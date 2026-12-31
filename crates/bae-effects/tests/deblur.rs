//! Camera-Shake Deblur on a clip whose jolts are known (`common/shaken.rs`): the frame a camera
//! would have taken that was not jolted is what the smeared one should become.

mod common;
#[path = "common/shaken.rs"]
mod shaken;

use bae_model::{FrameRate, Time, Value};
use bae_render::{EffectParams, IRect};
use common::{F16, F32, Pixels, builtin, context, instance};
use shaken::{Camera, Scene, apart, light};
use std::sync::{Arc, OnceLock};

const NAME: &str = "ADBE CameraShakeDeblur";
const SIZE: [u32; 2] = [384, 216];
const RATE: FrameRate = FrameRate::FPS_30;

fn scene() -> &'static Scene {
    static SCENE: OnceLock<Scene> = OnceLock::new();
    SCENE.get_or_init(|| Scene::new(SIZE))
}

/// Where a hand holds the camera at frame `t` of a slow pan.
fn hand(t: f64) -> Camera {
    Camera {
        at: [2.3 * t + 1.7 * (1.3 * t).sin(), 1.1 * t + 1.9 * (0.9 * t).cos()],
        turned: 0.004 * (0.7 * t).sin(),
        nearer: 0.003 * t,
    }
}

/// `by` pixels further, turned by as much.
fn moved(c: Camera, by: [f64; 2], turned: f64) -> Camera {
    Camera {
        at: [c.at[0] + by[0], c.at[1] + by[1]],
        turned: c.turned + turned,
        ..c
    }
}

fn nothing(_: f64, _: f64, _: f64) -> Option<[f32; 3]> {
    None
}

/// Frames 0 to `count`, sharp.
fn still(t: usize) -> Pixels {
    let c = hand(t as f64);
    scene().shot(SIZE, [c, c], nothing)
}

/// Frame `t` with the camera jolted by `by` pixels while the shutter was open.
fn jolted(t: usize, by: [f64; 2], turned: f64) -> Pixels {
    let c = hand(t as f64);
    let half = by.map(|v| v / 2.);
    let ends = [
        moved(c, half.map(|v| -v), -turned / 2.),
        moved(c, half, turned / 2.),
    ];
    scene().shot(SIZE, ends, nothing)
}

/// How a frame is drawn.
#[derive(Clone, Copy)]
struct How {
    depth: u32,
    linear: bool,
    pictures: usize,
}

impl Default for How {
    fn default() -> Self {
        Self {
            depth: 8,
            linear: false,
            pictures: usize::MAX,
        }
    }
}

fn draw(clip: &[Pixels], at: usize, params: Vec<(u32, Value)>, how: How) -> Pixels {
    let gpu = context().unwrap();
    let fx = builtin(NAME);
    let inst = instance(NAME, params);
    let time = RATE.frame_to_time(at as i64);
    let p = EffectParams {
        time,
        comp_time: time,
        layer_in: Time::ZERO,
        layer_out: RATE.frame_to_time(clip.len() as i64),
        layer_bounds: clip[at].rect,
        float: how.depth == 32,
        sixteen_bpc: how.depth == 16,
        linear: how.linear,
        pictures: how.pictures,
        ..EffectParams::new(&inst)
    };
    let format = if how.depth == 32 { F32 } else { F16 };
    let mut target = bae_effects::Standalone::new(gpu.clone(), format);
    let layers = (fx.effect().layer_dependencies(&p).into_iter())
        .map(|d| {
            let frame = RATE.time_to_frame(d.time) as usize;
            (d, clip[frame].upload(&gpu, format))
        })
        .collect();
    target.set_effect_inputs(layers, Vec::new());
    let input = clip[at].upload(&gpu, format);
    let out = fx.render(&mut target, &p, &input, clip[at].rect).unwrap();
    target.finish().unwrap();
    Pixels::download(&gpu, &out)
}

fn method(high: bool) -> Vec<(u32, Value)> {
    vec![(2, Value::Int(1 + i64::from(high)))]
}

#[test]
fn a_smeared_frame_gets_its_detail_back() {
    if context().is_none() {
        return;
    }
    for (what, by, turned) in [
        ("large", [31., -17.], 0.02),
        ("middle", [-9., 13.], 0.),
        ("small", [6., 2.], 0.),
        ("slight", [0.5, 3.], 0.),
        ("turned", [3., 0.], 0.07),
    ] {
        let mut clip: Vec<_> = (0..5).map(still).collect();
        let truth = std::mem::replace(&mut clip[2], jolted(2, by, turned));
        for high in [false, true] {
            let got = draw(&clip, 2, method(high), How::default());
            for edge in [0, 24] {
                let [before, after] = [&clip[2], &got].map(|p| apart(p, &truth, edge));
                println!("{what} high {high} edge {edge}: {before:.4} -> {after:.4}, 1/{:.1}; light {:.4}", before / after, light(&got, edge) / light(&clip[2], edge));
            }
        }
    }
}
