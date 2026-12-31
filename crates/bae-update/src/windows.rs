//! Windows install step, after the old program has ended. The only process
//! this ends is the runner from this installation. Restart Manager only reports.
use std::io;
use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::Path;

use windows_sys::Win32::Foundation::ERROR_MORE_DATA;
use windows_sys::Win32::System::RestartManager::{
    CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources,
    RmStartSession,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW,
    TerminateProcess,
};

pub(super) fn finish_runner(root: &Path, pid: u32) {
    // SAFETY: keep this handle for every check and for ending the process.
    // The PID found earlier may already have been reused.
    let handle = unsafe {
        let h = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
            0,
            pid,
        );
        if h.is_null() {
            return;
        }
        OwnedHandle::from_raw_handle(h)
    };
    let mut path = vec![0_u16; 32_768];
    let mut len = path.len() as u32;
    // SAFETY: the buffer has len code units, the process handle is still open.
    if unsafe { QueryFullProcessImageNameW(handle.as_raw_handle(), 0, path.as_mut_ptr(), &mut len) }
        == 0
    {
        return;
    }
    let image = std::ffi::OsString::from_wide(&path[..len as usize]);
    let expected = root.join("bae-aex-runner.exe");
    if bae_platform::process::real_path(Path::new(&image)).as_deref() == Some(expected.as_path()) {
        // SAFETY: this is still the exact child checked above. The caller
        // waits for the process to disappear before touching any files.
        unsafe { TerminateProcess(handle.as_raw_handle(), 1) };
    }
}

/// Identify file users only after the bounded retries. No shutdown request
/// is sent to any of them, even if Restart Manager says they can restart.
fn users(file: &Path) -> Vec<String> {
    let file: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    let mut key = [0; CCH_RM_SESSION_KEY as usize + 1];
    let mut session = 0;
    let mut apps = vec![RM_PROCESS_INFO::default(); 8];
    let (mut needed, mut reason) = (0, 0);
    // SAFETY: one terminated path, a session key including its terminator,
    // and space for count entries. Every started session ends here.
    unsafe {
        if RmStartSession(&mut session, 0, key.as_mut_ptr()) != 0 {
            return Vec::new();
        }
        let null = std::ptr::null();
        let mut result =
            RmRegisterResources(session, 1, &file.as_ptr(), 0, null, 0, std::ptr::null());
        if result == 0 {
            for _ in 0..2 {
                let mut count = apps.len() as u32;
                result = RmGetList(
                    session,
                    &mut needed,
                    &mut count,
                    apps.as_mut_ptr(),
                    &mut reason,
                );
                if result != ERROR_MORE_DATA {
                    apps.truncate(count as usize);
                    break;
                }
                apps.resize(needed as usize, RM_PROCESS_INFO::default());
            }
        }
        RmEndSession(session);
        if result != 0 {
            return Vec::new();
        }
    }
    apps.iter()
        .map(|app| {
            let pid = app.Process.dwProcessId;
            let name = app.strAppName.split(|&v| v == 0).next().unwrap_or_default();
            format!("{} (PID {pid})", String::from_utf16_lossy(name))
        })
        .collect()
}

pub(super) fn explain_lock(file: &Path, error: io::Error) -> io::Error {
    if !matches!(error.raw_os_error(), Some(5 | 32 | 33)) {
        return error;
    }
    let programs = users(file);
    if programs.is_empty() {
        return error;
    }
    io::Error::other(bae_i18n::tr("{programs} is using {file}. Close it or wait for it to finish, then try the update again.")
        .replace("{programs}", &programs.join(", "))
        .replace("{file}", &file.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_matching_name_alone_does_not_make_a_process_ours() {
        const CHILD: &str = "BAE_UPDATE_RUNNER_FIXTURE";
        if std::env::var_os(CHILD).is_some() {
            std::thread::sleep(std::time::Duration::from_secs(30));
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let root = bae_platform::process::real_path(folder.path()).unwrap();
        let runner = root.join("bae-aex-runner.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &runner).unwrap();
        let mut child = std::process::Command::new(&runner)
            .arg("a_matching_name_alone")
            .env(CHILD, "1")
            .spawn()
            .unwrap();
        let pid = child.id();
        finish_runner(&root.join("other"), pid);
        let host = root.join("bae.exe");
        std::fs::copy(&runner, &host).unwrap();
        let mut other = std::process::Command::new(&host)
            .arg("a_matching_name_alone")
            .env(CHILD, "1")
            .spawn()
            .unwrap();
        let place = crate::Place {
            kind: crate::Kind::Folder,
            waiting: root.join(".update"),
            root,
        };
        let others = crate::others::Others::of(&crate::Product::bae("0.2.13"), &place);
        assert!(others.to_close().is_some());
        others.finish_runners(&place);
        let holding = users(&runner);
        assert!(child.try_wait().unwrap().is_none());
        other.kill().unwrap();
        other.wait().unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(
            holding
                .iter()
                .any(|name| name.contains(&format!("PID {pid}"))),
            "{holding:?}"
        );
    }
}
