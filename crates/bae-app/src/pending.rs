//! Background registrations needed while reading a project. The reader can
//! run a particular registration itself as soon as its names are known, or ask
//! the scanner to run some before the others.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::time::{Duration, Instant};

use crate::InstalledEffect;

/// Given whether somebody waits for it.
type Load = Box<dyn FnOnce(bool) + Send>;
type Index = HashMap<String, Arc<Job>>;

struct Job {
    done: OnceLock<()>,
    load: Mutex<Option<Load>>,
    of: Arc<Shared>,
}

impl Job {
    /// Runs it once; returns when it is done, here or on another thread.
    fn run(&self, wanted: bool) {
        self.done.get_or_init(|| {
            let load = self
                .load
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            if let Some(load) = load {
                load(wanted);
            }
        });
        self.of.version.fetch_add(1, Ordering::Release);
    }
}

#[derive(Default)]
struct Shared {
    index: OnceLock<Weak<Index>>,
    /// What is known of those that are registered ([`Registering::tells`]).
    told: Mutex<Arc<[InstalledEffect]>>,
    /// [`PendingRegistrations::version`].
    version: AtomicU64,
    /// Asked for before the others ([`PendingRegistrations::first`]).
    first: Mutex<VecDeque<String>>,
    /// [`PendingRegistrations::settled`].
    settled: OnceLock<()>,
}

/// Shared by project readers. Only the scanner keeps the index alive.
#[derive(Clone)]
pub struct PendingRegistrations(Arc<Shared>);

/// The scanner publishes the names once, then runs the jobs in discovery order.
pub struct Registering {
    pending: PendingRegistrations,
    as_asked: bool,
}

/// The app's own ([`PendingRegistrations::publish`]).
static APP: Mutex<Option<PendingRegistrations>> = Mutex::new(None);

impl PendingRegistrations {
    /// These are the app's, for code without its resources at hand (writing
    /// an AE project).
    pub fn publish(&self) {
        *APP.lock().unwrap_or_else(PoisonError::into_inner) = Some(self.clone());
    }

