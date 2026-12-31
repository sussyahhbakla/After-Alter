//! Which program this is. A plug-in that looks for what lies beside After Effects (FX Console,
//! for the presets) asks the system for the file its process was started from and goes on from
//! there; in AE that is AE's. A path that is not built like AE's can be worse than useless: FX
//! Console takes the first six letters off a folder's name, and fails where it has fewer. So
//! the plug-in's own pointers to the system's function lead here, and it is told AE's. Those
//! of the runner, the system and other libraries stay: they are told what is true.
//!
//! The way it asks for a key is led the same way (`key_state`).
//!
//! (What goes wrong without this, and that these pointers can be led elsewhere, is from
//! GrushTom's pull request #2839.)

use std::ffi::c_void;
use std::path::Path;
use std::sync::OnceLock;

/// AE's program, as the system's functions write it: with a NUL.
struct Program {
    text: Vec<u8>,
    #[cfg(windows)]
    wide: Vec<u16>,
}

static PROGRAM: OnceLock<Program> = OnceLock::new();

/// From here on the file that has the function `code` is told that this program is `is`, on
/// Windows of the keys BAE's windows get, and nothing of those BAE keeps.
///
/// # Safety
/// `code` is in a library that is never unloaded, and no other thread runs code of it.
pub(crate) unsafe fn says(is: &Path, code: *const c_void) {
    PROGRAM.get_or_init(|| system::program(is));
    // SAFETY: as the caller says.
    unsafe { system::lead(code) };
}

/// `text` into the `room` at `out`: whether there was enough.
///
/// # Safety
/// `out` has that room.
unsafe fn put<T: Copy>(text: &[T], out: *mut T, room: u32) -> bool {
    let fits = text.len() <= room as usize;
    if fits {
        // SAFETY: as the caller says.
        unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), out, text.len()) };
    }
    fits
}

#[cfg(target_os = "macos")]
mod system {
    use std::ffi::{CStr, c_char, c_int};
    use std::os::unix::ffi::OsStrExt as _;

    use super::*;

    unsafe extern "C" {
        fn _NSGetExecutablePath(out: *mut c_char, room: *mut u32) -> c_int;
        fn getsectiondata(
            image: *const c_void,
            segment: *const c_char,
            section: *const c_char,
            size: *mut usize,
        ) -> *mut usize;
    }

    /// Where an image has its pointers to functions of others.
    const LISTS: [(&CStr, &CStr); 3] = [
        (c"__DATA", c"__la_symbol_ptr"),
        (c"__DATA", c"__got"),
        (c"__DATA_CONST", c"__got"),
    ];

    pub(super) fn program(is: &Path) -> Program {
        let text = is.as_os_str().as_bytes().iter().copied();
        Program {
            text: text.chain([0]).collect(),
        }
    }

    unsafe extern "C" fn path(out: *mut c_char, room: *mut u32) -> c_int {
        let Some(is) = PROGRAM.get() else {
            return -1;
        };
        // SAFETY: called as the system's function is.
        unsafe {
            if put(&is.text, out.cast(), *room) {
                return 0;
            }
            *room = is.text.len() as u32;
        }
        -1
    }

    pub(super) unsafe fn lead(code: *const c_void) {
        let led = [
            (
                _NSGetExecutablePath as *const () as usize,
                path as *const () as usize,
            ),
            (
                super::super::app::CGEventSourceKeyState as *const () as usize,
                super::super::app::key_state as *const () as usize,
            ),
        ];
        // SAFETY: the image `code` is in, its sections as long as is said. A page of its data
        // is this process's own copy once it is written to.
        unsafe {
            let mut about: libc::Dl_info = std::mem::zeroed();
            if libc::dladdr(code, &mut about) == 0 {
                return;
            }
            let page = libc::sysconf(libc::_SC_PAGESIZE) as usize;
            for (segment, section) in LISTS {
                let mut size = 0;
                let (image, segment) = (about.dli_fbase, segment.as_ptr());
                let list = getsectiondata(image, segment, section.as_ptr(), &mut size);
                for at in (0..size / size_of::<usize>()).map(|i| list.add(i)) {
                    let page_of = (at as usize & !(page - 1)) as *mut c_void;
                    let open = libc::PROT_READ | libc::PROT_WRITE;
                    let new = led.iter().find(|(systems, _)| *at == *systems);
                    if let Some((_, new)) = new
                        && libc::mprotect(page_of, page, open) == 0
                    {
                        *at = *new;
                    }
                }
            }
        }
    }
}

