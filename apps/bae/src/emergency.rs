//! The emergency save of a crash: the panic hook (`bae_platform::crash`)
//! writes a recovery copy of the open project before the process ends
//! (release builds abort on a panic). The copy goes to the project's auto-save
//! folder as `<name> crash recovery.bae` (untitled projects, and those whose
//! folder cannot be written, on a share that is away: the application's
//! "Crash Recovery" folder); the crash report names it. It is written to that
//! folder of the application first and then carried to the project's: a share
//! that does not answer holds up nothing, and whoever ends the process
//! meanwhile (KDE's "Terminate" after four seconds) ends no copy. That of an earlier
//! crash stays, the next is called `<name> crash recovery 2.bae`. A process
//! killed outright runs no hook: then the last auto-save copy is what is
//! left ([`crate::autosave`]).
//!
//! After every change of the project the UI thread leaves a snapshot reader in
//! a slot (document handles and versions, no export). The hook takes it with
//! `try_lock` and writes the copy on a thread of its own, waiting at most
//! [`WAIT`]: the crashed thread may hold a lock the copy needs, and then the
//! process ends without it rather than hanging.

use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError, mpsc};
use std::time::Duration;

use anyhow::Context as _;
use bae_host::copies::{CRASH, make_folder};
use bae_platform::crash::{self, EmergencyOutcome};
use bae_platform::logging;
use bae_prefs::Preferences;

use crate::autosave::left::{Left, LeftBy};
use crate::autosave::{CopyName, own};
use crate::document::{CopyJob, CrashSnapshot, Document};
use crate::i18n::tr;

/// How long the panic hook waits for the recovery copy.
const WAIT: Duration = Duration::from_secs(10);

/// How long it waits after that for the project's folder to take it. KDE's "Terminate" and a
/// shutdown leave four to ten seconds for everything.
const WAIT_THERE: Duration = Duration::from_secs(3);

/// How long the next start waits to hear that the copy is there.
const WAIT_TO_SEE: Duration = Duration::from_secs(1);

/// The last session crashed: the next launch shows AE's Crash Repair Options,
/// offering the recovery copy the crash wrote when it is still on disk.
pub struct PreviousCrash {
    /// The copy that was made, if that is there.
    pub copy: Option<PathBuf>,
    /// The same wherever it is: its disk may come later.
    pub left: Option<Left>,
    /// BAE ended by itself, for want of a graphics card.
    pub card: bool,
    /// It was no crash, something else ended BAE ([`closed`]).
    pub closed: bool,
    /// Why no copy could be made.
    pub not_kept: Option<String>,
}

impl PreviousCrash {
    pub fn read(report: &Path) -> Self {
        let text = std::fs::read_to_string(report).unwrap_or_default();
        let closed = text.contains(&format!("\nmessage:\n{CLOSED}"));
        let outcomes = crash::report_outcomes(&text);
        let saved = outcomes.into_iter().find(|o| o.name == SAVE_NAME);
        let (copy, not_kept) = match saved.map(|outcome| outcome.result) {
            Some(Ok(copy)) => (Some(PathBuf::from(copy)), None),
            Some(Err(why)) => (None, Some(why)),
            None => (None, Some(tr(NOT_FINISHED).to_owned())),
        };
        PreviousCrash {
            left: copy.clone().map(|copy| Left {
                project: project_of(&text),
                copy,
                by: if closed { LeftBy::Closed } else { LeftBy::Last },
            }),
            copy: copy.filter(|copy| is_there(copy)),
            card: card_was_gone(report),
            closed,
            not_kept,
        }
    }
}

/// How the message of a report begins that is no crash: BAE had no graphics card any more.
pub const CARD_GONE: &str = "the graphics card is gone";

/// The line of a report that says how the graphics card is, once it was lost.
pub const CARD: &str = "graphics card";
pub const CARD_STOPPED: &str = "stopped";

/// Whether that is what a report is of, or a crash after the card was lost.
fn card_was_gone(report: &Path) -> bool {
    std::fs::read_to_string(report).is_ok_and(|text| {
        text.contains(&format!("\nmessage:\n{CARD_GONE}"))
            || text.contains(&format!("\n{CARD}: {CARD_STOPPED}\n"))
    })
}

