//! What ends BAE from outside. The desktop's session asks before it ends ([`session_end`]): then the
//! user is asked as for Quit, and Cancel stops the log-out. Nobody can be asked after a signal, or
//! when the desktop is gone: what is not saved goes into a copy, and the next start offers it
//! ([`emergency::closed`]).
//!
//! BAE's window may not get to any of that: a script runs, a dialog of the desktop's is open, a
//! driver hangs. The threads that hear of it then do without the window.

use std::ffi::OsString;
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bae_platform::crash;
use bae_platform::session_end::signals::{self, Signal};
use bae_platform::session_end::{Answer, Said, Session, StartsAgain, display};
use bae_ui::Invocation;
use bae_ui::action::ids;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::raw_window_handle::{HasDisplayHandle as _, RawDisplayHandle};

use super::{Proxy, Shell, UserEvent, dialogs, leaving};
use crate::document::ProjectState;
use crate::emergency;

/// The parameter of Quit that says that the session ends: BAE is only got ready, and ends when it
/// is told to.
const SESSION: &str = "session";

/// How long the window may take to begin to leave. Whoever ends a program with a signal does not
/// wait for long, and the session's end waits for BAE's.
const LEAVES_WITHIN: Duration = Duration::from_secs(2);
/// A window that did not answer the session either is not waited for as long.
const LEAVES_AT_ONCE: Duration = Duration::from_millis(500);
/// How long a save that is under way may take: after that a copy is made instead.
const SAVES_WITHIN: Duration = Duration::from_secs(3);
/// How long the files of a render take to be closed. (A movie that is not closed opens nowhere.)
const RENDER_STOPS_WITHIN: Duration = Duration::from_secs(5);

/// Somebody has seen to it that BAE ends: its window, or a thread that did not wait for it.
static LEAVES: AtomicBool = AtomicBool::new(false);

/// What the window is told of it.
#[derive(Debug)]
pub(super) enum Told {
    Session(Said),
    /// BAE has to end now, for this reason.
    End(String),
}

/// What the window knows of it.
#[derive(Default)]
pub(super) struct Ends {
    session: Option<Session>,
    /// The session waits for what the user says.
    asks: bool,
    /// The project whose changes the user gave up for the end of the session, as it was then, and
    /// whether they said so ([`crate::document::Document::give_up_changes`]).
    given_up: Option<(ProjectState, bool)>,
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
        crash::set_real_cause(real_cause);
        let window = proxy.clone();
        let mut answers = true;
        let session = Session::join(starts_again(), move |said| {
            match said {
                Said::Ends { may_ask } => {
                    answers = true;
                    say(&window, said);
                    // (The window waits for the dialog, and cannot say so.)
                    let asks = may_ask && emergency::is_unsaved();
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
        Ends {
            session,
            ..Default::default()
        }
    }

    fn answers(&mut self, answer: Answer) {
        self.asks = false;
        if let Some(session) = &self.session {
            session.answer(answer);
        }
    }
}

fn say(window: &Proxy, said: Said) {
    let _ = window.send_event(UserEvent::Ends(Told::Session(said)));
}

/// How BAE is started with the next session, where the user has the programs come back.
fn starts_again() -> StartsAgain {
    let program = std::env::current_exe().map(OsString::from);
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
    let _ = window.send_event(UserEvent::Ends(Told::End(why.to_owned())));
    OpenDialog::close();
    let began = Instant::now();
    while began.elapsed() < within {
        if LEAVES.load(Ordering::Acquire) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    if !LEAVES.swap(true, Ordering::AcqRel) {
        tracing::warn!("BAE's window does not answer: it is ended without it");
        emergency::closed(why);
        leaving::now();
    }
}

/// From now on BAE hears that its desktop is gone.
pub(super) fn watch_display(event_loop: &EventLoop<UserEvent>) {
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
    emergency::closed("the desktop is gone");
    // (If BAE was on its way out already.)
    leaving::wait_put_away();
    leaving::now()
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
    if_display_is_gone();
    if emergency::is_closed() {
        leaving::wait_put_away();
        leaving::now();
    }
}

/// A dialog of the desktop's that BAE's window waits for, for as long as it is open.
pub(super) struct OpenDialog;

/// How many there are, and the program that shows the last one, if it is one that BAE started.
static DIALOGS: Mutex<(usize, Option<OwnedFd>)> = Mutex::new((0, None));

impl OpenDialog {
    pub fn opens() -> Self {
        DIALOGS.lock().unwrap_or_else(|p| p.into_inner()).0 += 1;
        OpenDialog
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

    fn is_there() -> bool {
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

impl Drop for OpenDialog {
    fn drop(&mut self) {
        let mut dialogs = DIALOGS.lock().unwrap_or_else(|p| p.into_inner());
        *dialogs = (dialogs.0.saturating_sub(1), None);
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
                if let Some(view) = &self.view {
                    view.window.set_minimized(false);
                    dialogs::to_front(&view.window);
                }
                self.ends.asks = true;
                let quit = serde_json::json!({ SESSION: true });
                self.pending.push(Invocation::with_params(ids::QUIT, quit));
                self.request_redraw();
            }
            Told::Session(Said::GoesOn) => {
                self.ends.asks = false;
                self.ends.given_up = None;
                self.workspace.withdraw(is_for_the_session);
                self.report_sharing();
                self.request_redraw();
            }
            Told::Session(Said::NoAnswer | Said::End) => {}
            Told::End(why) => self.end_now(event_loop, &why),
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
        self.ends.given_up = doc.is_dirty().then(|| (doc.state(), doc.gives_up_changes()));
        doc.give_up_changes(false);
        self.ends.answers(Answer::Ready);
        true
    }

    /// For every turn of the window's loop, once what came is done.
    pub(super) fn follow_the_ends(&mut self) {
        let given_up = self.ends.given_up.as_ref();
        let given_up = given_up.is_some_and(|(then, _)| *then == self.document.state());
        emergency::set_unsaved(self.document.is_dirty() && !given_up);
        // Nothing is asked any more, and it did not go on: Cancel, here or in the dialog for a
        // file, or it could not be saved.
        let goes_on = self.workspace.has_alerts()
            || self.after_save.is_some()
            || self.document.is_saving()
            || self.gate.is_waiting()
            || !self.pending.is_empty();
        if self.ends.asks && !goes_on {
            self.ends.answers(Answer::Stays);
        }
    }

    /// BAE ends, and nobody is asked.
    fn end_now(&mut self, event_loop: &ActiveEventLoop, why: &str) {
        if LEAVES.swap(true, Ordering::AcqRel) {
            return;
        }
        let until = Instant::now() + SAVES_WITHIN;
        while self.document.is_saving() && Instant::now() < until {
            if self.document.poll_save().is_none() {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        self.follow_the_ends();
        if let Some((_, said)) = &self.ends.given_up
            && !emergency::is_unsaved()
        {
            self.document.give_up_changes(*said);
        }
        emergency::closed(why);
        crate::view_state::stop_render(&self.app, RENDER_STOPS_WITHIN);
        event_loop.exit();
    }

    /// The window's loop is over. All there was to ask was asked, unless it ended by itself.
    pub(super) fn loop_is_over(&self) {
        if_display_is_gone();
        LEAVES.store(true, Ordering::Release);
        emergency::set_unsaved(false);
    }
}

fn is_for_the_session(quit: &Invocation) -> bool {
    quit.id == ids::QUIT && quit.params.get(SESSION).and_then(|v| v.as_bool()) == Some(true)
}
