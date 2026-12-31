//! ExtendScript a plug-in runs while a person uses it (AEGP_ExecuteScript in a click on
//! its own control, for a changed parameter, in its dialog): the thread that waits for
//! the plug-in hands it to the one the project is on, as AE runs them on its main thread.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use bae_aex_host::ipc::{PluginScript, ScriptOutcome, UndoStep};
use bae_model::UndoGroup;
use parking_lot::Mutex;

/// A script that waits to be run.
struct Asked {
    number: u64,
    plugin: String,
    script: PluginScript,
    answer: Sender<ScriptOutcome>,
}

static ASKED: Mutex<Vec<Asked>> = Mutex::new(Vec::new());

/// The thread that runs them ([`serve`]), and how it is woken.
static RUNS: OnceLock<(ThreadId, Box<dyn Fn() + Send + Sync>)> = OnceLock::new();

/// How long a script waits for that thread to come by: it may wait for something itself.
const TAKEN_WITHIN: Duration = Duration::from_secs(10);

/// This thread gives plug-ins idle time ([`super::idle`]), where their scripts run;
/// `wake` has it do so soon.
pub fn run_here(wake: impl Fn() + Send + Sync + 'static) {
    let _ = RUNS.set((std::thread::current().id(), Box::new(wake)));
}

/// Has that thread come by.
pub(crate) fn wake() {
    if let Some((_, wake)) = RUNS.get() {
        wake();
    }
}

/// The user drags something in BAE, or watches it play.
static BUSY: AtomicBool = AtomicBool::new(false);

/// Whether the user drags something in BAE or watches it play: what plug-ins that stay ask by
/// themselves and takes a moment ([`PluginScript::can_wait`]) waits until that is over.
pub fn set_busy(busy: bool) {
    BUSY.store(busy, Ordering::Relaxed);
}

/// How many of the system's windows that thread is in ([`away`]).
static AWAY: AtomicUsize = AtomicUsize::new(0);

/// It did not come by for a script, and has not since.
static MISSED: AtomicBool = AtomicBool::new(false);

const IN_A_WINDOW: &str = "a script cannot run while a window waits for an answer";

/// That thread is in a window of the system's (for files, for a colour) for as long as this is
/// there, and runs no scripts. There is no idle time meanwhile, and a script is refused at once:
/// on Windows a plug-in that waited would keep that window waiting for it, as its own
/// belong to BAE's (#3219, #3269).
#[must_use]
pub struct Away(());

pub fn away() -> Away {
    if AWAY.fetch_add(1, Ordering::SeqCst) == 0 {
        crate::stay::rest(true);
    }
    for asked in std::mem::take(&mut *ASKED.lock()) {
        let _ = asked.answer.send((Err(IN_A_WINDOW.to_owned()), 0));
    }
    Away(())
}

impl Drop for Away {
    fn drop(&mut self) {
        if AWAY.fetch_sub(1, Ordering::SeqCst) == 1 {
            crate::stay::rest(false);
        }
    }
}

/// Until when nothing waits all the same.
static HURRY: Mutex<Option<Instant>> = Mutex::new(None);

/// The user wants something of a plug-in, which may be at something that waits: that goes on,
/// or they would wait with it.
pub(crate) fn hurry() {
    *HURRY.lock() = Some(Instant::now() + Duration::from_secs(2));
    wake();
}

/// It is not run now.
fn is_held(script: &PluginScript) -> bool {
    let hurries = || HURRY.lock().is_some_and(|until| Instant::now() < until);
    script.can_wait && BUSY.load(Ordering::Relaxed) && !hurries()
}

