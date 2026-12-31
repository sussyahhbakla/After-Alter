//! Plug-ins that do not answer when they are read hold up nobody: not the others that are to be
//! read, nor who needs one of those, nor the next start. With one of BAE's own that sleeps for a
//! minute (`examples/sleeps.rs`); BAE stops it after half of that.

mod install;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bae_aex::catalog::{CacheFile, NotLoaded, Registered, register_installed};
use bae_app::{PendingRegistrations, Registering};
use bae_plugin::{AppEffectRegistries, Notices};
use install::{RUNNER, install_as};

/// How many plug-ins answer. (By their names they come after the two that do not.)
const AWAKE: usize = 6;
/// Longer than any of these takes, and much less than one that sleeps is waited for.
const SOON: Duration = Duration::from_secs(20);

/// BAE starts with what is in `folder`.
fn start(
    folder: &Path,
    registering: Registering,
) -> (AppEffectRegistries, std::thread::JoinHandle<Registered>) {
    let registries = AppEffectRegistries {
        definitions: Arc::new(bae_app::Registry::default()),
        effects: Arc::new(bae_app::Registry::default()),
    };
    let (to, folder) = (registries.clone(), folder.to_owned());
    let scan = std::thread::spawn(move || {
        register_installed(
            &to,
            &Notices::default(),
            Path::new(RUNNER),
            &CacheFile::new(folder.join("cache.json")),
            &[folder.join("Plug-ins")],
            registering,
            false,
        )
    });
    (registries, scan)
}

fn there(registries: &AppEffectRegistries) -> usize {
    registries.definitions.snapshot().iter().count()
}

#[test]
fn plug_ins_that_do_not_answer_hold_up_nobody() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("Plug-ins");
    for name in ["Asleep 1", "Asleep 2"] {
        install_as(&folder, "sleeps", name, &format!("BAE {name}"));
    }
    for n in 1..=AWAKE {
        let name = format!("Awake {n}");
        install_as(&folder, "takes_memory", &name, &format!("BAE {name}"));
    }

    // Who needs one of them has that one, and nothing else is read.
    let (pending, registering) = PendingRegistrations::start();
    let (registries, _reads_on_demand) = start(root.path(), registering.as_asked());
    let began = Instant::now();
    pending.resolve("BAE Awake 3");
    assert!(began.elapsed() < SOON, "{:?}", began.elapsed());
    println!("one of them is there after {:?}", began.elapsed());
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(there(&registries), 1);

    // All are read at the first start: both that sleep are in the way, then two more are read
    // at a time.
    let (_, registering) = PendingRegistrations::start();
    let began = Instant::now();
    let (registries, scan) = start(root.path(), registering);
    while there(&registries) < AWAKE {
        assert!(!scan.is_finished() && began.elapsed() < SOON);
        std::thread::sleep(Duration::from_millis(20));
    }
    println!("the others are there after {:?}", began.elapsed());
    let done = scan.join().unwrap();
    let took = began.elapsed();
    println!("all is over after {took:?}");
    // (Both at the same time.)
    assert!(took < Duration::from_secs(50), "{took:?}");
    assert_eq!((done.effects, done.problems.len()), (AWAKE, 2));
    for problem in &done.problems {
        assert_eq!(NotLoaded::of(problem), Some(NotLoaded::Silent), "{problem}");
    }

    // At the next start nobody waits for them, though they are tried again.
    let (pending, registering) = PendingRegistrations::start();
    let began = Instant::now();
    let (registries, scan) = start(root.path(), registering);
    pending.settled();
    println!("the next start: all others after {:?}", began.elapsed());
    assert!(began.elapsed() < SOON);
    assert_eq!(there(&registries), AWAKE);
    assert!(!scan.is_finished());
}
