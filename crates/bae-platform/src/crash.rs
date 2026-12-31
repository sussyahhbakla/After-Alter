//! Crash handling: panic hook, crash reports and emergency saves.
//!
//! [`install`] replaces the panic hook. On a panic (any thread) it:
//!
//! 1. logs the panic and flushes the session log,
//! 2. writes a crash report (version, build commit, OS, thread, message,
//!    location, the stack as `module+offset` frames for symbolizing with the
//!    build's PDB / dSYM, the standard backtrace, context such as the GPU name,
//!    log file path) to the crash report directory,
//! 3. runs every registered emergency-save callback (at most once per
//!    [`EMERGENCY_SAVE_INTERVAL`]), most recently registered first, and adds
//!    their outcomes to the report — written first, so a save that brings the
//!    process down still leaves the report,
//! 4. records the report path so the next launch can tell the user
//!    ([`take_previous_crash`]),
//! 5. chains to the previous hook (which prints the usual message to stderr).
//!
//! The hook always runs before the process ends: release builds use
//! `panic = "abort"`, which calls the hook first and then aborts (debug builds
//! and tests unwind). A crash in a library, as in the graphics driver, is no
//! panic: on Linux `report_fault` does the same for one.
//!
//! # Emergency-save callbacks
//!
//! Register one per open project with [`register_emergency_save`]. Callbacks run
//! **inside the panic hook on the panicking thread**, so they must:
//!
//! * never panic (a panic inside the hook aborts the process immediately),
//! * never block on locks the crashed thread may hold — use `try_lock` or a
//!   lock-free snapshot of the document,
//! * write a *recovery copy* (e.g. `MyFilm.bae/recovery/…`), never overwrite the
//!   user's project,
//! * be fast (well under a second).

use std::any::Any;
use std::fmt::Write as _;
use std::panic::{self, PanicHookInfo};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
use crate::session_end::faults;
use crate::time::UtcTime;

/// Minimum time between two emergency-save runs (panics can cascade).
pub const EMERGENCY_SAVE_INTERVAL: Duration = Duration::from_secs(10);

/// Name of the marker file pointing at the latest crash report.
const LAST_CRASH_MARKER: &str = "last-crash.txt";

/// Crash reporter configuration.
#[derive(Debug, Clone)]
pub struct CrashConfig {
    /// Directory for crash reports (created on demand).
    pub reports_dir: PathBuf,
    /// Version line included in reports (see [`crate::version_line`]).
    pub version: String,
    /// Commit the binary was built from (empty when unknown): the symbols of
    /// that build turn the report's frames into functions.
    pub build: String,
    /// Number of reports to keep (older ones are deleted when a new one is written).
    pub keep_reports: usize,
}

impl CrashConfig {
    /// Configuration writing to `reports_dir` with the current version line.
    pub fn new(reports_dir: impl Into<PathBuf>) -> Self {
        Self {
            reports_dir: reports_dir.into(),
            version: crate::version_line(),
            build: String::new(),
            keep_reports: 20,
        }
    }
}

/// Result of one emergency-save callback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmergencyOutcome {
    /// Callback name.
    pub name: String,
    /// `Ok(description)` (e.g. the recovery file path) or `Err(message)`.
    pub result: Result<String, String>,
}

type SaveFn = Arc<dyn Fn() -> Result<String, String> + Send + Sync>;

struct SaveEntry {
    id: u64,
    name: String,
    save: SaveFn,
}

#[derive(Default)]
struct State {
    config: Option<CrashConfig>,
    saves: Vec<SaveEntry>,
    context: Vec<(String, String)>,
    last_report: Option<PathBuf>,
    last_save_run: Option<Instant>,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();
static INSTALLED: AtomicBool = AtomicBool::new(false);
static IN_HOOK: AtomicBool = AtomicBool::new(false);
static NEXT_SAVE_ID: AtomicU64 = AtomicU64::new(1);

fn state() -> MutexGuard<'static, State> {
    STATE
        .get_or_init(|| Mutex::new(State::default()))
        .lock()
        .unwrap()
}

