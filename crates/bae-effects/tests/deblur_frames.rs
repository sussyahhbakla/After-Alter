//! Camera-Shake Deblur in whole frames: a sequence of pictures as a layer, its neighbours read
//! by the renderer, in any order and at every resolution.

mod common;
#[path = "common/shaken.rs"]
mod shaken;

use bae_model::{FrameRate, PrimPath, Time, Value};
use bae_render::graph::CompFrames;
use bae_render::testing::read_pixels;
use bae_render::{
    BitDepth, FootageRef, IRect, LayerCache, LayerContent, RenderComp, RenderEffect, RenderError,
    RenderLayer, RenderPurpose, RenderRequest, Renderer, RendererConfig, Resolution,
};
use common::{Pixels, context, instance};
use glam::{DAffine2, DVec2};
use shaken::{Camera, Scene, apart};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const SIZE: [u32; 2] = [384, 216];
const RATE: FrameRate = FrameRate::FPS_30;
/// The frames of the clip that are smeared.
const JOLTED: [usize; 2] = [3, 6];
const FRAMES: usize = 8;

/// Two sequences on the disk: a slow pan with two jolts, and the same without.
struct Clips {
    dir: tempfile::TempDir,
}

fn clips() -> &'static Clips {
    static CLIPS: OnceLock<Clips> = OnceLock::new();
    CLIPS.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        let scene = Scene::new(SIZE);
        for t in 0..FRAMES {
            let c = Camera::at(1.4 * t as f64, (0.8 * t as f64).sin());
            let still = scene.shot(SIZE, [c; 2], |_, _, _| None);
            write(&dir.path().join(format!("still_{t}.png")), &still);
            let jolted = JOLTED.contains(&t).then(|| {
                let half = [-5. + t as f64, 6.5];
                let ends =
                    [-1., 1.].map(|s| Camera::at(c.at[0] + s * half[0], c.at[1] + s * half[1]));
                scene.shot(SIZE, ends, |_, _, _| None)
            });
            write(
                &dir.path().join(format!("shaken_{t}.png")),
                &jolted.unwrap_or(still),
            );
        }
        Clips { dir }
    })
}

fn write(path: &Path, p: &Pixels) {
    let [w, h] = p.rect.size();
    let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut encoder = png::Encoder::new(file, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = (p.data.iter().flatten())
        .map(|v| (v * 255.).round() as u8)
        .collect();
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&data)
        .unwrap();
}

/// What is asked for of a comp with one of the clips.
#[derive(Clone)]
struct Shown {
    clip: PathBuf,
    /// The effect's parameters, if it is there.
    params: Option<Vec<(u32, Value)>>,
    /// On an adjustment layer above.
    above: bool,
    scale: f64,
}

fn shown(clip: &str, params: Option<Vec<(u32, Value)>>) -> Shown {
    Shown {
        clip: clips().dir.path().join(format!("{clip}_0.png")),
        params,
        above: false,
        scale: 1.,
    }
}

fn path(p: &str) -> PrimPath {
    PrimPath::new(p).unwrap()
}

struct Frames<'a>(&'a Shown);

impl CompFrames for Frames<'_> {
    fn comp_at(&mut self, _: &PrimPath, time: Time) -> Result<Option<RenderComp>, RenderError> {
        Ok(Some(self.0.at(time)))
    }
}

impl Shown {
    fn at(&self, time: Time) -> RenderComp {
        let mut comp = RenderComp::new(path("/comps/main"), SIZE[0], SIZE[1]);
        comp.time = time;
        comp.frame_rate = RATE;
        let footage = FootageRef {
            asset: path("/assets/clip"),
            name: "clip".into(),
            psd_layer: None,
            file_revision: 0,
            file: Some(self.clip.clone()),
            size: Some(SIZE),
            alphabetical: false,
            range: None,
            source_time: time,
            sequence: Some(RATE),
            blend: None,
            pass: None,
            proxy_of: None,
            color: Default::default(),
        };
        let mut layers = vec![RenderLayer::new(
            path("/comps/main/layers/clip"),
            LayerContent::Footage(footage),
        )];
        layers[0].transform = DAffine2::from_scale(DVec2::splat(self.scale));
        if self.above {
            let content = LayerContent::Solid {
                color: [1.; 4],
                width: SIZE[0],
                height: SIZE[1],
            };
            let mut above = RenderLayer::new(path("/comps/main/layers/above"), content);
            above.adjustment = true;
            layers.insert(0, above);
        }
        for layer in &mut layers {
            layer.time = time;
            layer.out_point = RATE.frame_to_time(FRAMES as i64);
        }
        if let Some(params) = &self.params {
            layers[0].effects = vec![RenderEffect {
                path: layers[0]
                    .path
                    .child("effects")
                    .unwrap()
                    .child("deblur")
                    .unwrap(),
                ..instance("ADBE CameraShakeDeblur", params.clone())
            }];
        }
        comp.layers = layers;
        comp
    }

