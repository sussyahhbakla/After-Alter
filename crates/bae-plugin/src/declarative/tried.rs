//! Effects somebody else wrote, drawn for the first time.

use super::*;
use crate::native::Notices;
use crate::{MemorySource, PluginSettings};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const ID: &str = "com.example.work";
const TOML: &str = r#"schema_version = 1
[plugin]
id = "com.example.work"
version = "1.0.0"
api = "1.0"
name = "Work"
[[effect]]
id = "work"
name = "Hard Work"
implementation = "wgsl"
style = "compute"
shader = "work.wgsl"
[[effect.param]]
id = 1
key = "n"
type = "int"
name = "Rounds"
default = 2
range = [1, 200]
[[effect.pass]]
entry = "work"
reads = ["input"]
writes = "output"
"#;
const COUNTS: &str = "for (var i = 0; i < params.n; i++)";

fn shader(header: &str) -> String {
    format!(
        "@compute @workgroup_size(8, 8)
fn work(@builtin(global_invocation_id) id: vec3<u32>) {{
    let p = bae_target_pixel(id);
    if (!bae_in_target(p)) {{ return; }}
    var x = bae_load_input(p);
    {header} {{ x = fract(sin(x + vec4<f32>(f32(p.y))) * 437.5); if (x.x > 2.0) {{ break; }} }}
    bae_store(p, vec4<f32>(x.rgb, 1.0));
}}"
    )
}

/// What the user has, and an effect that is new there.
struct New {
    _folder: tempfile::TempDir,
    settings: bae_platform::settings::SettingsFile<PluginSettings>,
    notices: Notices,
    trials: Trials,
}

impl New {
    fn nothing() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let settings = PluginSettings::file(folder.path());
        let notices = Notices::default();
        let mut trials = Trials::new(settings.clone(), notices.clone());
        // (The machines the tests run on have no card.)
        trials.limits.software = true;
        Self {
            _folder: folder,
            trials,
            settings,
            notices,
        }
    }

    fn effect(self, shader: &str) -> (Arc<DeclarativeEffect>, Self) {
        let trials = Arc::new(self.trials);
        let effect = effect(shader, Some(&trials));
        let limits = trials.limits;
        let mut trials = Trials::new(self.settings.clone(), self.notices.clone());
        trials.limits = limits;
        (effect, Self { trials, ..self })
    }

    fn tried(&self) -> Vec<Outcome> {
        let tried = self.settings.load().value.tried;
        tried.values().filter_map(|t| Outcome::of(t)).collect()
    }
}

fn effect(shader: &str, trials: Option<&Arc<Trials>>) -> Arc<DeclarativeEffect> {
    let source = MemorySource::new("test");
    let source = source.with_file("bae-plugin.toml", TOML);
    let package = Package::load(&source.with_file("work.wgsl", shader)).unwrap();
    DeclarativeEffect::from_package_tried(&package, trials).remove(0)
}

/// A frame that is submitted in parts, as the renderer's is.
struct InParts<'a> {
    gpu: &'a GpuContext,
    encoder: wgpu::CommandEncoder,
    parts: usize,
}

impl InParts<'_> {
    fn submit(&mut self) {
        let next = self
            .gpu
            .device()
            .create_command_encoder(&Default::default());
        self.gpu.flush_writes();
        let part = std::mem::replace(&mut self.encoder, next);
        self.gpu.queue().submit([part.finish()]);
        self.parts += 1;
    }
}

impl Work for InParts<'_> {
    fn encoder(&mut self) -> &mut wgpu::CommandEncoder {
        &mut self.encoder
    }
    fn has_parts(&self) -> bool {
        true
    }
    fn flush_part(&mut self, _pace: &bae_gpu::Pace) -> Result<(), RenderError> {
        self.submit();
        Ok(())
    }
}

