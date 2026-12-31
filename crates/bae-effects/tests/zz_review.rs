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
fn duration(option: i64) -> Vec<(u32, Value)> {
    vec![(1, Value::Int(option))]
}

/// Pans that start, stop, ease and swing: every frame of them.
#[test]
fn a_pans() {
    if context().is_none() {
        return;
    }
    let moves: [(&str, Vec<f64>); 7] = [
        ("stops", vec![16., 16., 16., 8., 0., 0., 0.]),
        ("stops at once", vec![24., 24., 24., 0., 0., 0.]),
        ("starts", vec![0., 0., 0., 8., 16., 16., 16.]),
        ("starts at once", vec![0., 0., 0., 24., 24., 24.]),
        ("slows down slowly", vec![24., 18., 12., 6., 0., 0.]),
        ("quick move, eased", vec![0., 0., 4., 12., 20., 24., 20., 12., 4., 0., 0.]),
        ("swing", vec![0., 6., 11., 14., 11., 6., 0., -6., -11., -14., -11., -6., 0.]),
    ];
    for (name, speeds) in moves {
        let mut x = -60.;
        let clip: Vec<_> = (speeds.iter())
            .map(|s| {
                let from = x;
                x += s;
                shot([from, 0.], [x, 0.])
            })
            .collect();
        for option in [1, 2, 3] {
            for at in 0..clip.len() {
                change(&format!("{name}, duration {option}"), &clip, at, duration(option), None);
            }
        }
    }
}

fn soft(p: &Pixels, r: i32) -> Pixels {
    let one = |p: &Pixels, d: [i32; 2]| {
        Pixels::new(p.rect, |x, y| {
            let mut s = [0f32; 4];
            for i in -r..=r {
                let c = p.get_clamped(x + i * d[0], y + i * d[1]);
                for k in 0..4 {
                    s[k] += c[k] / (2 * r + 1) as f32;
                }
            }
            s
        })
    };
    one(&one(p, [1, 0]), [0, 1])
}

/// One or two frames of something else between sharp ones: another shot, soft or with little in it.
#[test]
fn b_inserts() {
    if context().is_none() {
        return;
    }
    let pan = |t: usize| {
        let p = [2.3 * t as f64, 1.1 * t as f64];
        shot(p, p)
    };
    let base: Vec<_> = (0..6).map(pan).collect();
    let rect = base[0].rect;
    let far = shot([-70., 60.], [-70., 60.]);
    let inserts = [
        ("soft shot", soft(&far, 4)),
        ("very soft shot", soft(&far, 12)),
        ("same place, out of focus", soft(&base[2], 5)),
        ("sky", Pixels::new(rect, |_, y| {
            let v = y as f32 / 216.;
            [0.3 + 0.4 * v, 0.5 + 0.3 * v, 0.9, 1.]
        })),
        ("card", Pixels::new(rect, |x, y| {
            let on = (60..320).contains(&x) && (90..120).contains(&y) && (x / 9) % 3 != 0;
            if on { [0.9, 0.9, 0.9, 1.] } else { [0.12, 0.12, 0.14, 1.] }
        })),
    ];
    for (name, picture) in inserts {
        for long in [1usize, 2] {
            let mut clip = base.clone();
            for i in 0..long {
                clip[2 + i] = picture.clone();
                // (Not the same bits twice.)
                if i == 1 {
                    clip[3] = picture.map(|[r, g, b, a]| [r * 0.996, g * 0.996, b * 0.996, a]);
                }
            }
            for at in 1..(4 + long).min(6) {
                change(&format!("insert {name} x{long}"), &clip, at, duration(1), None);
            }
        }
    }
}

/// Something large passes close to the lens in one frame.
#[test]
fn c_passing() {
    if context().is_none() {
        return;
    }
    let pan = |t: usize| {
        let p = [2.3 * t as f64, 1.1 * t as f64];
        shot(p, p)
    };
    for (name, from, to) in [
        ("left half", -100., 190.),
        ("middle", 100., 280.),
        ("most", 40., 500.),
    ] {
        let mut clip: Vec<_> = (0..5).map(pan).collect();
        let truth = clip[2].clone();
        let _ = truth;
        clip[2] = Pixels::new(clip[2].rect, |x, y| {
            let c = clip[2].get(x, y);
            let x = x as f32;
            let on = ((x - from) / 14.).clamp(0., 1.) * ((to - x) / 14.).clamp(0., 1.);
            let d = [0.16 + 0.05 * (y as f32 / 216.), 0.1, 0.08];
            [0, 1, 2, 3].map(|k| if k == 3 { 1. } else { c[k] + (d[k] - c[k]) * on })
        });
        for at in 1..4 {
            change(&format!("passing {name}"), &clip, at, duration(1), None);
        }
    }
}