    fn draw(&self, renderer: &mut Renderer, t: usize, request: RenderRequest) -> Pixels {
        let comp = self.at(RATE.frame_to_time(t as i64));
        let request = RenderRequest {
            purpose: RenderPurpose::Final,
            ..request
        };
        let frame = renderer
            .render_frame_with(&comp, &request, Some(&mut Frames(self)))
            .unwrap();
        assert!(frame.warnings.is_empty(), "{:?}", frame.warnings);
        let [w, h] = frame.image.texel_size();
        Pixels {
            rect: IRect::from_size(w, h),
            data: read_pixels(&context().unwrap(), &frame.image).unwrap(),
        }
    }
}

/// Enough for all frames of a clip.
const KEPT: u64 = 256 << 20;

fn renderer() -> Option<Renderer> {
    keeping(0)
}

/// One that keeps up to `bytes` of what it drew, and has nothing from the others.
fn keeping(bytes: u64) -> Option<Renderer> {
    let config = RendererConfig {
        frame_cache_bytes: bytes,
        ..RendererConfig::default()
    };
    let mut renderer = Renderer::with_config(context()?, config);
    renderer.set_layer_cache((bytes > 0).then(|| LayerCache::private(bytes)));
    bae_effects::register(
        &mut bae_model::EffectRegistry::new(),
        renderer.effects_mut(),
    );
    Some(renderer)
}

/// Whichever frame is drawn first, and whatever was kept of the others.
#[test]
fn a_frame_is_the_same_in_any_order() {
    let Some(mut forth) = keeping(KEPT) else {
        return;
    };
    let full = RenderRequest::full();
    let (plain, clip) = (shown("shaken", None), shown("shaken", Some(vec![])));
    let frames: Vec<_> = (0..FRAMES)
        .map(|t| clip.draw(&mut forth, t, full))
        .collect();
    let mut back = keeping(KEPT).unwrap();
    for t in (0..FRAMES).rev() {
        assert!(
            clip.draw(&mut back, t, full).data == frames[t].data,
            "backwards, {t}"
        );
        let alone = clip.draw(&mut renderer().unwrap(), t, full);
        assert!(alone.data == frames[t].data, "alone, {t}");
        let own = plain.draw(&mut back, t, full);
        assert_eq!(own.data != frames[t].data, JOLTED.contains(&t), "frame {t}");
        let again = clip.draw(&mut forth, t, full);
        assert!(again.data == frames[t].data, "once more, {t}");
    }
}

/// Going on by a frame, the one that is new is measured, and the one that is drawn (as the
/// effect's input it has another key than beside a frame).
#[test]
fn what_was_measured_is_kept() {
    let Some(mut r) = keeping(KEPT) else { return };
    let clip = shown("shaken", Some(vec![]));
    let mut found = |t: usize| {
        let before = r.frame_cache().stats();
        clip.draw(&mut r, t, RenderRequest::full());
        let after = r.frame_cache().stats();
        [after.hits - before.hits, after.misses - before.misses]
    };
    let counts = [2, 3, 4, 5].map(&mut found);
    assert_eq!(counts, [[0, 5], [2, 3], [3, 2], [3, 2]]);
}

/// The smeared frame against the one that is not, in the finished picture.
#[test]
fn every_resolution_and_depth() {
    let Some(mut r) = renderer() else { return };
    let mut check = |change: &dyn Fn(&mut Shown), request: RenderRequest, better: f32| {
        let [plain, truth, clip] = [("shaken", None), ("still", None), ("shaken", Some(vec![]))]
            .map(|(name, params)| {
                let mut shown = shown(name, params);
                change(&mut shown);
                shown.draw(&mut r, 3, request)
            });
        let edge = plain.rect.height() as i32 / 9;
        let [before, after] = [&plain, &clip].map(|p| apart(p, &truth, edge));
        let what = format!(
            "{:?}, {:?}: {before:.4} -> {after:.4}: 1/{:.1}",
            request.resolution,
            request.depth,
            before / after
        );
        eprintln!("{what}");
        assert!(before > better * after, "{what}");
    };
    let full = RenderRequest::full();
    for depth in [BitDepth::Bpc8, BitDepth::Bpc16, BitDepth::Float32] {
        check(&|_| {}, RenderRequest { depth, ..full }, 3.6);
    }
    for (resolution, better) in [
        (Resolution::Half, 3.2),
        (Resolution::Third, 2.5),
        (Resolution::Quarter, 1.8),
    ] {
        check(&|_| {}, RenderRequest { resolution, ..full }, better);
    }
    check(&|shown| shown.scale = 0.6, full, 4.6);
    check(&|shown| shown.scale = 1.7, full, 4.6);
    check(&|shown| shown.above = true, full, 3.6);
}

/// A part of the frame is what it is in all of it.
#[test]
fn a_part_of_the_frame() {
    let Some(mut r) = renderer() else { return };
    let full = RenderRequest::full();
    let clip = shown("shaken", Some(vec![]));
    let all = clip.draw(&mut r, 3, full);
    let part = IRect::new(100, 40, 260, 170);
    let request = RenderRequest {
        roi: Some(part),
        ..full
    };
    let got = clip.draw(&mut r, 3, request);
    let want = Pixels::new(IRect::from_size(part.width(), part.height()), |x, y| {
        all.get(x + part.x0, y + part.y0)
    });
    // (To a step of the half floats: so far a clip without any effect is off as well.)
    common::assert_close(&got, &want, want.rect, 0.5 / 1024. / 4., "a part");
}
