//! Other processes this one started.

#[cfg(not(windows))]
use std::process::Child;
use std::process::Command;
use std::time::Duration;

/// On Windows a program for the command line opens a black window of its own when BAE,
/// which has none, starts it: over every other window, for as long as it runs. With this
/// it has none. Programs with windows of their own show them as ever.
pub fn without_console(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(
        command,
        windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
    );
    command
}

/// A process BAE started to do something for it.
#[cfg(not(windows))]
pub type Helper = Child;

/// A process BAE started to do something for it ([`crate::unseen::start`]).
#[cfg(windows)]
#[derive(Debug)]
pub struct Helper {
    process: std::os::windows::io::OwnedHandle,
    id: u32,
}

#[cfg(windows)]
impl Helper {
    pub(crate) fn new(process: std::os::windows::io::OwnedHandle, id: u32) -> Self {
        Helper { process, id }
    }

    /// Its number, while this is there.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Ends it.
    pub fn kill(&mut self) -> std::io::Result<()> {
        // SAFETY: a process this opened.
        match unsafe { windows_sys::Win32::System::Threading::TerminateProcess(self.handle(), 1) } {
            0 => Err(std::io::Error::last_os_error()),
            _ => Ok(()),
        }
    }

    /// Waits for its end: how it ended.
    pub fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        let ended = self.ended_within(windows_sys::Win32::System::Threading::INFINITE)?;
        ended.ok_or_else(|| std::io::ErrorKind::TimedOut.into())
    }

    /// How it ended, if it has.
    pub fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.ended_within(0)
    }

    fn ended_within(&self, time: u32) -> std::io::Result<Option<std::process::ExitStatus>> {
        use std::os::windows::process::ExitStatusExt;
        use windows_sys::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
        let mut code = 0;
        // SAFETY: a process this opened, and an out value.
        unsafe {
            match WaitForSingleObject(self.handle(), time) {
                WAIT_TIMEOUT => return Ok(None),
                WAIT_OBJECT_0 if GetExitCodeProcess(self.handle(), &mut code) != 0 => {}
                _ => return Err(std::io::Error::last_os_error()),
            }
        }
        Ok(Some(std::process::ExitStatus::from_raw(code)))
    }

    fn handle(&self) -> windows_sys::Win32::Foundation::HANDLE {
        std::os::windows::io::AsRawHandle::as_raw_handle(&self.process)
    }
}

/// A window of another program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    /// Its HWND.
    pub id: usize,
    /// Its title, and the longest text in it.
    pub says: String,
    /// It is a message box, which goes when somebody answers it.
    pub asks: bool,
}

/// The CPU time `child` has used so far (user and system, all its
/// threads), where the platform tells: whether a helper process is still
/// working or waits for something that will not come.
pub fn cpu_time(child: &Helper) -> Option<Duration> {
    platform::cpu_time(child)
}

/// The most memory `child` ever held that the system could not give to others: on
/// macOS its footprint (what it has on the GPU too), on Windows its private bytes.
pub fn most_memory(child: &Helper) -> Option<u64> {
    memory_of(child).map(|(_, most)| most)
}

/// What `child` holds of that now ([`most_memory`]).
pub fn memory(child: &Helper) -> Option<u64> {
    memory_of(child).map(|(now, _)| now)
}

/// What the process `pid` holds of graphics memory beside [`memory`]: on a graphics
/// card with memory of its own, and in the computer's for the graphics driver. Windows
/// only; macOS counts both in the footprint.
pub fn graphics_memory(pid: u32) -> Option<[u64; 2]> {
    #[cfg(windows)]
    return crate::memory::graphics_memory_of(pid);
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// Whether the window in front is one of this program's, also when what has the keyboard is
/// a part of it that another program draws (a panel of WebView2's). Windows only.
pub fn is_in_front() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        let mut process = 0;
        // SAFETY: a window or null, and an out value.
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
        process == std::process::id()
    }
    #[cfg(not(windows))]
    false
}