/// Like [`state`] but never blocks: the panicking thread may already hold the lock.
fn try_state() -> Option<MutexGuard<'static, State>> {
    STATE
        .get_or_init(|| Mutex::new(State::default()))
        .try_lock()
        .ok()
}

/// Installs the panic hook. Calling it again only updates the configuration.
pub fn install(config: CrashConfig) {
    state().config = Some(config);
    if INSTALLED.swap(true, Ordering::SeqCst) {
        return;
    }
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        #[cfg(target_os = "linux")]
        if let Some(code) = cannot_print(payload_str(info.payload())) {
            // SAFETY: nothing but the end of the process.
            unsafe { libc::_exit(code) };
        }
        wait_for_whoever_ends();
        look_for_the_real_cause();
        // A panic while handling a panic (or two threads panicking at once): do the
        // minimum and let the previous hook print the message.
        if !IN_HOOK.swap(true, Ordering::SeqCst) {
            handle_panic(info);
            #[cfg(target_os = "linux")]
            PANICKED.store(faults::this_thread(), Ordering::Release);
            IN_HOOK.store(false, Ordering::SeqCst);
        }
        previous(info);
    }));
}

/// Adds a `key: value` line to every future crash report (e.g. `gpu`, `project`).
/// Setting an existing key replaces it.
pub fn set_context(key: impl Into<String>, value: impl Into<String>) {
    let (key, value) = (key.into(), value.into());
    let mut state = state();
    match state.context.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = value,
        None => state.context.push((key, value)),
    }
}

/// What is noted for crash reports so far ([`set_context`]).
pub fn context() -> Vec<(String, String)> {
    state().context.clone()
}

/// Registers an emergency-save callback; it stays registered until the returned
/// guard is dropped. See the module docs for the rules callbacks must follow.
#[must_use = "the callback is unregistered when the guard is dropped"]
pub fn register_emergency_save(
    name: impl Into<String>,
    save: impl Fn() -> Result<String, String> + Send + Sync + 'static,
) -> EmergencySaveGuard {
    let id = NEXT_SAVE_ID.fetch_add(1, Ordering::Relaxed);
    state().saves.push(SaveEntry {
        id,
        name: name.into(),
        save: Arc::new(save),
    });
    EmergencySaveGuard { id }
}

/// Unregisters its emergency-save callback when dropped.
#[derive(Debug)]
pub struct EmergencySaveGuard {
    id: u64,
}

impl Drop for EmergencySaveGuard {
    fn drop(&mut self) {
        state().saves.retain(|entry| entry.id != self.id);
    }
}

/// Runs all emergency-save callbacks now (newest first). Also useful on an OS
/// shutdown request or a fatal GPU error. Respects [`EMERGENCY_SAVE_INTERVAL`]
/// only when called from the panic hook.
pub fn run_emergency_saves() -> Vec<EmergencyOutcome> {
    let saves: Vec<(String, SaveFn)> = state()
        .saves
        .iter()
        .rev()
        .map(|entry| (entry.name.clone(), entry.save.clone()))
        .collect();
    run_saves(saves)
}

/// A callback that panics aborts the process (release builds abort on panic,
/// and a panic inside the panic hook always does).
fn run_saves(saves: Vec<(String, SaveFn)>) -> Vec<EmergencyOutcome> {
    saves
        .into_iter()
        .map(|(name, save)| EmergencyOutcome {
            name,
            result: save(),
        })
        .collect()
}

/// The report whose saves run: where it is, what it says so far, and how many they are.
static BEING_SAVED: Mutex<Option<(PathBuf, String, usize)>> = Mutex::new(None);

