//! What ends BAE from outside. The desktop's session asks before it ends ([`session_end`]): then the
//! user is asked as for Quit, and Cancel stops the log-out. Nobody can be asked after a signal, or
//! when the desktop is gone: what is not saved goes into a copy, and the next start offers it
//! ([`emergency::closed`]).
//!
//! BAE's window may not get to any of that: a script runs, a dialog of the desktop's is open, a
//! driver hangs. The threads that hear of it then do without the window.
//!
//! A library that BAE uses can end it as well, mostly the graphics driver. That is a crash, and told
//! as one ([`watch_libraries`]).

use std::ffi::OsString;
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use bae_platform::own_program::own_program;
use bae_platform::session_end::signals::{self, Signal};
use bae_platform::session_end::{Answer, Said, Session, StartsAgain, display, faults};
use bae_platform::{crash, logging};
use bae_ui::Invocation;
use bae_ui::action::ids;
use egui::ViewportId;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::raw_window_handle::{HasDisplayHandle as _, RawDisplayHandle};

use super::{Proxy, Shell, UserEvent, dialogs, leaving, no_start_linux, only_one_linux};
use crate::document::ProjectState;
use crate::emergency;

/// The parameter of Quit that says that the session ends: BAE is only got ready, and ends when it
/// is told to.
const SESSION: &str = "session";

/// How long the window may take to begin to leave, and a save that is under way after that: then a
/// copy is made instead. Whoever ends a program with a signal does not wait for long, and the
/// session's end waits for BAE's.
const LEAVES_WITHIN: Duration = Duration::from_secs(2);
/// A window that did not answer the session either is not waited for as long, and KDE's "Terminate"
/// leaves four seconds for everything.
const LEAVES_AT_ONCE: Duration = Duration::from_millis(500);
/// How long the files of a render take to be closed. (A movie that is not closed opens nowhere.)
const RENDER_STOPS_WITHIN: Duration = Duration::from_secs(5);
/// In this time a desktop that closes everything closes all of BAE's windows.
const ALL_WINDOWS_WITHIN: Duration = Duration::from_millis(200);

/// Somebody has seen to it that BAE ends: its window, or a thread that did not wait for it.
static LEAVES: AtomicBool = AtomicBool::new(false);
/// Whether Quit would ask something ([`Shell::has_to_ask`]), for a thread that cannot wait for
/// the window.
static HAS_TO_ASK: AtomicBool = AtomicBool::new(false);
/// BAE's place in the session, until its process has ended: the desktop waits for that.
static SESSION_JOINED: OnceLock<Option<Session>> = OnceLock::new();

/// What the window is told of it.
#[derive(Debug)]
pub(super) enum Told {
    Session(Said),
    /// BAE has to end now, for this reason. A save that is under way may take this long.
    End(String, Duration),
}

/// What the window knows of it.
#[derive(Default)]
pub(super) struct Ends {
    listens: bool,
    /// The window's loop was told to end.
    quits: bool,
    /// The session waits for what the user says.
    asks: bool,
    /// The question is in front of all other windows.
    is_in_front: bool,
    /// The session was told that BAE can end.
    is_ready: bool,
    /// The project whose changes the user gave up for the end of the session, as it was then, and
    /// whether they said so ([`crate::document::Document::give_up_changes`]).
    given_up: Option<(ProjectState, bool)>,
    /// Panels' windows that are to close, and since when.
    panels: Vec<(ViewportId, Instant)>,
    /// When the main window was to close.
    closes: Option<Instant>,
}