/// Whether the user is at this program: a window of its own or of a process it started, such as
/// that of a plug-in, is in front. Where the system does not say, they are.
pub fn is_active() -> bool {
    #[cfg(any(windows, target_os = "macos"))]
    return match in_front() {
        Front::Own => true,
        Front::Of(program) => is_ours(&program),
        Front::Unknown => cfg!(target_os = "macos"),
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    true
}

/// Those BAE starts lie beside it.
#[cfg(any(windows, target_os = "macos"))]
fn is_ours(program: &std::path::Path) -> bool {
    static OWN: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let folder = |path: &std::path::Path| Some(path.parent()?.to_string_lossy().to_lowercase());
    let own = OWN.get_or_init(|| folder(&std::env::current_exe().ok()?));
    own.is_some() && *own == folder(program)
}

/// Whose window is in front.
#[cfg(any(windows, target_os = "macos"))]
enum Front {
    /// This process's.
    Own,
    /// Another program's.
    Of(std::path::PathBuf),
    Unknown,
}

#[cfg(windows)]
fn in_front() -> Front {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };
    let mut name = [0_u16; 1024];
    let mut length = name.len() as u32;
    // SAFETY: plain questions about a window and a process that may be gone, which then fail; the
    // handle is closed, and `length` is the room in `name`.
    let known = unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &raw mut id);
        if id == std::process::id() {
            return Front::Own;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            return Front::Unknown;
        }
        let known = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            name.as_mut_ptr(),
            &raw mut length,
        );
        CloseHandle(process);
        known
    };
    if known == 0 {
        return Front::Unknown;
    }
    use std::os::windows::ffi::OsStringExt as _;
    Front::Of(std::ffi::OsString::from_wide(&name[..length as usize]).into())
}

#[cfg(target_os = "macos")]
fn in_front() -> Front {
    let front = objc2::rc::autoreleasepool(|_| {
        use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
        // SAFETY: plain getters of AppKit's for any thread.
        unsafe {
            let all: Option<Retained<AnyObject>> = msg_send![class!(NSWorkspace), sharedWorkspace];
            let front: Option<Retained<AnyObject>> = msg_send![&*all?, frontmostApplication];
            let front = front?;
            let id: i32 = msg_send![&*front, processIdentifier];
            if id == std::process::id() as i32 {
                return Some(Front::Own);
            }
            let file: Option<Retained<AnyObject>> = msg_send![&*front, executableURL];
            let path: Option<Retained<objc2_foundation::NSString>> = msg_send![&*file?, path];
            Some(Front::Of(path?.to_string().into()))
        }
    });
    front.unwrap_or(Front::Unknown)
}

/// Puts `window` (an HWND) of the process `pid` before this program's, which has to be the
/// one in front: no other may do that. Windows only.
pub fn bring_forward(pid: u32, window: usize) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, SetForegroundWindow,
        };
        // SAFETY: a process id, and a window that may be gone.
        unsafe {
            AllowSetForegroundWindow(pid);
            SetForegroundWindow(window as _);
        }
    }
    #[cfg(not(windows))]
    let _ = (pid, window);
}

/// `window` (an HWND of this program's) takes the mouse and the keys again. A window of another
/// process that was to be answered first kept it from that, and ended without a word. Windows
/// only.
pub fn take_input_again(window: usize) {
    #[cfg(windows)]
    // SAFETY: a window that may be gone.
    unsafe {
        windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(window as _, 1);
    }
    #[cfg(not(windows))]
    let _ = window;
}