/// Runs `script` for `plugin` and waits for what it gives.
pub(crate) fn run(plugin: &str, script: &PluginScript) -> ScriptOutcome {
    static NUMBER: AtomicU64 = AtomicU64::new(0);
    let refused = |why: &str| (Err(why.to_owned()), 0);
    let Some((thread, wake)) = RUNS.get() else {
        return refused("BAE runs no scripts here");
    };
    if *thread == std::thread::current().id() {
        return refused("BAE waits for the plug-in and cannot run a script now");
    }
    // (Not woken either: Windows keeps no more than some thousand messages for a thread.)
    if MISSED.load(Ordering::Relaxed) {
        return refused("BAE does not come to run scripts");
    }
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    let (answer, answered) = channel();
    {
        let mut asked = ASKED.lock();
        // (Under the lock: `away` answers those it finds.)
        if AWAY.load(Ordering::SeqCst) > 0 {
            return refused(IN_A_WINDOW);
        }
        asked.push(Asked {
            number,
            plugin: plugin.to_owned(),
            script: script.clone(),
            answer,
        });
    }
    wake();
    let mut since = Instant::now();
    loop {
        if is_held(script) {
            since = Instant::now();
        }
        match answered.recv_timeout(Duration::from_millis(200)) {
            Ok(outcome) => return outcome,
            Err(RecvTimeoutError::Disconnected) => return refused("the script was not finished"),
            Err(RecvTimeoutError::Timeout) if since.elapsed() > TAKEN_WITHIN => {
                // (One that runs may take its time.)
                let mut asked = ASKED.lock();
                if let Some(at) = asked.iter().position(|a| a.number == number) {
                    asked.remove(at);
                    MISSED.store(true, Ordering::Relaxed);
                    return refused("BAE did not come to run the script");
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// Whether a plug-in waits for a script that can be run now.
pub fn waiting() -> bool {
    ASKED.lock().iter().any(|a| !is_held(&a.script))
}

/// Runs the scripts that wait: `script` gets the plug-in's name and what it asked for.
pub(super) fn serve(script: &mut dyn FnMut(&str, &PluginScript) -> ScriptOutcome) {
    MISSED.store(false, Ordering::Relaxed);
    loop {
        // (Without the lock while one runs.)
        let Some(asked) = ({
            let mut all = ASKED.lock();
            let next = all.iter().position(|a| !is_held(&a.script));
            next.map(|at| all.remove(at))
        }) else {
            return;
        };
        let _ = asked.answer.send(script(&asked.plugin, &asked.script));
    }
}

/// The group of undo steps that `step` of `plugin` is: the same for all its scripts.
pub fn undo_group(plugin: &str, step: &UndoStep) -> UndoGroup {
    /// The steps last seen, one a plug-in.
    static LAST: Mutex<Vec<(String, UndoStep, UndoGroup)>> = Mutex::new(Vec::new());
    let mut last = LAST.lock();
    let known = last.iter().position(|(of, ..)| of == plugin);
    if let Some((_, _, group)) = known.map(|i| &last[i]).filter(|(_, was, _)| was == step) {
        return *group;
    }
    let group = UndoGroup::new();
    let new = (plugin.to_owned(), step.clone(), group);
    match known {
        Some(i) => last[i] = new,
        None => last.push(new),
    }
    group
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (They share what waits.)
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    #[test]
    fn a_script_runs_on_the_thread_that_serves() {
        let _one = ONE_AT_A_TIME.lock();
        let (woken, wakes) = channel();
        let woken = Mutex::new(woken);
        run_here(move || {
            let _ = woken.lock().send(());
        });
        // The one that runs them cannot wait for one.
        let script = |source: &str| PluginScript {
            source: source.to_owned(),
            step: None,
            can_wait: false,
        };
        assert!(run("Here", &script("1")).0.is_err());

        let clicked = std::thread::spawn(move || run("Effect", &script("app.version")));
        wakes.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(waiting());
        serve(&mut |plugin, asked| (Ok(format!("{plugin} ran {}", asked.source)), 7));
        assert!(!waiting());
        let outcome = clicked.join().unwrap();
        assert_eq!(outcome, (Ok("Effect ran app.version".into()), 7));
        serve(&mut |_, _| unreachable!("it ran once"));
        nothing_waits_while_a_window_of_the_systems_is_open();
    }

    /// What waits is answered when one opens, what is asked then is refused at once, and scripts
    /// run again when the last of them is closed. (In the test above: which thread runs them is
    /// said once.)
    fn nothing_waits_while_a_window_of_the_systems_is_open() {
        let ask = || {
            let script = PluginScript {
                source: "1".into(),
                step: None,
                can_wait: false,
            };
            std::thread::spawn(move || run("One", &script).0)
        };
        let asks = || {
            let asked = ask();
            while !waiting() {
                std::thread::yield_now();
            }
            asked
        };
        let first = asks();
        let window = away();
        assert_eq!(first.join().unwrap().unwrap_err(), IN_A_WINDOW);
        let within = away();
        assert_eq!(ask().join().unwrap().unwrap_err(), IN_A_WINDOW);
        drop(within);
        assert_eq!(ask().join().unwrap().unwrap_err(), IN_A_WINDOW);
        drop(window);
        let last = asks();
        serve(&mut |_, _| (Ok("ran".into()), 1));
        assert_eq!(last.join().unwrap().unwrap(), "ran");
    }

    /// What a plug-in asks by itself waits while the user drags something; the others are
    /// answered meanwhile, and it once that is over.
    #[test]
    fn what_can_wait_waits_while_the_user_drags() {
        let asked = |source: &str, can_wait| Asked {
            number: u64::MAX,
            plugin: "One".into(),
            script: PluginScript {
                source: source.into(),
                step: None,
                can_wait,
            },
            answer: channel().0,
        };
        let _one = ONE_AT_A_TIME.lock();
        ASKED
            .lock()
            .extend([asked("all", true), asked("a name", false)]);
        let ran = || {
            let mut ran = Vec::new();
            serve(&mut |_, script| {
                ran.push(script.source.clone());
                (Ok(String::new()), 0)
            });
            ran
        };
        set_busy(true);
        assert!(waiting());
        assert_eq!(ran(), ["a name"]);
        assert!(!waiting());
        set_busy(false);
        assert!(waiting());
        assert_eq!(ran(), ["all"]);
        // One the plug-in is at when the user chooses something of it.
        set_busy(true);
        ASKED.lock().push(asked("all", true));
        assert!(!waiting());
        hurry();
        assert_eq!(ran(), ["all"]);
        *HURRY.lock() = None;
        set_busy(false);
    }

    /// What a plug-in does between AEGP_StartUndoGroup and AEGP_EndUndoGroup is one step.
    #[test]
    fn the_scripts_of_a_step_are_one() {
        let step = |number| UndoStep {
            number,
            name: "Apply".into(),
        };
        let first = undo_group("One", &step(1));
        let other = undo_group("Two", &step(1));
        assert_eq!(undo_group("One", &step(1)), first);
        assert_ne!(first, other);
        assert_ne!(undo_group("One", &step(2)), first);
    }
}
