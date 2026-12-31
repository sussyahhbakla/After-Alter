//! The connection to the desktop: to its X server, or natively to its Wayland compositor.
//!
//! Nobody announces that it breaks. The X server goes a second after the order to log out, and with
//! a compositor that crashes. Xlib ends the process at the next thing asked of it then, with a line
//! nobody reads; what winit asks another way panics, and with Wayland its loop ends as if BAE had
//! been quit.

use std::ffi::{CStr, c_int, c_void};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI32, Ordering};

/// Its file descriptor.
static CONNECTION: AtomicI32 = AtomicI32::new(-1);
static GONE: OnceLock<fn() -> !> = OnceLock::new();

/// Keeps an eye on the connection to the X server. `gone` is called when Xlib finds it broken, on
/// the thread that asked it for something.
///
/// # Safety
/// `display` is Xlib's `Display` and stays open.
pub unsafe fn watch_x(display: *mut c_void, gone: fn() -> !) -> Result<(), String> {
    type OnEnd = unsafe extern "C" fn(*mut c_void) -> c_int;
    let _ = GONE.set(gone);
    let library = c"libX11.so.6";
    // SAFETY: Xlib's functions by the types they have (Xlib.h).
    unsafe {
        let on_end = function(library, c"XSetIOErrorHandler")?;
        let on_end: unsafe extern "C" fn(OnEnd) -> Option<OnEnd> = std::mem::transmute(on_end);
        on_end(is_broken);
        watch(library, c"XConnectionNumber", display)
    }
}

/// Keeps an eye on the connection to the compositor ([`is_gone`]).
///
/// # Safety
/// `display` is libwayland's `wl_display` and stays open.
pub unsafe fn watch_wayland(display: *mut c_void) -> Result<(), String> {
    // SAFETY: as the caller says.
    unsafe { watch(c"libwayland-client.so.0", c"wl_display_get_fd", display) }
}

/// Whether nobody is there any more at its other end.
pub fn is_gone() -> bool {
    let mut connection = libc::pollfd {
        fd: CONNECTION.load(Ordering::Acquire),
        events: libc::POLLRDHUP,
        revents: 0,
    };
    // SAFETY: one entry, and no waiting. (A number below zero is passed over.)
    let answers = unsafe { libc::poll(&mut connection, 1, 0) };
    let broken = libc::POLLRDHUP | libc::POLLHUP | libc::POLLERR;
    answers > 0 && connection.revents & broken != 0
}

unsafe extern "C" fn is_broken(_: *mut c_void) -> c_int {
    match GONE.get() {
        Some(gone) => gone(),
        None => 0,
    }
}

/// # Safety
/// The function `number` of `library` gives the file descriptor of `display`.
unsafe fn watch(library: &CStr, number: &CStr, display: *mut c_void) -> Result<(), String> {
    // SAFETY: as the caller says.
    unsafe {
        let number: unsafe extern "C" fn(*mut c_void) -> c_int =
            std::mem::transmute(function(library, number)?);
        CONNECTION.store(number(display), Ordering::Release);
    }
    Ok(())
}

fn function(library: &CStr, name: &CStr) -> Result<*mut c_void, String> {
    // SAFETY: the system's own library, which winit has open already, and names that end.
    let found = unsafe {
        let library = libc::dlopen(library.as_ptr(), libc::RTLD_NOW);
        match library.is_null() {
            true => library,
            false => libc::dlsym(library, name.as_ptr()),
        }
    };
    match found.is_null() {
        true => Err(format!("no {} in {library:?}", name.to_string_lossy())),
        false => Ok(found),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::AsRawFd as _;
    use std::os::unix::net::UnixStream;

    #[test]
    fn a_connection_is_gone_once_its_other_end_is_closed() {
        assert!(!is_gone(), "without one");
        let (ours, theirs) = UnixStream::pair().unwrap();
        CONNECTION.store(ours.as_raw_fd(), Ordering::Release);
        assert!(!is_gone());
        // What is still to be read does not hide it.
        std::io::Write::write_all(&mut &theirs, b"the last words").unwrap();
        assert!(!is_gone());
        drop(theirs);
        assert!(is_gone());
        CONNECTION.store(-1, Ordering::Release);
        assert!(!is_gone());
    }
}