/// Sends the process `pid` a signal of Unix' (0: none, only whether it runs). Windows
/// knows only two: 0, and every other ends it.
pub fn signal(pid: u32, signal: i32) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let pid = i32::try_from(pid).map_err(|_| std::io::ErrorKind::InvalidInput)?;
        // SAFETY: takes numbers.
        match unsafe { libc::kill(pid, signal) } {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        }
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
        use windows_sys::Win32::System::Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
            TerminateProcess,
        };
        let rights = match signal {
            0 => PROCESS_QUERY_LIMITED_INFORMATION,
            _ => PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
        };
        // SAFETY: a handle that is closed here, and a number to write into.
        unsafe {
            let handle = OpenProcess(rights, 0, pid);
            if handle.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            let mut code = 0;
            let runs = GetExitCodeProcess(handle, &mut code) != 0 && code == STILL_ACTIVE as u32;
            let done = runs && (signal == 0 || TerminateProcess(handle, 1) != 0);
            CloseHandle(handle);
            match done {
                true => Ok(()),
                false => Err(std::io::ErrorKind::NotFound.into()),
            }
        }
    }
}

/// The name of the program the process `pid` runs, as its file is called, without the
/// ending. Windows and Linux; none for a process of the system or one that ended.
pub fn program_name(pid: u32) -> Option<String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        };
        let mut name = [0_u16; 1024];
        let mut length = name.len() as u32;
        // SAFETY: a handle that is closed here; the call writes at most `length` characters.
        let done = unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let done = QueryFullProcessImageNameW(handle, 0, name.as_mut_ptr(), &mut length);
            CloseHandle(handle);
            done
        };
        let path = String::from_utf16_lossy(name.get(..length as usize).filter(|_| done != 0)?);
        let stem = std::path::Path::new(&path).file_stem()?;
        Some(stem.to_string_lossy().into_owned())
    }
    #[cfg(target_os = "linux")]
    {
        // (A thread of the system has no file; another user's program does not tell its.)
        let file = std::fs::read_link(format!("/proc/{pid}/exe")).ok();
        let file = file.as_deref().and_then(std::path::Path::file_name);
        let file = file.map(|name| name.to_string_lossy().into_owned());
        // (Of one that was updated while it runs the old file is gone.)
        let file = file.map(|name| name.trim_end_matches(" (deleted)").to_owned());
        // Wine runs all of Windows' programs, and has their names here.
        file.filter(|name| !name.starts_with("wine")).or_else(|| {
            let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
            Some(name.trim().to_owned()).filter(|name| !name.is_empty())
        })
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = pid;
        None
    }
}

/// Lowers the calling thread's priority (utility QoS on Apple platforms, below normal on
/// Windows): it does something nobody waits for.
pub fn lower_this_thread() {
    #[cfg(target_vendor = "apple")]
    // SAFETY: changes only the calling thread's QoS class.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0);
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
        };
        // SAFETY: GetCurrentThread is the calling thread's pseudo handle.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
    }
}

