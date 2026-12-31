//! The runner is a program of Windows: on Linux it runs in Wine. How BAE starts it there, and
//! what it says of itself, since an exit status of Linux says little of Windows' errors
//! (`docs/linux/plugins-design.md`).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use bae_ipc::in_wine::DRIVES_ENV;
pub use bae_wine::keep_in;
use bae_wine::{Prefix, Wine};

use crate::ipc::{NO_WINE, RUNS, exception_name};

/// How long a runner may take to start: a moment, but after an update Wine puts its folder in
/// order first.
const STARTING: Duration = Duration::from_secs(180);

/// How long the next ones may take after one that did not start within that: Wine hangs, and
/// there may be a hundred plug-ins to read.
const HANGING: Duration = Duration::from_secs(10);
static HANGS: AtomicBool = AtomicBool::new(false);

/// How long a runner that is gone has for its last words to be read.
const LAST_WORDS: Duration = Duration::from_millis(300);

/// Whether there is a Wine for plug-ins to run in.
pub fn is_there() -> bool {
    Wine::find().is_some()
}

/// Whether `program` runs in Wine.
pub(crate) fn runs(program: &Path) -> bool {
    (program.extension()).is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
}

/// What starts the runner `program` for `plugin`: in the prefix the plug-in was installed into, or
/// in BAE's own, which is made first if there is none yet (some seconds). What goes wrong has
/// "Wine" in it: so it is told from a runner that is missing.
pub(crate) fn command(program: &Path, plugin: Option<&Path>) -> Result<Command, String> {
    let wine = Wine::find().ok_or(NO_WINE)?;
    if plugin.is_some_and(|plugin| plugin.to_str().is_none()) {
        return Err("Wine cannot open it: its name is not in Unicode".into());
    }
    let prefix = plugin.map_or_else(Prefix::own, Prefix::of);
    let prefix = prefix.ok_or("Wine has no folder to be in")?;
    prefix.make(&wine)?;
    prefix.keep_server(&wine);
    let mut command = prefix.command(&wine, program);
    // (One with a name of other letters has no files BAE could speak of.)
    let mut drives = prefix.drives();
    drives.retain(|_, folder| folder.to_str().is_some());
    let drives = serde_json::to_string(&drives).map_err(|e| e.to_string())?;
    command.env(DRIVES_ENV, drives);
    Ok(command)
}

/// The folder `path` (its parts with `/` between) in `folder`, however its name is spelled there:
/// for Windows, and so for Wine, `Plug-Ins` is `Plug-ins`.
pub(crate) fn inside(folder: &Path, path: &str) -> Option<PathBuf> {
    path.split('/').try_fold(folder.to_owned(), |folder, part| {
        let exact = folder.join(part);
        if exact.is_dir() {
            return Some(exact);
        }
        let entries = std::fs::read_dir(&folder).ok()?.flatten();
        let mut same: Vec<PathBuf> = entries
            .filter(|entry| entry.file_name().eq_ignore_ascii_case(part))
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        same.sort_unstable();
        same.into_iter().next()
    })
}

/// `path` on `C:` of every prefix plug-ins may have been installed into.
fn on_disks(path: &str) -> Vec<PathBuf> {
    let all = Prefix::all().into_iter();
    all.filter_map(|prefix| inside(&prefix.disk(), path))
        .collect()
}

/// Where After Effects is in Wine, or what installers of plug-ins take for it.
pub(crate) fn applications() -> Vec<PathBuf> {
    on_disks("Program Files/Adobe")
}

/// The folders of plug-ins for all of Adobe's programs in Wine.
pub(crate) fn common_folders() -> Vec<PathBuf> {
    on_disks("Program Files/Adobe/Common/Plug-ins/7.0/MediaCore")
}

/// What a runner has said on its error output, which another thread reads.
#[derive(Default)]
pub(crate) struct Said {
    so_far: Mutex<SoFar>,
    more: Condvar,
}

#[derive(Default)]
struct SoFar {
    /// It runs: what happens from now on is the plug-in's doing.
    runs: bool,
    /// How it crashed.
    crash: Option<String>,
    /// What came last, before it ran: Wine's own words.
    last: String,
    /// There will be no more.
    over: bool,
}

