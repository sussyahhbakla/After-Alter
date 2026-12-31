//! The runner in Wine, for a BAE that is a program of Linux (`docs/linux/plugins-design.md`).
//! Files have other names here than there; and BAE is no process this one can wait for, but
//! its requests come through a pipe that ends with it.
//!
//! BAE says that it is one with [`DRIVES_ENV`]: without that nothing here does anything, also
//! in Wine (BAE for Windows may run there itself).

use bae_aex_host::general::Question;
use bae_aex_host::ipc::Request;
#[cfg(windows)]
use bae_aex_host::paths;

/// Every path in `request`, which BAE sent, becomes the one it has here.
pub fn receive(request: &mut Request) {
    #[cfg(windows)]
    if platform::DRIVES.is_some() {
        paths::of_request(request, &platform::here);
    }
    let _ = request;
}

/// Every path in `question` becomes the one BAE has.
pub(crate) fn asks(question: &mut Question) {
    #[cfg(windows)]
    if platform::DRIVES.is_some() {
        paths::of_question(question, &platform::there);
    }
    let _ = question;
}

/// The name `file` has here, which has this one for BAE.
pub(crate) fn here(file: String) -> String {
    #[cfg(windows)]
    if platform::DRIVES.is_some() {
        return platform::here(&file).unwrap_or(file);
    }
    file
}

/// The name `file` has for BAE.
pub(crate) fn there(file: &str) -> String {
    #[cfg(windows)]
    if platform::DRIVES.is_some()
        && let Some(file) = platform::there(file)
    {
        return file;
    }
    file.to_owned()
}

/// [`there`] for every line of `text` that is a file.
pub(crate) fn lines(text: String) -> String {
    #[cfg(windows)]
    if platform::DRIVES.is_some() {
        let ends = ['\r', '\n'];
        let lines = text.split_inclusive(ends).map(|line| {
            let file = line.trim_end_matches(ends);
            there(file) + &line[file.len()..]
        });
        return lines.collect();
    }
    text
}

#[cfg(windows)]
pub use platform::ends_with_input;