/// How the message of a report begins when something else ended BAE, with changes that were not
/// saved ([`closed`]).
const CLOSED: &str = "BAE was closed from outside";

/// Said at the next start if there is no copy.
pub const NOT_KEPT: &str = "BAE was closed by the system before your changes were saved, and no copy of them could be made: {error}";
pub const NOT_FINISHED: &str = "BAE was ended before the copy was finished.";

/// The line of a report that says where the open project is.
const PROJECT: &str = "project";

/// `None`: that has no file.
fn project_of(report: &str) -> Option<PathBuf> {
    let (begins, _) = report.split_once("\nmessage:\n")?;
    let mut lines = begins.lines().filter_map(|line| line.split_once(": "));
    let (_, project) = lines.find(|(key, _)| *key == PROJECT)?;
    Some(PathBuf::from(project)).filter(|project| project.is_absolute())
}

/// Whether the copy is there. A disk that does not say so soon is away: the window comes after this.
fn is_there(copy: &Path) -> bool {
    let copy = copy.to_owned();
    let (tx, rx) = mpsc::channel();
    let looks = std::thread::Builder::new()
        .name("bae-last-copy".into())
        .spawn(move || tx.send(copy.exists()));
    looks.is_ok() && rx.recv_timeout(WAIT_TO_SEE).unwrap_or(false)
}

/// The emergency save's name in crash reports.
const SAVE_NAME: &str = "project";

/// What it says when there is no project.
const NOTHING_OPEN: &str = "no project snapshot";

/// The outcome of the open project's emergency save; `None`: none is open.
pub fn of_the_project(outcomes: &[EmergencyOutcome]) -> Option<&Result<String, String>> {
    let project = outcomes.iter().find(|outcome| outcome.name == SAVE_NAME)?;
    (project.result != Err(NOTHING_OPEN.to_owned())).then_some(&project.result)
}

/// Whether the open project has something that is saved nowhere, and that its user did not give up:
/// for the threads that may have to end BAE. The window's says so in every turn of its loop.
static UNSAVED: AtomicBool = AtomicBool::new(false);

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn set_unsaved(unsaved: bool) {
    UNSAVED.store(unsaved, Ordering::Release);
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn is_unsaved() -> bool {
    UNSAVED.load(Ordering::Acquire)
}

static IS_CLOSED: AtomicBool = AtomicBool::new(false);

/// Whether BAE is being ended from outside ([`closed`]): whatever goes wrong now is no crash to
/// tell of.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn is_closed() -> bool {
    IS_CLOSED.load(Ordering::Acquire)
}

/// BAE is being ended from outside, for the reason `why`: what is not saved goes into a copy, and
/// the next start offers that and speaks of no crash. Once: whoever comes meanwhile, from whatever
/// thread, waits until it is done. The caller ends the process.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn closed(why: &str) {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
    // (Others may crash of the same reason, and have to wait before this counts.)
    crash::hold_other_crashes();
    if IS_CLOSED.swap(true, Ordering::AcqRel) {
        return;
    }
    if is_unsaved() {
        let outcomes = crash::report_closed(&format!("{CLOSED}: {why}"));
        let copy = outcomes.iter().find(|outcome| outcome.name == SAVE_NAME);
        if !copy.is_some_and(|copy| copy.result.is_ok()) {
            // (The next start says so, and has the last automatic copy.)
            tracing::error!("no copy of what was not saved: {copy:?}");
        }
    } else {
        let line = format!("{CLOSED}, and everything was saved: {why}");
        logging::last_lines(move || tracing::info!("{line}"));
    }
    crate::session::end();
}

/// `BAE_DEBUG_PANIC=ui|thread`: panic on the UI thread, or on another
/// thread, once a project is tracked, to check crash handling in a release
/// build (`bae --headless` with it saves and crashes without a GPU).
pub const DEBUG_PANIC: &str = "BAE_DEBUG_PANIC";

struct Pending {
    snapshot: CrashSnapshot,
    dir: PathBuf,
    /// Resolved by the hook: asking the disk after every edit would hold the
    /// UI thread.
    name: CopyName,
    /// `None`: it has no file.
    project: Option<PathBuf>,
    /// Where on this computer it goes first, and what it is called there;
    /// `None`: `dir` is that.
    here: Option<(PathBuf, String)>,
}