/// A title (sharp) over a soft background that is off in one frame, and one that is on in one.
#[test]
fn d_blinking() {
    if context().is_none() {
        return;
    }
    let back = |t: i32| {
        move |x: i32, y: i32| {
            let (u, v) = ((x + 2 * t) as f32 / 384., y as f32 / 216.);
            let w = 0.35 + 0.25 * (5. * u + 1.7).sin() * (3. * v).cos() + 0.2 * v;
            [w * 0.8, w * 0.9, w, 1.]
        }
    };
    let words = |x: i32, y: i32| {
        let row = (y - 60).div_euclid(24);
        let (cx, cy) = ((x - 70).rem_euclid(13), (y - 60).rem_euclid(24));
        (0..4).contains(&row) && (70..320).contains(&x) && cy < 15 && cx < 9
            && !((3..6).contains(&cx) && cy % 7 > 2)
            && (x / 13 + 3 * row) % 7 != 0
    };
    let small = |x: i32, y: i32| words(x, y) && (60..84).contains(&y) && (130..260).contains(&x);
    let frame = |t: i32, on: bool, all: bool| {
        Pixels::new(IRect::from_size(SIZE[0], SIZE[1]), |x, y| {
            let hit = if all { words(x, y) } else { small(x, y) };
            if on && hit { [0.95, 0.95, 0.9, 1.] } else { back(t)(x, y) }
        })
    };
    for all in [true, false] {
        let mut clip: Vec<_> = (0..5).map(|t| frame(t, true, all)).collect();
        clip[2] = frame(2, false, all);
        for at in 1..4 {
            change(&format!("title off, large {all}"), &clip, at, duration(1), None);
        }
        let mut clip: Vec<_> = (0..5).map(|t| frame(t, false, all)).collect();
        clip[2] = frame(2, true, all);
        for at in 1..4 {
            change(&format!("title on, large {all}"), &clip, at, duration(1), None);
        }
    }
}

/// One pixel that is no number, or endless: in a neighbour or in the smeared frame.
#[test]
fn e_no_numbers() {
    if context().is_none() {
        return;
    }
    let mut clip: Vec<_> = (0..5)
        .map(|t| {
            let p = [2.3 * t as f64, 1.1 * t as f64];
            shot(p, p)
        })
        .collect();
    clip[2] = shot([0.1, 8.7], [9.1, -4.3]);
    let clean = draw(&clip, 2, vec![], 32);
    for (what, v) in [("NaN", f32::NAN), ("infinity", f32::INFINITY), ("1e20", 1e20), ("1e36", 1e36)] {
        for at in [1usize, 2, 3] {
            let mut clip = clip.clone();
            clip[at].data[30 * SIZE[0] as usize + 300] = [v, 0.5, 0.5, 1.];
            let got = draw(&clip, 2, vec![], 32);
            let bad = got.data.iter().filter(|c| c.iter().any(|v| !v.is_finite())).count();
            let off = (got.data.iter().zip(&clean.data))
                .filter(|(a, b)| (0..4).any(|k| (a[k] - b[k]).abs() > 0.02 || a[k].is_nan()))
                .count();
            let same = got.data.iter().zip(&clip[2].data).filter(|(a, b)| a == b).count();
            eprintln!(
                "[{what} in frame {at}, drawn 2] {bad} pixels no number, {off} off by over 0.02 from the clean result, {same} as in the smeared frame, of {}",
                got.data.len()
            );
        }
        // A sharp frame beside it.
        let mut clip = clip.clone();
        clip[1].data[30 * SIZE[0] as usize + 300] = [v, 0.5, 0.5, 1.];
        let got = draw(&clip, 3, vec![], 32);
        let bad = got.data.iter().filter(|c| c.iter().any(|v| !v.is_finite())).count();
        eprintln!("[{what} in frame 1, drawn 3, a sharp one] {bad} pixels no number, same {}", got.data == clip[3].data);
    }
}

