//! The runner in Wine, for a BAE that is a program of Linux (`docs/linux/plugins-design.md`).
//! Files have other names here than there ([`bae_ipc::in_wine`]): they are translated where
//! messages come in and go out, so that plug-ins only see Windows' and BAE only Linux'. And
//! BAE is no process this one can wait for, but its requests come through a pipe that ends
//! with it.
//!
//! Elsewhere nothing here does anything.

use bae_aex_host::general::Question;
use bae_aex_host::ipc::Request;
use bae_aex_host::paths;
use bae_ipc::in_wine;

/// Every path in `request`, which BAE sent, becomes the one it has here.
pub fn receive(request: &mut Request) {
    if in_wine::is_in_wine() {
        paths::of_request(request, &in_wine::here);
    }
}

/// Every path in `question` becomes the one BAE has.
pub(crate) fn asks(question: &mut Question) {
    if in_wine::is_in_wine() {
        paths::of_question(question, &in_wine::there);
    }
}

/// The name `file` has here, which has this one for BAE.
pub(crate) fn here(file: String) -> String {
    in_wine::here(&file).unwrap_or(file)
}

/// The name `file` has for BAE.
pub(crate) fn there(file: &str) -> String {
    in_wine::there(file).unwrap_or_else(|| file.to_owned())
}

/// [`there`] for every line of `text` that is a file.
pub(crate) fn lines(text: String) -> String {
    if !in_wine::is_in_wine() {
        return text;
    }
    let ends = ['\r', '\n'];
    let lines = text.split_inclusive(ends).map(|line| {
        let file = line.trim_end_matches(ends);
        there(file) + &line[file.len()..]
    });
    lines.collect()
}

/// For a BAE on Linux: says that the runner runs, and has a thread end it `after` the requests
/// have ended, if it is still there then. (It may wait for an answer in a window of the
/// plug-in's, and does not read them.) Whether BAE is one.
#[cfg(windows)]
pub fn ends_with_input(after: std::time::Duration, end: fn(u8) -> !) -> bool {
    use std::os::windows::io::AsRawHandle as _;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn PeekNamedPipe(
            pipe: *mut std::ffi::c_void,
            buffer: *mut std::ffi::c_void,
            size: u32,
            read: *mut u32,
            available: *mut u32,
            left: *mut u32,
        ) -> i32;
    }
    /// How often it looks.
    const EVERY: std::time::Duration = std::time::Duration::from_millis(500);

    if !in_wine::is_in_wine() {
        return false;
    }
    let version = in_wine::version().map_or("Windows".into(), |v| format!("Wine {v}"));
    crate::eprintln!("bae-aex-runner: {}{version}", bae_aex_host::ipc::RUNS);
    let input = std::io::stdin().as_raw_handle() as usize;
    let look = move || {
        // SAFETY: looks how much there is to read of the process's own input, and takes
        // nothing of it. It fails once the other end is gone and all is read.
        while unsafe {
            let none = std::ptr::null_mut();
            PeekNamedPipe(input as _, none, 0, none.cast(), none.cast(), none.cast())
        } != 0
        {
            std::thread::sleep(EVERY);
        }
        std::thread::sleep(after);
        end(1)
    };
    let thread = std::thread::Builder::new().name("bae-aex-ends".into());
    let _ = thread.spawn(look);
    true
}
