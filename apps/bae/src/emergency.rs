//! The emergency save of a crash: the panic hook (`bae_platform::crash`)
//! writes a recovery copy of the open project before the process ends
//! (release builds abort on a panic). The copy goes to the project's auto-save
//! folder as `<name> crash recovery.bae` (untitled projects, and those whose
//! folder cannot be written, on a share that is away: the application's
//! "Crash Recovery" folder); the crash report names it. That of an earlier
//! crash stays, the next is called `<name> crash recovery 2.bae`. A process
//! killed outright runs no hook: then the last auto-save copy is what is
//! left ([`crate::autosave`]).
//!
//! After every change of the project the UI thread leaves a snapshot reader in
//! a slot (document handles and versions, no export). The hook takes it with
//! `try_lock` and writes the copy on a thread of its own, waiting at most
//! [`WAIT`]: the crashed thread may hold a lock the copy needs, and then the
//! process ends without it rather than hanging.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError, mpsc};
use std::time::Duration;

use anyhow::Context as _;
use bae_host::copies::CRASH;
use bae_platform::crash::{self, EmergencyOutcome};
use bae_prefs::Preferences;

use crate::autosave::CopyName;
use crate::document::{CopyJob, CrashSnapshot, Document};
use crate::i18n::tr;

/// How long the panic hook waits for the recovery copy.
const WAIT: Duration = Duration::from_secs(10);

/// How long it waits after that for one on this computer, when there is none
/// in the project's folder.
const WAIT_LOCAL: Duration = Duration::from_secs(5);

/// The last session crashed: the next launch shows AE's Crash Repair Options,
/// offering the recovery copy the crash wrote when it is still on disk.
pub struct PreviousCrash {
    pub copy: Option<PathBuf>,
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
        let outcomes = crash::report_outcomes(&text);
        PreviousCrash {
            copy: recovery_copy(report),
            card: card_was_gone(report),
            closed: text.contains(&format!("\nmessage:\n{CLOSED}")),
            not_kept: match outcomes.iter().find(|outcome| outcome.name == SAVE_NAME) {
                Some(outcome) => outcome.result.clone().err(),
                None => Some(tr(NOT_FINISHED).to_owned()),
            },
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

/// The recovery copy a crash report names, when it still exists.
fn recovery_copy(report: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(report).ok()?;
    crash::report_outcomes(&text)
        .into_iter()
        .find(|outcome| outcome.name == SAVE_NAME)
        .and_then(|outcome| outcome.result.ok())
        .map(PathBuf::from)
        .filter(|copy| copy.exists())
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
        tracing::info!("{CLOSED}, and everything was saved: {why}");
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
    /// Where else it can go, and the project's path; `None`: untitled, it
    /// goes there already.
    local: Option<(PathBuf, PathBuf)>,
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
        let dir = crate::autosave::folder(doc.kept_at(), prefs);
        let pending = Pending {
            snapshot: doc.crash_snapshot(),
            dir: dir.unwrap_or_else(|| self.untitled_dir.clone()),
            name: crate::autosave::copy_name(doc.kept_at(), &doc.display_name(), prefs),
            local: (doc.kept_at()).map(|at| (self.untitled_dir.clone(), at.to_owned())),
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

fn save_off_thread(pending: Pending) -> Result<String, String> {
    let Pending {
        snapshot,
        dir,
        name,
        local,
    } = pending;
    let (tx, rx) = mpsc::channel();
    let there = on_thread(WAIT, move || {
        let job = Arc::new(snapshot.job()?);
        let _ = tx.send(job.clone());
        write(&job, &dir, &name)
    });
    let error = match there {
        Ok(path) => return Ok(path),
        Err(error) => error,
    };
    let (Some((dir, project)), Ok(job)) = (local, rx.try_recv()) else {
        return Err(error);
    };
    on_thread(WAIT_LOCAL, move || {
        write(&job, &dir, &crate::autosave::local_name(&project))
    })
    .map_err(|own| format!("{error}; {own}"))
}

fn write(job: &CopyJob, dir: &Path, name: &str) -> anyhow::Result<PathBuf> {
    // The one of an earlier crash stays: nobody may have seen it yet, or somebody works in it
    // (until 0.2.6 it was opened in its place).
    let numbered = (2..).map(|n| format!("{name} {CRASH} {n}.bae"));
    let target = std::iter::once(format!("{name} {CRASH}.bae"))
        .chain(numbered)
        .map(|file| dir.join(file))
        .find(|p| std::fs::symlink_metadata(p).is_err_and(|e| e.kind() == ErrorKind::NotFound))
        .context("no name is free")?;
    job.write(&target)?;
    // (It is promised to the user: seen, not assumed.)
    anyhow::ensure!(target.is_file(), "the copy is not there");
    crate::autosave::own::wrote_while_crashing(&target);
    Ok(target)
}

fn on_thread(
    wait: Duration,
    save: impl FnOnce() -> anyhow::Result<PathBuf> + Send + 'static,
) -> Result<String, String> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("bae-emergency-save".into())
        .spawn(move || {
            let _ = tx.send(save().map_err(|e| format!("{e:#}")));
        })
        .map_err(|e| e.to_string())?;
    match rx.recv_timeout(wait) {
        Ok(Ok(path)) => Ok(path.display().to_string()),
        Ok(Err(error)) => Err(error),
        Err(_) => Err(format!("no copy after {} s", wait.as_secs())),
    }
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
        std::fs::write(
            &report,
            format!("message:\nboom\n\nemergency saves:\n  ok    project: {path}\n\nbacktrace:\n"),
        )
        .unwrap();
        assert_eq!(recovery_copy(&report), Some(PathBuf::from(&path)));
        std::fs::remove_file(&path).unwrap();
        assert_eq!(recovery_copy(&report), None);
    }

    /// What becomes of a session that something else ends, and what the next start hears of it.
    #[test]
    fn an_end_from_outside_loses_nothing_and_is_no_crash() {
        const ENDS: &str = "BAE_TEST_ENDS";
        let test = "emergency::tests::an_end_from_outside_loses_nothing_and_is_no_crash";
        let Ok(ends) = std::env::var(ENDS) else {
            for ends in ["saved", "unsaved", "nowhere to write"] {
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
        doc.run(&bae_ui::Invocation::with_params(
            "prim.create",
            serde_json::json!({"path": "/Kept", "prim_type": "Comp"}),
        ));
        let mut emergency = Emergency::install(folder.clone());
        emergency.track(&doc, &Preferences::default());
        set_unsaved(ends != "saved");
        // Several hear of it at once. Whoever comes back finds everything done.
        let copies = || std::fs::read_dir(&folder).map_or(0, |copies| copies.count());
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
        assert_eq!(seen, [usize::from(ends == "unsaved"); 3]);

        let next = crate::session::begin(&dirs);
        assert!(crate::session::ended_badly().is_none());
        if ends == "saved" {
            assert!(next.is_none());
            return;
        }
        let next = next.unwrap();
        assert!(next.closed && !next.card);
        if ends == "unsaved" {
            assert!(next.not_kept.is_none());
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

    /// The recovery copy is next to the project; while that folder cannot be
    /// written, on this computer.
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
                local: Some((app.clone(), doc.location().unwrap().to_owned())),
            })
        };
        let there = PathBuf::from(save().unwrap());
        let folder = share.join(bae_host::copies::FOLDER);
        assert!(there.starts_with(&folder) && !app.exists());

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