/// For an emergency save that goes on: what it has by now. The report says so at once, because the
/// process may be ended before the save is done.
pub fn saved_already(name: &str, what: &str) {
    let being_saved = BEING_SAVED.try_lock().ok();
    if let Some((path, report, saves)) = being_saved.as_ref().and_then(|b| b.as_ref()) {
        let has = format!("emergency saves:\n  ok    {name}: {what}\n");
        replace_report(path, &report.replacen(&not_finished(*saves), &has, 1));
    }
}

/// Path of the crash report written during this process, if any.
pub fn last_report() -> Option<PathBuf> {
    state().last_report.clone()
}

/// Returns the crash report left by a *previous* run (and clears the marker), so
/// the UI can offer to open it and the recovery files.
pub fn take_previous_crash(reports_dir: &Path) -> Option<PathBuf> {
    let marker = reports_dir.join(LAST_CRASH_MARKER);
    let text = std::fs::read_to_string(&marker).ok()?;
    let _ = std::fs::remove_file(&marker);
    let path = PathBuf::from(text.trim());
    path.exists().then_some(path)
}

/// The emergency saves a crash report records (its `emergency saves:`
/// section), e.g. the recovery copy to offer at the next launch.
pub fn report_outcomes(report: &str) -> Vec<EmergencyOutcome> {
    report
        .lines()
        .skip_while(|line| *line != "emergency saves:")
        .skip(1)
        .take_while(|line| !line.is_empty())
        .filter_map(|line| {
            let (ok, rest) = match line.strip_prefix("  ok    ") {
                Some(rest) => (true, rest),
                None => (false, line.strip_prefix("  FAIL  ")?),
            };
            let (name, detail) = rest.split_once(": ")?;
            Some(EmergencyOutcome {
                name: name.to_owned(),
                result: if ok {
                    Ok(detail.to_owned())
                } else {
                    Err(detail.to_owned())
                },
            })
        })
        .collect()
}

/// For an end that is no panic, as when the graphics card cannot be had again: what a
/// crash does, the emergency saves and the report the next launch finds them by. The
/// process goes on; the caller ends it, and can say what was saved.
#[track_caller]
pub fn report_fatal(message: &str) -> Vec<EmergencyOutcome> {
    // (However short ago a crash saved: the process ends now.)
    state().last_save_run = None;
    let l = panic::Location::caller();
    let location = format!("{}:{}:{}", l.file(), l.line(), l.column());
    report_end(message, Some(Crash::here(&location)))
}

/// The same for an end that is no fault of BAE's: the system or the desktop ends it. The report
/// says so and what was saved, not where in its code BAE was.
pub fn report_closed(message: &str) -> Vec<EmergencyOutcome> {
    state().last_save_run = None;
    report_end(message, None)
}

/// The thread whose panic was told last.
#[cfg(target_os = "linux")]
static PANICKED: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// A crash that is no panic ([`faults::listen`]): what one does, on another thread than the one
/// that crashed. The process ends after this.
#[cfg(target_os = "linux")]
pub fn report_fault(fault: &faults::Fault) {
    // (A panic ends the process by `abort`, once it was told.)
    if fault.gives_up() && PANICKED.load(Ordering::Acquire) == fault.number {
        return;
    }
    wait_for_whoever_ends();
    // (And with one that is being told right now the process ends, too.)
    let mut is_told = false;
    while IN_HOOK.swap(true, Ordering::SeqCst) {
        is_told = true;
        std::thread::sleep(Duration::from_millis(10));
    }
    if !is_told {
        look_for_the_real_cause();
        if let Some(mut state) = try_state() {
            state.last_save_run = None;
            let more = format!("coredumpctl info {}", std::process::id());
            state.context.push(("more of it".into(), more));
        }
        let crash = Crash {
            thread: fault.thread.clone(),
            location: "",
            frames: vec![fault.at.clone()],
        };
        let message = fault.to_string();
        say_farewell(&message, &report_end(&message, Some(crash)));
    }
    IN_HOOK.store(false, Ordering::SeqCst);
}

static REAL_CAUSE: Mutex<Option<fn()>> = Mutex::new(None);