/// The open project's emergency save (one per process).
pub struct Emergency {
    slot: Arc<Mutex<Option<Pending>>>,
    seen: Option<(u64, Option<PathBuf>)>,
    untitled_dir: PathBuf,
    _guard: crash::EmergencySaveGuard,
}

impl Emergency {
    /// Registers the emergency save; untitled projects are saved to
    /// `untitled_dir`.
    pub fn install(untitled_dir: PathBuf) -> Self {
        let slot: Arc<Mutex<Option<Pending>>> = Arc::default();
        let hook = slot.clone();
        let last: Mutex<Option<String>> = Mutex::default();
        let guard = crash::register_emergency_save(SAVE_NAME, move || {
            // (Held while it is written: whoever comes meanwhile waits for that copy.)
            let mut last = last.lock().unwrap_or_else(|p| p.into_inner());
            let pending = lock_soon(&hook).and_then(|mut slot| slot.take());
            let Some(pending) = pending else {
                // Another thread crashed a moment ago and saved it; nothing changed since.
                let there = last.clone().filter(|copy| Path::new(copy).is_file());
                return there.ok_or_else(|| NOTHING_OPEN.to_owned());
            };
            let copy = save_off_thread(pending)?;
            *last = Some(copy.clone());
            Ok(copy)
        });
        Self {
            slot,
            seen: None,
            untitled_dir,
            _guard: guard,
        }
    }

    /// Keeps what the hook would save up to date (call once per frame; it
    /// does work only when the project changed).
    pub fn track(&mut self, doc: &Document, prefs: &Preferences) {
        let key = (doc.stage().revision(), doc.kept_at().map(Path::to_owned));
        if self.seen.as_ref() == Some(&key) {
            return;
        }
        if self.seen.as_ref().is_none_or(|(_, at)| *at != key.1) {
            // (A report is text: of another name the next start could not make the path again.)
            let at = match doc.kept_at().map(Path::to_str) {
                Some(Some(at)) => at,
                Some(None) => "its name is no text",
                None => "has no file",
            };
            crash::set_context(PROJECT, at);
        }
        let dir = crate::autosave::folder(doc.kept_at(), prefs);
        let here = || match doc.kept_at() {
            Some(at) => crate::autosave::local_name(at),
            None => doc.display_name(),
        };
        let pending = Pending {
            snapshot: doc.crash_snapshot(),
            project: doc.kept_at().map(Path::to_owned),
            here: (dir.is_some()).then(|| (self.untitled_dir.clone(), here())),
            dir: dir.unwrap_or_else(|| self.untitled_dir.clone()),
            name: crate::autosave::copy_name(doc.kept_at(), &doc.display_name(), prefs),
        };
        if let Ok(mut slot) = self.slot.lock() {
            *slot = Some(pending);
        }
        if self.seen.replace(key).is_none() {
            debug_panic();
        }
    }
}

