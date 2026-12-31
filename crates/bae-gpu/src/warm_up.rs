//! Work done before its first use — shader compilation, renderers, font and
//! glyph caches, decoders, audio devices, plugins — run in the background as
//! soon as the GPU context exists, so no first action stalls the UI.
//!
//! Modules register tasks in the app registry
//! (`register_arc::<dyn WarmUp>(id, task)`); the app runs them in
//! [`WarmUp::priority`] order on one low-priority thread ([`spawn`]). Code that
//! needs something a task is still preparing must not wait for it on the UI
//! thread (see `bae_render::is_interactive_thread`): it skips the frame and
//! the app repaints when the warm-up is done.

use std::sync::Arc;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::GpuContext;

/// The number of the warm-up that is running (0: none). After a device was lost the next one
/// gets its own, and the end of the old one's is not that of the new one's.
static RUNNING: AtomicU64 = AtomicU64::new(0);

type Redraw = Arc<dyn Fn() + Send + Sync>;
static REDRAW: parking_lot::Mutex<Option<Redraw>> = parking_lot::Mutex::new(None);

/// Sets how the app redraws its viewers when warm-up work finishes (frames
/// drawn without it are incomplete and must be drawn again).
pub fn set_redraw(redraw: impl Fn() + Send + Sync + 'static) {
    *REDRAW.lock() = Some(Arc::new(redraw));
}

/// Asks the app to redraw (after a warm-up task or on-demand preparation
/// finished).
pub fn request_redraw() {
    let redraw = REDRAW.lock().clone();
    if let Some(redraw) = redraw {
        redraw();
    }
}

static PLAYING: AtomicBool = AtomicBool::new(false);
/// When the user last did something ([`since_start`]; 0: not yet).
static TOUCHED: AtomicU64 = AtomicU64::new(0);

/// Milliseconds since the first call, from 1.
fn since_start() -> u64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_millis() as u64 + 1
}

/// The app plays, or stopped playing: see [`user_is_busy`].
pub fn set_playing(playing: bool) {
    PLAYING.store(playing, Ordering::Relaxed);
}

/// The user drags, types or scrolls: see [`user_is_busy`].
pub fn note_input() {
    TOUCHED.store(since_start(), Ordering::Relaxed);
}

/// The user plays, or dragged or typed less than a second ago: background
/// work nobody waits for does not start now, it would take processor time from
/// the frames.
pub fn user_is_busy() -> bool {
    const QUIET: u64 = 1000;
    let touched = TOUCHED.load(Ordering::Relaxed);
    PLAYING.load(Ordering::Relaxed) || touched > 0 && since_start() - touched < QUIET
}

/// Waits until [`user_is_busy`] no more: between the steps of background work
/// (never on the UI thread, nor holding what a frame may need).
pub fn give_way() {
    while user_is_busy() {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Whether the warm-up is still running: first-use work it covers should not
/// be done on the UI thread meanwhile (skip the frame instead). Without the
/// tasks that wait for the user ([`WarmUp::waits`]).
pub fn is_running() -> bool {
    RUNNING.load(Ordering::Acquire) != 0
}

/// One piece of warm-up work.
pub trait WarmUp: Send + Sync {
    /// Shown in the log ("vector renderer", "fonts", "effects").
    fn name(&self) -> &str;

    /// Lower runs first: what the user is likely to touch first.
    fn priority(&self) -> u8 {
        50
    }

    /// It is for something the user may do later: it comes after the others,
    /// and not while the user plays or drags. A long one calls [`give_way`]
    /// between its steps, too.
    fn waits(&self) -> bool {
        false
    }

    /// Does the work (on the warm-up thread).
    fn run(&self, gpu: &Arc<GpuContext>) -> Result<(), String>;
}

/// Runs `tasks` in priority order on a new low-priority thread, those that
/// wait for the user last, logs the time of each and the total, and requests a
/// redraw after each task. Ends early when the device is lost: the next one has
/// a warm-up of its own, and this one would keep the old one's memory until then.
pub fn spawn(gpu: Arc<GpuContext>, mut tasks: Vec<Arc<dyn WarmUp>>) {
    static STARTED: AtomicU64 = AtomicU64::new(0);
    tasks.sort_by_key(|t| (t.waits(), t.priority()));
    let number = STARTED.fetch_add(1, Ordering::Relaxed) + 1;
    RUNNING.store(number, Ordering::Release);
    let through = move || {
        let _ = RUNNING.compare_exchange(number, 0, Ordering::Release, Ordering::Relaxed);
    };
    let spawned = std::thread::Builder::new()
        .name("bae-warm-up".into())
        .spawn(move || {
            lower_priority();
            let start = Instant::now();
            let mut times = Vec::with_capacity(tasks.len());
            for task in &tasks {
                if task.waits() {
                    through();
                    give_way();
                }
                if gpu.is_lost() {
                    tracing::info!("warm-up: the device was lost");
                    break;
                }
                let t = Instant::now();
                if let Err(e) = task.run(&gpu) {
                    tracing::warn!("warm-up {}: {e}", task.name());
                }
                times.push(format!("{} {:.0?}", task.name(), t.elapsed()));
                request_redraw();
            }
            through();
            tracing::info!(
                "warm-up done in {:.0?} ({})",
                start.elapsed(),
                times.join(", ")
            );
            request_redraw();
        });
    if let Err(e) = spawned {
        through();
        tracing::warn!("warm-up thread: {e}");
    }
}

thread_local! {
    static RAISED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Raises the calling thread's priority while `on`, for the frames of a
/// preview someone is waiting for, and sets it back to normal after them
/// (user-initiated QoS on Apple platforms, above normal on Windows). With other
/// programs at work it then keeps the fast cores: at the normal priority a
/// frame took more than twice as long next to a compiler. Still below the UI.
/// Costs nothing while it stays the same.
pub fn raise_priority(on: bool) {
    if RAISED.replace(on) != on {
        #[cfg(target_vendor = "apple")]
        {
            let class = if on {
                libc::qos_class_t::QOS_CLASS_USER_INITIATED
            } else {
                libc::qos_class_t::QOS_CLASS_DEFAULT
            };
            // SAFETY: changes only the calling thread's QoS class.
            unsafe { libc::pthread_set_qos_class_self_np(class, 0) };
        }
        #[cfg(windows)]
        {
            use windows::Win32::System::Threading::{
                GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
                THREAD_PRIORITY_NORMAL,
            };
            let priority = if on {
                THREAD_PRIORITY_ABOVE_NORMAL
            } else {
                THREAD_PRIORITY_NORMAL
            };
            // SAFETY: GetCurrentThread is the calling thread's pseudo handle.
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), priority) };
        }
    }
}

