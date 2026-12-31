//! The RAM preview of what is not on screen, the comp at another resolution
//! and other comps: there again when it is shown again (AE 26.2), never out
//! of date, and the first to go when memory is short.

use crate::display_color::testing::stay_as_in;
use crate::playback::PlaybackPreview;
use bae_gpu::viewport::ViewportTextureRegistry;
use bae_model::{FrameRate, PrimPath, TimeRange, Value};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const FRAMES: i64 = 12;
const RATE: FrameRate = FrameRate::FPS_30;
const W: u32 = 64;
const H: u32 = 32;
/// A frame at Full.
const BYTES: u64 = W as u64 * H as u64 * 4;

/// A comp and the resolution (1: Full, 2: Half) it is shown at.
type View<'a> = (&'a PrimPath, u32);

struct Viewer {
    h: super::Harness,
    gpu: Arc<bae_gpu::GpuContext>,
    registry: Arc<ViewportTextureRegistry>,
    worker: PlaybackPreview,
    /// The display colors and the fonts seen. All viewers share them: another
    /// test that changes them makes every frame of this one be drawn again.
    colors: std::collections::HashSet<(u64, u64)>,
}

impl Viewer {
    fn new() -> Option<Self> {
        let gpu = bae_gpu::testing::shared_context()?;
        let mut h = super::Harness::new();
        let mut modules = bae_app::AppBuilder::new();
        modules.add_module(bae_effects::EffectsModule);
        modules
            .register_arc::<dyn bae_render::SourceProvider>(
                bae_text::TEXT_PROVIDER,
                bae_text::render::TextProvider::shared(),
            )
            .unwrap();
        let mut app = modules.build();
        bae_motion::effect::register_effect_commands(&mut h.reg, app.registry());
        h.resources
            .insert(crate::gpu_preview::PreviewEffects(app.registry()));
        h.resources
            .insert(crate::gpu_preview::PreviewSources(app.registry()));
        let registry = Arc::new(ViewportTextureRegistry::new());
        let worker = PlaybackPreview::new(gpu.clone(), registry.clone());
        worker.set_ram_budget(1 << 30);
        Some(Viewer {
            h,
            gpu,
            registry,
            worker,
            colors: Default::default(),
        })
    }

    /// Runs a command that makes something; its path.
    fn make(&mut self, id: &str, params: serde_json::Value) -> PrimPath {
        PrimPath::new(self.h.run(id, params)["path"].as_str().unwrap()).unwrap()
    }

    fn set(&mut self, path: &PrimPath, attr: &str, value: Value) {
        self.h.run(
            "attr.set",
            json!({"path": path, "attr": attr, "value": value}),
        );
    }

    /// A comp with a square that turns, another picture in every frame.
    fn comp(&mut self, name: &str, color: [f64; 4]) -> (PrimPath, PrimPath) {
        let duration = RATE.frame_to_time(FRAMES);
        let comp = self.make(
            "comp.create",
            json!({"name": name, "width": W, "height": H, "fps": 30, "duration": duration}),
        );
        let square = self.make(
            "layer.create",
            json!({"comp": comp, "kind": "solid", "color": color, "size": [20, 20]}),
        );
        self.h.run(
            "attr.set_expression",
            json!({"path": square, "attr": "transform:rotation", "source": "time * 200"}),
        );
        (comp, square)
    }

    fn poll(&mut self, (comp, step): View<'_>, frame: i64) -> bool {
        self.colors.insert((
            crate::display_color::current().0,
            bae_render::anim::font_revision(),
        ));
        for e in self.registry.snapshot() {
            if e.texture.is_some() {
                self.registry.set_display_handle(e.id, Some(e.id.raw()));
            }
        }
        let time = RATE.frame_to_time(frame);
        let shown = self.worker.poll(
            &self.h.stage,
            &self.h.resources,
            comp,
            time,
            RATE,
            TimeRange::new(time, RATE.frame_to_time(frame + 1)),
            false,
            0,
            [step; 2],
            false,
            &self.h.ctx,
        );
        shown.is_some_and(|(_, actual, _)| actual == time)
    }