#[cfg(windows)]
mod system {
    use std::os::windows::ffi::OsStrExt as _;

    use windows_sys::Win32::Foundation::{
        ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, HMODULE, SetLastError,
    };
    use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        GetModuleFileNameA, GetModuleFileNameW, GetModuleHandleExW, GetModuleHandleW,
        GetProcAddress,
    };
    use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
    use windows_sys::core::w;

    use super::*;

    pub(super) fn program(is: &Path) -> Program {
        let mut text = crate::host::to_platform_text(&is.to_string_lossy());
        text.push(0);
        Program {
            text,
            wide: is.as_os_str().encode_wide().chain([0]).collect(),
        }
    }

    /// What `GetModuleFileName` gives for `text`.
    unsafe fn name<T: Copy + Default>(text: &[T], out: *mut T, room: u32) -> u32 {
        // SAFETY: called as the system's function is: `out` has that room.
        unsafe {
            if put(text, out, room) {
                SetLastError(ERROR_SUCCESS);
                return text.len() as u32 - 1;
            }
            // (As much as there is room for, then a NUL.)
            if let Some(last) = room.checked_sub(1) {
                put(&text[..last as usize], out, room);
                *out.add(last as usize) = T::default();
            }
            SetLastError(ERROR_INSUFFICIENT_BUFFER);
        }
        room
    }

    /// AE's program, if that is what `module` stands for.
    fn asked(module: HMODULE) -> Option<&'static Program> {
        // SAFETY: gives this program's module.
        let itself = module.is_null() || module == unsafe { GetModuleHandleW(std::ptr::null()) };
        PROGRAM.get().filter(|_| itself)
    }

    unsafe extern "system" fn wide(module: HMODULE, out: *mut u16, room: u32) -> u32 {
        // SAFETY: called as the system's function is.
        unsafe {
            match asked(module) {
                Some(is) => name(&is.wide, out, room),
                None => GetModuleFileNameW(module, out, room),
            }
        }
    }

    unsafe extern "system" fn ansi(module: HMODULE, out: *mut u8, room: u32) -> u32 {
        // SAFETY: as above.
        unsafe {
            match asked(module) {
                Some(is) => name(&is.text, out, room),
                None => GetModuleFileNameA(module, out, room),
            }
        }
    }

    /// The table of a loaded file's pointers to functions of others: the thirteenth of the
    /// directories at the end of its headers (64-bit).
    unsafe fn table(file: *const u8) -> &'static mut [usize] {
        const HEADERS: usize = 0x3c;
        const HOW_MANY: usize = 24 + 108;
        const TABLE: usize = HOW_MANY + 4 + 12 * 8;
        // SAFETY: a file Windows has loaded: its headers are right.
        unsafe {
            let headers = file.add(file.add(HEADERS).cast::<u32>().read_unaligned() as usize);
            let number = |at: usize| headers.add(at).cast::<u32>().read_unaligned() as usize;
            if number(HOW_MANY) <= 12 || number(TABLE) == 0 {
                return &mut [];
            }
            let pointers = file.add(number(TABLE)).cast_mut().cast();
            std::slice::from_raw_parts_mut(pointers, number(TABLE + 4) / size_of::<usize>())
        }
    }

    pub(super) unsafe fn lead(code: *const c_void) {
        // SAFETY: the module `code` is in; its pages are this process's own copy once they
        // are written to.
        unsafe {
            let how = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
            let mut file = std::ptr::null_mut();
            if GetModuleHandleExW(how, code.cast(), &mut file) == 0 {
                return;
            }
            let pointers = table(file.cast());
            // (The first two are linked by either name.)
            for library in [w!("kernel32.dll"), w!("kernelbase.dll"), w!("user32.dll")] {
                let library = GetModuleHandleW(library);
                for (name, new) in [
                    (c"GetModuleFileNameW", wide as *const ()),
                    (c"GetModuleFileNameA", ansi as *const ()),
                    (c"GetKeyState", super::super::app::key_state as *const ()),
                ] {
                    let Some(was) = GetProcAddress(library, name.as_ptr().cast()) else {
                        continue;
                    };
                    let was = was as *const () as usize;
                    for at in pointers.iter_mut().filter(|at| **at == was) {
                        let page = std::ptr::from_mut(at).cast();
                        let (size, mut before) = (size_of::<usize>(), 0);
                        if VirtualProtect(page, size, PAGE_READWRITE, &mut before) != 0 {
                            *at = new as usize;
                            VirtualProtect(page, size, before, &mut before);
                        }
                    }
                }
            }
        }
    }
}