/// From now on a crash asks `looks` first, on the thread that crashed, whether it is only the
/// consequence of something else, as of a desktop that is gone. It does not come back if it is.
pub fn set_real_cause(looks: fn()) {
    *REAL_CAUSE.lock().unwrap_or_else(|p| p.into_inner()) = Some(looks);
}

fn look_for_the_real_cause() {
    let real_cause = REAL_CAUSE.try_lock().ok().and_then(|cause| *cause);
    if let Some(looks) = real_cause {
        looks();
    }
}

static ENDING: OnceLock<std::thread::ThreadId> = OnceLock::new();

/// This thread ends BAE for a reason it knows ([`report_fatal`]): others that crash because of
/// it wait from now on, and do not end the process before everything is saved and said.
pub fn hold_other_crashes() {
    let _ = ENDING.set(std::thread::current().id());
}

fn wait_for_whoever_ends() {
    while ENDING
        .get()
        .is_some_and(|ending| *ending != std::thread::current().id())
    {
        std::thread::park();
    }
}

/// What a crash says to the user, after everything was saved: its message, and what was.
pub type Farewell = fn(&str, &[EmergencyOutcome]);

static FAREWELL: Mutex<Option<Farewell>> = Mutex::new(None);

/// From now on a crash calls `farewell` last, on the thread that crashed (`None`: nothing).
/// For as long as it is known why BAE would crash: the graphics card was lost.
pub fn set_farewell(farewell: Option<Farewell>) {
    *FAREWELL.lock().unwrap_or_else(|p| p.into_inner()) = farewell;
}

/// What cannot be printed panics in Rust, and is no crash to tell of, unless there is something to
/// save. What the process ends with instead.
///
/// Where whoever read it is gone (`bae gpu-info | head -1`), a signal ends other programs without a
/// word. Else they say why, as on a full disk (`bae gpu-info > file`).
#[cfg(target_os = "linux")]
fn cannot_print(message: &str) -> Option<i32> {
    let nothing_to_save = || try_state().is_some_and(|state| state.saves.is_empty());
    if !message.starts_with("failed printing to std") || !nothing_to_save() {
        return None;
    }
    if message.ends_with(&format!("(os error {})", libc::EPIPE)) {
        return Some(128 + libc::SIGPIPE);
    }
    let (out, name) = (&mut std::io::stderr(), crate::BINARY_NAME);
    let _ = std::io::Write::write_fmt(out, format_args!("{name}: {message}\n"));
    Some(1)
}

fn handle_panic(info: &PanicHookInfo<'_>) {
    let location = info
        .location()
        .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
        .unwrap_or_else(|| "<unknown>".into());
    let message = payload_str(info.payload());
    say_farewell(message, &report_end(message, Some(Crash::here(&location))));
}

fn say_farewell(message: &str, outcomes: &[EmergencyOutcome]) {
    let farewell = FAREWELL.try_lock().ok().and_then(|f| *f);
    if let Some(farewell) = farewell {
        farewell(message, outcomes);
    }
}

/// What a report says of a crash besides its message.
struct Crash<'a> {
    /// Which thread it was.
    thread: String,
    /// Where in BAE's code (empty: in a library).
    location: &'a str,
    /// How it came there.
    frames: Vec<String>,
}

impl<'a> Crash<'a> {
    fn here(location: &'a str) -> Self {
        Self {
            thread: name_of_this_thread(),
            location,
            frames: crate::stack::frames(),
        }
    }
}

fn name_of_this_thread() -> String {
    let thread = std::thread::current();
    thread.name().unwrap_or("<unnamed>").to_owned()
}