/// Whether the calling thread's priority is raised ([`raise_priority`]): a
/// thread that does part of its work takes the same.
pub fn is_raised() -> bool {
    RAISED.get()
}

/// Lowers the calling thread's priority so warm-up does not compete with the UI.
pub fn lower_priority() {
    bae_platform::process::lower_this_thread();
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::Mutex;
    use std::sync::mpsc;

    /// Playing holds background work back until it ends, input for a second.
    #[test]
    fn background_work_gives_way_to_the_user() {
        let waited = |until: &dyn Fn()| {
            let start = Instant::now();
            std::thread::scope(|scope| {
                let work = scope.spawn(give_way);
                std::thread::sleep(Duration::from_millis(250));
                assert!(!work.is_finished(), "the user is busy");
                until();
                work.join().unwrap();
            });
            start.elapsed()
        };
        assert!(!user_is_busy());
        give_way();
        set_playing(true);
        waited(&|| set_playing(false));
        note_input();
        let took = waited(&|| {});
        assert!(took >= Duration::from_millis(900), "{took:?}");
        assert!(!user_is_busy());
    }

    /// Says that it began, then waits until it may end.
    struct Work {
        begun: mpsc::Sender<&'static str>,
        end: Mutex<mpsc::Receiver<()>>,
        name: &'static str,
        priority: u8,
    }

    impl WarmUp for Work {
        fn name(&self) -> &str {
            self.name
        }
        fn priority(&self) -> u8 {
            self.priority
        }
        fn run(&self, _: &Arc<GpuContext>) -> Result<(), String> {
            self.begun.send(self.name).unwrap();
            // (An error: nobody holds it back.)
            let _ = self.end.lock().recv();
            Ok(())
        }
    }

    /// The warm-up of a lost device does no more than it has begun, lets go of the device,
    /// and its end is not taken for the end of the next one's.
    #[test]
    fn the_warm_up_of_a_lost_device_ends() {
        if crate::testing::shared_context().is_none() {
            return;
        }
        let (begun, begins) = mpsc::channel();
        let work = |name, priority| {
            let (end, ends) = mpsc::channel();
            let (begun, ends) = (begun.clone(), Mutex::new(ends));
            let work = Work {
                begun,
                end: ends,
                name,
                priority,
            };
            (Arc::new(work) as Arc<dyn WarmUp>, end)
        };
        let next = || begins.recv_timeout(Duration::from_secs(20));
        let soon = |what: &str, is_so: &dyn Fn() -> bool| {
            let start = Instant::now();
            while !is_so() {
                assert!(start.elapsed() < Duration::from_secs(20), "{what}");
                std::thread::sleep(Duration::from_millis(10));
            }
        };

        let descriptor = crate::GpuContextDescriptor::default().with_env();
        let old = GpuContext::new_headless(descriptor).unwrap();
        let (first, end_first) = work("first", 1);
        let (second, _) = work("second", 2);
        spawn(old.clone(), vec![second, first]);
        assert_eq!(next(), Ok("first"));
        assert!(is_running());
        old.device().destroy();
        soon("the device is lost", &|| old.is_lost());

        // The next device comes while the old one's work is under way.
        let (other, end_other) = work("other", 1);
        spawn(old.recreate().unwrap(), vec![other]);
        assert_eq!(next(), Ok("other"));
        let old = {
            let weak = Arc::downgrade(&old);
            drop(old);
            weak
        };
        drop(end_first);
        soon("the old device is let go", &|| old.strong_count() == 0);
        assert!(is_running(), "the new one's warm-up is not through");
        drop(end_other);
        soon("it is through", &|| !is_running());
        assert!(begins.try_recv().is_err(), "nothing else was begun");
    }
}