/// Draws it over 256 × 256 pixels: the picture, and in how many parts.
fn draw(gpu: &GpuContext, effect: &DeclarativeEffect) -> Result<(Vec<u8>, usize), RenderError> {
    let input = speckled(gpu, FORMAT).unwrap();
    let rect = input.rect;
    let program = effect.program(gpu, None, FORMAT)?;
    let values = effect.given(false, 256.0);
    let running = effect.running(&program, &values);
    let output = create_image(gpu, rect, 1.0, FORMAT)?;
    let mut work = InParts {
        gpu,
        encoder: gpu.device().create_command_encoder(&Default::default()),
        parts: 0,
    };
    let frame = FrameInfo::for_a_trial(rect);
    effect.encode(
        gpu,
        &mut work,
        &program,
        &running,
        &values,
        &frame,
        &input,
        &output,
        &[],
    )?;
    work.submit();
    let picture = transfer::read_texture(gpu, &output.texture).unwrap();
    let bytes = (0..256 * 256).flat_map(|i| picture.pixel(i % 256, i / 256).to_vec());
    Ok((bytes.collect(), work.parts))
}

#[test]
fn what_it_takes_is_written_down_and_not_asked_again() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let (work, new) = New::nothing().effect(&shader(COUNTS));
    work.prewarm(&gpu, FORMAT).unwrap();
    let [Outcome::Takes { usual, most }] = new.tried()[..] else {
        panic!("{:?}", new.tried());
    };
    assert!(
        usual > 0.0 && most >= usual && most < 7600.0,
        "{usual} {most}"
    );
    assert!(new.notices.take().is_empty());

    // The next start.
    let written = Outcome::Takes {
        usual: 3.0,
        most: 7.0,
    };
    let key = work.key(&gpu);
    new.trials.write(&key, written);
    let (work, new) = new.effect(&shader(COUNTS));
    let program = work.program(&gpu, None, FORMAT).unwrap();
    assert_eq!(program.most.get(), Some(&7.0));
    assert_eq!(new.tried(), [written]);
}

/// Where the processor draws no card can hang, and what is slow there is no fault of the effect.
#[test]
fn without_a_graphics_card_nothing_is_too_slow() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let mut new = New::nothing();
    new.trials.limits.slowest = 1e-6;
    new.trials.limits.software = false;
    let (work, new) = new.effect(&shader(COUNTS));
    let done = work.prewarm(&gpu, FORMAT);
    if gpu.is_software() {
        done.unwrap();
        assert!(new.tried().is_empty() && new.notices.take().is_empty());
    } else {
        assert!(done.is_err());
    }
}

/// A card that is busy with something else when an effect is tried does not make it a slow one.
#[test]
fn what_seems_slow_is_timed_again() {
    let tried = |times: &[f64]| {
        let mut drawn = 0;
        let least = least(|| {
            drawn += 1;
            times.get(drawn - 1).copied()
        });
        (least, drawn)
    };
    assert_eq!(tried(&[12.0]), (Some(12.0), 1));
    assert_eq!(tried(&[90_000.0, 120_000.0, 12.0]), (Some(12.0), 3));
    let slow = [90_000.0, 80_000.0, 85_000.0, 81_000.0, 82_000.0, 1.0];
    assert_eq!(tried(&slow), (Some(80_000.0), 5));
    // What keeps the card for so long by itself is not drawn once more.
    let mut drawn = 0;
    let said = least(|| {
        drawn += 1;
        std::thread::sleep(LONGEST_AGAIN + std::time::Duration::from_millis(20));
        Some(1e9)
    });
    assert_eq!((said, drawn), (Some(1e9), 1));
}