/// `crash`: `None` if it is none.
fn report_end(message: &str, crash: Option<Crash<'_>>) -> Vec<EmergencyOutcome> {
    let crashed = crash.is_some();
    let Crash {
        thread: thread_name,
        location,
        frames,
    } = crash.unwrap_or_else(|| Crash {
        thread: name_of_this_thread(),
        location: "",
        frames: Vec::new(),
    });

    // (Another thread may have the log, and not go on.)
    let is_of_another = location.is_empty();
    if is_of_another {
        let (message, thread) = (message.to_owned(), thread_name.clone());
        crate::logging::last_lines(move || {
            match crashed {
                true => tracing::error!(target: "bae::crash", %thread, "{message}"),
                false => tracing::warn!("{message}"),
            }
            crate::logging::flush();
        });
    } else {
        tracing::error!(target: "bae::crash", thread = %thread_name, %location, "panic: {message}");
    }

    // Snapshot state without blocking (this thread may hold the lock).
    let (config, context, saves) = match try_state() {
        Some(mut state) => {
            let now = Instant::now();
            let run_saves_now = state
                .last_save_run
                .is_none_or(|last| now.duration_since(last) >= EMERGENCY_SAVE_INTERVAL);
            if run_saves_now {
                state.last_save_run = Some(now);
            }
            let saves: Vec<(String, SaveFn)> = if run_saves_now {
                state
                    .saves
                    .iter()
                    .rev()
                    .map(|e| (e.name.clone(), e.save.clone()))
                    .collect()
            } else {
                Vec::new()
            };
            (state.config.clone(), state.context.clone(), saves)
        }
        None => (None, Vec::new(), Vec::new()),
    };

    crate::logging::flush();

    let Some(config) = config else {
        let outcomes = run_saves(saves);
        crate::logging::flush();
        return outcomes;
    };
    let backtrace = match is_of_another {
        true => String::new(),
        false => std::backtrace::Backtrace::force_capture().to_string(),
    };
    let log_file = crate::logging::current_log_file();
    let report = |outcomes: &[EmergencyOutcome], saves_running: usize| {
        format_report(&ReportInput {
            version: &config.version,
            build: &config.build,
            thread: &thread_name,
            message,
            location,
            context: &context,
            outcomes,
            saves_running,
            log_file: log_file.clone(),
            frames: &frames,
            backtrace: backtrace.clone(),
        })
    };
    // The report goes to disk before the saves run: with `panic = "abort"` a
    // save that panics (or hangs past the OS's patience) ends the process.
    let begun = report(&[], saves.len());
    let path = write_report(&config, &begun);
    let being_saved = |report| {
        if let Ok(mut being_saved) = BEING_SAVED.try_lock() {
            *being_saved = report;
        }
    };
    being_saved(path.clone().map(|path| (path, begun, saves.len())));
    let outcomes = run_saves(saves);
    being_saved(None);
    crate::logging::flush();
    let Some(path) = path else {
        return outcomes;
    };
    if !outcomes.is_empty() {
        replace_report(&path, &report(&outcomes, 0));
    }
    // (`eprintln!` panics where nobody reads it, and that ends the process here and now.)
    let what = match crashed {
        true => "BAE crashed. Crash report",
        false => message,
    };
    let line = format!("{what}: {}\n", path.display());
    let says = move || {
        drop(std::io::Write::write_all(
            &mut std::io::stderr(),
            line.as_bytes(),
        ))
    };
    match is_of_another {
        true => crate::logging::last_lines(says),
        false => says(),
    }
    if let Some(mut state) = try_state() {
        state.last_report = Some(path);
    }
    outcomes
}

struct ReportInput<'a> {
    version: &'a str,
    build: &'a str,
    thread: &'a str,
    message: &'a str,
    location: &'a str,
    context: &'a [(String, String)],
    outcomes: &'a [EmergencyOutcome],
    /// Saves still running when the report is written (shown until the
    /// report is rewritten with their outcomes).
    saves_running: usize,
    log_file: Option<PathBuf>,
    frames: &'a [String],
    backtrace: String,
}