/// `path` without links, and on Windows in long names, on the drive or the server it really is
/// on, and without the `\\?\` that other programs do not take. `None` where there is nothing.
pub fn real_path(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let real = path.canonicalize().ok()?;
    let plain = real.to_str().and_then(|p| p.strip_prefix(r"\\?\"));
    Some(match plain {
        Some(plain) => match plain.strip_prefix(r"UNC\") {
            Some(shared) => format!(r"\\{shared}").into(),
            None => plain.into(),
        },
        None => real,
    })
}

/// The programs that run from `folder` ([`real_path`]) or below it, as far as this user may see
/// them: the process and its program's file. Without this process.
pub fn run_from(folder: &std::path::Path) -> Vec<(u32, std::path::PathBuf)> {
    let me = std::process::id();
    #[cfg(windows)]
    let found = {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::ProcessStatus::EnumProcesses;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        };
        let mut pids = vec![0_u32; 16_384];
        let mut bytes = 0;
        // SAFETY: the buffer has that many bytes.
        let done =
            unsafe { EnumProcesses(pids.as_mut_ptr(), size_of_val(&pids[..]) as u32, &mut bytes) };
        pids.truncate(if done == 0 { 0 } else { bytes as usize / 4 });
        // (Paths are the same whatever the case, and the slashes.)
        let same = |p: &std::path::Path| p.to_string_lossy().to_lowercase().replace('/', r"\");
        let within = same(folder) + r"\";
        let mut name = vec![0_u16; 32_768];
        let mut found = Vec::new();
        for pid in pids {
            let mut length = name.len() as u32;
            // SAFETY: a handle that is closed here; the call writes at most `length` characters.
            let done = unsafe {
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if handle.is_null() {
                    continue;
                }
                let done = QueryFullProcessImageNameW(handle, 0, name.as_mut_ptr(), &mut length);
                CloseHandle(handle);
                done
            };
            if done == 0 {
                continue;
            }
            let program =
                std::path::PathBuf::from(String::from_utf16_lossy(&name[..length as usize]));
            if same(&program).starts_with(&within) {
                found.push((pid, program));
                continue;
            }
            // It says how it was started: by a short name (`PROGRA~1`), through a link or from a
            // drive that is a server's folder. (Only what has its name there is looked at.)
            let there = program.file_name().map(|name| folder.join(name));
            if there.is_some_and(|there| there.is_file())
                && let Some(real) = real_path(&program)
                && same(&real).starts_with(&within)
            {
                found.push((pid, real));
            }
        }
        found
    };
    #[cfg(target_os = "macos")]
    let found = {
        let mut pids = vec![0 as libc::pid_t; 16_384];
        // SAFETY: the buffer has that many bytes.
        let count = unsafe {
            libc::proc_listallpids(
                pids.as_mut_ptr().cast(),
                size_of_val(&pids[..]) as libc::c_int,
            )
        };
        pids.truncate(count.max(0) as usize);
        let mut name = vec![0_u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        let mut found = Vec::new();
        for pid in pids {
            // SAFETY: the buffer has that many bytes.
            let length =
                unsafe { libc::proc_pidpath(pid, name.as_mut_ptr().cast(), name.len() as u32) };
            let Ok(program) = std::str::from_utf8(&name[..length.max(0) as usize]) else {
                continue;
            };
            if std::path::Path::new(program).starts_with(folder) {
                found.push((pid as u32, program.into()));
            }
        }
        found
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let found: Vec<(u32, std::path::PathBuf)> = {
        let _ = folder;
        Vec::new()
    };
    found.into_iter().filter(|(pid, _)| *pid != me).collect()
}

/// What the process `pid`, one of this user's, was started with, without the program itself.
/// `None`: it ended, or this user may not see it.
pub fn arguments(pid: u32) -> Option<Vec<String>> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree, UNICODE_STRING};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        use windows_sys::Win32::UI::Shell::CommandLineToArgvW;
        #[link(name = "ntdll", kind = "raw-dylib")]
        unsafe extern "system" {
            fn NtQueryInformationProcess(
                process: HANDLE,
                what: i32,
                to: *mut std::ffi::c_void,
                size: u32,
                needed: *mut u32,
            ) -> i32;
        }
        /// ProcessCommandLineInformation, since Windows 8.1: a `UNICODE_STRING` and its text.
        const COMMAND_LINE: i32 = 60;
        // (As large as such a text can be, aligned for what stands before it.)
        let mut buffer = vec![0_u64; (size_of::<UNICODE_STRING>() + (1 << 16)) / 8 + 1];
        let size = size_of_val(&buffer[..]) as u32;
        // SAFETY: a handle that is closed here, a buffer of that size; the text is in it, and
        // ended with a zero for the call that takes it apart, whose memory is given back.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut needed = 0;
            let to = buffer.as_mut_ptr().cast();
            let done = NtQueryInformationProcess(handle, COMMAND_LINE, to, size, &mut needed);
            CloseHandle(handle);
            if done != 0 {
                return None;
            }
            let text = &*buffer.as_ptr().cast::<UNICODE_STRING>();
            if text.Buffer.is_null() {
                return None;
            }
            let line = std::slice::from_raw_parts(text.Buffer, usize::from(text.Length) / 2);
            let line: Vec<u16> = line.iter().copied().chain([0]).collect();
            let mut count = 0;
            let words = CommandLineToArgvW(line.as_ptr(), &mut count);
            if words.is_null() {
                return None;
            }
            let word = |at: usize| {
                let from = *words.add(at);
                let length = (0..).take_while(|n| *from.add(*n) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(from, length))
            };
            let all = (1..count as usize).map(word).collect();
            LocalFree(words.cast());
            Some(all)
        }
    }
    #[cfg(target_os = "macos")]
    {
        let mut name = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid as libc::c_int];
        let mut bytes = vec![0_u8; 1 << 20];
        let mut length = bytes.len();
        // SAFETY: a name of three numbers, and a buffer of that length.
        let done = unsafe {
            libc::sysctl(
                name.as_mut_ptr(),
                3,
                bytes.as_mut_ptr().cast(),
                &mut length,
                std::ptr::null_mut(),
                0,
            )
        };
        if done != 0 {
            return None;
        }
        // How many there are, the program's file, zeros, and then each with a zero at its end.
        let count = u32::from_ne_bytes(*bytes.get(..length)?.first_chunk()?) as usize;
        let rest = bytes.get(4..length)?;
        let rest = &rest[rest.iter().position(|b| *b == 0)?..];
        let rest = &rest[rest.iter().position(|b| *b != 0)?..];
        let words = rest.split(|b| *b == 0).take(count).skip(1);
        Some(
            words
                .map(|w| String::from_utf8_lossy(w).into_owned())
                .collect(),
        )
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = pid;
        None
    }
}

