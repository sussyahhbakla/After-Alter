//! After Effects' plug-ins on Linux: the runner is a program for Windows and runs in Wine. With
//! BAE's own test plug-ins, which `tools/linux/build_runner.sh --samples` builds; where they or
//! Wine are missing these tests say so and do nothing.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bae_aex_host::ipc::{Depth, Frame, FrameTime, LayerInfo, LayerKind, Rect, Runner, RunnerError};
use bae_aex_host::params::ParamValue;
use bae_aex_host::testing::{InWine, crashing_library, effect_pipl_windows, hanging_library};
use bae_model::{PrimPath, Value};
use bae_plugin::{AppEffectRegistries, Notices};
use bae_render::effect::registry_id;
use bae_render::{EffectParams, IRect, RenderEffect, testing};

/// Letters of other languages, and what a shell, Windows or a list of files would trip over.
const ODD: &str = "Größe 效果 & Co's {1}, a: b;c";

const NOW: FrameTime = FrameTime {
    time: 0,
    step: 1,
    scale: 25,
};

fn frame(width: u32, height: u32) -> Frame {
    let output = Rect::sized(width, height);
    Frame {
        width,
        height,
        origin: [0; 2],
        depth: Depth::Eight,
        scale: 1.0,
        output,
        asked: None,
        layer: LayerInfo {
            start: 0.0,
            in_point: 0.0,
            out_point: 10.0,
            stretch: 1.0,
            draft: false,
            pixel_aspect: 1.0,
            duration: 10.0,
            adjustment: false,
            three_d: false,
            solid: false,
            bounds: [0.0, 0.0, width.into(), height.into()],
            comp_background: [0.0; 3],
            to_world: None,
            kind: LayerKind::default(),
            id: 1,
        },
        linear: false,
    }
}

/// The files of shared memory `process` maps: device and number of each.
fn mapped(process: u32) -> Vec<String> {
    let maps = std::fs::read_to_string(format!("/proc/{process}/maps")).unwrap();
    let shared = maps.lines().filter(|line| line.contains("/dev/shm/bae-"));
    let file = |line: &str| {
        // (Where it is, what may be done with it, from where in the file.)
        let mut parts = line.split_whitespace().skip(3);
        format!("{} {}", parts.next().unwrap(), parts.next().unwrap())
    };
    shared.map(file).collect()
}

/// What BAE writes the plug-in reads, and the other way round, without a copy between them: both
/// map the same file, which has no name any more and never was on a disk.
#[test]
fn a_frame_lies_in_one_memory_for_both() {
    let Some(wine) = InWine::find() else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let plugin = folder.path().join("TakesMemory.aex");
    wine.install("takes_memory", &plugin);
    let mut runner = Runner::start_for(&wine.runner, &plugin).unwrap();
    let info = runner.load(&plugin, 0).unwrap();
    assert_eq!(info.match_name, "BAE Takes Memory");

    let frame = frame(1920, 1080);
    // (The third is in new memory: it is larger.)
    for (seed, frame) in [(3, frame), (5, frame), (7, self::frame(2560, 1440))] {
        let input: Vec<u8> = (0..frame.input_len())
            .map(|i| (i * seed / 7) as u8)
            .collect();
        let (values, comp, context) = (&[ParamValue::Int(0)], <_>::default(), <_>::default());
        let out = runner.render(1, NOW, values, frame, &input, &[], &comp, &context);
        assert!(out.unwrap() == input, "the picture is another one");
        let ours = mapped(std::process::id());
        let its = mapped(runner.pid());
        assert_eq!(its.len(), 1, "{its:?}");
        assert!(ours.contains(&its[0]), "{its:?} is none of {ours:?}");
    }
}

/// Reading a plug-in that crashes fails, in Windows' words for it; nothing else does.
#[test]
fn a_crash_is_the_plug_ins() {
    let Some(wine) = InWine::find() else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let plugin = folder.path().join("Falls Over.aex");
    let pipl = effect_pipl_windows("BAE Falls Over", "Falls Over", 1);
    std::fs::write(&plugin, crashing_library("EffectMain", &pipl)).unwrap();
    let mut runner = Runner::start_for(&wine.runner, &plugin).unwrap();
    let process = PathBuf::from(format!("/proc/{}", runner.pid()));
    let why = runner.describe(&plugin).unwrap_err();
    let RunnerError::Crashed(why) = why else {
        panic!("{why}");
    };
    assert_eq!(why, "the plug-in crashed (access violation, 0xC0000005)");
    assert!(!process.exists());
}

/// What a runner in Wine takes is seen as of any other program: a plug-in that takes ever more
/// memory is stopped before the whole computer stands still.
#[test]
fn a_plug_in_that_takes_ever_more_memory_is_stopped() {
    use bae_platform::process::{cpu_time, memory};
    const MOST: u64 = 600 << 20;
    let Some(wine) = InWine::find() else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let plugin = folder.path().join("TakesMemory.aex");
    wine.install("takes_memory", &plugin);
    let mut runner = Runner::start_for(&wine.runner, &plugin).unwrap();
    runner.load(&plugin, 0).unwrap();
    assert!((1 << 20..MOST).contains(&runner.measure(memory).unwrap()));
    assert!(runner.measure(cpu_time).unwrap() > Duration::ZERO);
    bae_aex_host::memory::limit_to(MOST);
    let frame = frame(64, 32);
    let (input, without_end) = (vec![0; frame.input_len()], ParamValue::Int(1 << 19));
    let (comp, context) = (<_>::default(), <_>::default());
    let out = runner.render(1, NOW, &[without_end], frame, &input, &[], &comp, &context);
    let why = out.unwrap_err();
    let RunnerError::TooMuchMemory(took) = why else {
        panic!("{why}");
    };
    assert!((MOST..4 * MOST).contains(&took), "{took}");
    assert!(!runner.alive());
}

