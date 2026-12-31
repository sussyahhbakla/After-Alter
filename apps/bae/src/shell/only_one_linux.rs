//! One BAE for each user: a second start hands its files to the one that runs, which opens them and
//! comes to the front.
//!
//! That one may only begin, as when the desktop starts BAE with the session and the user does so,
//! too; or it ends, and still writes a project. A moment later it can be reached, or this start is
//! the one. If it hangs the user has to hear of it.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use bae_platform::SingleInstance;
use bae_platform::single_instance::{ANSWERS_WITHIN, SingleInstanceError, forward};
use winit::event_loop::EventLoopProxy;

use super::ends_linux::OpenDialog;
use super::{INSTANCE, UserEvent, no_start_linux};

/// How long one takes that begins, or that ends.
const TAKES: Duration = Duration::from_secs(15);

/// `Ok`: this start is the one (`None`: nobody can tell). `Err`: another one has the `files`, or
/// the user knows why not.
pub(super) fn begins(state: &Path, files: &[PathBuf]) -> Result<Option<SingleInstance>, ExitCode> {
    let files: Vec<PathBuf> = (files.iter())
        .map(|file| std::path::absolute(file).unwrap_or_else(|_| file.clone()))
        .collect();
    let until = Instant::now() + TAKES;
    loop {
        let process = match SingleInstance::acquire(state, INSTANCE) {
            Ok(this) => return Ok(Some(this)),
            Err(SingleInstanceError::AlreadyRunning { pid }) => pid,
            Err(error) => {
                tracing::warn!("single-instance check skipped: {error}");
                return Ok(None);
            }
        };
        match forward(state, INSTANCE, &files) {
            Ok(()) => return Err(ExitCode::SUCCESS),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::ConnectionRefused
                ) && Instant::now() < until =>
            {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => {
                tracing::error!("the BAE that runs does not answer: {error}");
                no_start_linux::other_is_silent(process);
                return Err(ExitCode::FAILURE);
            }
        }
    }
}

/// Whether the window took the files that were sent to it just now. Another start waits for that.
pub(super) fn window_answers(window: &EventLoopProxy<UserEvent>) -> bool {
    // (It answers once the dialog is closed, and the user has that before them.)
    if OpenDialog::is_there() {
        return true;
    }
    let (answer, answers) = mpsc::channel();
    // (Where its loop is over nobody has the other end any more.)
    let _ = window.send_event(UserEvent::Answer(answer));
    answers.recv_timeout(ANSWERS_WITHIN).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_waits_for_one_that_begins_or_ends() {
        let dir = tempfile::tempdir().unwrap();
        let film = dir.path().join("Film.bae");
        let starts = || {
            let (state, files) = (dir.path().to_owned(), vec![film.clone()]);
            std::thread::spawn(move || begins(&state, &files))
        };
        let a_moment = || std::thread::sleep(Duration::from_millis(300));
        let mut first = begins(dir.path(), &[]).unwrap().unwrap();
        let second = starts();
        a_moment();
        assert!(!second.is_finished());
        let (taken, files) = mpsc::channel();
        first.serve(move |paths| taken.send(paths).is_ok()).unwrap();
        // (It has a code to end with.)
        assert!(second.join().unwrap().is_err());
        assert_eq!(files.recv().unwrap(), std::slice::from_ref(&film));

        first.stop_serving();
        let third = starts();
        a_moment();
        assert!(!third.is_finished());
        drop(first);
        assert!(third.join().unwrap().unwrap().is_some());
    }
}