/// [`memory`] of the process `pid`, one of this user's; none once it ended.
pub fn memory_of_pid(pid: u32) -> Option<u64> {
    held_by(pid).map(|(now, _)| now)
}

#[cfg(not(windows))]
fn memory_of(child: &Helper) -> Option<(u64, u64)> {
    held_by(child.id())
}

/// What process `pid` holds now, and the most it ever held.
#[cfg(target_os = "macos")]
fn held_by(pid: u32) -> Option<(u64, u64)> {
    let mut info = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: the flavor and the buffer agree.
    let result = unsafe {
        libc::proc_pid_rusage(
            pid as libc::c_int,
            libc::RUSAGE_INFO_V4,
            info.as_mut_ptr().cast(),
        )
    };
    // SAFETY: filled in.
    let info = (result == 0).then(|| unsafe { info.assume_init() })?;
    Some((info.ri_phys_footprint, info.ri_lifetime_max_phys_footprint))
}

#[cfg(windows)]
fn memory_of(child: &Helper) -> Option<(u64, u64)> {
    // SAFETY: the handle is the child's, open while `child` lives.
    unsafe { held_through(child.handle()) }
}

#[cfg(windows)]
fn held_by(pid: u32) -> Option<(u64, u64)> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };
    // SAFETY: the handle, if there is one, is closed once, after its last use.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
        if process.is_null() {
            return None;
        }
        let held = held_through(process);
        CloseHandle(process);
        held
    }
}

/// # Safety
/// `process` is an open handle that may ask for this.
#[cfg(windows)]
unsafe fn held_through(process: windows_sys::Win32::Foundation::HANDLE) -> Option<(u64, u64)> {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut usage = PROCESS_MEMORY_COUNTERS {
        cb: size,
        ..Default::default()
    };
    // SAFETY: the caller's handle; the larger structure begins as the smaller one and
    // says how large it is.
    let done = unsafe { K32GetProcessMemoryInfo(process, (&raw mut usage).cast(), size) };
    (done != 0).then_some((usage.PagefileUsage as u64, usage.PeakPagefileUsage as u64))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn held_by(pid: u32) -> Option<(u64, u64)> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let bytes = |name: &str| {
        let line = status.lines().find_map(|l| l.strip_prefix(name))?;
        let kilobytes: u64 = line.split_whitespace().next()?.parse().ok()?;
        Some(kilobytes << 10)
    };
    Some((bytes("VmRSS:")?, bytes("VmHWM:")?))
}