    /// The first picture shown of a frame, whatever is still being done.
    fn picture(&mut self, view: View<'_>, frame: i64) -> Vec<u8> {
        let mut patience = super::Patience::new(self.worker.debug_state());
        while !self.poll(view, frame) {
            patience.check(self.worker.debug_state(), format_args!("frame {frame}"));
            std::thread::sleep(Duration::from_millis(1));
        }
        let texture = self.worker.shown_texture().unwrap().texture;
        let image = bae_gpu::transfer::read_texture(&self.gpu, &texture).unwrap();
        (0..image.height)
            .flat_map(|y| image.row(y).to_vec())
            .collect()
    }

    /// Shows `view` until the green bar is whole; how many frames had to be
    /// drawn for it.
    fn fill(&mut self, view: View<'_>) -> u64 {
        let before = self.worker.frames_rendered();
        let start = || crate::session::CachePass {
            first: 0,
            next: 0,
            step: 1,
            base: 0,
            frames: FRAMES,
        };
        let mut pass = start();
        let mut patience = super::Patience::new(String::new());
        loop {
            self.poll(view, 0);
            if let Some(report) = self.worker.fill_cache(&mut pass, RATE, 1) {
                if report.reason == crate::session::CacheEnd::Complete {
                    return self.worker.frames_rendered() - before;
                }
                pass = start();
            }
            patience.check(self.worker.debug_state(), format_args!("{}", pass.next));
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// A viewer that has seen nothing yet takes its place, and the other way
    /// round.
    fn swap(&mut self, other: &mut PlaybackPreview) {
        std::mem::swap(&mut self.worker, other);
    }

    /// Every one of `views` shows what a viewer that never saw another
    /// version of the project shows; how many frames each had to draw.
    fn check(&mut self, views: &[View<'_>], what: &str) -> Vec<u64> {
        let mut new = PlaybackPreview::new(self.gpu.clone(), self.registry.clone());
        new.set_ram_budget(1 << 30);
        let mut drawn = Vec::new();
        for &view in views {
            // The first look comes before anything had the time to be done.
            let some = [5, 0, FRAMES - 1];
            let before = self.worker.frames_rendered();
            let seen = some.map(|frame| self.picture(view, frame));
            self.fill(view);
            drawn.push(self.worker.frames_rendered() - before);
            self.swap(&mut new);
            let want = some.map(|frame| self.picture(view, frame));
            self.swap(&mut new);
            for ((frame, seen), want) in some.iter().zip(&seen).zip(&want) {
                assert!(seen == want, "{what}: frame {frame} of {view:?}");
            }
        }
        drawn
    }
}

/// Full, Half and Full again, another comp and back: every frame is still
/// there, none is drawn again.
#[test]
fn frames_of_other_resolutions_and_comps_are_still_there() {
    let Some(mut v) = Viewer::new() else {
        return;
    };
    let (a, _) = v.comp("A", [1., 0., 0., 1.]);
    let (b, _) = v.comp("B", [0., 1., 0., 1.]);
    let views = [(&a, 1), (&a, 2), (&b, 1), (&a, 3)];
    let pictures: Vec<_> = views
        .iter()
        .map(|&view| {
            v.fill(view);
            v.picture(view, 7)
        })
        .collect();
    let drawn = v.worker.frames_rendered();
    for _ in 0..3 {
        for (&view, picture) in views.iter().zip(&pictures) {
            v.poll(view, 7);
            if v.colors.len() == 1 {
                // At once: the green bar.
                assert_eq!(v.worker.cached_runs(), (FRAMES as usize, 1));
                assert_eq!(v.worker.kept_views().len(), views.len() - 1);
            }
            assert!(v.picture(view, 7) == *picture, "{view:?}");
        }
    }
    if v.colors.len() == 1 {
        assert_eq!(v.worker.frames_rendered(), drawn);
    }
    // Edit ▸ Purge: all of them.
    v.worker.purge();
    assert_eq!((v.worker.kept_views().len(), v.worker.ram_bytes()), (0, 0));
}

fn grey(file: &Path, grey: u8) {
    let out = std::fs::File::create(file).unwrap();
    let mut png = png::Encoder::new(out, 16, 16);
    png.set_color(png::ColorType::Rgb);
    let mut png = png.write_header().unwrap();
    png.write_image_data(&[grey; 16 * 16 * 3]).unwrap();
}

/// Every kind of edit reaches the frames of every resolution and comp: none
/// shows a picture from before it, and those it does not touch stay.
#[test]
fn an_edit_reaches_the_frames_that_are_not_on_screen() {
    let Some(mut v) = Viewer::new() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("grey.png");
    grey(&file, 60);
    let info = bae_media::MediaFormats::builtin()
        .find(&file)
        .and_then(|f| f.open(&file))
        .unwrap();
    let attrs: serde_json::Map<String, serde_json::Value> = info
        .info()
        .asset_attributes()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), serde_json::to_value(v).unwrap()))
        .collect();
    v.h.run(
        "item.import",
        json!({"files": [{"path": file.to_string_lossy(), "attrs": attrs}]}),
    );
    let assets = PrimPath::new(bae_motion::query::ASSETS_FOLDER).unwrap();
    let asset = v.h.stage.children(&assets)[0].clone();