/// The thread of the window has it for a moment after each change. (For good, if that is what
/// crashed.)
fn lock_soon<T>(slot: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    for _ in 0..50 {
        match slot.try_lock() {
            Ok(slot) => return Some(slot),
            Err(TryLockError::Poisoned(slot)) => return Some(slot.into_inner()),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    None
}

/// Writes the copy on this computer, which takes no time, and carries it to the project's folder.
/// The report names whichever is there: BAE may be ended at any moment.
fn save_off_thread(pending: Pending) -> Result<String, String> {
    let Pending {
        snapshot,
        dir,
        name,
        project,
        here,
    } = pending;
    let text = |copy: PathBuf| copy.display().to_string();
    let Some((here, name_here)) = here else {
        return on_thread(WAIT, move || write(&snapshot.job()?, &dir, &name)).map(text);
    };
    let (tx, rx) = mpsc::channel();
    let written = on_thread(WAIT, move || {
        let job = Arc::new(snapshot.job()?);
        let _ = tx.send(job.clone());
        write(&job, &here, &name_here)
    });
    let copy = match (written, rx.try_recv()) {
        (Ok(copy), _) => copy,
        // (No room on this computer, but perhaps there.)
        (Err(error), Ok(job)) => {
            let there = on_thread(WAIT, move || {
                its_folder(&dir, project.as_deref())?;
                write(&job, &dir, &name)
            });
            return there.map(text).map_err(|there| format!("{error}; {there}"));
        }
        (Err(error), Err(_)) => return Err(error),
    };
    crash::saved_already(SAVE_NAME, &text(copy.clone()));
    let from = copy.clone();
    let carried = on_thread(WAIT_THERE, move || {
        // (A report is text, and could not say where it is.)
        anyhow::ensure!(dir.to_str().is_some(), "the folder's name is no text");
        its_folder(&dir, project.as_deref())?;
        carry(&from, &dir, &name)
    });
    match carried {
        Ok(there) => {
            crash::saved_already(SAVE_NAME, &text(there.clone()));
            own::carried_while_crashing(&copy, &there);
            let _ = std::fs::remove_file(&copy);
            Ok(text(there))
        }
        Err(error) => {
            logging::last_lines(move || {
                tracing::warn!("the copy stays on this computer: {error}");
            });
            Ok(text(copy))
        }
    }
}

fn write(job: &CopyJob, dir: &Path, name: &str) -> anyhow::Result<PathBuf> {
    let target = free(dir, name)?;
    job.write(&target)?;
    // (It is promised to the user: seen, not assumed.)
    anyhow::ensure!(target.is_file(), "the copy is not there");
    own::wrote_while_crashing(&target);
    Ok(target)
}

/// Makes the folder `dir` for the copies of `project`.
fn its_folder(dir: &Path, project: Option<&Path>) -> anyhow::Result<()> {
    make_folder(dir, project).with_context(|| dir.display().to_string())
}

/// Puts the copy `from` into the folder `dir`.
fn carry(from: &Path, dir: &Path, name: &str) -> anyhow::Result<PathBuf> {
    let target = free(dir, name)?;
    let half = dir.join(half_carried());
    let copied = || {
        // (Not `fs::copy`: FAT, on a stick, takes no file modes, and that is an error to it.)
        let mut to = File::create(&half)?;
        std::io::copy(&mut File::open(from)?, &mut to)?;
        to.sync_all()?;
        std::fs::rename(&half, &target)
    };
    if let Err(error) = copied() {
        let _ = std::fs::remove_file(&half);
        return Err(error).with_context(|| target.display().to_string());
    }
    Ok(target)
}

/// What a copy is called until all of it is there.
fn half_carried() -> String {
    format!(".bae.carried-{}", std::process::id())
}

/// The name for a copy in `dir`. The one of an earlier crash stays: nobody may have seen it yet,
/// or somebody works in it (until 0.2.6 it was opened in its place).
fn free(dir: &Path, name: &str) -> anyhow::Result<PathBuf> {
    let numbered = (2_u32..).map(|n| format!("{name} {CRASH} {n}.bae"));
    for file in std::iter::once(format!("{name} {CRASH}.bae")).chain(numbered) {
        let path = dir.join(file);
        match std::fs::symlink_metadata(&path) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(path),
            // (With the next number it would be the same.)
            Err(e) => return Err(e).with_context(|| path.display().to_string()),
        }
    }
    anyhow::bail!("no name is free")
}

fn on_thread(
    wait: Duration,
    save: impl FnOnce() -> anyhow::Result<PathBuf> + Send + 'static,
) -> Result<PathBuf, String> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("bae-emergency-save".into())
        .spawn(move || {
            let _ = tx.send(save().map_err(|e| format!("{e:#}")));
        })
        .map_err(|e| e.to_string())?;
    let given_up = |_| Err(format!("no copy after {} s", wait.as_secs()));
    rx.recv_timeout(wait).unwrap_or_else(given_up)
}

/// [`DEBUG_PANIC`]: a deliberate panic.
fn debug_panic() {
    match std::env::var(DEBUG_PANIC).as_deref() {
        Ok("ui") => panic!("{DEBUG_PANIC}=ui: a deliberate panic on the UI thread"),
        Ok("thread") => {
            let _ = std::thread::Builder::new()
                .name("bae-debug-panic".into())
                .spawn(|| panic!("{DEBUG_PANIC}=thread: a deliberate panic on a worker thread"))
                .map(std::thread::JoinHandle::join);
        }
        _ => {}
    }
}

