//! The way out. The user was asked all there was to ask, and nothing of BAE is to be seen any
//! more. What is taken down now waits for others, and some never answer: a graphics driver, the
//! web pages of panels, a plug-in whose window belongs to BAE's, a virus scanner that looks at the
//! new version. Until this was so BAE's window stood there as a picture of itself, and neither
//! went away nor became the new version.
//!
//! Each step says what it is and how long it may take ([`step`]). A thread of its own looks: a step
//! that takes longer is written into the log, what is left to do is done all the same (the new
//! version goes in place), and the process ends. What is still written of a project is waited for
//! whatever happens ([`writes`], [`puts_away`]).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::document::PuttingAway;

/// What is left to do for the user once BAE has ended: BAE as the new version.
type Rest = Box<dyn FnOnce() + Send>;

/// How often the thread looks.
const LOOK: Duration = Duration::from_millis(50);
/// A step that took longer than this is in the log.
const SLOW: Duration = Duration::from_millis(500);
/// How long the new version's program may take to start. (A virus scanner looks at it first, and
/// may ask the user.)
pub(super) const STARTS_WITHIN: Duration = Duration::from_secs(90);

/// `BAE_DEBUG_STAND_STILL=<the name of a step>`: that one never ends, as where a driver does not
/// answer.
const DEBUG_STAND_STILL: &str = "BAE_DEBUG_STAND_STILL";

struct Step {
    name: &'static str,
    began: Instant,
    /// `None`: as long as it takes.
    within: Option<Duration>,
}

impl Step {
    fn is_over(&self, now: Instant) -> bool {
        (self.within).is_some_and(|within| now.saturating_duration_since(self.began) > within)
    }
}

static NOW: Mutex<Option<Step>> = Mutex::new(None);
static REST: Mutex<Option<Rest>> = Mutex::new(None);
static AWAY: Mutex<Option<PuttingAway>> = Mutex::new(None);
/// The thread that looks ends BAE: whoever comes back late does nothing any more.
static ENDS: AtomicBool = AtomicBool::new(false);

fn enter(name: &'static str, within: Option<Duration>) {
    let began = Instant::now();
    let before = NOW.lock().unwrap().replace(Step {
        name,
        began,
        within,
    });
    if ENDS.load(Ordering::Acquire) {
        // (It came back after all, while the process ends.)
        loop {
            std::thread::park();
        }
    }
    if let Some(before) = before
        && began.duration_since(before.began) > SLOW
    {
        let took = began.duration_since(before.began);
        tracing::info!("quitting: {} took {took:.1?}", before.name);
    }
    if within.is_some() && std::env::var(DEBUG_STAND_STILL).is_ok_and(|step| step == name) {
        loop {
            std::thread::park();
        }
    }
}

/// The next step is `name`, and takes no longer than `within`.
pub(super) fn step(name: &'static str, within: Duration) {
    enter(name, Some(within));
}

/// The next step writes something of the user's: it takes as long as it takes.
pub(super) fn writes(name: &'static str) {
    enter(name, None);
}

/// From here on every step is looked at. `rest`: what is done also where one stands still.
pub(super) fn begins(rest: Option<Rest>) {
    *REST.lock().unwrap() = rest;
    let looks = std::thread::Builder::new()
        .name("bae-quits".into())
        .spawn(|| {
            loop {
                std::thread::sleep(LOOK);
                let stands = (NOW.lock().unwrap().as_ref())
                    .filter(|step| step.is_over(Instant::now()))
                    .map(|step| (step.name, step.began.elapsed()));
                if let Some((name, since)) = stands {
                    ENDS.store(true, Ordering::Release);
                    tracing::error!(
                        "quitting stands still at {name} since {since:.1?}: BAE ends without it"
                    );
                    end_all_the_same();
                }
            }
        });
    if let Err(error) = looks {
        tracing::warn!("nobody looks whether quitting stands still: {error}");
    }
}

/// What [`begins`] was given, if nobody has done it yet.
pub(super) fn rest() -> Option<Rest> {
    REST.lock().unwrap().take()
}

/// The projects' edits that still go into their files.
pub(super) fn puts_away(away: PuttingAway) {
    *AWAY.lock().unwrap() = Some(away);
}

/// Waits until they are there.
pub(super) fn wait_put_away() {
    // (In this order: while the step before still counts, the thread that looks may end BAE, and
    // has to find what is written, to wait for it.)
    writes("the projects' files");
    let away = AWAY.lock().unwrap().take();
    if let Some(away) = away {
        away.wait();
    }
}

/// Without the thread that stands still.
pub(super) fn end_all_the_same() -> ! {
    if let Some(rest) = rest() {
        // (That may stand still, too.)
        let (done, is_done) = std::sync::mpsc::channel::<()>();
        let does = std::thread::Builder::new().spawn(move || {
            rest();
            drop(done);
        });
        if does.is_ok() {
            let _ = is_done.recv_timeout(STARTS_WITHIN);
        }
    }
    let away = AWAY.lock().unwrap().take();
    if let Some(away) = away {
        away.wait();
    }
    now()
}

/// Ends the process at once, whatever its threads are at: at its end every library would be told
/// first, and one of them may be what does not answer.
pub(super) fn now() -> ! {
    #[cfg(target_os = "linux")]
    super::only_one_linux::makes_room();
    bae_platform::logging::flush();
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        // SAFETY: this process ends here; no thread of it goes on.
        let _ = unsafe { TerminateProcess(GetCurrentProcess(), 1) };
    }
    #[cfg(unix)]
    // SAFETY: as above.
    unsafe {
        libc::_exit(1)
    }
    #[cfg(not(unix))]
    std::process::exit(1)
}

/// Those [`off_the_screen`] took away.
#[cfg(windows)]
static WINDOWS: Mutex<Vec<usize>> = Mutex::new(Vec::new());

/// The windows end, on their own thread and once its event loop is over. winit leaves that to a
/// message nobody reads any more. Until then the window asks to be drawn again and again, and
/// Windows shows a message box only once its thread has nothing else to do: never.
#[cfg(windows)]
pub(super) fn windows_end() {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, IsWindow};
    for window in std::mem::take(&mut *WINDOWS.lock().unwrap()) {
        let window = HWND(window as _);
        // SAFETY: a window of this thread's, or none any more.
        unsafe {
            if IsWindow(Some(window)).as_bool()
                && let Err(error) = DestroyWindow(window)
            {
                tracing::warn!("a window stays until BAE has ended: {error}");
            }
        }
    }
}

/// Takes `window` off the screen, whatever other windows it is tied to: hiding it alone waits for
/// the threads of those.
#[cfg(windows)]
pub(super) fn off_the_screen(window: windows::Win32::Foundation::HWND) {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
    use windows::core::BOOL;
    WINDOWS.lock().unwrap().push(window.0 as usize);
    let on = BOOL::from(true);
    // SAFETY: a window of this process, and a value that is alive during the call.
    let done = unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_CLOAK,
            (&raw const on).cast(),
            size_of::<BOOL>() as u32,
        )
    };
    if let Err(error) = done {
        tracing::warn!("the window stays until BAE has ended: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_stands_still_once_its_time_is_over() {
        let began = Instant::now();
        let step = |within| Step {
            name: "a step",
            began,
            within,
        };
        let limited = step(Some(Duration::from_secs(3)));
        assert!(!limited.is_over(began + Duration::from_secs(3)));
        assert!(limited.is_over(began + Duration::from_secs(4)));
        // What is written of a project is never cut short.
        assert!(!step(None).is_over(began + Duration::from_secs(3600)));
    }
}
