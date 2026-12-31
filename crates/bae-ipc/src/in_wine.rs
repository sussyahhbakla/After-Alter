//! A helper process for Windows that runs in Wine, with a BAE that is a program of Linux
//! (`docs/linux/plugins-design.md`): files have other names here than there.
//!
//! BAE says that it is one with [`DRIVES_ENV`]. Without that all of this leaves every name as
//! it is, also in Wine: BAE for Windows may run there itself.

/// Environment variable of a helper process in Wine: the drives there are, as JSON, each letter
/// with its folder on Linux (`{"c": "/home/…/drive_c", "z": "/"}`).
pub const DRIVES_ENV: &str = "BAE_AEX_DRIVES";

/// Whether this process runs in Wine for a BAE on Linux.
pub fn is_in_wine() -> bool {
    #[cfg(windows)]
    return platform::DRIVES.is_some();
    #[cfg(not(windows))]
    false
}

/// The name a file has here that is `path` for BAE. `None`: the same.
pub fn here(path: &str) -> Option<String> {
    #[cfg(windows)]
    if is_in_wine() {
        return platform::here(path);
    }
    let _ = path;
    None
}

/// The name a file has for BAE that is `path` here. `None`: the same.
pub fn there(path: &str) -> Option<String> {
    #[cfg(windows)]
    if is_in_wine() {
        return platform::there(path);
    }
    let _ = path;
    None
}

/// Which Wine this process runs in (`9.0`).
pub fn version() -> Option<String> {
    #[cfg(windows)]
    return platform::version();
    #[cfg(not(windows))]
    None
}

#[cfg(windows)]
mod platform {
    use std::collections::HashMap;
    use std::ffi::{CStr, CString, OsStr, c_char, c_void};
    use std::os::windows::ffi::OsStrExt as _;
    use std::path::Path;
    use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapFree};

    pub static DRIVES: LazyLock<Option<HashMap<char, String>>> = LazyLock::new(|| {
        let drives = std::env::var(super::DRIVES_ENV).ok()?;
        serde_json::from_str(&drives).ok()
    });

    /// A function of Wine's own.
    fn of_wine(library: &str, name: &CStr) -> Option<unsafe extern "system" fn() -> isize> {
        // SAFETY: looks up a loaded library and a function in it, both by names that end.
        unsafe {
            let library = GetModuleHandleW(wide(OsStr::new(library)).as_ptr());
            if library.is_null() {
                return None;
            }
            GetProcAddress(library, name.as_ptr().cast())
        }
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

    /// The path of Linux `path` as Windows has it. (Wine knows which drive it is on: `C:` for
    /// what is in its folder, else `Z:`.)
    pub fn here(path: &str) -> Option<String> {
        const MOST: usize = 4096;
        if !path.starts_with('/') {
            return None;
        }
        if let Some(name) = known().here.get(path) {
            return Some(name.clone());
        }
        let name = by_wine(path)?;
        let mut known = known();
        if known.here.len() >= MOST {
            *known = Known::default();
        }
        known.here.insert(path.to_owned(), name.clone());
        known.there.insert(name.clone(), path.to_owned());
        Some(name)
    }

    /// [`here`] in Wine's words. A file has a name also when its folder is away with a disk:
    /// Wine 9 gives one, Wine 11 does not.
    fn by_wine(path: &str) -> Option<String> {
        type Asks = unsafe extern "C" fn(*const c_char) -> *mut u16;
        let asks = of_wine("kernel32.dll", c"wine_get_dos_file_name")?;
        let text = CString::new(path).ok()?;
        // SAFETY: the function of that name, a text that ends; what it gives is ours to free.
        let name = unsafe {
            let asks: Asks = std::mem::transmute(asks);
            let said = asks(text.as_ptr());
            (!said.is_null()).then(|| {
                let len = (0..).take_while(|at| *said.add(*at) != 0).count();
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(said, len));
                HeapFree(GetProcessHeap(), 0, said.cast::<c_void>());
                name
            })
        };
        name.or_else(|| {
            let (folder, name) = path.trim_end_matches('/').rsplit_once('/')?;
            let folder = by_wine(if folder.is_empty() { "/" } else { folder })?;
            Some(format!("{}\\{name}", folder.trim_end_matches('\\')))
        })
    }

    /// The path of Windows `path` as Linux has it, with the capitals its folders really have.
    pub fn there(path: &str) -> Option<String> {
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
        let name = linked.unwrap_or(name);
        // (Of a file that is not there Wine 11 writes `//a` for `Z:\a`.)
        match path.starts_with(r"\\") {
            true => Some(name),
            false => Some(name.replace("//", "/")),
        }
    }

    /// [`there`] in Wine's words. A file in a folder that is not there yet has a path, too.
    fn of_file(path: &Path) -> Option<String> {
        type Asks = unsafe extern "C" fn(*const u16) -> *mut c_char;
        let asks = of_wine("kernel32.dll", c"wine_get_unix_file_name")?;
        let text = wide(path.as_os_str());
        // SAFETY: the function of that name, a text that ends; what it gives is ours to free.
        let name = unsafe {
            let asks: Asks = std::mem::transmute(asks);
            let said = asks(text.as_ptr());
            (!said.is_null()).then(|| {
                let name = CStr::from_ptr(said).to_string_lossy().into_owned();
                HeapFree(GetProcessHeap(), 0, said.cast::<c_void>());
                name
            })
        };
        name.or_else(|| {
            let (folder, name) = (path.parent()?, path.file_name()?.to_str()?);
            Some(format!("{}/{name}", of_file(folder)?.trim_end_matches('/')))
        })
    }

    pub fn version() -> Option<String> {
        type Says = unsafe extern "C" fn() -> *const c_char;
        let says = of_wine("ntdll.dll", c"wine_get_version")?;
        // SAFETY: the function of that name gives a text that stays.
        let version = unsafe {
            let says: Says = std::mem::transmute(says);
            CStr::from_ptr(says())
        };
        Some(version.to_string_lossy().into_owned())
    }
}