/// `bae --headless` with [`DEBUG_PANIC`]: opens `project` (else a new one
/// with a comp named "Crash Check"), tracks it and panics, so CI checks the
/// crash report and the recovery copy of a release build without a GPU.
pub fn debug_crash(project: Option<&Path>, untitled_dir: PathBuf) -> std::process::ExitCode {
    let mut doc = Document::new(None);
    match project {
        Some(path) => {
            if let Err(error) = doc.open(path) {
                eprintln!("{}: {error:#}", bae_platform::BINARY_NAME);
                return std::process::ExitCode::FAILURE;
            }
        }
        None => {
            for (path, kind) in [("/comps", "Folder"), ("/comps/Crash_Check", "Comp")] {
                doc.run(&bae_ui::Invocation::with_params(
                    "prim.create",
                    serde_json::json!({"path": path, "prim_type": kind}),
                ));
            }
        }
    }
    let mut emergency = Emergency::install(untitled_dir);
    emergency.track(&doc, &Preferences::default());
    // Not reached when the variable asks for a panic.
    std::process::ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The copy the hook writes opens again with the project's prims.
    #[test]
    fn the_recovery_copy_holds_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = Document::new(None);
        for (path, kind) in [("/comps", "Folder"), ("/comps/Kept", "Comp")] {
            doc.run(&bae_ui::Invocation::with_params(
                "prim.create",
                serde_json::json!({"path": path, "prim_type": kind}),
            ));
        }
        let mut emergency = Emergency::install(dir.path().to_owned());
        emergency.track(&doc, &Preferences::default());
        let saved = crash::run_emergency_saves();
        let path = saved
            .iter()
            .find(|o| o.name == "project")
            .and_then(|o| o.result.clone().ok())
            .expect("saved");
        assert!(path.ends_with("crash recovery.bae"), "{path}");
        // Asked again, with nothing changed since: it is that copy, not another or none.
        let again = crash::run_emergency_saves();
        assert_eq!(of_the_project(&again), Some(&Ok(path.clone())));
        let mut copy = Document::new(None);
        copy.open(Path::new(&path)).unwrap();
        let kept = bae_model::PrimPath::new("/comps/Kept").unwrap();
        assert!(copy.stage().has_prim(&kept));

        // The next launch finds the copy through the crash report.
        let report = dir.path().join("crash.txt");
        let saves = format!("emergency saves:\n  ok    project: {path}\n");
        let text = |project: &str| {
            format!("gpu: a card\n{PROJECT}: {project}\n\nmessage:\nboom\n\n{saves}\nbacktrace:\n")
        };
        std::fs::write(&report, text("has no file")).unwrap();
        let next = PreviousCrash::read(&report);
        assert_eq!(next.copy, Some(PathBuf::from(&path)));
        let mut left = Left {
            project: None,
            copy: PathBuf::from(&path),
            by: LeftBy::Last,
        };
        assert_eq!(next.left.as_ref(), Some(&left));
        // Not there, but perhaps later. And whose it is.
        std::fs::remove_file(&path).unwrap();
        std::fs::write(&report, text("/films/Spot: 1.bae")).unwrap();
        let next = PreviousCrash::read(&report);
        assert!(next.copy.is_none() && next.not_kept.is_none());
        left.project = Some(PathBuf::from("/films/Spot: 1.bae"));
        assert_eq!(next.left, Some(left));
    }

    /// What becomes of a session that something else ends, and what the next start hears of it.
    #[test]
    fn an_end_from_outside_loses_nothing_and_is_no_crash() {
        const ENDS: &str = "BAE_TEST_ENDS";
        let test = "emergency::tests::an_end_from_outside_loses_nothing_and_is_no_crash";
        const NO_ANSWER: &str = "no answer";
        const NO_TEXT: &str = "a name that is no text";
        let Ok(ends) = std::env::var(ENDS) else {
            for ends in ["saved", "unsaved", "nowhere to write"] {
                crate::acceptance::in_child(test, &[(ENDS, ends)]);
            }
            #[cfg(target_os = "linux")]
            for ends in [NO_ANSWER, NO_TEXT] {
                crate::acceptance::in_child(test, &[(ENDS, ends)]);
            }
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let dirs = bae_platform::AppDirs::under_root(dir.path().join("home"));
        dirs.create_all().unwrap();
        crash::install(crash::CrashConfig::new(dirs.crash_reports.clone()));
        assert!(crate::session::begin(&dirs).is_none());
        let folder = dir.path().join("copies");
        if ends == "nowhere to write" {
            std::fs::write(&folder, b"a file").unwrap();
        }
        let mut doc = Document::new(None);
        let share = std::ffi::OsStr::new("share");
        // (As a folder from an old Windows archive is called.)
        #[cfg(target_os = "linux")]
        let share = match &*ends {
            NO_TEXT => std::os::unix::ffi::OsStrExt::from_bytes(b"Caf\xe9"),
            _ => share,
        };
        let project = dir.path().join(share).join("Spot.bae");
        if [NO_ANSWER, NO_TEXT].contains(&&*ends) {
            std::fs::create_dir(project.parent().unwrap()).unwrap();
            doc.save_as(&project).unwrap();
        }
        if ends == NO_ANSWER {
            // Whoever writes to a pipe waits until somebody reads: for ever.
            let there = project.with_file_name(bae_host::copies::FOLDER);
            std::fs::create_dir(&there).unwrap();
            let pipe = there.join(half_carried());
            let made = std::process::Command::new("mkfifo").arg(pipe).status();
            assert!(made.unwrap().success());
        }
        doc.run(&bae_ui::Invocation::with_params(
            "prim.create",
            serde_json::json!({"path": "/Kept", "prim_type": "Comp"}),
        ));
        let mut emergency = Emergency::install(folder.clone());
        emergency.track(&doc, &Preferences::default());
        set_unsaved(ends != "saved");
        // Several hear of it at once. Whoever comes back finds everything done.
        let copies = || std::fs::read_dir(&folder).map_or(0, |copies| copies.count());
        let began = std::time::Instant::now();
        // It may be ended while it waits for the share: the report has the copy already.
        let reports = dirs.crash_reports.clone();
        let waits = (ends == NO_ANSWER).then(|| {
            std::thread::spawn(move || {
                let marker = reports.join("last-crash.txt");
                let report =
                    || std::fs::read_to_string(std::fs::read_to_string(&marker).ok()?).ok();
                let has = || Some(crash::report_outcomes(&report()?).first()?.result.is_ok());
                while has() != Some(true) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                began.elapsed()
            })
        });
        let seen: Vec<usize> = std::thread::scope(|threads| {
            let hears = || {
                closed("a test");
                copies()
            };
            let all = [(); 3].map(|()| threads.spawn(hears));
            all.map(|one| one.join().unwrap()).into()
        });
        // (What fails now is no crash that waits for another one.)
        let _ = std::panic::take_hook();
        let has_copy = ["unsaved", NO_ANSWER, NO_TEXT].contains(&&*ends);
        assert_eq!(seen, [usize::from(has_copy); 3]);
        // (With some time for a machine that is busy.)
        assert!(began.elapsed() < WAIT_THERE + Duration::from_secs(5));
        if let Some(waits) = waits {
            assert!(waits.join().unwrap() < WAIT_THERE);
        }

        let next = crate::session::begin(&dirs);
        assert!(crate::session::ended_badly().is_none());
        if ends == "saved" {
            assert!(next.is_none());
            return;
        }
        let next = next.unwrap();
        assert!(next.closed && !next.card);
        if has_copy {
            assert!(next.not_kept.is_none());
            let left = next.left.unwrap();
            assert!(left.by == LeftBy::Closed && Some(&left.copy) == next.copy.as_ref());
            assert_eq!(left.project, (ends == NO_ANSWER).then_some(project));
            let copy = bae_model::Project::open(next.copy.unwrap()).unwrap();
            let kept = bae_model::PrimPath::new("/Kept").unwrap();
            assert!(copy.stage.has_prim(&kept));
        } else {
            assert!(next.copy.is_none() && next.not_kept.is_some());
        }
    }

    #[test]
    fn a_copy_that_was_not_finished_is_said() {
        let dir = tempfile::tempdir().unwrap();
        let report = dir.path().join("report.txt");
        let saves = "emergency saves: 1 did not finish (the process ended first)";
        let text = format!("pid: 1\n\nmessage:\n{CLOSED}: SIGTERM\n\n{saves}\n\n");
        std::fs::write(&report, text).unwrap();
        let next = PreviousCrash::read(&report);
        assert!(next.closed && next.copy.is_none());
        assert_eq!(next.not_kept.as_deref(), Some(tr(NOT_FINISHED)));
    }

    /// The recovery copy is next to the project, and none stays on this computer; while that folder
    /// cannot be written, it does.
    #[test]
    fn the_recovery_copy_is_on_this_computer_while_the_folder_is_away() {
        let dir = tempfile::tempdir().unwrap();
        let (share, app) = (dir.path().join("share"), dir.path().join("app"));
        std::fs::create_dir(&share).unwrap();
        let mut doc = Document::new(None);
        doc.save_as(&share.join("Spot.baez")).unwrap();
        doc.run(&bae_ui::Invocation::with_params(
            "prim.create",
            serde_json::json!({"path": "/Kept", "prim_type": "Comp"}),
        ));
        let save = || {
            let prefs = Preferences::default();
            save_off_thread(Pending {
                snapshot: doc.crash_snapshot(),
                dir: crate::autosave::folder(doc.location(), &prefs).unwrap(),
                name: crate::autosave::copy_name(doc.location(), "", &prefs),
                project: doc.location().map(Path::to_owned),
                here: Some((app.clone(), "Spot here".into())),
            })
        };
        let there = PathBuf::from(save().unwrap());
        let folder = share.join(bae_host::copies::FOLDER);
        assert_eq!(there, folder.join("Spot.baez crash recovery.bae"));
        let count = |folder: &Path| std::fs::read_dir(folder).unwrap().count();
        assert_eq!((count(&folder), count(&app)), (1, 0));
        // (Nobody wrote to it since: BAE may remove it one day.)
        assert!(own::is(&there));
        // The one of an earlier crash stays.
        let second = PathBuf::from(save().unwrap());
        assert_eq!(second, folder.join("Spot.baez crash recovery 2.bae"));
        assert_eq!((count(&folder), count(&app)), (2, 0));

        // A file in the folder's place: nothing can be written there.
        std::fs::remove_dir_all(&folder).unwrap();
        std::fs::write(&folder, b"").unwrap();
        let here = PathBuf::from(save().unwrap());
        assert!(here.starts_with(&app), "{}", here.display());
        let kept = bae_model::PrimPath::new("/Kept").unwrap();
        assert!(
            bae_model::Project::open(&here)
                .unwrap()
                .stage
                .has_prim(&kept)
        );

        // Nor there: why the first did not work comes first.
        std::fs::remove_dir_all(&app).unwrap();
        std::fs::write(&app, b"").unwrap();
        assert!(save().is_err());
    }

    /// A second recovery copy is written before the first goes: at every
    /// step, the copy's name or its stand-in while they swap holds a
    /// complete project, and at the end the new one is in place.
    #[test]
    fn a_recovery_copy_is_replaced_by_a_complete_one() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("Spot crash recovery.bae");
        let create = |doc: &mut Document, path: &str| {
            doc.run(&bae_ui::Invocation::with_params(
                "prim.create",
                serde_json::json!({"path": path, "prim_type": "Comp"}),
            ));
        };
        let mut doc = Document::new(None);
        create(&mut doc, "/Old");
        doc.crash_snapshot().save(&target).unwrap();
        create(&mut doc, "/New");
        let aside = dir.path().join(format!(
            ".Spot crash recovery.bae.replaced-{}",
            std::process::id()
        ));
        let (watched, kept) = (target.clone(), aside.clone());
        crate::document::fault::check_each_step(move |step| {
            let complete = |p: &Path| bae_model::Project::open(p).is_ok();
            assert!(
                complete(&watched) || complete(&kept),
                "step {step}: no complete recovery copy"
            );
        });
        doc.crash_snapshot().save(&target).unwrap();
        assert!(crate::document::fault::stop_checking() >= 4);
        let copy = bae_model::Project::open(&target).unwrap();
        assert!(
            copy.stage
                .has_prim(&bae_model::PrimPath::new("/New").unwrap())
        );
        assert!(!aside.exists());
    }
}
