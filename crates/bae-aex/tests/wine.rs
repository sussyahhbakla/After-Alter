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
use bae_render::{EffectParams, GpuImage, IRect, RenderEffect, testing};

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

/// The viewer, the playback and the thumbnails draw at the same time, with one runner: a frame is
/// read from its memory before the next one is written there, or gets larger memory in its place.
#[test]
fn every_frame_is_read_before_the_next_one_is_drawn() {
    let Some(wine) = InWine::find() else {
        return;
    };
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    wine.install("takes_memory", &folder.path().join("TakesMemory.aex"));
    let (registries, problems) = registered(folder.path(), &wine.runner);
    assert!(problems.is_empty(), "{problems:?}");
    let id = registry_id("BAE Takes Memory");
    let megabytes = registries.definitions.get(&id).unwrap().params[0].id;
    let effect = registries.effects.get(&id).unwrap();
    let instance = RenderEffect {
        path: PrimPath::new("/comp/layers/solid/effects/memory").unwrap(),
        effect: "BAE Takes Memory".into(),
        enabled: true,
        params: vec![(megabytes, Value::Int(1))],
    };
    let square = |size: i32| IRect::new(0, 0, size, size);
    let grey = |size: i32, grey: f32| {
        let pixels = vec![[grey, grey, grey, 1.0]; (size * size) as usize];
        testing::upload(&gpu, square(size), 1.0, &pixels).unwrap()
    };
    let check = |drawn: &GpuImage, grey: f32| {
        let drawn = testing::read_pixels(&gpu, drawn).unwrap();
        let other = drawn.iter().find(|pixel| (pixel[0] - grey).abs() > 3e-3);
        assert_eq!(other, None, "in a frame of {grey}");
    };

    // Another frame is drawn while what this one is made of is not on its way to the graphics
    // card yet.
    let drawn = testing::with_encode_context(&gpu, |ctx| {
        let params = EffectParams::new(&instance);
        let first = effect.render(ctx, &params, &grey(64, 0.25), square(64))?;
        let second = grey(64, 0.75);
        let second = testing::render_effect(&gpu, &*effect, &params, &second, square(64))?;
        Ok([first, second])
    });
    let [first, second] = drawn.unwrap();
    check(&first, 0.25);
    check(&second, 0.75);

    // Three at once, each larger than those before.
    std::thread::scope(|threads| {
        for shade in [0.2, 0.5, 0.8] {
            let (gpu, effect, instance) = (&gpu, &effect, &instance);
            let (square, grey, check) = (&square, &grey, &check);
            threads.spawn(move || {
                let params = EffectParams::new(instance);
                for size in (32..=640).step_by(32) {
                    let input = grey(size, shade);
                    let drawn =
                        testing::render_effect(gpu, &**effect, &params, &input, square(size));
                    check(&drawn.unwrap(), shade);
                }
            });
        }
    });
    assert_eq!(bae_render::effect::take_effect_failures().len(), 0);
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
    // Asked to, it ends by itself. (After two seconds BAE would end it.)
    let asked = Instant::now();
    drop(runner);
    assert!(asked.elapsed() < Duration::from_secs(2));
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
