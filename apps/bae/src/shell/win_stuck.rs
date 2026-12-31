//! A plug-in's window that waits for the user keeps BAE's own from taking anything until it is
//! closed (Windows). When the plug-in is stuck neither can be used, and what is not saved
//! would be lost: the user is asked whether to end the plug-in, in a box of the system's that
//! belongs to neither window.
//!
//! So are they about a plug-in that stays and is stuck while it has the keyboard: BAE's window
//! owns its own, so Windows has one queue of keys and clicks for both, and BAE got none.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use bae_ui::tr;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
use windows::Win32::System::Threading::{GetCurrentThreadId, Sleep};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, IDYES,
    IsHungAppWindow, MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO,
    MessageBoxW,
};
use windows::core::{HSTRING, PCWSTR};

const LOOK: Duration = Duration::from_millis(500);
/// The window has not answered the system for this long before the user is asked, and for this
/// long after they said to wait. (It may only be busy: with a preview of its own.)
const PATIENCE: Duration = Duration::from_secs(10);
const LONGER: Duration = Duration::from_secs(60);

const IN_ITS_WINDOW: &str = "The window of the plug-in “{name}” does not respond, and BAE cannot be used while it is open.\n\nEnd the plug-in? What you changed in its window is lost. Your project stays as it is and can be saved.";
const WITH_THE_KEYBOARD: &str = "The plug-in “{name}” does not respond, and BAE gets no clicks or keys until it does.\n\nEnd the plug-in? Your project stays as it is and can be saved.";

/// Looks after one plug-in's window for as long as it is there.
#[derive(Default)]
pub(super) struct Watch(Arc<AtomicBool>);

impl Drop for Watch {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Watch {
    /// The process `pid` runs the plug-in `name`.
    pub(super) fn start(&self, pid: u32, name: String) {
        let over = self.0.clone();
        let started = std::thread::Builder::new()
            .name("bae-aex-stuck".into())
            .spawn(move || {
                let stuck = || {
                    let window = bae_platform::unseen::window_of(pid, false, &[])?;
                    // SAFETY: any window, also one that is gone.
                    let stuck = unsafe { IsHungAppWindow(HWND(window.id as _)) }.as_bool();
                    stuck.then(|| (pid, name.clone()))
                };
                run(stuck, IN_ITS_WINDOW, &over, || {});
            });
        if let Err(e) = started {
            tracing::warn!("nobody looks after the plug-in's window: {e}");
        }
    }
}

/// Looks after the plug-ins that stay from when there is one. `owner` is BAE's main window.
pub(super) fn look_after_those_that_stay(owner: usize) {
    static LOOKS: AtomicBool = AtomicBool::new(false);
    if LOOKS.load(Ordering::Relaxed) || bae_aex::stay::processes().is_empty() {
        return;
    }
    LOOKS.store(true, Ordering::Relaxed);
    let started = std::thread::Builder::new()
        .name("bae-aex-stuck".into())
        .spawn(move || {
            let ended = || {
                // (Its window is gone a moment later.)
                std::thread::sleep(LOOK);
                super::dialogs::handle_to_front(HWND(owner as _));
            };
            let never = AtomicBool::new(false);
            run(with_the_keyboard, WITH_THE_KEYBOARD, &never, ended);
        });
    if let Err(e) = started {
        tracing::warn!("nobody looks after the plug-ins that stay: {e}");
    }
}

/// The plug-in that stays, has the keyboard and does not look at it. Windows puts a window of its
/// own ("Ghost") in the place and in front of one that hangs, which has another process.
fn with_the_keyboard() -> Option<(u32, String)> {
    let (mut pid, mut class) = (0, [0; 16]);
    // SAFETY: a window or none, an out value, and room for a name.
    let ghost = unsafe {
        let front = GetForegroundWindow();
        GetWindowThreadProcessId(front, Some(&mut pid));
        let length = GetClassNameW(front, &mut class);
        String::from_utf16_lossy(&class[..length.max(0) as usize]) == "Ghost"
    };
    let all = bae_aex::stay::processes().into_iter();
    all.filter(|(process, _)| ghost || *process == pid)
        .find(|(process, _)| hangs(*process))
}

/// Whether the process does not look at what its windows are sent. (All of them: the one Windows
/// has replaced may be hidden.)
fn hangs(process: u32) -> bool {
    let (mut last, mut pid) = (None, 0);
    // SAFETY: windows on the screen, which may be gone when they are asked about.
    unsafe {
        while let Ok(window) = FindWindowExW(None, last, PCWSTR::null(), PCWSTR::null()) {
            GetWindowThreadProcessId(window, Some(&mut pid));
            if pid == process && IsHungAppWindow(window).as_bool() {
                return true;
            }
            last = Some(window);
        }
    }
    false
}

/// Asks `question` when `stuck` gives a plug-in's process and name for long, until it is `over`;
/// `ended`: the user ended one.
fn run(
    stuck: impl Fn() -> Option<(u32, String)>,
    question: &str,
    over: &AtomicBool,
    ended: impl Fn(),
) {
    let is_over = || over.load(Ordering::Relaxed);
    let (mut since, mut patience) = (None::<Instant>, PATIENCE);
    while !is_over() {
        std::thread::sleep(LOOK);
        let Some((pid, name)) = stuck() else {
            since = None;
            continue;
        };
        if since.get_or_insert_with(Instant::now).elapsed() < patience {
            continue;
        }
        tracing::warn!("the window of the plug-in {name} does not answer");
        let ends = ask(question, &name);
        if is_over() {
            return;
        }
        if ends {
            tracing::warn!("the user ends the plug-in {name}");
            if let Err(e) = bae_platform::process::signal(pid, 1) {
                tracing::warn!("the plug-in {name} did not end: {e}");
            }
            ended();
        }
        (since, patience) = (None, if ends { PATIENCE } else { LONGER });
    }
}

static ENDING: AtomicU32 = AtomicU32::new(0);

/// This thread ends BAE, and saves and says something first: another one that faults meanwhile
/// (it works with a device that is gone) waits, and does not take the process with it.
pub(super) fn hold_other_faults() {
    unsafe extern "system" fn hold(_: *const EXCEPTION_POINTERS) -> i32 {
        // SAFETY: asks for this thread's number, and sleeps.
        unsafe {
            while ENDING.load(Ordering::SeqCst) != GetCurrentThreadId() {
                Sleep(u32::MAX);
            }
        }
        // EXCEPTION_CONTINUE_SEARCH
        0
    }
    // SAFETY: `hold` is a function of the program, there until its end.
    unsafe {
        ENDING.store(GetCurrentThreadId(), Ordering::SeqCst);
        SetUnhandledExceptionFilter(Some(hold));
    }
}

/// Says `text`, and returns once it was read. On a thread of its own: this one crashed, and
/// must not be given its windows' messages.
pub(super) fn say(text: &str) {
    let text = HSTRING::from(text);
    let said = std::thread::Builder::new().spawn(move || {
        let how = MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST;
        // SAFETY: strings that outlive the call, and no window it belongs to.
        unsafe { MessageBoxW(None, &text, &HSTRING::from("BAE"), how) }
    });
    if let Ok(said) = said {
        let _ = said.join();
    }
}

fn ask(question: &str, name: &str) -> bool {
    let text = HSTRING::from(tr(question).replace("{name}", name));
    let how = MB_YESNO | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST;
    // SAFETY: strings that outlive the call, and no window it belongs to.
    unsafe { MessageBoxW(None, &text, &HSTRING::from("BAE"), how) == IDYES }
}