/// One effect of `folder` in BAE.
fn registered(folder: &Path, runner: &Path) -> (AppEffectRegistries, Vec<String>) {
    let registries = AppEffectRegistries {
        definitions: Arc::new(bae_app::Registry::default()),
        effects: Arc::new(bae_app::Registry::default()),
    };
    let done = bae_aex::catalog::register_installed(
        &registries,
        &Notices::default(),
        runner,
        &bae_aex::catalog::CacheFile::new(folder.join("cache.json")),
        &[folder.to_owned()],
        bae_app::PendingRegistrations::start().1,
        false,
    );
    (registries, done.problems)
}

/// A plug-in in a folder with any name is an effect of BAE's and draws.
#[test]
fn a_plug_in_is_an_effect() {
    let Some(wine) = InWine::find() else {
        return;
    };
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    wine.install(
        "takes_memory",
        &folder.path().join(ODD).join("Größe 效果's.AEX"),
    );
    let (registries, problems) = registered(folder.path(), &wine.runner);
    assert!(problems.is_empty(), "{problems:?}");
    let id = registry_id("BAE Takes Memory");
    let megabytes = registries.definitions.get(&id).unwrap().params[0].id;
    let instance = RenderEffect {
        path: PrimPath::new("/comp/layers/solid/effects/memory").unwrap(),
        effect: "BAE Takes Memory".into(),
        enabled: true,
        params: vec![(megabytes, Value::Int(1))],
    };
    let rect = IRect::new(0, 0, 64, 32);
    let pixels: Vec<[f32; 4]> = (0..64 * 32)
        .map(|i| [(i % 64) as f32 / 64.0, 0.4, 0.6, 1.0])
        .collect();
    let input = testing::upload(&gpu, rect, 1.0, &pixels).unwrap();
    let effect = registries.effects.get(&id).unwrap();
    let params = EffectParams::new(&instance);
    let out = testing::render_effect(&gpu, &*effect, &params, &input, rect).unwrap();
    let out = testing::read_pixels(&gpu, &out).unwrap();
    assert_eq!(bae_render::effect::take_effect_failures().len(), 0);
    for (out, pixel) in out.iter().zip(&pixels) {
        let far = out.iter().zip(pixel).any(|(a, b)| (a - b).abs() > 3e-3);
        assert!(!far, "{out:?} is not {pixel:?}");
    }
}

/// A runner that has nothing to do for a while is still there: it has ten seconds only once BAE
/// is gone.
#[test]
fn a_runner_stays_as_long_as_bae() {
    let Some(wine) = InWine::find() else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let plugin = folder.path().join("TakesMemory.aex");
    wine.install("takes_memory", &plugin);
    let mut runner = Runner::start_for(&wine.runner, &plugin).unwrap();
    runner.load(&plugin, 0).unwrap();
    std::thread::sleep(Duration::from_secs(12));
    assert_eq!(
        runner.load(&plugin, 0).unwrap().match_name,
        "BAE Takes Memory"
    );
    // Asked to, it ends at once.
    let process = PathBuf::from(format!("/proc/{}", runner.pid()));
    let asked = Instant::now();
    drop(runner);
    while process.exists() {
        assert!(asked.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Set in the BAE that [`a_runner_ends_with_bae`] ends: the plug-in it reads.
const READS: &str = "BAE_TEST_READS";

/// Whether BAE closes it, crashes or is killed: a runner does not stay behind, also while its
/// plug-in does something for ever.
#[test]
fn a_runner_ends_with_bae() {
    let Some(wine) = InWine::find() else {
        return;
    };
    if let Some(plugin) = std::env::var_os(READS) {
        let mut runner = Runner::start_for(&wine.runner, Path::new(&plugin)).unwrap();
        println!("\nrunner {}", runner.pid());
        let _ = runner.describe(Path::new(&plugin));
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let plugin = folder.path().join("Hangs.aex");
    let pipl = effect_pipl_windows("BAE Hangs", "Hangs", 1);
    std::fs::write(&plugin, hanging_library("EffectMain", &pipl)).unwrap();
    let mut bae = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "a_runner_ends_with_bae", "--nocapture"])
        .env(READS, &plugin)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let said = std::io::BufReader::new(bae.stdout.take().unwrap());
    let mut said = std::io::BufRead::lines(said).map_while(Result::ok);
    let runner = said.find_map(|line| {
        let process = line.strip_prefix("runner ")?.to_owned();
        Some(PathBuf::from("/proc").join(process))
    });
    let runner = runner.unwrap();
    // It is in the plug-in by then.
    std::thread::sleep(Duration::from_secs(3));
    assert!(runner.exists());
    bae.kill().unwrap();
    bae.wait().unwrap();
    let killed = Instant::now();
    while runner.exists() {
        // (It has ten seconds to set the plug-in down, which it cannot.)
        assert!(
            killed.elapsed() < Duration::from_secs(20),
            "it is still there"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}