impl Said {
    fn so_far(&self) -> MutexGuard<'_, SoFar> {
        self.so_far.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A line without what every line begins with.
    pub(crate) fn hear(&self, line: &str) {
        let mut so_far = self.so_far();
        if line.starts_with(RUNS) {
            so_far.runs = true;
        } else if let Some(crash) = crash(line) {
            so_far.crash.get_or_insert(crash);
        } else if !so_far.runs {
            line.clone_into(&mut so_far.last);
        }
        self.more.notify_all();
    }

    /// Its output has ended.
    pub(crate) fn over(&self) {
        self.so_far().over = true;
        self.more.notify_all();
    }

    /// Waits until the runner runs. Else why it does not; `gone` says whether its process is.
    pub(crate) fn wait(&self, gone: impl FnMut() -> bool) -> Result<(), String> {
        let hangs = HANGS.load(Ordering::Relaxed);
        self.wait_within(if hangs { HANGING } else { STARTING }, gone)
    }

    fn wait_within(&self, within: Duration, mut gone: impl FnMut() -> bool) -> Result<(), String> {
        const LOOKS: Duration = Duration::from_millis(100);
        let until = Instant::now() + within;
        let mut so_far = self.so_far();
        loop {
            if so_far.runs {
                HANGS.store(false, Ordering::Relaxed);
                return Ok(());
            }
            let said = match so_far.last.is_empty() {
                true => String::new(),
                false => format!(" ({})", so_far.last),
            };
            if so_far.over {
                return Err(format!("Wine did not run it{said}"));
            }
            if Instant::now() >= until {
                HANGS.store(true, Ordering::Relaxed);
                let within = within.as_secs();
                return Err(format!("Wine did not run it within {within} s{said}"));
            }
            drop(so_far);
            if gone() {
                // (Others may still hold its output open.)
                drop(self.until(LAST_WORDS, |so_far| so_far.runs || so_far.over));
                self.so_far().over = true;
            }
            so_far = self.until(LOOKS, |so_far| so_far.runs || so_far.over);
        }
    }

    /// How the runner, which is gone, crashed: Windows' name and number of it.
    pub(crate) fn crash(&self) -> Option<String> {
        let so_far = self.until(LAST_WORDS, |so_far| so_far.crash.is_some() || so_far.over);
        so_far.crash.clone()
    }

    fn until(&self, within: Duration, done: impl Fn(&SoFar) -> bool) -> MutexGuard<'_, SoFar> {
        let so_far = self.so_far();
        let waited = self
            .more
            .wait_timeout_while(so_far, within, |so_far| !done(so_far));
        waited.unwrap_or_else(PoisonError::into_inner).0
    }
}

/// A runner's error output, of which [`Said`] hears every line before the log has it.
pub(crate) struct Heard<R> {
    output: R,
    said: Option<Arc<Said>>,
    /// The line it is in.
    line: Vec<u8>,
}

impl<R> Heard<R> {
    pub(crate) fn new(output: R, said: Option<Arc<Said>>) -> Self {
        Heard {
            output,
            said,
            line: Vec::new(),
        }
    }
}

impl<R: std::io::Read> std::io::Read for Heard<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        /// No line that matters is as long.
        const LONGEST: usize = 4096;
        let read = self.output.read(buf);
        let Some(said) = &self.said else {
            return read;
        };
        for &byte in &buf[..*read.as_ref().unwrap_or(&0)] {
            if byte == b'\n' {
                let line = String::from_utf8_lossy(&self.line);
                let line = line.trim();
                said.hear(line.strip_prefix("bae-aex-runner: ").unwrap_or(line));
                self.line.clear();
            } else if self.line.len() < LONGEST {
                self.line.push(byte);
            }
        }
        if !matches!(&read, Ok(1..)) {
            said.over();
        }
        read
    }
}

