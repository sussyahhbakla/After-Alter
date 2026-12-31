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

/// Frames of a real clip (320 x 240, 25 frames per second, handheld).
fn real(name: &str, first: usize, size: [u32; 2]) -> Vec<Pixels> {
    let bytes = std::fs::read(format!("/home/user/tmp/deblur-review/real/{name}-{first}.rgb")).unwrap();
    let n = (size[0] * size[1] * 3) as usize;
    (bytes.chunks_exact(n))
        .map(|f| Pixels {
            rect: IRect::from_size(size[0], size[1]),
            data: (f.chunks_exact(3))
                .map(|c| [c[0] as f32 / 255., c[1] as f32 / 255., c[2] as f32 / 255., 1.])
                .collect(),
        })
        .collect()
}

const CLIPS: [(&str, usize); 17] = [
    ("david", 20), ("david", 150), ("david", 266), ("david", 376), ("david", 436), ("david", 470),
    ("david", 580), ("david", 700), ("dudek", 10), ("dudek", 300), ("dudek", 600), ("dudek", 900),
    ("dudek", 1100), ("faceocc2", 10), ("faceocc2", 400), ("faceocc2", 700), ("vtest", 100),
];

/// How much of a frame that should have stayed as it is was changed.
fn touched(name: &str, clip: &[Pixels], at: usize, params: Vec<(u32, Value)>) -> f32 {
    let got = draw(clip, at, params, 16);
    let own = clip[at].map(|c| c.map(|v| half::f16::from_f32(v).to_f32()));
    if got.data == own.data {
        return 0.;
    }
    let d: Vec<f32> = (got.data.iter().zip(&own.data))
        .map(|(a, b)| (0..4).map(|k| (a[k] - b[k]).abs()).fold(0., f32::max))
        .collect();
    let share = |by: f32| 100. * d.iter().filter(|v| **v > by / 255.).count() as f32 / d.len() as f32;
    let (small, big) = (share(2.), share(12.));
    if small >= 0.1 {
        eprintln!(
            "[{name}] frame {at}: rms {:.4}, most {:.3}, {small:.1} % of the pixels by over 2/255, {big:.1} % by over 12/255",
            apart(&got, &own, 0),
            d.iter().copied().fold(0., f32::max)
        );
        save(&format!("{name}-{at}-own"), &own);
        save(&format!("{name}-{at}-got"), &got);
    }
    big
}

/// A frame of another shot between those of a real one.
#[test]
fn a_real_inserts() {
    if context().is_none() {
        return;
    }
    let all: Vec<_> = CLIPS.iter().map(|(n, f)| real(n, *f, [320, 240])).collect();
    let (mut tried, mut hit, mut much) = (0, 0, 0);
    for (b, base) in all.iter().enumerate() {
        if ![3, 5, 6, 8, 10, 13, 16].contains(&b) {
            continue;
        }
        for (i, insert) in all.iter().enumerate() {
            if i == b {
                continue;
            }
            let mut clip = base[..5].to_vec();
            clip[2] = insert[2].clone();
            let name = format!("{}{} in {}{}", CLIPS[i].0, CLIPS[i].1, CLIPS[b].0, CLIPS[b].1);
            let big = touched(&name, &clip, 2, vec![]);
            tried += 1;
            hit += (big > 0.1) as i32;
            much += (big > 2.) as i32;
        }
    }
    eprintln!("real inserts: {tried} tried, in {hit} over 0.1 % of the pixels off by over 12/255, in {much} over 2 %");
}

/// One shot fades into another.
#[test]
fn b_dissolves() {
    if context().is_none() {
        return;
    }
    let of = |i: usize| real(CLIPS[i].0, CLIPS[i].1, [320, 240]);
    let pairs = [(6, 10), (8, 13), (16, 5), (14, 12), (3, 16), (6, 5)];
    let (mut tried, mut hit, mut much) = (0, 0, 0);
    for (a, b) in pairs {
        let (from, to) = (of(a), of(b));
        for (long, option) in [(3usize, 1i64), (5, 1), (6, 2), (8, 2), (8, 3), (11, 3)] {
            // (The clips are 14 long: they go back and forth where that is too short.)
            let n = long + 8;
            let clip: Vec<_> = (0..n)
                .map(|t| {
                    let i = if t < 14 { t } else { 27 - t };
                    let w = ((t as f32 - 3.) / (long as f32 + 1.)).clamp(0., 1.);
                    Pixels::new(from[i].rect, |x, y| {
                        let (p, q) = (from[i].get(x, y), to[i].get(x, y));
                        std::array::from_fn(|k| p[k] * (1. - w) + q[k] * w)
                    })
                })
                .collect();
            for at in 4..4 + long {
                let name = format!(
                    "dissolve {} from {}{} to {}{}, duration {option}",
                    long, CLIPS[a].0, CLIPS[a].1, CLIPS[b].0, CLIPS[b].1
                );
                let big = touched(&name, &clip, at, duration(option));
                tried += 1;
                hit += (big > 0.1) as i32;
                much += (big > 2.) as i32;
            }
        }
    }
    eprintln!("dissolves: {tried} frames tried, in {hit} over 0.1 % of the pixels off by over 12/255, in {much} over 2 %");
}
