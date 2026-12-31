//! What BAE and its helper processes (plug-in runners) share: control
//! messages as length-prefixed JSON over the child's stdin/stdout, and frames
//! in shared memory both map ([`shm`]). A helper that is a program of Windows and runs in Wine
//! has other names for files than BAE on Linux ([`in_wine`]).

use std::fs::File;
use std::io::{self, Read, Write};

use serde::Serialize;

pub mod in_wine;
pub mod shm;

/// Largest control message accepted (pixels never go through the channel).
pub const MAX_MESSAGE: usize = 64 << 20;

/// Writes `value` as one message.
pub fn write_message(w: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    let bytes = serde_json::to_vec(value).map_err(io::Error::other)?;
    w.write_all(&(bytes.len() as u32).to_le_bytes())?;
    w.write_all(&bytes)?;
    w.flush()
}

/// Reads one message.
pub fn read_message(r: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "message too large",
        ));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    Ok(buf)
}

/// In a helper process: the protocol output, the original stdout, after
/// stdout itself was pointed at stderr (so `printf` in a plug-in cannot
/// corrupt the channel).
pub fn protocol_output() -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::os::fd::FromRawFd;
        // SAFETY: plain descriptor calls; the duplicate is owned by the File.
        unsafe {
            let fd = libc::dup(1);
            if fd < 0 || libc::dup2(2, 1) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(File::from_raw_fd(fd))
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsHandle;
        use windows_sys::Win32::System::Console::{
            GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
        };

        // The CRT already owns fd 1. Keep an independent pipe handle before
        // _dup2 closes it, then redirect both C and Win32 writers.
        let channel = io::stdout().as_handle().try_clone_to_owned()?;
        #[cfg(target_env = "gnu")]
        let _original = gnu::redirect();
        // SAFETY: standard descriptors and handles in the helper at startup.
        unsafe {
            if libc::dup2(2, 1) < 0 {
                return Err(io::Error::other("cannot redirect C stdout to stderr"));
            }
            if SetStdHandle(STD_OUTPUT_HANDLE, GetStdHandle(STD_ERROR_HANDLE)) == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(File::from(channel))
    }
}

/// A program built with MinGW, to run in Wine, has one of Windows' two C runtimes and plug-ins
/// may have the other. In Wine both are there before the program begins, and each has a
/// descriptor 1.
#[cfg(all(windows, target_env = "gnu"))]
mod gnu {
    use windows_sys::Win32::Foundation::{
        CloseHandle, HANDLE, HANDLE_FLAG_PROTECT_FROM_CLOSE, SetHandleInformation,
    };
    use windows_sys::Win32::System::Console::{GetStdHandle, STD_OUTPUT_HANDLE};
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

    /// The original stdout, closed when both runtimes have let go of it.
    pub struct Original(HANDLE);

    /// Points descriptor 1 of the C runtimes that are loaded at stderr. (One that is loaded
    /// later takes what the process has then.) They had one and the same handle there, and each
    /// closes it: the second would close whatever has its number by then. So none may, until
    /// the result is dropped.
    pub fn redirect() -> Original {
        type Dup2 = unsafe extern "C" fn(i32, i32) -> i32;
        // SAFETY: the process's own handle.
        let original = unsafe {
            let original = GetStdHandle(STD_OUTPUT_HANDLE);
            let keep = HANDLE_FLAG_PROTECT_FROM_CLOSE;
            SetHandleInformation(original, keep, keep);
            Original(original)
        };
        for library in ["msvcrt.dll\0", "ucrtbase.dll\0"] {
            let library: Vec<u16> = library.encode_utf16().collect();
            // SAFETY: names that end, and a function of that name in a library that stays.
            unsafe {
                let library = GetModuleHandleW(library.as_ptr());
                if library.is_null() {
                    continue;
                }
                if let Some(dup2) = GetProcAddress(library, c"_dup2".as_ptr().cast()) {
                    let dup2: Dup2 = std::mem::transmute(dup2);
                    dup2(2, 1);
                }
            }
        }
        original
    }

    impl Drop for Original {
        fn drop(&mut self) {
            // SAFETY: nobody has it any more.
            unsafe {
                SetHandleInformation(self.0, HANDLE_FLAG_PROTECT_FROM_CLOSE, 0);
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn plugin_stdout_stays_out_of_protocol() {
        // Redirect in a child so the other tests keep their streams.
        const CHILD: &str = "BAE_IPC_TEST_CHILD";
        if std::env::var_os(CHILD).is_some() {
            #[cfg(target_env = "gnu")]
            let ucrt = Ucrt::loaded();
            let mut channel = protocol_output().unwrap();
            #[cfg(target_env = "gnu")]
            ucrt.puts(c"plug-in log");
            // SAFETY: the string is valid for this call. Simulate a plug-in
            // logging through the C runtime that was initialized at startup.
            unsafe {
                assert!(libc::puts(c"plugin log".as_ptr()) >= 0);
                assert_eq!(libc::fflush(std::ptr::null_mut()), 0);
            }
            println!("host log");
            write_message(&mut channel, &42).unwrap();
            return;
        }

        let child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "tests::plugin_stdout_stays_out_of_protocol",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(child.status.success(), "{child:?}");
        let stderr = String::from_utf8_lossy(&child.stderr);
        let ucrt = cfg!(target_env = "gnu").then_some("plug-in log");
        for log in ["plugin log", "host log"].into_iter().chain(ucrt) {
            assert!(stderr.contains(log), "{child:?}");
            assert!(!String::from_utf8_lossy(&child.stdout).contains(log));
        }
        assert!(
            child
                .stdout
                .windows(6)
                .any(|w| w == [2, 0, 0, 0, b'4', b'2'])
        );
    }

    /// The C runtime of plug-ins, which is another than this program's.
    #[cfg(target_env = "gnu")]
    struct Ucrt(windows_sys::Win32::Foundation::HMODULE);

    #[cfg(target_env = "gnu")]
    impl Ucrt {
        fn loaded() -> Self {
            use windows_sys::Win32::System::LibraryLoader::LoadLibraryA;
            // SAFETY: a library of the system's, by a name that ends.
            Ucrt(unsafe { LoadLibraryA(c"ucrtbase.dll".as_ptr().cast()) })
        }

        fn puts(&self, text: &std::ffi::CStr) {
            use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
            type Puts = unsafe extern "C" fn(*const std::ffi::c_char) -> i32;
            type Flush = unsafe extern "C" fn(*mut std::ffi::c_void) -> i32;
            // SAFETY: functions of these names in the C runtime, a text that ends.
            unsafe {
                let of = |name: &std::ffi::CStr| GetProcAddress(self.0, name.as_ptr().cast());
                let puts: Puts = std::mem::transmute(of(c"puts").unwrap());
                let flush: Flush = std::mem::transmute(of(c"fflush").unwrap());
                assert!(puts(text.as_ptr()) >= 0);
                assert_eq!(flush(std::ptr::null_mut()), 0);
            }
        }
    }
}
