//! One BAE for each user: a second start hands its files to the one that runs, which opens them and
//! comes to the front.
//!
//! That one may only begin, as when the desktop starts BAE with the session and the user does so,
//! too; or it ends, and still writes a project. A moment later it can be reached, or this start is
//! the one. If it hangs the user has to hear of it.

use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, mpsc};
use std::time::{Duration, Instant};

use bae_platform::SingleInstance;
use bae_platform::single_instance::{ANSWERS_WITHIN, SingleInstanceError, forward};

use super::ends_linux::OpenDialog;
use super::{INSTANCE, UserEvent, no_start_linux};

/// How long one takes that begins, or that ends: some seconds more than what it had open may take
/// to go (`leaving`).
const TAKES: Duration = Duration::from_secs(30);
/// How long the window of one may be busy.
const IS_BUSY: Duration = Duration::from_secs(15);

/// What says that this BAE is the one.
static LOCK: OnceLock<File> = OnceLock::new();

/// All is saved, and this process only has to end: from now on another start is the one.
pub(super) fn makes_room() {
    if let Some(lock) = LOCK.get() {
        let _ = lock.unlock();
    }
}

/// `Ok`: this start is the one (`None`: nobody can tell). `Err`: another one has the `files`, or
/// the user knows why not.
pub(super) fn begins(state: &Path, files: &[PathBuf]) -> Result<Option<SingleInstance>, ExitCode> {
    let files: Vec<PathBuf> = (files.iter())
        .map(|file| std::path::absolute(file).unwrap_or_else(|_| file.clone()))
        .collect();
    let since = Instant::now();
    loop {
        let process = match SingleInstance::acquire(state, INSTANCE) {
            Ok(this) => {
                if let Ok(lock) = this.lock() {
                    let _ = LOCK.set(lock);
                }
                return Ok(Some(this));
            }
            Err(SingleInstanceError::AlreadyRunning { pid }) => pid,
            Err(error) => {
                tracing::warn!("single-instance check skipped: {error}");
                return Ok(None);
            }
        };
        let asked = Instant::now();
        match forward(state, INSTANCE, &files) {
            Ok(()) => {
                forget_the_log();
                return Err(ExitCode::SUCCESS);
            }
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::ConnectionRefused
                ) && since.elapsed() < waits(asked.elapsed()) =>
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

/// How long to go on with one that said no after it was asked for `asked`: its window did not
/// answer, or, where it knows at once, it begins or ends.
fn waits(asked: Duration) -> Duration {
    if asked < ANSWERS_WITHIN / 2 {
        TAKES
    } else {
        IS_BUSY
    }
}

/// This start did nothing of its own. Its log would take the place of an earlier one, which may
/// tell of a crash.
fn forget_the_log() {
    if let Some(log) = bae_platform::logging::current_log_file() {
        let _ = std::fs::remove_file(log);
    }
}

/// Files of another start, which waits to hear that the window has them.
#[derive(Debug)]
pub(super) struct Offer {
    files: Vec<PathBuf>,
    stands: Arc<AtomicBool>,
    taken: mpsc::Sender<()>,
}

impl Offer {
    /// `None`: too late. The other start sends them again, or has told the user that BAE does not
    /// answer: they are not opened twice, nor when nobody expects it any more.
    pub(super) fn take(self) -> Option<Vec<PathBuf>> {
        let stands = self.stands.swap(false, Ordering::AcqRel);
        // (If it still waits.)
        let _ = self.taken.send(());
        stands.then_some(self.files)
    }
}

/// Whether the window takes `files`, which `sends` brings to it.
pub(super) fn window_takes(files: Vec<PathBuf>, sends: impl Fn(UserEvent) -> bool) -> bool {
    // (It takes them once the dialog is closed, and the user has that before them.)
    if OpenDialog::is_there() {
        return sends(UserEvent::OpenFiles(files));
    }
    takes_within(ANSWERS_WITHIN, files, |offer| {
        sends(UserEvent::Offered(offer))
    })
}

fn takes_within(time: Duration, files: Vec<PathBuf>, sends: impl Fn(Offer) -> bool) -> bool {
    let (taken, is_taken) = mpsc::channel();
    let stands = Arc::new(AtomicBool::new(true));
    let offer = Offer {
        files,
        stands: stands.clone(),
        taken,
    };
    // (Where the window's loop is over nobody has the other end any more.)
    sends(offer) && (is_taken.recv_timeout(time).is_ok() || !stands.swap(false, Ordering::AcqRel))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A script may keep the window busy for longer than another start waits.
    #[test]
    fn files_are_opened_once_or_not_at_all() {
        let film = vec![PathBuf::from("/a/Film.bae")];
        let window = |busy: u64| {
            let (sent, offers) = mpsc::channel::<Offer>();
            let opens = std::thread::spawn(move || {
                let offer = offers.recv().unwrap();
                std::thread::sleep(Duration::from_millis(busy));
                offer.take()
            });
            let took = takes_within(Duration::from_millis(500), film.clone(), |offer| {
                sent.send(offer).is_ok()
            });
            (took, opens.join().unwrap())
        };
        assert_eq!(window(0), (true, Some(film.clone())));
        assert_eq!(window(1500), (false, None));
        // Its loop is over.
        assert!(!takes_within(Duration::from_secs(60), film.clone(), |_| {
            false
        }));
        assert!(!takes_within(Duration::from_secs(60), film, |offer| {
            drop(offer);
            true
        }));
    }

    /// One that ends may take as long as the end allows, one that stands still not.
    #[test]
    fn one_that_ends_is_waited_for_until_it_has() {
        let ends = super::super::ALL_WITHIN + super::super::TAKEN_DOWN_WITHIN;
        assert!(waits(Duration::ZERO) >= ends);
        assert!(waits(ANSWERS_WITHIN) < 2 * ANSWERS_WITHIN);
    }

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