/// Long smears, and such that are no straight line.
#[test]
fn f_long_and_bent() {
    if context().is_none() {
        return;
    }
    let still = [4., 2.];
    let base: Vec<_> = (0..5)
        .map(|t| {
            let p = [still[0] + 1.5 * (t as f64 - 2.), still[1]];
            shot(p, p)
        })
        .collect();
    let truth = base[2].clone();
    let add = |parts: Vec<Pixels>| {
        let n = parts.len() as f32;
        Pixels::new(parts[0].rect, |x, y| {
            let mut s = [0f32; 4];
            for p in &parts {
                let c = p.get(x, y);
                for k in 0..3 {
                    s[k] += c[k].powf(2.4) / n;
                }
            }
            [s[0].powf(1. / 2.4), s[1].powf(1. / 2.4), s[2].powf(1. / 2.4), 1.]
        })
    };
    let to = |dx: f64, dy: f64| [still[0] + dx, still[1] + dy];
    let smears = [
        ("60 px", shot(to(-30., 0.), to(30., 0.))),
        ("90 px", shot(to(-40., 20.), to(40., -20.))),
        ("bent: 20 right, 20 down", add(vec![shot(to(-10., -10.), to(10., -10.)), shot(to(10., -10.), to(10., 10.))])),
        ("bent: 34 right, 34 down", add(vec![shot(to(-17., -17.), to(17., -17.)), shot(to(17., -17.), to(17., 17.))])),
        ("out and back, 24", shot(to(0., 0.), to(24., 8.))),
        ("a triangle of 16", add(vec![
            shot(to(-8., -6.), to(8., -6.)), shot(to(8., -6.), to(0., 8.)), shot(to(0., 8.), to(-8., -6.)),
        ])),
        ("two places, 9 apart", add(vec![shot(to(-4.5, 0.), to(-4.5, 0.)), shot(to(4.5, 0.), to(4.5, 0.))])),
    ];
    for (name, smeared) in smears {
        let mut clip = base.clone();
        clip[2] = smeared;
        for option in [1, 2] {
            change(&format!("{name}, high {option}"), &clip, 2, vec![(2, Value::Int(option))], Some(&truth));
        }
    }
}

/// The frames cut to what they show, each at another place, as a renderer may hand them over.
#[test]
fn g_cut_to_the_ink() {
    if context().is_none() {
        return;
    }
    // A disk cut out of a pan, that itself goes across the picture.
    let cut = |t: i32, jolt: f64, whole: bool| {
        let n = if jolt == 0. { 1 } else { 16 };
        let mut sum = vec![[0f32; 4]; (SIZE[0] * SIZE[1]) as usize];
        for i in 0..n {
            let part = (i as f64 + 0.5) / n as f64 - 0.5;
            let c = [3. * t as f64 + jolt * part, 0.4 * jolt * part];
            let p = shot(c, c);
            for (at, s) in sum.iter_mut().enumerate() {
                let x = (at as u32 % SIZE[0]) as f64 + 0.5 - (190. - c[0]);
                let y = (at as u32 / SIZE[0]) as f64 + 0.5 - (100. - c[1]);
                let a = ((60. - x.hypot(y)) / 1.5 + 0.5).clamp(0., 1.) as f32;
                for k in 0..4 {
                    s[k] += p.data[at][k] * a / n as f32;
                }
            }
        }
        let all = Pixels { rect: IRect::from_size(SIZE[0], SIZE[1]), data: sum };
        if whole {
            return all;
        }
        let (mut r, mut any) = (IRect::new(i32::MAX, i32::MAX, i32::MIN, i32::MIN), false);
        for y in 0..SIZE[1] as i32 {
            for x in 0..SIZE[0] as i32 {
                if all.get(x, y)[3] > 0. {
                    r = IRect::new(r.x0.min(x), r.y0.min(y), r.x1.max(x + 1), r.y1.max(y + 1));
                    any = true;
                }
            }
        }
        assert!(any);
        Pixels::new(r, |x, y| all.get(x, y))
    };
    for jolt in [14., 26.] {
        let truth = cut(2, 0., true);
        for whole in [true, false] {
            let mut clip: Vec<_> = (0..5).map(|t| cut(t, 0., whole)).collect();
            clip[2] = cut(2, jolt, whole);
            let got = draw(&clip, 2, vec![], 16);
            let on_all = |p: &Pixels| Pixels::new(truth.rect, |x, y| p.get(x, y));
            let [before, after] = [&clip[2], &got].map(|p| apart(&on_all(p), &truth, 0));
            eprintln!(
                "[disk smeared by {jolt}, whole pictures {whole}, own {:?}, out {:?}] {before:.4} -> {after:.4}: 1/{:.1}",
                clip[2].rect, got.rect, before / after
            );
            save(&format!("disk-{jolt}-{whole}"), &on_all(&got));
        }
    }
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
#[test]
fn a_real_clip() {
    if context().is_none() {
        return;
    }
    for first in [446, 194, 256, 102, 287, 487, 505] {
        let clip = real("david", first, [320, 240]);
        for at in 0..clip.len() {
            let name = format!("david {}", first + at);
            let _ = change(&name, &clip, at, vec![], None);
        }
        // The worst one with every setting.
        if first == 446 {
            for (what, params) in [
                ("high", vec![(2, Value::Int(2))]),
                ("9 frames", vec![(1, Value::Int(3))]),
                ("200 percent", vec![(3, Value::Float(200.))]),
            ] {
                change(&format!("david 450, {what}"), &clip, 4, params, None);
            }
        }
    }
}