impl Ends {
    /// Begins to listen. (Not for a BAE that only hands its files to the one that runs: nobody would
    /// know which of the two is asked.)
    pub fn listen(proxy: &Proxy) -> Self {
        let window = proxy.clone();
        let heard = signals::listen(move |signal| {
            let within = match signal.is_the_last() {
                // (It comes for a window that does not answer.)
                true => LEAVES_AT_ONCE,
                false => LEAVES_WITHIN,
            };
            end(&window, &told_by(signal), within);
        });
        if let Err(error) = heard {
            tracing::warn!("a signal ends BAE at once: {error}");
        }
        let window = proxy.clone();
        let mut answers = true;
        let session = Session::join(starts_again(), move |said| {
            match said {
                Said::Ends { may_ask } => {
                    answers = true;
                    say(&window, said);
                    // (The window waits for the dialog, and cannot say so.)
                    let asks = may_ask && HAS_TO_ASK.load(Ordering::Acquire);
                    return OpenDialog::is_there().then_some(match asks {
                        true => Answer::Asks,
                        false => Answer::Ready,
                    });
                }
                Said::Ask => {
                    say(&window, said);
                    OpenDialog::close();
                }
                Said::NoAnswer => answers = false,
                Said::GoesOn => say(&window, said),
                Said::End => {
                    let within = match answers {
                        true => LEAVES_WITHIN,
                        false => LEAVES_AT_ONCE,
                    };
                    end(&window, "the session ends", within);
                }
            }
            None
        });
        let _ = SESSION_JOINED.set(session);
        Ends {
            listens: true,
            ..Default::default()
        }
    }

    fn answers(&mut self, answer: Answer) {
        self.asks = false;
        self.is_ready = answer == Answer::Ready;
        if let Some(Some(session)) = SESSION_JOINED.get() {
            session.answer(answer);
        }
    }

    /// The window of a panel is to close. The end of a session closes every window of Wayland's,
    /// one by one, and a panel that its user did not close has to be there again the next time: it
    /// waits whether the main window is to close, too.
    pub fn panel_closes(&mut self, panel: ViewportId) {
        let is_with_all = |at: Instant| at.elapsed() < ALL_WINDOWS_WITHIN;
        if !self.is_ready && !self.closes.is_some_and(is_with_all) {
            self.panels.push((panel, Instant::now()));
        }
    }

    /// The main window is to close.
    pub fn window_closes(&mut self) {
        self.closes = Some(Instant::now());
        self.panels.clear();
    }

    /// The panels that their user closed, and when to look for the next one.
    fn closed_panels(&mut self) -> (Vec<ViewportId>, Option<Instant>) {
        let over = |(_, at): &mut (_, Instant)| at.elapsed() >= ALL_WINDOWS_WITHIN;
        let closed = self.panels.extract_if(.., over).map(|(panel, _)| panel);
        let closed = closed.collect();
        let next = self.panels.iter().map(|(_, at)| *at + ALL_WINDOWS_WITHIN);
        (closed, next.min())
    }
}

fn say(window: &Proxy, said: Said) {
    let _ = window.send_event(UserEvent::Ends(Told::Session(said)));
}

/// How BAE is started with the next session, where the user has the programs come back.
fn starts_again() -> StartsAgain {
    let program = own_program().map(OsString::from);
    StartsAgain {
        name: bae_platform::APP_NAME.to_owned(),
        command: program.into_iter().collect(),
    }
}

fn told_by(signal: Signal) -> String {
    let Some(process) = signal.from else {
        return signal.name().to_owned();
    };
    let name = std::fs::read_to_string(format!("/proc/{process}/comm")).unwrap_or_default();
    format!("{} from process {process} ({})", signal.name(), name.trim())
}