/// Lowers the priority of `child`: it gets the processor time others leave.
pub fn lower_priority(child: &Helper) {
    #[cfg(unix)]
    // SAFETY: changes the priority of the child only; if that is refused it
    // keeps the one it has.
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, child.id(), 10);
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            BELOW_NORMAL_PRIORITY_CLASS, SetPriorityClass,
        };
        // SAFETY: the handle is the child's, open while `child` lives.
        unsafe { SetPriorityClass(child.handle(), BELOW_NORMAL_PRIORITY_CLASS) };
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::Helper;
    use std::mem::MaybeUninit;
    use std::time::Duration;

    // libc points to the mach2 crate for mach_timebase_info, which is the
    // same call.
    #[allow(deprecated)]
    pub(super) fn cpu_time(child: &Helper) -> Option<Duration> {
        let mut info = MaybeUninit::<libc::proc_taskinfo>::uninit();
        let size = size_of::<libc::proc_taskinfo>() as libc::c_int;
        // SAFETY: the flavor, buffer type and byte count agree.
        let result = unsafe {
            libc::proc_pidinfo(
                child.id() as libc::c_int,
                libc::PROC_PIDTASKINFO,
                0,
                info.as_mut_ptr().cast(),
                size,
            )
        };
        if result != size {
            return None;
        }
        // SAFETY: proc_pidinfo filled the structure.
        let info = unsafe { info.assume_init() };
        let ticks = info.pti_total_user.saturating_add(info.pti_total_system);
        // The task's times are in Mach absolute time units (nanoseconds on
        // Intel, not on Apple silicon).
        let mut base = libc::mach_timebase_info { numer: 0, denom: 0 };
        // SAFETY: base is writable.
        if unsafe { libc::mach_timebase_info(&mut base) } != 0 || base.denom == 0 {
            return None;
        }
        let nanos = u128::from(ticks) * u128::from(base.numer) / u128::from(base.denom);
        Some(Duration::from_nanos(nanos.min(u128::from(u64::MAX)) as u64))
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::Helper;
    use std::time::Duration;

    pub(super) fn cpu_time(child: &Helper) -> Option<Duration> {
        let stat = std::fs::read_to_string(format!("/proc/{}/stat", child.id())).ok()?;
        // The command can hold spaces and parentheses: the fields start
        // after its last ')'. utime and stime are fields 14 and 15.
        let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
        let ticks: u64 =
            fields.get(11)?.parse::<u64>().ok()? + fields.get(12)?.parse::<u64>().ok()?;
        // SAFETY: sysconf has no preconditions.
        let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        (hz > 0).then(|| Duration::from_secs_f64(ticks as f64 / hz as f64))
    }
}

#[cfg(windows)]
mod platform {
    use super::Helper;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetProcessTimes;

    pub(super) fn cpu_time(child: &Helper) -> Option<Duration> {
        let zero = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
        // SAFETY: the handle is the child's, open while `child` lives; the
        // four outputs are writable.
        let ok = unsafe {
            GetProcessTimes(
                child.handle(),
                &mut created,
                &mut exited,
                &mut kernel,
                &mut user,
            )
        };
        let hundreds =
            |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        (ok != 0).then(|| Duration::from_nanos((hundreds(kernel) + hundreds(user)) * 100))
    }
}

#[cfg(not(any(unix, windows)))]
mod platform {
    use super::Helper;
    use std::time::Duration;

    pub(super) fn cpu_time(_child: &Helper) -> Option<Duration> {
        None
    }
}