    let (a, square) = v.comp("A", [0.8, 0.3, 0.2, 1.]);
    let (b, turning) = v.comp("B", [0.2, 0.8, 0.3, 1.]);
    for path in [&b, &turning] {
        v.set(path, "motion_blur", Value::Bool(true));
    }
    let (outer, _) = v.comp("Outer", [0.1, 0.1, 0.9, 1.]);
    v.h.run(
        "layer.create",
        json!({"comp": outer, "kind": "pre_comp", "source": a}),
    );
    let effect = v.h.run(
        "effect.apply",
        json!({"layers": [square], "match_name": "ADBE Exposure2"}),
    )["effects"][0]
        .clone();
    let effect = PrimPath::new(effect.as_str().unwrap()).unwrap();
    let footage = v.make(
        "layer.create",
        json!({"comp": a, "kind": "footage", "source": asset}),
    );
    v.set(&footage, "transform:position", Value::Vec3([8., 8., 0.]));

    let views = [(&a, 1), (&a, 2), (&outer, 1), (&b, 1), (&b, 2)];
    v.check(&views, "at first");
    // The frames each edit changes, in A, Outer and B.
    let at = |frame| Value::Time(RATE.frame_to_time(frame));
    type Edit<'a> = Box<dyn Fn(&mut Viewer) + 'a>;
    let run = |id: &'static str, params: serde_json::Value| -> Edit<'_> {
        Box::new(move |v| {
            v.h.run(id, params.clone());
        })
    };
    let set = |path: &PrimPath, attr: &'static str, value: Value| -> Edit<'_> {
        let path = path.clone();
        Box::new(move |v| v.set(&path, attr, value.clone()))
    };
    let opacity = |value| set(&square, "transform:opacity", Value::Float(value));
    let all = FRAMES as u64;
    let edits: Vec<(&str, Edit<'_>, [u64; 2])> = vec![
        ("a layer", opacity(40.), [all, 0]),
        (
            "undo",
            Box::new(|v| {
                let author = v.h.author.clone();
                assert!(v.h.stage.undo(&author).is_some());
            }),
            [all, 0],
        ),
        (
            "an effect",
            set(&effect, "param:0003", Value::Float(1.)),
            [all, 0],
        ),
        ("a cut", set(&footage, "out_point", at(4)), [all - 4, 0]),
        (
            "a new layer",
            run(
                "layer.create",
                json!({"comp": a, "kind": "solid", "color": [1, 1, 1, 1], "size": [9, 9]}),
            ),
            [all, 0],
        ),
        (
            "the footage file",
            Box::new(|v| {
                grey(&file, 200);
                // The viewers look at the files every few seconds.
                std::thread::sleep(Duration::from_millis(4100));
                v.poll((&b, 1), 0);
                std::thread::sleep(Duration::from_millis(300));
            }),
            [all, all],
        ),
        (
            "the color depth",
            run("project.set_settings", json!({"bit_depth": "16"})),
            [all, all],
        ),
        (
            "the working space",
            run(
                "project.set_settings",
                json!({"working_space": "ProPhoto RGB", "linearize": true}),
            ),
            [all, all],
        ),
        (
            "the frame size",
            run("comp.set_settings", json!({"comp": a, "width": 80})),
            [all, 0],
        ),
        (
            "the shutter",
            run(
                "comp.set_settings",
                json!({"comp": b, "shutter_angle": 300}),
            ),
            [0, all],
        ),
        (
            "a layer that goes",
            {
                let layers = [square.clone()];
                run("layer.delete", json!({"layers": layers}))
            },
            [all, 0],
        ),
    ];
    for (what, edit, [in_a, in_b]) in edits {
        let before = std::mem::take(&mut v.colors);
        edit(&mut v);
        let drawn = v.check(&views, what);
        eprintln!("{what}: {drawn:?} of {FRAMES} drawn again");
        // (What they changed under in the step before is drawn again in this one.)
        if before.union(&v.colors).count() == 1 {
            let most = [in_a, in_a, in_a, in_b, in_b];
            // (The frame on screen can be drawn twice, and once more for its copy in RAM.)
            let few = drawn.iter().zip(most).all(|(&n, most)| n <= most + 2);
            assert!(few, "{what}: {drawn:?} drawn again, {most:?} changed");
        }
    }
}