#[cfg(windows)]
mod platform {
    use super::*;
    use std::collections::HashMap;
    use std::ffi::{CStr, CString, OsStr, c_char, c_void};
    use std::os::windows::ffi::OsStrExt as _;
    use std::os::windows::io::AsRawHandle as _;
    use std::path::Path;
    use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
    use std::time::Duration;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
        fn GetProcessHeap() -> *mut c_void;
        fn HeapFree(heap: *mut c_void, flags: u32, memory: *mut c_void) -> i32;
        fn PeekNamedPipe(
            pipe: *mut c_void,
            buffer: *mut c_void,
            size: u32,
            read: *mut u32,
            available: *mut u32,
            left: *mut u32,
        ) -> i32;
    }

    /// Where the drives are for BAE, if it is a program of Linux.
    pub(super) static DRIVES: LazyLock<Option<HashMap<char, String>>> = LazyLock::new(|| {
        let drives = std::env::var(paths::DRIVES_ENV).ok()?;
        serde_json::from_str(&drives).ok()
    });

    /// A function of Wine's own.
    fn of_wine(library: &str, name: &CStr) -> Option<*mut c_void> {
        // SAFETY: looks up a loaded library and a function in it, both by names that end.
        let function = unsafe {
            let library = GetModuleHandleW(wide(OsStr::new(library)).as_ptr());
            (!library.is_null()).then(|| GetProcAddress(library, name.as_ptr()))?
        };
        (!function.is_null()).then_some(function)
    }

    fn wide(text: &OsStr) -> Vec<u16> {
        text.encode_wide().chain([0]).collect()
    }

    /// The names of files BAE has sent. The same few are in every message about a comp's
    /// layers, and BAE has to get back the very one it sent: it compares them.
    #[derive(Default)]
    struct Known {
        here: HashMap<String, String>,
        there: HashMap<String, String>,
    }

    static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

    fn known() -> MutexGuard<'static, Known> {
        KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The path of Linux `path` as Windows has it (Wine knows which drive it is on: `C:` for
    /// what is in its folder, else `Z:`).
    pub(super) fn here(path: &str) -> Option<String> {
        const MOST: usize = 4096;
        if !path.starts_with('/') {
            return None;
        }
        if let Some(name) = known().here.get(path) {
            return Some(name.clone());
        }
        type Asks = unsafe extern "C" fn(*const c_char) -> *mut u16;
        let asks = of_wine("kernel32.dll", c"wine_get_dos_file_name")?;
        let text = CString::new(path).ok()?;
        // SAFETY: the function of that name, a text that ends; what it gives is ours to free.
        let name = unsafe {
            let asks = std::mem::transmute::<*mut c_void, Asks>(asks);
            let said = asks(text.as_ptr());
            if said.is_null() {
                return None;
            }
            let len = (0..).take_while(|at| *said.add(*at) != 0).count();
            let name = String::from_utf16_lossy(std::slice::from_raw_parts(said, len));
            HeapFree(GetProcessHeap(), 0, said.cast());
            name
        };
        let mut known = known();
        if known.here.len() >= MOST {
            *known = Known::default();
        }
        known.here.insert(path.to_owned(), name.clone());
        known.there.insert(name.clone(), path.to_owned());
        Some(name)
    }

    /// The path of Windows `path` as Linux has it, with the capitals its folders really have.
    pub(super) fn there(path: &str) -> Option<String> {
        if path.starts_with('/') || !Path::new(path).is_absolute() {
            return None;
        }
        if let Some(file) = known().there.get(path) {
            return Some(file.clone());
        }
        let name = of_file(Path::new(path))?;
        // Wine says it by its own links to the drives, which are nothing to keep in a project.
        let linked = name.split_once("/dosdevices/").and_then(|(_, rest)| {
            let (drive, rest) = rest.split_once(':')?;
            let root = DRIVES.as_ref()?.get(&drive.parse().ok()?)?;
            Some(format!("{}{rest}", root.trim_end_matches('/')))
        });
        Some(linked.unwrap_or(name))
    }

    /// [`there`] in Wine's words. A file in a folder that is not there yet has a path, too.
    fn of_file(path: &Path) -> Option<String> {
        type Asks = unsafe extern "C" fn(*const u16) -> *mut c_char;
        let asks = of_wine("kernel32.dll", c"wine_get_unix_file_name")?;
        let text = wide(path.as_os_str());
        // SAFETY: the function of that name, a text that ends; what it gives is ours to free.
        let name = unsafe {
            let asks = std::mem::transmute::<*mut c_void, Asks>(asks);
            let said = asks(text.as_ptr());
            (!said.is_null()).then(|| {
                let name = CStr::from_ptr(said).to_string_lossy().into_owned();
                HeapFree(GetProcessHeap(), 0, said.cast());
                name
            })
        };
        name.or_else(|| {
            let (folder, name) = (path.parent()?, path.file_name()?.to_str()?);
            Some(format!("{}/{name}", of_file(folder)?.trim_end_matches('/')))
        })
    }

    /// For a BAE on Linux: says that the runner runs, and has a thread end it `after` the
    /// requests have ended, if it is still there then. (It may wait for an answer in a window
    /// of the plug-in's, and does not read them.) Whether BAE is one.
    pub fn ends_with_input(after: Duration, end: fn(u8) -> !) -> bool {
        if DRIVES.is_none() {
            return false;
        }
        crate::eprintln!("bae-aex-runner: {}{}", bae_aex_host::ipc::RUNS, version());
        let input = std::io::stdin().as_raw_handle() as usize;
        let look = move || {
            // SAFETY: looks how much there is to read of the process's own input, and takes
            // nothing of it. It fails once the other end is gone and all is read.
            while unsafe {
                let none = std::ptr::null_mut();
                PeekNamedPipe(input as _, none, 0, none.cast(), none.cast(), none.cast())
            } != 0
            {
                std::thread::sleep(Duration::from_millis(500));
            }
            std::thread::sleep(after);
            end(1)
        };
        let _ = std::thread::Builder::new()
            .name("bae-aex-ends".into())
            .spawn(look);
        true
    }

    /// Which Wine this is.
    fn version() -> String {
        type Says = unsafe extern "C" fn() -> *const c_char;
        let Some(says) = of_wine("ntdll.dll", c"wine_get_version") else {
            return "Windows".into();
        };
        // SAFETY: the function of that name gives a text that stays.
        let version = unsafe {
            let says = std::mem::transmute::<*mut c_void, Says>(says);
            CStr::from_ptr(says())
        };
        format!("Wine {}", version.to_string_lossy())
    }
}
