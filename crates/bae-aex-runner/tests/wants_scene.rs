//! A plug-in that wants the comp's camera is started ahead of its first frame, and not given one
//! without a comp: Element 3D asked something then in a window nobody saw, and waited for the
//! answer (#3175). With one of BAE's own (`examples/wants_scene.rs`).

mod install;

use std::sync::Arc;
use std::time::{Duration, Instant};

use bae_aex::catalog::{CacheFile, register_installed};
use bae_plugin::{AppEffectRegistries, Notices};

#[test]
fn a_plug_in_that_wants_a_scene_gets_no_frame_without_one() {
    let folder = tempfile::tempdir().unwrap();
    let log = folder.path().join("log.txt");
    // SAFETY: the only test here.
    unsafe { std::env::set_var("BAE_TEST_SCENE", &log) };
    let plugins = folder.path().join("Plug-ins");
    install::install_as(&plugins, "wants_scene", "Wants Scene", "BAE Wants Scene");
    let registries = AppEffectRegistries {
        definitions: Arc::new(bae_app::Registry::default()),
        effects: Arc::new(bae_app::Registry::default()),
    };
    let done = register_installed(
        &registries,
        &Notices::default(),
        install::RUNNER.as_ref(),
        &CacheFile::new(folder.path().join("cache.json")),
        &[plugins],
        bae_app::PendingRegistrations::start().1,
        false,
    );
    assert_eq!(done.effects, 1, "{:?}", done.problems);
    let said = || std::fs::read_to_string(&log).unwrap_or_default();
    // (To be read.)
    assert_eq!(said(), "starts\n");

    let id = bae_render::effect::registry_id("BAE Wants Scene");
    let effect = registries.effects.get(&id).unwrap();
    effect.prepare();
    let began = Instant::now();
    while said() == "starts\n" {
        assert!(began.elapsed() < Duration::from_secs(20), "it is started");
        std::thread::sleep(Duration::from_millis(20));
    }
    println!("started after {:?}", began.elapsed());
    // (A frame would come right after that.)
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(said(), "starts\nstarts\n");
}