/// A font that is installed while a project is open: the texts that miss it are drawn with it, also
/// where they are not on screen, and what effects write and expressions measure. What has no text is not
/// drawn again.
#[test]
fn a_new_font_reaches_every_frame_with_text() {
    const FONT: &str = "BAEFixtureLetters-Regular";
    let Some(mut v) = Viewer::new() else {
        return;
    };
    bae_anim::set_source_bounds(bae_text::render::TextProvider::shared());
    let (a, square) = v.comp("A", [1., 0., 0., 1.]);
    let measured = "(thisComp.layer(1).sourceRectAtTime(0).width - 20) * 5";
    v.h.run(
        "attr.set_expression",
        json!({"path": square, "attr": "transform:opacity", "source": measured}),
    );
    v.make(
        "text.create",
        json!({
            "comp": a, "text": "AB", "position": [4., 28.], "font": FONT, "font_size": 24.,
        }),
    );
    let (b, _) = v.comp("B", [0., 1., 0., 1.]);
    let (c, square) = v.comp("C", [0., 0., 1., 1.]);
    let (d, matte) = v.comp("D", [1., 1., 1., 1.]);
    let below = v.make(
        "layer.create",
        json!({"comp": d, "kind": "solid", "color": [1., 1., 0., 1.], "size": [20, 20]}),
    );
    v.h.run(
        "layer.set_track_matte",
        json!({"layers": [below], "matte": "alpha", "source": matte}),
    );
    // (Its styles keep a picture of what is below them, with the matte's text.)
    let styled = v.make(
        "layer.create",
        json!({"comp": d, "kind": "solid", "color": [0., 0., 0., 1.], "size": [4, 4]}),
    );
    v.h.run(
        "layer.styles",
        json!({"layers": [styled], "operation": "add", "style": "dropShadow"}),
    );
    for layer in [square, matte] {
        let effect = v.h.run(
            "effect.apply",
            json!({"layers": [layer], "match_name": "ADBE Basic Text2"}),
        )["effects"][0]
            .clone();
        let effect = PrimPath::new(effect.as_str().unwrap()).unwrap();
        for (param, value) in [
            ("param:0101", Value::String("AB".into())),
            ("param:0102", Value::String(FONT.into())),
            ("param:0001", Value::Float(16.)),
            ("param:0002", Value::Vec2([10., 10.])),
        ] {
            v.set(&effect, param, value);
        }
    }
    let views = [(&a, 1), (&a, 2), (&c, 1), (&d, 1), (&b, 1)];
    v.check(&views, "at first");
    let mut texts = || [&a, &c, &d].map(|comp| v.picture((comp, 1), 5));
    let missing = texts();

    let font = include_bytes!("../../../bae-text/tests/fonts/lacking.ttc");
    bae_text::add_project_fonts([font.to_vec()]);
    let there = texts();
    for i in 0..3 {
        assert!(there[i] != missing[i], "{i} is still in another font");
    }
    v.colors.clear();
    let drawn = v.check(&views, "the font is there");
    if v.colors.len() == 1 {
        assert!(drawn[4] <= 2, "{drawn:?} drawn again");
    }
}

/// An edit that comes between the frame on screen and its copy in RAM leaves it on the GPU
/// alone. The cache is filled all the same: it waited for that one frame for ever.
#[test]
fn the_frame_on_screen_gets_into_ram_too() {
    let Some(mut v) = Viewer::new() else {
        return;
    };
    let (a, _) = v.comp("A", [1., 0., 0., 1.]);
    v.fill((&a, 1));
    v.picture((&a, 1), 0);
    v.worker.lose_from_ram(RATE.frame_to_time(0));
    let drawn = v.fill((&a, 1));
    if v.colors.len() == 1 {
        assert_eq!(drawn, 1);
    }
}