/// Has the window end BAE, and does it here if that does not begin to `within` this time.
fn end(window: &Proxy, why: &str, within: Duration) {
    let _ = window.send_event(UserEvent::Ends(Told::End(why.to_owned(), within)));
    OpenDialog::close();
    let began = Instant::now();
    while began.elapsed() < within {
        if LEAVES.load(Ordering::Acquire) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    if !LEAVES.swap(true, Ordering::AcqRel) {
        logging::last_lines(|| {
            tracing::warn!("BAE's window does not answer: it is ended without it");
        });
        end_here(why);
    }
}

/// Without the window, on whatever thread this is.
fn end_here(why: &str) -> ! {
    // (If BAE was still starting: that is not what kept it from it.)
    no_start_linux::is_up();
    crate::graphics_card::not_to_blame();
    emergency::closed(why);
    // (If BAE was on its way out already.)
    leaving::wait_put_away();
    leaving::now()
}

/// From now on a crash in a library leaves what a panic does: a report, and a copy of what is not
/// saved.
pub(super) fn watch_libraries() {
    let listens = faults::listen(|fault| {
        if emergency::is_closed() {
            // (Whoever does that may be what crashed.)
            logging::last_lines(move || tracing::error!("{fault}, while BAE is closed"));
            end_here("a crash");
        }
        if LEAVES.load(Ordering::Acquire) && !emergency::is_unsaved() {
            // (Drivers are taken down last. There is nothing left to lose, and nothing to tell.)
            logging::last_lines(move || tracing::error!("{fault}, while BAE leaves"));
            crate::session::end();
            leaving::end_all_the_same();
        }
        no_start_linux::library_crashes();
        crash::report_fault(&fault);
        // (The system writes away what BAE had in memory now, and that may be a long preview.)
        only_one_linux::makes_room();
    });
    if let Err(error) = listens {
        tracing::warn!("a crash in a library takes what is not saved with it: {error}");
    }
}

/// From now on BAE hears that its desktop is gone.
pub(super) fn watch_display(event_loop: &EventLoop<UserEvent>) {
    crash::set_real_cause(real_cause);
    let Ok(handle) = event_loop.display_handle() else {
        return;
    };
    // SAFETY: the connection is winit's, and open as long as its loop. After that nothing but the
    // end of the process comes.
    let watched = unsafe {
        match handle.as_raw() {
            RawDisplayHandle::Xlib(handle) => match handle.display {
                Some(server) => display::watch_x(server.as_ptr(), display_is_gone),
                None => return,
            },
            RawDisplayHandle::Wayland(handle) => display::watch_wayland(handle.display.as_ptr()),
            _ => return,
        }
    };
    if let Err(error) = watched {
        tracing::warn!("the end of the desktop is not noticed: {error}");
    }
}

/// There is nothing left to show anything on, and nobody to ask. (Nothing of the window can be
/// used here: it is in the middle of asking the desktop for something.)
fn display_is_gone() -> ! {
    LEAVES.store(true, Ordering::Release);
    end_here("the desktop is gone")
}

/// Ends BAE here and now if its desktop is gone. For where that shows as something else: a surface
/// that is lost, or a loop that ends.
pub(super) fn if_display_is_gone() {
    if display::is_gone() {
        display_is_gone();
    }
}

/// Whether a crash is only what comes of an end from outside.
fn real_cause() {
    if emergency::is_closed() {
        // (This thread is the one that ends BAE: the others wait for it.)
        leaving::wait_put_away();
        leaving::now();
    }
    if_display_is_gone();
}

/// A dialog of the desktop's that BAE's window waits for, for as long as it is open.
pub(super) struct OpenDialog;

/// How many there are, and the program that shows the last one, if it is one that BAE started.
static DIALOGS: Mutex<(usize, Option<OwnedFd>)> = Mutex::new((0, None));

impl OpenDialog {
    pub fn opens() {
        DIALOGS.lock().unwrap_or_else(|p| p.into_inner()).0 += 1;
    }

    pub fn closes() {
        let mut dialogs = DIALOGS.lock().unwrap_or_else(|p| p.into_inner());
        *dialogs = (dialogs.0.saturating_sub(1), None);
    }

    /// The program with this number shows it, and nobody waited for that yet.
    pub fn shown_by(program: u32) {
        // SAFETY: a new descriptor that is this one's alone, or -1. (It stands for this program
        // also once its number is another's.)
        let program = unsafe {
            match libc::syscall(libc::SYS_pidfd_open, program, 0) {
                -1 => None,
                descriptor => Some(OwnedFd::from_raw_fd(descriptor as i32)),
            }
        };
        DIALOGS.lock().unwrap_or_else(|p| p.into_inner()).1 = program;
    }

    pub fn is_there() -> bool {
        DIALOGS.lock().unwrap_or_else(|p| p.into_inner()).0 > 0
    }

    /// As if its user had closed it. (The portal's cannot be: that waits for them.)
    fn close() {
        if let Some(program) = &DIALOGS.lock().unwrap_or_else(|p| p.into_inner()).1 {
            let (program, ends) = (program.as_raw_fd(), libc::SIGTERM);
            let nothing = std::ptr::null::<libc::siginfo_t>();
            // SAFETY: a program that BAE started, or that has ended.
            unsafe { libc::syscall(libc::SYS_pidfd_send_signal, program, ends, nothing, 0) };
        }
    }
}

impl Shell {
    pub(super) fn told_of_an_end(&mut self, event_loop: &ActiveEventLoop, told: Told) {
        match told {
            Told::Session(Said::Ends { may_ask }) => {
                self.save_window_state();
                self.ends.given_up = None;
                self.ends.answers(match may_ask && self.has_to_ask() {
                    true => Answer::Asks,
                    false => Answer::Ready,
                });
            }
            Told::Session(Said::Ask) => {
                self.ends.asks = true;
                self.ends.is_in_front = false;
                let quit = serde_json::json!({ SESSION: true });
                self.pending.push(Invocation::with_params(ids::QUIT, quit));
                self.request_redraw();
            }
            Told::Session(Said::GoesOn) => {
                self.ends.asks = false;
                self.ends.is_ready = false;
                self.ends.given_up = None;
                self.workspace.withdraw(is_for_the_session);
                self.report_sharing();
                self.request_redraw();
            }
            Told::Session(Said::NoAnswer | Said::End) => {}
            Told::End(why, within) => self.end_now(event_loop, &why, within),
        }
    }

    /// Whether Quit would ask something, or wait for something. (It does so once it is BAE's turn.)
    fn has_to_ask(&self) -> bool {
        let doc = &self.document;
        doc.is_dirty()
            || doc.is_saving()
            || doc.has_new_footage()
            || doc.sharing().is_some()
            || doc.has_closing_links()
            || crate::view_state::rendering(&self.app).is_some()
    }

    /// Whether Quit asks nobody anything: its user has answered it all when the session was to end,
    /// which closes windows of Wayland's one by one after that; or it is a question from a session
    /// that goes on by now.
    pub(super) fn has_answered(&mut self, event_loop: &ActiveEventLoop, quit: &Invocation) -> bool {
        if is_for_the_session(quit) {
            return !self.ends.asks;
        }
        let state = self.document.state();
        let given_up = self.ends.given_up.as_ref();
        let Some((_, said)) = given_up.filter(|(then, _)| *then == state) else {
            return false;
        };
        self.document.give_up_changes(*said);
        self.save_window_state();
        event_loop.exit();
        true
    }

    /// Whether `quit` was only for the session: BAE may be ended now, but goes on until it is.
    /// Somebody else may still stop the end.
    pub(super) fn is_ready_for_the_session(&mut self, quit: &Invocation) -> bool {
        if !is_for_the_session(quit) {
            return false;
        }
        self.save_window_state();
        let doc = &mut self.document;
        self.ends.given_up = doc
            .is_dirty()
            .then(|| (doc.state(), doc.gives_up_changes()));
        doc.give_up_changes(false);
        self.ends.answers(Answer::Ready);
        true
    }

    /// For every turn of the window's loop, once what came is done.
    pub(super) fn follow_the_ends(&mut self, event_loop: &ActiveEventLoop) {
        self.ends.quits = event_loop.exiting();
        self.note_what_is_unsaved();
        let (closed, next) = self.ends.closed_panels();
        for panel in closed {
            self.floats.borrow_mut().close_requested(panel);
        }
        self.repaint_at = self.repaint_at.into_iter().chain(next).min();
        if !self.ends.asks {
            return;
        }
        let asks = self.workspace.has_alerts();
        if asks
            && !std::mem::replace(&mut self.ends.is_in_front, true)
            && let Some(view) = &self.view
        {
            dialogs::to_front_for_the_user(&view.window);
        }
        // Nothing is asked any more, and it did not go on: Cancel, here or in the dialog for a
        // file, or it could not be saved.
        let goes_on = asks
            || self.after_save.is_some()
            || self.document.is_saving()
            || self.gate.is_waiting()
            || !self.pending.is_empty();
        if !goes_on {
            self.ends.answers(Answer::Stays);
        }
    }

    fn note_what_is_unsaved(&self) {
        let doc = &self.document;
        let given_up = self.ends.given_up.as_ref();
        let given_up = given_up.is_some_and(|(then, _)| *then == doc.state());
        emergency::set_unsaved(doc.is_dirty() && !doc.gives_up_changes() && !given_up);
        HAS_TO_ASK.store(self.has_to_ask(), Ordering::Release);
    }

    /// BAE ends, and nobody is asked.
    fn end_now(&mut self, event_loop: &ActiveEventLoop, why: &str, saves_within: Duration) {
        if LEAVES.swap(true, Ordering::AcqRel) {
            return;
        }
        let until = Instant::now() + saves_within;
        while self.document.is_saving() && Instant::now() < until {
            if self.document.poll_save().is_none() {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        self.note_what_is_unsaved();
        if let Some((_, said)) = &self.ends.given_up
            && !emergency::is_unsaved()
        {
            self.document.give_up_changes(*said);
        }
        emergency::closed(why);
        crate::view_state::stop_render(&self.app, RENDER_STOPS_WITHIN);
        event_loop.exit();
    }

    /// The window's loop is over. If it was told to, all there was to ask was asked.
    pub(super) fn loop_is_over(&self) {
        if_display_is_gone();
        let is_seen_to = LEAVES.swap(true, Ordering::AcqRel) || self.ends.quits;
        if self.ends.listens && !is_seen_to {
            emergency::closed("its window's loop broke off");
        }
        emergency::set_unsaved(false);
    }
}

fn is_for_the_session(quit: &Invocation) -> bool {
    quit.id == ids::QUIT && quit.params.get(SESSION).and_then(|v| v.as_bool()) == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acceptance::{Gui, gui_with, settle};
    use crate::document::Document;
    use std::ffi::c_void;
    use std::os::fd::IntoRawFd as _;
    use std::os::unix::process::ExitStatusExt as _;
    use std::process::{Command, ExitStatus, Stdio};

    #[test]
    fn a_panel_closed_with_all_other_windows_was_not_closed_by_its_user() {
        let (one, two) = (ViewportId::from_hash_of(1), ViewportId::from_hash_of(2));
        let later = |ends: &mut Ends| {
            for (_, at) in &mut ends.panels {
                *at -= ALL_WINDOWS_WITHIN;
            }
            ends.closes = ends.closes.map(|at| at - ALL_WINDOWS_WITHIN);
        };
        // The user closes one, and it goes a moment later.
        let mut ends = Ends::default();
        ends.panel_closes(one);
        let (closed, next) = ends.closed_panels();
        assert!(closed.is_empty() && next.is_some());
        later(&mut ends);
        assert_eq!(ends.closed_panels(), (vec![one], None));

        // The desktop closes all, the main window in the middle: the user is asked about the
        // project and stays, and the panels do, too.
        ends.panel_closes(one);
        ends.window_closes();
        ends.panel_closes(two);
        later(&mut ends);
        assert_eq!(ends.closed_panels(), (vec![], None));
        // A panel that is closed after that is one that the user closes.
        ends.panel_closes(two);
        later(&mut ends);
        assert_eq!(ends.closed_panels(), (vec![two], None));

        // The user has answered everything already, and the windows go one by one.
        ends.is_ready = true;
        ends.panel_closes(one);
        later(&mut ends);
        assert_eq!(ends.closed_panels(), (vec![], None));
    }

    /// The question of Quit is there when the session ends: its answer then goes to the session.
    #[test]
    fn the_same_question_is_asked_once_and_answers_the_session() {
        let mut gui = Gui::new();
        gui.alerts = true;
        gui.doc.run(&Invocation::with_params(
            "prim.create",
            serde_json::json!({"path": "/Kept", "prim_type": "Comp"}),
        ));
        let mut h = gui_with(gui);
        let quit = Invocation::new(ids::QUIT);
        let for_the_session =
            Invocation::with_params(ids::QUIT, serde_json::json!({ SESSION: true }));
        assert!(is_for_the_session(&for_the_session) && !is_for_the_session(&quit));
        h.state_mut().invoke(quit);
        settle(&mut h);
        let asked = h.state().workspace.current_alert().cloned();
        assert!(asked.is_some());
        h.state_mut().invoke(for_the_session);
        settle(&mut h);
        assert_eq!(h.state().workspace.current_alert(), asked.as_ref());
        // It is taken back when the session goes on: both, as they are one.
        h.state_mut().workspace.withdraw(is_for_the_session);
        settle(&mut h);
        assert!(!h.state().workspace.has_alerts());
    }

    #[test]
    fn a_dialog_that_another_program_shows_is_closed() {
        // (Other tests open some, too.)
        let test = "shell::ends_linux::tests::a_dialog_that_another_program_shows_is_closed";
        if !crate::acceptance::in_child(test, &[]) {
            return;
        }
        // (Without one there is nothing to do.)
        OpenDialog::close();
        OpenDialog::opens();
        assert!(OpenDialog::is_there());
        let mut program = Command::new("sleep").arg("60").spawn().unwrap();
        OpenDialog::shown_by(program.id());
        OpenDialog::close();
        assert_eq!(program.wait().unwrap().signal(), Some(libc::SIGTERM));
        // Its number may be another's by now.
        OpenDialog::close();
        OpenDialog::closes();
        assert!(!OpenDialog::is_there());
    }

    const HOW: &str = "BAE_TEST_ENDS";
    const HOME: &str = "BAE_TEST_ENDS_HOME";

    /// How a BAE with a project that is not saved ended, and what it left.
    struct Left {
        status: ExitStatus,
        said: String,
        report: Option<String>,
        /// What the next start hears of it.
        next: Option<emergency::PreviousCrash>,
    }

    /// Runs `test` in a process of its own, where [`is_to_end`] says `how`.
    fn another(test: &str, how: &str) -> Left {
        let dir = tempfile::tempdir().unwrap();
        let dirs = bae_platform::AppDirs::under_root(dir.path());
        dirs.create_all().unwrap();
        let bae = Command::new(std::env::current_exe().unwrap())
            .args([&format!("shell::ends_linux::tests::{test}"), "--exact"])
            .arg("--nocapture")
            .env(HOME, dir.path())
            .env(HOW, how)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&bae.stderr).into_owned();
        let report = crash::take_previous_crash(&dirs.crash_reports);
        let next = report.as_deref().map(emergency::PreviousCrash::read);
        if let Some(next) = &next {
            let copy = next
                .copy
                .as_ref()
                .unwrap_or_else(|| panic!("{how}: {said}"));
            let copy = bae_model::Project::open(copy).unwrap();
            let kept = bae_model::PrimPath::new("/Kept").unwrap();
            assert!(copy.stage.has_prim(&kept));
        }
        Left {
            status: bae.status,
            said,
            report: report.map(|report| std::fs::read_to_string(report).unwrap()),
            next,
        }
    }

    /// In the process that [`another`] started, with the project: how it is to end.
    fn is_to_end() -> Option<(String, bae_platform::AppDirs, emergency::Emergency)> {
        let dirs = bae_platform::AppDirs::under_root(std::env::var_os(HOME)?);
        crash::install(crash::CrashConfig::new(dirs.crash_reports.clone()));
        let mut doc = Document::new(None);
        doc.run(&Invocation::with_params(
            "prim.create",
            serde_json::json!({"path": "/Kept", "prim_type": "Comp"}),
        ));
        let mut emergency = emergency::Emergency::install(dirs.data.clone());
        emergency.track(&doc, &bae_prefs::Preferences::default());
        emergency::set_unsaved(true);
        let no_dump = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: a value that is there. (Nobody wants this process's memory in a file.)
        unsafe { libc::setrlimit(libc::RLIMIT_CORE, &no_dump) };
        Some((std::env::var(HOW).unwrap(), dirs, emergency))
    }

    /// What a library does that is broken.
    fn touches_nothing() {
        // SAFETY: none. It crashes.
        unsafe { std::ptr::without_provenance_mut::<u8>(8).write_volatile(1) };
    }

    #[test]
    fn a_crash_in_a_library_leaves_a_copy() {
        let Some((how, _dirs, _emergency)) = is_to_end() else {
            let ends = |how| another("a_crash_in_a_library_leaves_a_copy", how);
            for (how, signal, says) in [
                ("touches", libc::SIGSEGV, "a crash in bae"),
                ("aborts", libc::SIGABRT, "a crash in libc"),
                // As a release build does it. It is told once.
                ("panics", libc::SIGABRT, "a fault of BAE's"),
            ] {
                let left = ends(how);
                assert_eq!(left.status.signal(), Some(signal), "{how}: {}", left.said);
                let report = left.report.expect("a report");
                assert!(report.contains(&format!("\nmessage:\n{says}")), "{report}");
                assert!(!left.next.unwrap().closed);
                assert_eq!(
                    left.said.matches("Crash report").count(),
                    1,
                    "{}",
                    left.said
                );
            }
            // A driver that is taken down, once all was asked.
            let left = ends("leaves");
            assert_eq!(left.status.code(), Some(1), "{}", left.said);
            assert!(left.next.is_none());
            return;
        };
        watch_libraries();
        signals::listen(|_| ()).unwrap();
        match &*how {
            "aborts" => std::process::abort(),
            "panics" => {
                let _ = std::panic::catch_unwind(|| panic!("a fault of BAE's"));
                std::process::abort();
            }
            "leaves" => {
                LEAVES.store(true, Ordering::Release);
                emergency::set_unsaved(false);
            }
            _ => {}
        }
        touches_nothing();
    }

    /// What winit and the graphics driver do when the desktop is gone is a crash. It is told as
    /// what it is.
    #[test]
    fn a_crash_because_the_desktop_is_gone_is_an_end_from_outside() {
        let Some((how, dirs, _emergency)) = is_to_end() else {
            for how in ["winit panics", "the driver crashes"] {
                let test = "a_crash_because_the_desktop_is_gone_is_an_end_from_outside";
                let left = another(test, how);
                assert_eq!(left.status.code(), Some(1), "{how}: {}", left.said);
                assert!(left.next.expect("a report").closed, "{how}: {}", left.said);
            }
            return;
        };
        // A desktop that is nothing but the other end of a connection.
        let (ours, desktop) = std::os::unix::net::UnixStream::pair().unwrap();
        // SAFETY: a function of the library's by the type it has (wayland-client-core.h).
        unsafe {
            let library = libc::dlopen(c"libwayland-client.so.0".as_ptr(), libc::RTLD_NOW);
            let connect = libc::dlsym(library, c"wl_display_connect_to_fd".as_ptr());
            assert!(!library.is_null() && !connect.is_null());
            let connect: unsafe extern "C" fn(i32) -> *mut c_void = std::mem::transmute(connect);
            display::watch_wayland(connect(ours.into_raw_fd())).unwrap();
        }
        crash::set_real_cause(real_cause);
        // One that has another reason is a crash.
        let other = std::thread::spawn(|| panic!("something else")).join();
        assert!(other.is_err());
        let first = crash::take_previous_crash(&dirs.crash_reports).expect("a report");
        assert!(!emergency::PreviousCrash::read(&first).closed);
        drop(desktop);
        if how == "the driver crashes" {
            watch_libraries();
            touches_nothing();
        }
        panic!("the surface is lost");
    }
}