/// These run in Wine: `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine cargo test --target
/// x86_64-pc-windows-gnu -p bae-ipc`.
#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_file_has_a_name_on_either_side() {
        let Some(prefix) = version().and_then(|_| std::env::var("WINEPREFIX").ok()) else {
            return;
        };
        let disk = format!("{prefix}/drive_c");
        let drives = serde_json::json!({ "c": disk, "z": "/" });
        // SAFETY: the other tests do not look at it.
        unsafe { std::env::set_var(DRIVES_ENV, drives.to_string()) };
        assert!(is_in_wine());

        let both = |linux: &str, windows: &str| {
            assert_eq!(here(linux).as_deref(), Some(windows));
            assert_eq!(there(windows).as_deref(), Some(linux));
        };
        both(&format!("{disk}/windows/win.ini"), r"C:\windows\win.ini");
        both("/etc/hosts", r"Z:\etc\hosts");
        // What is not there, or whose folder is not.
        both("/none", r"Z:\none");
        both("/etc/none.mov", r"Z:\etc\none.mov");
        both("/none/a disk/none.mov", r"Z:\none\a disk\none.mov");
        both(&format!("{disk}/none/a.mov"), r"C:\none\a.mov");
        // Any letters; also those Windows has no files with.
        both(
            "/none/Größe 效果: Co's {1} & more/a?.mov",
            r"Z:\none\Größe 效果: Co's {1} & more\a?.mov",
        );
        // What BAE sent it gets back, however it was written.
        let odd = format!("{disk}//windows/./win.ini");
        let name = here(&odd).unwrap();
        assert_eq!(there(&name).as_deref(), Some(&*odd));

        // A plug-in's own names: with the capitals that are there, and of what is not there yet.
        let folder = there(r"C:\windows\temp").unwrap();
        assert_eq!(folder, format!("{disk}/windows/temp"));
        std::fs::create_dir_all(r"C:\windows\temp\Größe 效果").unwrap();
        let there_is = |path: &str| there(path).unwrap();
        assert_eq!(
            there_is(r"c:\WINDOWS\Temp\GRÖSSE 效果"),
            format!("{folder}/GRÖSSE 效果")
        );
        assert_eq!(
            there_is(r"c:\WINDOWS\Temp\GRÖßE 效果"),
            format!("{folder}/Größe 效果")
        );
        assert_eq!(
            there_is("C:/windows/temp/größe 效果/New/a.txt"),
            format!("{folder}/Größe 效果/New/a.txt")
        );
        std::fs::remove_dir(r"C:\windows\temp\Größe 效果").unwrap();
        assert_eq!(there_is(r"Z:\none\a.txt"), "/none/a.txt");
        assert_eq!(there_is(r"Z:\nothing"), "/nothing");
        assert_eq!(there_is(r"C:\none\b.txt"), format!("{disk}/none/b.txt"));
        assert_eq!(there_is(r"Z:\"), "/");
        assert_eq!(here("/").as_deref(), Some(r"Z:\"));

        // What is no file's name stays as it is.
        for name in ["", "win.ini", r"\windows", "http://a/b", "/etc/hosts"] {
            assert_eq!(there(name), None, "{name}");
        }
        for name in ["", "win.ini", r"C:\windows"] {
            assert_eq!(here(name), None, "{name}");
        }
    }
}