fn format_report(input: &ReportInput<'_>) -> String {
    let mut out = String::with_capacity(4096 + input.backtrace.len());
    let _ = writeln!(out, "BAE crash report");
    let _ = writeln!(out, "time:     {}", UtcTime::now().rfc3339());
    let _ = writeln!(out, "version:  {}", input.version);
    if !input.build.is_empty() {
        let _ = writeln!(out, "build:    {}", input.build);
    }
    let _ = writeln!(
        out,
        "os:       {} {} (family {})",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::env::consts::FAMILY
    );
    let _ = writeln!(out, "pid:      {}", std::process::id());
    let _ = writeln!(out, "thread:   {}", input.thread);
    if !input.location.is_empty() {
        let _ = writeln!(out, "location: {}", input.location);
    }
    if let Some(log) = &input.log_file {
        let _ = writeln!(out, "log:      {}", log.display());
    }
    for (key, value) in input.context {
        let _ = writeln!(out, "{key}: {value}");
    }
    let _ = writeln!(out, "\nmessage:\n{}\n", input.message);
    if !input.outcomes.is_empty() {
        let _ = writeln!(out, "emergency saves:");
        for outcome in input.outcomes {
            match &outcome.result {
                Ok(detail) => {
                    let _ = writeln!(out, "  ok    {}: {detail}", outcome.name);
                }
                Err(error) => {
                    let _ = writeln!(out, "  FAIL  {}: {error}", outcome.name);
                }
            }
        }
        out.push('\n');
    } else if input.saves_running > 0 {
        let _ = writeln!(out, "{}", not_finished(input.saves_running));
    }
    if !input.frames.is_empty() {
        let _ = writeln!(
            out,
            "frames (module+offset; tools/crash/symbolize.py <report> names them):"
        );
        for (i, frame) in input.frames.iter().enumerate() {
            let _ = writeln!(out, "  {i:3}  {frame}");
        }
        out.push('\n');
    }
    if !input.backtrace.is_empty() {
        let _ = writeln!(out, "backtrace:\n{}", input.backtrace);
    }
    out
}

/// What a report says until its saves are done.
fn not_finished(saves: usize) -> String {
    format!("emergency saves: {saves} did not finish (the process ended first)\n")
}

/// In one step: whenever the process is ended, one of the two is there.
fn replace_report(path: &Path, report: &str) {
    let new = path.with_extension("new");
    if (std::fs::write(&new, report).and_then(|()| std::fs::rename(&new, path))).is_err() {
        let _ = std::fs::remove_file(&new);
    }
}

fn write_report(config: &CrashConfig, report: &str) -> Option<PathBuf> {
    let dir = &config.reports_dir;
    std::fs::create_dir_all(dir).ok()?;
    prune_reports(dir, config.keep_reports.saturating_sub(1));
    let path = dir.join(format!(
        "crash-{}-{}.txt",
        UtcTime::now().file_stamp(),
        std::process::id()
    ));
    std::fs::write(&path, report).ok()?;
    let _ = std::fs::write(
        dir.join(LAST_CRASH_MARKER),
        path.to_string_lossy().as_bytes(),
    );
    Some(path)
}

fn prune_reports(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut reports: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("crash-") && n.ends_with(".txt"))
        })
        .collect();
    if reports.len() <= keep {
        return;
    }
    reports.sort(); // names start with a sortable UTC stamp
    let excess = reports.len() - keep;
    for path in reports.into_iter().take(excess) {
        let _ = std::fs::remove_file(path);
    }
}