#[test]
fn one_that_is_too_slow_is_not_drawn_and_its_plug_in_is_switched_off() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let mut new = New::nothing();
    new.trials.limits.slowest = 1e-6;
    let (work, new) = new.effect(&shader(COUNTS));
    for _ in 0..2 {
        let error = work.prewarm(&gpu, FORMAT).unwrap_err();
        assert!(matches!(error, RenderError::Pipeline(_)), "{error}");
    }
    assert_eq!(new.tried(), [Outcome::TooSlow]);
    assert!(new.settings.load().value.disabled.contains(ID));
    let notices = new.notices.take();
    assert_eq!(notices[0].kind, crate::NoticeKind::TooSlow);
    assert_eq!(
        (notices[0].plugin.as_str(), notices[0].detail.as_str()),
        (ID, "Hard Work")
    );

    // It began and BAE ended: nobody tries that again.
    new.trials.write(&work.key(&gpu), Outcome::Trying);
    let (work, new) = new.effect(&shader(COUNTS));
    assert!(work.prewarm(&gpu, FORMAT).is_err());
    // Unless the user wants it: with other limits it is fast enough.
    PluginSettings::enable(&new.settings, ID, true).unwrap();
    assert!(new.tried().is_empty());
}

#[test]
fn what_takes_long_is_drawn_in_parts_and_looks_the_same() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let (whole, parts) = draw(&gpu, &effect(&shader(COUNTS), None)).unwrap();
    assert_eq!(parts, 1);
    let mut new = New::nothing();
    new.trials.limits.part = 1.0;
    let (work, new) = new.effect(&shader(COUNTS));
    let (picture, parts) = draw(&gpu, &work).unwrap();
    assert!(parts >= 32, "{parts}");
    assert!(picture == whole, "the parts are not where they belong");

    // Even a part would take too long.
    let mut new = new;
    (new.trials.limits.part, new.trials.limits.longest) = (1.0, 1.0);
    let (work, _new) = new.effect(&shader(COUNTS));
    let Err(RenderError::Other(why)) = draw(&gpu, &work) else {
        panic!("it was drawn");
    };
    assert!(why.contains("too long"));
}

#[test]
fn one_that_may_never_end_is_not_even_tried() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    // (As somebody puts it into the folder by hand: the market does not install it.)
    let (work, new) = New::nothing().effect(&shader("while (x.y < 9.0)"));
    let error = work.prewarm(&gpu, FORMAT).unwrap_err().to_string();
    assert!(error.contains("work.wgsl:6:5"), "{error}");
    assert!(new.tried().is_empty());
}

/// `cargo test -p bae-plugin --release --lib -- --ignored --nocapture ours_are`: what the effects we
/// list take on this card, how long it takes to find out, and that none is drawn in parts for it.
#[test]
#[ignore = "measures"]
fn ours_are_fast_enough_to_be_drawn_whole() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let market = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/market");
    let new = New::nothing();
    let trials = Arc::new(new.trials);
    let mut slow = Vec::new();
    for entry in std::fs::read_dir(market).unwrap() {
        let source = crate::DirSource::new(entry.unwrap().path());
        let package = Package::load(&source).unwrap();
        for effect in DeclarativeEffect::from_package_tried(&package, Some(&trials)) {
            let plain = DeclarativeEffect::from_package(&package);
            let plain = plain
                .iter()
                .find(|e| e.def.match_name == effect.def.match_name);
            let began = std::time::Instant::now();
            plain.unwrap().prewarm(&gpu, FORMAT).unwrap();
            let compiled = began.elapsed();
            let began = std::time::Instant::now();
            effect.prewarm(&gpu, FORMAT).unwrap();
            let tried = began.elapsed().saturating_sub(compiled);
            let Some(Outcome::Takes { usual, most }) = trials.outcome(&effect.key(&gpu)) else {
                panic!("{}", effect.def.match_name);
            };
            println!(
                "{:32} {usual:7.2} ns, at most {most:7.2}; tried in {tried:.1?}",
                effect.def.match_name
            );
            // (Of a 4K picture.)
            if most * 3840.0 * 2160.0 > trials.limits.part {
                slow.push(effect.def.match_name.clone());
            }
        }
    }
    println!("in parts at 4K, with every slider at its end: {slow:?}");
}
