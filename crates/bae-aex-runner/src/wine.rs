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
/// have ended, if it is still there then: it may wait for an answer in a window of the
/// plug-in's, and does not read them. Whether BAE is one.
#[cfg(windows)]
pub fn ends_with_input(after: std::time::Duration, end: fn(u8) -> !) -> bool {
    use std::io::{Read as _, Write as _};
    use std::os::windows::io::{AsHandle as _, AsRawHandle as _, IntoRawHandle as _};
    use windows_sys::Win32::System::Console::{STD_INPUT_HANDLE, SetStdHandle};

    if !in_wine::is_in_wine() {
        return false;
    }
    let version = in_wine::version().map_or("Windows".into(), |v| format!("Wine {v}"));
    crate::eprintln!("bae-aex-runner: {}{version}", bae_aex_host::ipc::RUNS);
    // Wine cannot say of an input that comes from Linux whether it has ended, but by reading it
    // (`PeekNamedPipe` fails, also while there is somebody at the other end). So the thread
    // reads it, and the runner what the thread passes on.
    let input = std::io::stdin().as_handle().try_clone_to_owned();
    let (Ok(input), Ok((passed, mut to))) = (input, std::io::pipe()) else {
        return true;
    };
    let mut input = std::fs::File::from(input);
    let original = std::io::stdin().as_raw_handle();
    // SAFETY: the reading end is open, and stays so in place of the input.
    unsafe { SetStdHandle(STD_INPUT_HANDLE, passed.into_raw_handle()) };
    let passes = std::thread::Builder::new().name("bae-aex-input".into());
    let passes = passes.spawn(move || {
        // (Each piece costs some calls of Wine's server; a request may have megabytes.)
        let mut piece = vec![0; 1 << 16];
        while let Ok(length @ 1..) = input.read(&mut piece) {
            if to.write_all(&piece[..length]).is_err() {
                break;
            }
        }
        drop(to);
        std::thread::sleep(after);
        end(1)
    });
    if passes.is_err() {
        // SAFETY: the process's own, which nobody has closed.
        unsafe { SetStdHandle(STD_INPUT_HANDLE, original) };
    }
    true
}