/// How the runner crashed, of its `line` that says so (`crashed during SMART_RENDER: access
/// violation (0xC0000005) reading …`), in the words [`crate::ipc::ending`] has for it.
fn crash(line: &str) -> Option<String> {
    let said = line.strip_prefix("crashed")?;
    let (_, code) = said.split_once("0x")?;
    let code = u32::from_str_radix(code.get(..8)?, 16).ok()?;
    Some(match exception_name(code) {
        Some(name) => format!("{name}, 0x{code:08X}"),
        None => format!("exception 0x{code:08X}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What goes wrong before the runner runs is Wine's fault, and in its words.
    #[test]
    fn a_runner_that_does_not_start_is_told_from_a_plug_in_that_crashes() {
        let said = Said::default();
        said.hear("wine: could not load kernel32.dll, status c0000135");
        let why = said.wait(|| true).unwrap_err();
        assert!(why.contains("could not load kernel32.dll"), "{why}");

        let said = Said::default();
        std::thread::scope(|scope| {
            let runner = scope.spawn(|| said.wait(|| false));
            said.hear("fixme: something of Wine's");
            assert!(!runner.is_finished());
            said.hear("runs in Wine 11.0");
            assert_eq!(runner.join().unwrap(), Ok(()));
        });
        // What the plug-in says is no reason.
        said.hear("a line of the plug-in's");
        said.over();
        assert_eq!(said.wait(|| true), Ok(()));
        assert_eq!(said.crash(), None);

        // One that hangs is not waited for without end.
        let why = Said::default().wait_within(Duration::ZERO, || false);
        assert_eq!(why, Err("Wine did not run it within 0 s".into()));
    }

    #[test]
    fn a_crash_is_what_windows_calls_it() {
        for (line, is) in [
            (
                "crashed during SMART_RENDER: access violation (0xC0000005) reading 0x10 at a.aex+0x1",
                Some("access violation, 0xC0000005"),
            ),
            (
                "crashed outside the plug-in's commands: exception 0xE0000001 at ?",
                Some("exception 0xE0000001"),
            ),
            ("the plug-in crashed 0xC0000005 times", None),
            ("crashed", None),
        ] {
            assert_eq!(crash(line).as_deref(), is, "{line}");
        }
        let said = Said::default();
        said.hear("runs in Wine 9.0");
        said.hear("crashed during RENDER: stack overflow (0xC00000FD) at a.aex+0x1");
        said.hear("crashed during RENDER: access violation (0xC0000005) at a.aex+0x1");
        assert_eq!(said.crash().as_deref(), Some("stack overflow, 0xC00000FD"));
    }

    /// Installers spell the folders as they like.
    #[test]
    fn folders_are_found_in_any_spelling() {
        let disk = tempfile::tempdir().unwrap();
        let there = disk
            .path()
            .join("Program Files/ADOBE/common/Plug-Ins/7.0/mediacore");
        std::fs::create_dir_all(&there).unwrap();
        std::fs::write(disk.path().join("program files"), "").unwrap();
        let common = "Program Files/Adobe/Common/Plug-ins/7.0/MediaCore";
        assert_eq!(inside(disk.path(), common), Some(there));
        assert_eq!(inside(disk.path(), "Program Files/Adobe/After"), None);
        // The usual one, where there are several.
        let usual = disk.path().join("Program Files/Adobe");
        std::fs::create_dir_all(&usual).unwrap();
        assert_eq!(inside(disk.path(), "Program Files/Adobe"), Some(usual));
    }

    /// The log gets every byte, however it comes.
    #[test]
    fn the_lines_of_a_runner_are_heard() {
        struct Slowly(&'static [u8]);
        impl std::io::Read for Slowly {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                std::io::Read::read(&mut self.0, &mut buf[..3])
            }
        }
        let text = b"wine: late\nbae-aex-runner: runs in Wine 9.0\r\nbae-aex-runner: crashed \
            during RENDER: breakpoint (0x80000003) at x\nthe rest";
        let said = Arc::new(Said::default());
        let mut heard = Heard::new(Slowly(text), Some(said.clone()));
        let mut log = Vec::new();
        std::io::Read::read_to_end(&mut heard, &mut log).unwrap();
        assert_eq!(log, text);
        assert_eq!(said.wait(|| false), Ok(()));
        assert_eq!(said.crash().as_deref(), Some("breakpoint, 0x80000003"));
        assert!(said.so_far().over);
    }

    #[test]
    fn a_program_of_windows_runs_in_wine() {
        assert!(runs(Path::new("/opt/bae/bae-aex-runner.exe")));
        assert!(!runs(Path::new("/opt/bae/bae-aex-runner")));
    }
}
