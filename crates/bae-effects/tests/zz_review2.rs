//! Temporary: doubts tried by a reader of the change. Not to be committed.
mod common;
#[path = "common/shaken.rs"]
mod shaken;

use bae_effects::Standalone;
use bae_model::{FrameRate, Time, Value};
use bae_render::{EffectParams, IRect};
use common::{F16, F32, Pixels, builtin, context, instance};
use shaken::{Camera, Scene, apart};
use std::sync::OnceLock;

const NAME: &str = "ADBE CameraShakeDeblur";
const SIZE: [u32; 2] = [384, 216];
const RATE: FrameRate = FrameRate::FPS_30;
const OUT: &str = "/home/user/tmp/deblur-review/pics";

fn scene() -> &'static Scene {
    static SCENE: OnceLock<Scene> = OnceLock::new();
    SCENE.get_or_init(|| Scene::new(SIZE))
}
fn nothing(_: f64, _: f64, _: f64) -> Option<[f32; 3]> {
    None
}
fn shot(from: [f64; 2], to: [f64; 2]) -> Pixels {
    let c = |p: [f64; 2]| Camera::at(p[0], p[1]);
    scene().shot(SIZE, [c(from), c(to)], nothing)
}

fn draw(clip: &[Pixels], at: usize, params: Vec<(u32, Value)>, depth: u32) -> Pixels {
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
        frame_rate: RATE,
        float: depth == 32,
        sixteen_bpc: depth == 16,
        ..EffectParams::new(&inst)
    };
    let format = if depth == 32 { F32 } else { F16 };
    let mut target = Standalone::new(gpu.clone(), format);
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

fn save(name: &str, p: &Pixels) {
    std::fs::create_dir_all(OUT).unwrap();
    let [w, h] = p.rect.size();
    let file = std::io::BufWriter::new(std::fs::File::create(format!("{OUT}/{name}.png")).unwrap());
    let mut e = png::Encoder::new(file, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = (p.data.iter().flatten())
        .map(|v| (v.clamp(0., 1.) * 255.).round() as u8)
        .collect();
    e.write_header().unwrap().write_image_data(&data).unwrap();
}

/// Own as stored, how far the result is from it (rms, most, share of pixels off by over 2 of 255).
fn change(name: &str, clip: &[Pixels], at: usize, params: Vec<(u32, Value)>, truth: Option<&Pixels>) -> bool {
    let got = draw(clip, at, params, 16);
    let own = clip[at].map(|c| c.map(|v| half::f16::from_f32(v).to_f32()));
    if got.data == own.data {
        eprintln!("[{name}] frame {at}: untouched");
        return false;
    }
    let most = |a: &Pixels, b: &Pixels| {
        let d: Vec<f32> = (a.data.iter().zip(&b.data))
            .map(|(a, b)| (0..4).map(|k| (a[k] - b[k]).abs()).fold(0., f32::max))
            .collect();
        let off = d.iter().filter(|v| **v > 2. / 255.).count() as f32 / d.len() as f32;
        (d.iter().copied().fold(0., f32::max), 100. * off)
    };
    let (max, off) = most(&got, &own);
    let mut text = format!(
        "[{name}] frame {at}: CHANGED, rms {:.4}, most {max:.3}, {off:.1} % of the pixels by over 2/255",
        apart(&got, &own, 0)
    );
    if let Some(t) = truth {
        text += &format!("; from the truth {:.4} -> {:.4}", apart(&own, t, 0), apart(&got, t, 0));
    }
    eprintln!("{text}");
    save(&format!("{name}-{at}-own"), &own);
    save(&format!("{name}-{at}-got"), &got);
    true
}
#[allow(dead_code)]
fn duration(option: i64) -> Vec<(u32, Value)> {
    vec![(1, Value::Int(option))]
}


/// A layer that begins (or ends) inside a pan, with the effect as it comes.
#[test]
fn a_layer_cut_inside_a_pan() {
    if context().is_none() {
        return;
    }
    let moves: [(&str, Vec<f64>); 8] = [
        ("begins, 24 24 0 0 0", vec![24., 24., 0., 0., 0.]),
        ("begins, 16 16 0 0 0", vec![16., 16., 0., 0., 0.]),
        ("begins, 16 16 8 0 0", vec![16., 16., 8., 0., 0.]),
        ("begins, 12 12 0 0 0", vec![12., 12., 0., 0., 0.]),
        ("begins, 8 8 0 0 0", vec![8., 8., 0., 0., 0.]),
        ("begins, 24 18 12 6 0", vec![24., 18., 12., 6., 0., 0.]),
        ("ends, 0 0 0 16 16", vec![0., 0., 0., 16., 16.]),
        ("ends, 0 0 6 12 18", vec![0., 0., 6., 12., 18.]),
    ];
    for (name, speeds) in moves {
        let mut x = -30.;
        let clip: Vec<_> = (speeds.iter())
            .map(|s| {
                let from = x;
                x += s;
                shot([from, 0.], [x, 0.])
            })
            .collect();
        for at in 0..clip.len() {
            if speeds[at] > 0. {
                change(name, &clip, at, vec![], None);
            }
        }
    }
}