/// From here on the process ends without the C library's clean-up. The graphics
/// driver takes itself down in it, under threads that still make pipelines: that
/// is a segmentation fault in NVIDIA's (#2675), and waiting for the threads would
/// hold up quitting. BAE leaves nothing to the clean-up.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn end_without_clean_up() {
    use std::ffi::{c_int, c_void};
    unsafe extern "C" {
        /// glibc: `function` is called with the exit status, the last one first.
        fn on_exit(
            function: unsafe extern "C" fn(c_int, *mut c_void),
            argument: *mut c_void,
        ) -> c_int;
    }
    unsafe extern "C" fn end(status: c_int, _: *mut c_void) {
        // SAFETY: ends the process.
        unsafe { libc::_exit(status) }
    }
    // SAFETY: `end` fits what glibc calls and needs no argument.
    unsafe { on_exit(end, std::ptr::null_mut()) };
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_childs_priority_is_lowered() {
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .unwrap();
        // SAFETY: reads the priority of the child.
        let priority = || unsafe { libc::getpriority(libc::PRIO_PROCESS, child.id()) };
        let before = priority();
        lower_priority(&child);
        let after = priority();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(after > before, "{before} to {after}");
    }

    /// A process that works shows its CPU time grow; one that waits does
    /// not.
    #[test]
    fn a_working_child_uses_cpu_time_and_a_waiting_one_does_not() {
        let mut busy = std::process::Command::new("/bin/sh")
            // (It ends with this process, however that ends.)
            .args(["-c", "while kill -0 $PPID 2>/dev/null; do :; done"])
            .spawn()
            .unwrap();
        let mut idle = std::process::Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let (b0, i0) = (cpu_time(&busy).unwrap(), cpu_time(&idle).unwrap());
        std::thread::sleep(Duration::from_millis(500));
        let (b1, i1) = (cpu_time(&busy).unwrap(), cpu_time(&idle).unwrap());
        let _ = busy.kill();
        let _ = idle.kill();
        let _ = busy.wait();
        let _ = idle.wait();
        assert!(b1 - b0 >= Duration::from_millis(100), "{b0:?} -> {b1:?}");
        assert!(i1 - i0 < Duration::from_millis(20), "{i0:?} -> {i1:?}");
    }
}

/// The processor time the calling thread has had so far. Next to the time
/// that passed it tells how much of a processor the thread gets.
pub fn thread_cpu_time() -> Option<std::time::Duration> {
    #[cfg(unix)]
    {
        let mut time = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: writes the time into `time`.
        let got = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) };
        (got == 0).then(|| std::time::Duration::new(time.tv_sec as u64, time.tv_nsec as u32))
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
        let zero = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
        // SAFETY: the pseudo handle of this thread, and four places to write to.
        let got = unsafe {
            GetThreadTimes(
                GetCurrentThread(),
                &mut created,
                &mut exited,
                &mut kernel,
                &mut user,
            )
        };
        // In units of 100 ns.
        let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
        (got != 0).then(|| std::time::Duration::from_nanos((ticks(kernel) + ticks(user)) * 100))
    }
}

#[cfg(all(test, any(windows, target_os = "macos")))]
mod arguments_tests {
    #[test]
    fn a_process_says_what_it_was_started_with() {
        let (program, words) = match cfg!(windows) {
            true => ("ping", ["-n", "20", "127.0.0.1"].as_slice()),
            false => ("/bin/sleep", ["20"].as_slice()),
        };
        let mut other = std::process::Command::new(program);
        let mut other = (other.args(words).stdout(std::process::Stdio::null()))
            .spawn()
            .unwrap();
        let said = super::arguments(other.id());
        other.kill().unwrap();
        other.wait().unwrap();
        assert_eq!(said.unwrap(), words);
        // This one, too.
        let own: Vec<_> = std::env::args().skip(1).collect();
        assert_eq!(super::arguments(std::process::id()).unwrap(), own);
    }
}