/// More edits than the project keeps a list of, and another project: nothing
/// old is shown.
#[test]
fn frames_from_before_what_is_not_known_any_more_go() {
    let Some(mut v) = Viewer::new() else {
        return;
    };
    let (a, square) = v.comp("A", [1., 0., 0., 1.]);
    let (b, _) = v.comp("B", [0., 1., 0., 1.]);
    let views = [(&a, 1), (&b, 1)];
    v.check(&views, "at first");
    for n in 0..200 {
        v.set(
            &square,
            "transform:opacity",
            Value::Float(f64::from(n % 90)),
        );
    }
    v.check(&views, "200 edits");
    // Another project with the same comps and layers in other colors.
    v.h.stage = bae_model::Stage::new();
    let again = [
        v.comp("A", [0., 0., 1., 1.]).0,
        v.comp("B", [1., 1., 0., 1.]).0,
    ];
    assert_eq!(again, [a.clone(), b.clone()]);
    v.check(&views, "another project");
}

/// With no room for all, those not on screen go, the least recently shown
/// first; the comp on screen keeps its own. All of them together stay
/// within the budget.
#[test]
fn what_is_not_on_screen_makes_room() {
    let Some(mut v) = Viewer::new() else {
        return;
    };
    let (a, _) = v.comp("A", [1., 0., 0., 1.]);
    let (b, _) = v.comp("B", [0., 1., 0., 1.]);
    let (c, _) = v.comp("C", [0., 0., 1., 1.]);
    let room = |frames: i64| frames as u64 * BYTES;
    v.worker.set_ram_budget(room(FRAMES * 2 + 5));
    for view in [(&a, 1), (&b, 1), (&c, 1)] {
        v.fill(view);
        assert!(v.worker.ram_bytes_of_all() <= room(FRAMES * 2 + 5));
    }
    if v.colors.len() > 1 {
        return;
    }
    let kept = |v: &Viewer| -> Vec<(PrimPath, usize)> {
        let views = v.worker.kept_views().into_iter();
        views.map(|(comp, _, frames)| (comp, frames)).collect()
    };
    assert_eq!(kept(&v), [(a.clone(), 5), (b.clone(), FRAMES as usize)]);
    // Back to A: the five are used, the rest takes C's place no more than it
    // must: B was shown before it.
    assert_eq!(v.fill((&a, 1)), FRAMES as u64 - 5);
    assert_eq!(kept(&v), [(b.clone(), 5), (c.clone(), FRAMES as usize)]);

    // The system needs memory: B's, C's, then what A has left of its own.
    let mut shrink = |frames: i64, kept_in_a: i64, others: usize| {
        v.worker.set_ram_budget(room(frames));
        let mut patience = super::Patience::new(0);
        v.poll((&a, 1), 0);
        while v.worker.ram_bytes_of_all() > room(frames) {
            patience.check(v.worker.ram_bytes_of_all(), "the smaller budget");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(v.worker.ram_bytes(), room(kept_in_a), "{frames} frames");
        assert_eq!(v.worker.kept_views().len(), others, "{frames} frames");
    };
    shrink(FRAMES + 3, FRAMES, 1);
    shrink(FRAMES, FRAMES, 0);
    shrink(4, 4, 0);
}

/// While the render queue shows its own picture the preview rests: it keeps
/// what it has, here and at another resolution, and goes with a smaller budget.
#[test]
fn a_preview_that_rests_keeps_its_frames_within_the_budget() {
    let Some(mut v) = Viewer::new() else {
        return;
    };
    let (a, _) = v.comp("A", [1., 0., 0., 1.]);
    v.fill((&a, 2));
    v.fill((&a, 1));
    let all = v.worker.ram_bytes_of_all();
    let rest = |v: &mut Viewer| {
        for _ in 0..20 {
            v.worker.rest(&v.h.resources);
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    rest(&mut v);
    assert!(!v.worker.asks());
    assert_eq!(v.worker.ram_bytes_of_all(), all);
    if v.colors.len() == 1 {
        assert_eq!([v.fill((&a, 1)), v.fill((&a, 2)), v.fill((&a, 1))], [0; 3]);
    }

    let half = v.worker.ram_bytes() / 2;
    v.worker.set_ram_budget(half);
    let mut patience = super::Patience::new(0);
    while v.worker.ram_bytes_of_all() > half {
        rest(&mut v);
        patience.check(v.worker.ram_bytes_of_all(), "the smaller budget");
    }
    assert_eq!(v.worker.ram_bytes(), half);
    assert!(v.worker.kept_views().is_empty());
}

/// Preview ▸ Resolution counts only while it plays. Between two previews the comp stands at
/// the viewer's: the frames of the first are there for the second, and the green bar says so.
#[test]
fn a_preview_at_a_resolution_of_its_own_is_there_when_it_plays_again() {
    let Some(mut v) = Viewer::new() else {
        return;
    };
    let (a, square) = v.comp("A", [1., 0., 0., 1.]);
    let session = v.h.session();
    let bar = |v: &mut Viewer| -> i64 {
        v.worker.publish_ranges(&session, RATE);
        let s = session.lock();
        let spans = s.cached_frames(&a, v.h.stage.revision());
        let frames = |t: &TimeRange| RATE.time_to_frame(t.end) - RATE.time_to_frame(t.start);
        spans.iter().map(frames).sum()
    };
    session.lock().preview.profiles[0].resolution = Some(4);
    v.fill((&a, 4));
    for _ in 0..3 {
        v.picture((&a, 1), 5);
        let whole = bar(&mut v);
        let drawn = v.fill((&a, 4));
        if v.colors.len() == 1 {
            assert_eq!((whole, drawn), (FRAMES, 0));
        }
    }
    // Chosen for the viewer: the bar is that resolution's.
    session.lock().preview.profiles[0].resolution = None;
    v.picture((&a, 1), 5);
    assert!(bar(&mut v) < FRAMES);
    // An edit meanwhile changes all of them.
    v.set(&square, "transform:opacity", Value::Float(40.));
    v.picture((&a, 1), 5);
    assert_eq!(v.fill((&a, 4)), FRAMES as u64);
}

/// BAE is behind another program that takes the memory: nobody asks for a frame, and what is
/// kept of other views goes all the same, then what is on screen.
#[test]
fn memory_goes_back_while_the_interface_rests() {
    let Some(mut v) = Viewer::new() else {
        return;
    };
    let _colors = stay_as_in(&v.h.stage);
    let (a, _) = v.comp("A", [1., 0., 0., 1.]);
    let (b, _) = v.comp("B", [0., 1., 0., 1.]);
    v.fill((&b, 1));
    v.fill((&a, 1));
    let all = v.worker.ram_bytes_of_all();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(v.worker.ram_bytes_of_all(), all, "there is enough");
    for frames in [FRAMES + 3, 4] {
        let most = frames as u64 * BYTES;
        v.worker.set_ram_budget(most);
        let mut patience = super::Patience::new(0);
        while v.worker.ram_bytes_of_all() > most {
            patience.check(v.worker.ram_bytes_of_all(), "the memory back");
            std::thread::sleep(Duration::from_millis(5));
        }
        let shown = v.worker.ram_bytes();
        assert_eq!(shown, most.min(FRAMES as u64 * BYTES), "{frames} frames");
    }
}

/// Who looks something up in another program and comes back after five seconds finds every
/// frame; after half a minute with little memory left, that program has got it.
#[test]
fn a_short_look_at_another_program_costs_no_frame() {
    let Some(mut v) = Viewer::new() else {
        return;
    };
    let _colors = stay_as_in(&v.h.stage);
    let (a, _) = v.comp("A", [1., 0., 0., 1.]);
    let (b, _) = v.comp("B", [0., 1., 0., 1.]);
    v.fill((&b, 1));
    v.fill((&a, 1));
    let all = v.worker.ram_bytes_of_all();
    let little = 2 << 30;
    v.worker.go_behind(Duration::from_secs(5), little);
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(v.worker.ram_bytes_of_all(), all);
    v.worker.go_behind(Duration::from_secs(30), little);
    let mut patience = super::Patience::new(0);
    while v.worker.ram_bytes_of_all() > 0 {
        patience.check(v.worker.ram_bytes_of_all(), "the memory back");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// What a look at the memory costs, once a second for each viewer.
#[test]
#[ignore = "timing"]
fn a_look_at_the_memory_is_cheap() {
    let Some(v) = Viewer::new() else {
        return;
    };
    v.worker.set_ram_budget(0);
    let start = std::time::Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(v.worker.ask_the_system());
    }
    eprintln!("a look at the memory: {:?}", start.elapsed() / 1000);
}