fn payload_str(payload: &(dyn Any + Send)) -> &str {
    if let Some(s) = payload.downcast_ref::<&'static str>() {
        s
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s
    } else {
        "<non-string panic payload>"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The panic hook is process-global; keep all hook-related assertions in one
    // test so parallel tests do not race on it.
    #[test]
    fn panic_writes_report_and_runs_emergency_saves() {
        let dir = tempfile::tempdir().unwrap();
        install(CrashConfig::new(dir.path()));
        set_context("gpu", "Test Adapter");
        set_context("gpu", "Test Adapter 2");

        let saved = Arc::new(AtomicBool::new(false));
        let saved2 = saved.clone();
        let guard = register_emergency_save("test-project", move || {
            saved2.store(true, Ordering::SeqCst);
            Ok("recovery/test.bae".into())
        });
        let _failing = register_emergency_save("failing", || Err("disk full".into()));
        static SAID: AtomicU64 = AtomicU64::new(0);
        fn farewell(message: &str, outcomes: &[EmergencyOutcome]) {
            assert_eq!(message, "boom for the crash test");
            SAID.store(outcomes.len() as u64, Ordering::SeqCst);
        }
        set_farewell(Some(farewell));

        let result = std::thread::Builder::new()
            .name("crash-test".into())
            .spawn(|| panic!("boom for the crash test"))
            .unwrap()
            .join();
        assert!(result.is_err());
        assert!(saved.load(Ordering::SeqCst), "emergency save ran");
        assert_eq!(
            SAID.load(Ordering::SeqCst),
            2,
            "the last word, of both saves"
        );
        set_farewell(None);

        let report_path = last_report().expect("report written");
        let report = std::fs::read_to_string(&report_path).unwrap();
        assert!(report.contains("boom for the crash test"));
        assert!(report.contains("thread:   crash-test"));
        assert!(report.contains("gpu: Test Adapter 2"));
        assert!(!report.contains("gpu: Test Adapter\n"));
        assert!(report.contains("ok    test-project: recovery/test.bae"));
        assert!(report.contains("FAIL  failing: disk full"));
        assert!(report.contains("backtrace:"));
        assert!(report.contains("frames (module+offset"), "{report}");
        assert_eq!(
            report_outcomes(&report),
            [
                EmergencyOutcome {
                    name: "failing".into(),
                    result: Err("disk full".into())
                },
                EmergencyOutcome {
                    name: "test-project".into(),
                    result: Ok("recovery/test.bae".into())
                },
            ]
        );

        // The next launch sees the report exactly once.
        assert_eq!(take_previous_crash(dir.path()), Some(report_path));
        assert_eq!(take_previous_crash(dir.path()), None);

        // What a save has already is in the report while it goes on.
        let reports = dir.path().to_owned();
        let goes_on = register_emergency_save("goes on", move || {
            let report = || {
                let path = std::fs::read_to_string(reports.join(LAST_CRASH_MARKER)).unwrap();
                std::fs::read_to_string(path).unwrap()
            };
            let begun = report();
            assert!(report_outcomes(&begun).is_empty() && begun.contains("3 did not finish"));
            saved_already("goes on", "here");
            let has = report();
            let here = EmergencyOutcome {
                name: "goes on".into(),
                result: Ok("here".into()),
            };
            assert_eq!(report_outcomes(&has), [here]);
            assert!(has.contains("\nmessage:\nit goes on\n") && has.ends_with("\n\n"));
            Ok("there".into())
        });
        let outcomes = report_closed("it goes on");
        assert_eq!(outcomes[0].result, Ok("there".into()));
        let report = std::fs::read_to_string(take_previous_crash(dir.path()).unwrap()).unwrap();
        assert_eq!(report_outcomes(&report), outcomes);
        saved_already("goes on", "nobody asks any more");
        let left = std::fs::read_dir(dir.path()).unwrap().flatten();
        assert!(
            !left
                .into_iter()
                .any(|e| e.path().extension().is_some_and(|e| e == "new"))
        );
        drop(goes_on);

        // An end that is no panic does the same, also right after one.
        saved.store(false, Ordering::SeqCst);
        let outcomes = report_fatal("no graphics card");
        assert!(saved.load(Ordering::SeqCst));
        assert_eq!(outcomes[1].result, Ok("recovery/test.bae".into()));
        let report_path = take_previous_crash(dir.path()).expect("a second report");
        let report = std::fs::read_to_string(&report_path).unwrap();
        assert!(report.contains("\nmessage:\nno graphics card"), "{report}");
        assert_eq!(report_outcomes(&report), outcomes);

        // One that is no fault of BAE's is told the same way, without where in its code it was.
        saved.store(false, Ordering::SeqCst);
        let outcomes = report_closed("closed from outside");
        assert!(saved.load(Ordering::SeqCst));
        let report_path = take_previous_crash(dir.path()).expect("a third report");
        let report = std::fs::read_to_string(&report_path).unwrap();
        assert!(
            report.contains("\nmessage:\nclosed from outside\n"),
            "{report}"
        );
        assert_eq!(report_outcomes(&report), outcomes);
        for of_a_crash in ["location:", "backtrace:", "frames ("] {
            assert!(!report.contains(of_a_crash), "{report}");
        }
        drop(guard);
    }

    /// What the next test starts, in a process of its own.
    #[test]
    #[cfg(target_os = "linux")]
    #[ignore = "ends when it cannot print"]
    fn prints_until_nobody_reads() {
        let reports = std::env::var_os("BAE_TEST_REPORTS").expect("set by the next test");
        install(CrashConfig::new(PathBuf::from(reports)));
        let _open = std::env::var_os("BAE_TEST_UNSAVED")
            .map(|_| register_emergency_save("open", || Ok("a copy".into())));
        if std::env::var_os("BAE_TEST_FULL").is_some() {
            use std::os::fd::AsRawFd as _;
            let full = std::fs::File::options().write(true).open("/dev/full");
            // SAFETY: from here on that is where this process prints.
            unsafe { libc::dup2(full.unwrap().as_raw_fd(), libc::STDOUT_FILENO) };
        }
        loop {
            println!("a line");
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_closed_pipe_is_no_crash() {
        use std::io::Read as _;
        use std::process::{Command, Stdio};

        for unsaved in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let mut program = Command::new(std::env::current_exe().unwrap());
            program
                .args(["--ignored", "--nocapture", "--exact"])
                .arg("crash::tests::prints_until_nobody_reads")
                .env("BAE_TEST_REPORTS", dir.path())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            if unsaved {
                program.env("BAE_TEST_UNSAVED", "1");
            }
            let mut program = program.spawn().unwrap();
            let mut output = program.stdout.take().unwrap();
            output.read_exact(&mut [0; 100]).unwrap();
            drop(output);
            let status = program.wait().unwrap();
            // Nobody hears of it, unless there was something to save.
            assert_eq!(status.code() == Some(141), !unsaved, "{status}");
            assert_eq!(take_previous_crash(dir.path()).is_some(), unsaved);
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_full_disk_is_no_crash() {
        for unsaved in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let mut program = std::process::Command::new(std::env::current_exe().unwrap());
            program
                .args(["--ignored", "--nocapture", "--exact"])
                .arg("crash::tests::prints_until_nobody_reads")
                .env("BAE_TEST_REPORTS", dir.path())
                .env("BAE_TEST_FULL", "1");
            if unsaved {
                program.env("BAE_TEST_UNSAVED", "1");
            }
            let ended = program.output().unwrap();
            let said = String::from_utf8(ended.stderr).unwrap();
            let why = "bae: failed printing to stdout: No space left on device";
            let short = ended.status.code() == Some(1) && said.contains(why);
            assert_eq!(short, !unsaved, "{}: {said}", ended.status);
            assert_eq!(take_previous_crash(dir.path()).is_some(), unsaved);
        }
    }

    #[test]
    fn prune_reports_keeps_newest() {
        let dir = tempfile::tempdir().unwrap();
        for stamp in ["20260101-000000", "20260102-000000", "20260103-000000"] {
            std::fs::write(dir.path().join(format!("crash-{stamp}-1.txt")), "x").unwrap();
        }
        prune_reports(dir.path(), 1);
        let left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(left, ["crash-20260103-000000-1.txt"]);
    }
}