    /// The app's, once there are any.
    pub fn published() -> Option<Self> {
        APP.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Create the reader and scanner before spawning the worker.
    pub fn start() -> (Self, Registering) {
        let pending = Self(Arc::default());
        let registering = Registering {
            pending: pending.clone(),
            as_asked: false,
        };
        (pending, registering)
    }

    /// Off the UI thread. Wait for discovery, then run or join only this job.
    pub fn resolve(&self, name: &str) {
        if let Some(index) = self.0.index.wait().upgrade()
            && let Some(job) = index.get(name)
        {
            job.run(true);
        }
    }

    /// The scanner runs these before the others, also while those wait: the
    /// open project uses them. Does not wait. Names it does not know are
    /// passed over.
    pub fn first(&self, names: impl IntoIterator<Item = String>) {
        let mut first = self.0.first.lock().unwrap_or_else(PoisonError::into_inner);
        // Before those of a project opened earlier.
        for name in names.into_iter().collect::<Vec<_>>().into_iter().rev() {
            first.push_front(name);
        }
    }

    /// Off the UI thread. Waits until all are there but those that take long for nothing
    /// ([`Registering::settles`]), which go on.
    pub fn settled(&self) {
        self.0.settled.wait();
    }

    /// Those that were found and are still to be read, as far as they are known by now.
    pub fn waiting(&self) -> Vec<InstalledEffect> {
        let index = self.0.index.get().map(Weak::upgrade);
        let waits = |effect: &&InstalledEffect| match &index {
            None => true,
            Some(Some(index)) => {
                let job = index.get(effect.match_name.as_str());
                job.is_some_and(|job| job.done.get().is_none())
            }
            Some(None) => false,
        };
        let told = self.0.told.lock().unwrap_or_else(PoisonError::into_inner);
        let told = told.clone();
        told.iter().filter(waits).cloned().collect()
    }

    /// Whether it is known by now which there are; until then more can come.
    pub fn are_known(&self) -> bool {
        self.0.index.get().is_some()
    }

    /// Waits until [`Self::are_known`], `at_most` so long.
    pub fn wait_until_known(&self, at_most: Duration) -> bool {
        let begun = Instant::now();
        while !self.are_known() && begun.elapsed() < at_most {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.are_known()
    }

    /// Another number once [`Self::waiting`] may be another.
    pub fn version(&self) -> u64 {
        self.0.version.load(Ordering::Acquire) + u64::from(self.are_known())
    }

    fn next_wanted(&self, index: &Index) -> Option<Arc<Job>> {
        let mut first = self.0.first.lock().unwrap_or_else(PoisonError::into_inner);
        std::iter::from_fn(|| first.pop_front()).find_map(|name| index.get(&name).cloned())
    }
}

impl Registering {
    /// Of what is not known from an earlier time only that is run which somebody asks for:
    /// for a command that needs a few, and not the whole list.
    pub fn as_asked(mut self) -> Self {
        self.as_asked = true;
        self
    }

    /// [`Self::as_asked`] was said.
    pub fn is_as_asked(&self) -> bool {
        self.as_asked
    }

    /// What there is to read, by what its files say of it: for lists that are to have all from the
    /// beginning ([`PendingRegistrations::waiting`]). Said again it takes the place of what was.
    pub fn tells(&self, effects: impl IntoIterator<Item = InstalledEffect>) {
        let shared = &self.pending.0;
        *shared.told.lock().unwrap_or_else(PoisonError::into_inner) = effects.into_iter().collect();
        shared.version.fetch_add(1, Ordering::Release);
    }

    /// For who asks for them.
    pub fn pending(&self) -> PendingRegistrations {
        self.pending.clone()
    }

    /// To be called once nobody needs to wait for what is left
    /// ([`PendingRegistrations::settled`]). Not called, that is so at the end.
    pub fn settles(&self) -> impl Fn() + Send + Sync + 'static {
        let shared = self.pending.0.clone();
        move || {
            let _ = shared.settled.set(());
        }
    }

    /// Names from the same source share one job, even when requested concurrently.
    pub fn run<F>(self, entries: impl IntoIterator<Item = (Vec<String>, F)>)
    where
        F: FnOnce() + Send + 'static,
    {
        let entries = entries
            .into_iter()
            .map(|(names, load)| (names, move |_| load()));
        self.run_paced(entries, 1, || 1, |_| false);
    }

    /// [`Self::run`] on up to `most` threads, this one among them, as many of them as `workers`
    /// says at a time (one at least): one that waits for the user is to hold up nobody. A job is told
    /// whether somebody waits for it (a project reader, or
    /// [`PendingRegistrations::first`]); others are not started while
    /// `held_back` says so of their place in `entries`.
    pub fn run_paced<F>(
        self,
        entries: impl IntoIterator<Item = (Vec<String>, F)>,
        most: usize,
        workers: impl Fn() -> usize + Sync,
        held_back: impl Fn(usize) -> bool + Sync,
    ) where
        F: FnOnce(bool) + Send + 'static,
    {
        /// How soon a job that was held back is looked at again.
        const LOOK_AGAIN: Duration = Duration::from_millis(100);
        let mut index = Index::new();
        let mut jobs = Vec::new();
        for (names, load) in entries {
            let job = Arc::new(Job {
                done: OnceLock::new(),
                load: Mutex::new(Some(Box::new(load))),
                of: self.pending.0.clone(),
            });
            for name in names {
                index.insert(name, job.clone());
            }
            jobs.push(job);
        }
        let index = Arc::new(index);
        let _ = self.pending.0.index.set(Arc::downgrade(&index));
        let next = AtomicUsize::new(0);
        let work = |own: usize| {
            loop {
                if own > 0 && own >= workers() {
                    if next.load(Ordering::Relaxed) >= jobs.len() {
                        return;
                    }
                    std::thread::sleep(LOOK_AGAIN);
                    continue;
                }
                if let Some(job) = self.pending.next_wanted(&index) {
                    job.run(true);
                    continue;
                }
                let at = next.load(Ordering::Relaxed);
                let Some(job) = jobs.get(at) else {
                    return;
                };
                if held_back(at) {
                    std::thread::sleep(LOOK_AGAIN);
                } else if next
                    .compare_exchange(at, at + 1, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
                {
                    job.run(false);
                }
            }
        };
        std::thread::scope(|scope| {
            let work = &work;
            for own in 1..most {
                let spawned = std::thread::Builder::new()
                    .name("bae-register".into())
                    .spawn_scoped(scope, move || work(own));
                if spawned.is_err() {
                    // This thread does it all.
                    break;
                }
            }
            work(0);
        });
    }
}

impl Drop for Registering {
    fn drop(&mut self) {
        // A failed spawn or discovery must also release readers.
        let _ = self.pending.0.index.set(Weak::new());
        let _ = self.pending.0.settled.set(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    };
    use std::time::Duration;

    /// What waits is known by name before it is read, all of it and each until it is.
    #[test]
    fn those_that_wait_are_known_by_name() {
        let effect = |name: &str| InstalledEffect {
            match_name: name.to_owned(),
            name: format!("{name} as shown"),
            category: "Test".to_owned(),
        };
        let (pending, scanner) = PendingRegistrations::start();
        assert!(!pending.are_known() && pending.waiting().is_empty());
        assert!(!pending.wait_until_known(Duration::from_millis(1)));
        let before = pending.version();
        // ("Gone" is in no file after all.)
        scanner.tells(["first", "second", "Gone"].map(effect));
        assert_ne!(pending.version(), before);
        assert_eq!(pending.waiting().len(), 3);
        let (go_on, wait) = mpsc::channel::<()>();
        let (reads, reading) = mpsc::channel();
        let run = std::thread::spawn(move || {
            scanner.run(
                [("first", None), ("second", Some((reads, wait)))].map(|(name, gate)| {
                    let load = move || {
                        if let Some((reads, wait)) = gate {
                            reads.send(()).unwrap();
                            wait.recv().unwrap();
                        }
                    };
                    (vec![name.to_owned()], load)
                }),
            );
        });
        reading.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(pending.wait_until_known(Duration::ZERO));
        // One is read by now, the other is being read.
        assert_eq!(pending.waiting(), [effect("second")]);
        let before = pending.version();
        go_on.send(()).unwrap();
        run.join().unwrap();
        assert!(pending.waiting().is_empty());
        assert_ne!(pending.version(), before);
    }

    /// The app's are found without its resources, in time to read a plug-in
    /// the scan has not come to.
    #[test]
    fn the_apps_are_found_without_its_resources() {
        assert!(PendingRegistrations::published().is_none());
        let (pending, scanner) = PendingRegistrations::start();
        pending.publish();
        let read = Arc::new(AtomicUsize::new(0));
        let count = read.clone();
        let (go, wait) = mpsc::channel::<()>();
        let first: Box<dyn FnOnce() + Send> = Box::new(move || wait.recv().unwrap());
        let second = move || {
            count.fetch_add(1, Ordering::Relaxed);
        };
        let scan = std::thread::spawn(move || {
            scanner.run([
                (vec!["first".into()], first),
                (vec!["second".into()], Box::new(second)),
            ]);
        });
        PendingRegistrations::published().unwrap().resolve("second");
        assert_eq!(read.load(Ordering::Relaxed), 1);
        go.send(()).unwrap();
        scan.join().unwrap();
    }

    #[test]
    fn requested_names_share_one_job_and_skip_unrelated_work() {
        let (pending, scanner) = PendingRegistrations::start();
        let (started, blocked) = mpsc::channel();
        let (resume, wait) = mpsc::channel();
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let worker = std::thread::spawn(move || {
            let slow: Box<dyn FnOnce() + Send> = Box::new(move || {
                started.send(()).unwrap();
                wait.recv_timeout(Duration::from_secs(5)).unwrap();
            });
            scanner.run([
                (vec!["unrelated".into()], slow),
                (
                    vec!["first".into(), "second".into()],
                    Box::new(move || {
                        count.fetch_add(1, Ordering::Relaxed);
                    }),
                ),
            ]);
        });
        blocked.recv().unwrap();
        pending.resolve("missing");
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        pending.resolve("second");
        pending.resolve("first");
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        resume.send(()).unwrap();
        worker.join().unwrap();
        pending.resolve("second");
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }

    /// While the others are held back, what the open project uses is read
    /// (asked for before the scanner knew any name, too), and is told that
    /// somebody waits for it. Then the rest, on two threads.
    #[test]
    fn what_a_project_uses_comes_first_and_is_never_held_back() {
        use std::sync::atomic::AtomicBool;

        let (pending, scanner) = PendingRegistrations::start();
        pending.first(["c", "unknown", "b"].map(String::from));
        let busy = Arc::new(AtomicBool::new(true));
        let (ran, runs) = mpsc::channel();
        let held = busy.clone();
        let worker = std::thread::spawn(move || {
            let entries = ["cached", "a", "b", "c", "d"].map(|name| {
                let ran = ran.clone();
                (vec![name.to_owned()], move |wanted| {
                    ran.send((name, wanted)).unwrap();
                })
            });
            // The first place is not worth holding back.
            scanner.run_paced(
                entries,
                2,
                || 2,
                move |at| at > 0 && held.load(Ordering::Relaxed),
            );
        });
        let next = || runs.recv_timeout(Duration::from_secs(5)).unwrap();
        let mut early = [next(), next(), next()];
        early.sort_unstable();
        assert_eq!(early, [("b", true), ("c", true), ("cached", false)]);
        pending.first(["d".to_owned()]);
        assert_eq!(next(), ("d", true));
        let quiet = runs.recv_timeout(Duration::from_millis(300));
        assert!(quiet.is_err(), "{quiet:?} while the user is busy");
        busy.store(false, Ordering::Relaxed);
        assert_eq!(next(), ("a", false));
        worker.join().unwrap();
        assert!(runs.recv().is_err(), "each once");
    }

    /// One that waits for the user takes no place from the others: "asks" ends only once "next"
    /// has run, which needs a second thread.
    #[test]
    fn more_threads_run_while_one_waits() {
        let (_, scanner) = PendingRegistrations::start();
        let (waiting, answered) = (AtomicUsize::new(0), std::sync::Barrier::new(2));
        let state = Arc::new((waiting, answered));
        let (asks, next, workers) = (state.clone(), state.clone(), state.clone());
        type Job = Box<dyn FnOnce(bool) + Send>;
        let entries: Vec<(Vec<String>, Job)> = vec![
            (
                vec!["asks".into()],
                Box::new(move |_| {
                    asks.0.store(1, Ordering::Relaxed);
                    asks.1.wait();
                    asks.0.store(0, Ordering::Relaxed);
                }),
            ),
            (
                vec!["next".into()],
                Box::new(move |_| {
                    assert_eq!(next.0.load(Ordering::Relaxed), 1, "one at a time before");
                    next.1.wait();
                }),
            ),
        ];
        let workers = move || 1 + workers.0.load(Ordering::Relaxed);
        scanner.run_paced(entries, 2, workers, |_| false);
    }

    /// Who waits for all goes on once the scanner says that the rest takes long for nothing;
    /// without that at the end.
    #[test]
    fn what_takes_long_is_not_waited_for() {
        for says in [true, false] {
            let (pending, scanner) = PendingRegistrations::start();
            let settles = scanner.settles();
            let (go_on, waits) = mpsc::channel::<()>();
            let scan = std::thread::spawn(move || {
                let long = move || {
                    if says {
                        settles();
                    }
                    let _ = waits.recv_timeout(Duration::from_secs(5));
                };
                scanner.run([(vec!["long".to_owned()], long)]);
            });
            let (settled, is_settled) = mpsc::channel();
            std::thread::spawn(move || {
                pending.settled();
                settled.send(()).unwrap();
            });
            let early = is_settled.recv_timeout(Duration::from_millis(match says {
                true => 5000,
                false => 200,
            }));
            assert_eq!(early.is_ok(), says);
            go_on.send(()).unwrap();
            scan.join().unwrap();
            assert!(says || is_settled.recv_timeout(Duration::from_secs(5)).is_ok());
        }
    }

    #[test]
    fn failed_discovery_releases_readers() {
        let (pending, scanner) = PendingRegistrations::start();
        drop(scanner);
        pending.resolve("missing");
        pending.settled();
    }
}
