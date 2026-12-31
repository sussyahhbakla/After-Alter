//! Camera-Shake Deblur on a clip whose jolts are known (`common/shaken.rs`): the frame of a
//! camera that was not jolted is what the smeared one should become.

mod common;
#[path = "common/shaken.rs"]
mod shaken;

use bae_effects::Standalone;
use bae_model::{FrameRate, Time, Value};
use bae_render::{EffectParams, IRect};
use common::{F16, F32, Pixels, Rng, builtin, context, instance};
use shaken::{Camera, Scene, apart, brought, light};
use std::sync::OnceLock;

const NAME: &str = "ADBE CameraShakeDeblur";
const SIZE: [u32; 2] = [384, 216];
const RATE: FrameRate = FrameRate::FPS_30;
/// A smear of the camera while the shutter is open: pixels, and radians it turns by.
type Jolt = ([f64; 2], f64);
const LARGE: Jolt = ([31., -17.], 0.02);
const MIDDLE: Jolt = ([-9., 13.], 0.);

fn scene() -> &'static Scene {
    static SCENE: OnceLock<Scene> = OnceLock::new();
    SCENE.get_or_init(|| Scene::new(SIZE))
}

/// Where a hand holds the camera at frame `t` of a slow pan.
fn hand(t: f64) -> Camera {
    Camera {
        at: [
            2.3 * t + 1.7 * (1.3 * t).sin(),
            1.1 * t + 1.9 * (0.9 * t).cos(),
        ],
        turned: 0.004 * (0.7 * t).sin(),
        nearer: 0.003 * t,
    }
}

fn nothing(_: f64, _: f64, _: f64) -> Option<[f32; 3]> {
    None
}

/// The camera's way through a jolt around where it is.
fn way(c: Camera, (by, turned): Jolt) -> [Camera; 2] {
    [-0.5, 0.5].map(|part| Camera {
        at: [c.at[0] + by[0] * part, c.at[1] + by[1] * part],
        turned: c.turned + turned * part,
        ..c
    })
}

/// Frame `t` of the pan, jolted.
fn jolted(t: usize, jolt: Jolt) -> Pixels {
    scene().shot(SIZE, way(hand(t as f64), jolt), nothing)
}

/// Frame `t` of the pan.
fn sharp(t: usize) -> Pixels {
    static CLIP: OnceLock<Vec<Pixels>> = OnceLock::new();
    CLIP.get_or_init(|| (0..9).map(|t| jolted(t, ([0.; 2], 0.))).collect())[t].clone()
}

fn pan(frames: usize) -> Vec<Pixels> {
    (0..frames).map(sharp).collect()
}

/// How a frame is drawn.
#[derive(Clone, Copy)]
struct How {
    depth: u32,
    linear: bool,
    pictures: usize,
}

const PLAIN: How = How {
    depth: 16,
    linear: false,
    pictures: usize::MAX,
};

/// Frame `at` of `clip` with the effect.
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
        frame_rate: RATE,
        float: how.depth == 32,
        sixteen_bpc: how.depth == 16,
        linear: how.linear,
        pictures: how.pictures,
        ..EffectParams::new(&inst)
    };
    let format = if how.depth == 32 { F32 } else { F16 };
    let mut target = Standalone::new(gpu.clone(), format);
    let layers = (fx.effect().layer_dependencies(&p).into_iter())
        .map(|d| {
            let frame = RATE.time_to_frame(d.time) as usize;
            assert_ne!(frame, at, "it has this one");
            (d, clip[frame].upload(&gpu, format))
        })
        .collect();
    target.set_effect_inputs(layers, Vec::new());
    let input = clip[at].upload(&gpu, format);
    let out = fx.render(&mut target, &p, &input, clip[at].rect).unwrap();
    target.finish().unwrap();
    Pixels::download(&gpu, &out)
}

/// `p` as the effect gets it in half floats.
fn stored(p: &Pixels) -> Pixels {
    p.map(|c| c.map(|v| half::f16::from_f32(v).to_f32()))
}

/// How much nearer to `truth` the mended picture is than the smeared one, `edge` pixels at the
/// rim left out (no neighbour shows all of that).
fn nearer(smeared: &Pixels, mended: &Pixels, truth: &Pixels, edge: i32) -> f32 {
    let [before, after] = [smeared, mended].map(|p| apart(p, truth, edge));
    eprintln!("{before:.4} -> {after:.4}: 1/{:.1}", before / after);
    before / after
}

fn high(on: bool) -> Vec<(u32, Value)> {
    vec![(2, Value::Int(1 + i64::from(on)))]
}

fn of(id: u32, value: f64) -> Vec<(u32, Value)> {
    vec![(id, Value::Float(value))]
}

/// The smeared frame is up to five times nearer to the unsmeared one, about as near as a
/// neighbour can be that is moved exactly as the camera moved, and as bright.
#[test]
fn a_smeared_frame_gets_its_detail_back() {
    if context().is_none() {
        return;
    }
    // How much nearer, and how much farther than such a neighbour is.
    for (what, jolt, better, off) in [
        ("large", LARGE, 5., 1.6),
        ("middle", MIDDLE, 4.8, 1.4),
        ("small", ([6., 2.], 0.), 3.3, 1.3),
        ("slight", ([0.5, 3.], 0.), 1.9, 1.3),
        ("turned", ([3., 0.], 0.07), 3.4, 1.4),
    ] {
        let mut clip = pan(5);
        let truth = std::mem::replace(&mut clip[2], jolted(2, jolt));
        let best = brought(&clip[3], hand(3.), hand(2.));
        let best = apart(&best, &truth, 24);
        for fine in [false, true] {
            eprint!("{what}, High Quality {fine}, at best {best:.4}: ");
            let got = draw(&clip, 2, high(fine), PLAIN);
            assert!(nearer(&clip[2], &got, &truth, 24) > better);
            assert!(
                nearer(&clip[2], &got, &truth, 0) > better * 0.6,
                "with its rim"
            );
            assert!(apart(&got, &truth, 24) < off * best, "{what}: misplaced");
            let brighter = light(&got, 24) / light(&truth, 24);
            assert!(
                (brighter - 1.).abs() < 0.02,
                "{what}: {brighter} times the light"
            );
            assert!(got.data.iter().all(|c| c[3] == 1.));
        }
    }
}

/// A tripod that is hit: the frames beside show all of this one, and up to its edges it is
/// mended, although a part of what was smeared over them came from beyond.
#[test]
fn up_to_the_edges() {
    if context().is_none() {
        return;
    }
    let shot = |jolt| scene().shot(SIZE, way(Camera::at(0., 0.), jolt), nothing);
    let truth = shot(([0.; 2], 0.));
    let rim = |p: &Pixels| {
        let [all, inner] = [0, 16].map(|edge| {
            let area = truth.rect.inflate(-edge).area() as f32;
            (apart(p, &truth, edge).powi(2) * area, area)
        });
        ((all.0 - inner.0) / (all.1 - inner.1)).sqrt()
    };
    for (what, jolt) in [("large", LARGE), ("middle", MIDDLE)] {
        let mut clip = vec![truth.clone(); 5];
        clip[2] = shot(jolt);
        let got = draw(&clip, 2, vec![], PLAIN);
        eprint!("{what}, inside: ");
        assert!(nearer(&clip[2], &got, &truth, 16) > 8.);
        let [before, after] = [&clip[2], &got].map(rim);
        eprintln!(
            "{what}, its rim: {before:.4} -> {after:.4}: 1/{:.1}",
            before / after
        );
        assert!(before > 8. * after, "{what}: the rim stays smeared");
    }
}

/// What is sharp, or as smeared as the frames around it, comes back to the last bit.
#[test]
fn frames_without_a_jolt_stay_as_they_are() {
    if context().is_none() {
        return;
    }
    let mut clips = vec![("a pan", pan(5))];
    // All of them smeared by the same movement.
    let fast = |t: usize| Camera::at(17. * t as f64, 4. * t as f64);
    let smeared = |t| scene().shot(SIZE, [fast(t), fast(t + 1)], nothing);
    clips.push(("a fast pan", (0..5).map(smeared).collect()));
    // It starts: each is smeared more than the one before.
    let speeds = [0., 0., 8., 16., 16.];
    let mut x = 0.;
    let starts = speeds.map(|speed| {
        let from = Camera::at(x, 0.);
        x += speed;
        scene().shot(SIZE, [from, Camera::at(x, 0.)], nothing)
    });
    clips.push(("a pan that starts", starts.to_vec()));
    let mut stops = starts.to_vec();
    stops.reverse();
    clips.push(("a pan that stops", stops));
    // Another shot from the middle frame on, and up to it.
    let other = |t: usize| {
        let y = 70. + 2. * t as f64;
        scene().shot(SIZE, [Camera::at(-60., y), Camera::at(-50., y)], nothing)
    };
    let cut = |at: usize| (0..5).map(move |t| if t < at { sharp(t) } else { other(t) });
    clips.push(("a cut before it", cut(2).collect()));
    clips.push(("a cut after it", cut(3).collect()));
    for (what, clip) in clips {
        for depth in [8, 16, 32] {
            let got = draw(&clip, 2, high(depth == 16), How { depth, ..PLAIN });
            let own = match depth {
                32 => clip[2].clone(),
                _ => stored(&clip[2]),
            };
            assert!(got.data == own.data, "{what} at {depth} bpc");
        }
    }
}

/// A frame of black or of light, or one that fades to another, is none of a jolt.
#[test]
fn a_flash_is_no_jolt() {
    if context().is_none() {
        return;
    }
    let fades = [
        ("black", 0., 0.),
        ("nearly black", 0.02, 0.),
        ("white", 0., 1.),
        ("nearly white", 0.05, 0.95),
    ];
    for (what, by, plus) in fades {
        let mut clip = pan(5);
        clip[2] = clip[2].map(|[r, g, b, a]| [r * by + plus, g * by + plus, b * by + plus, a]);
        let got = draw(&clip, 2, vec![], PLAIN);
        assert!(got.data == stored(&clip[2]).data, "{what}");
    }
}

/// What goes its own way in front of the scene lies elsewhere in the other frames: it is not
/// brought along from there.
#[test]
fn what_moves_on_its_own_leaves_no_ghost() {
    if context().is_none() {
        return;
    }
    // A disk with stripes that crosses the picture.
    let middle = |t: f64| [90. + 34. * t, 150. - 21. * t];
    let disk = |t: usize| {
        move |u: f64, v: f64, _: f64| {
            let [x, y] = middle(t as f64);
            let [x, y] = [u - x, v - y];
            (x.hypot(y) < 26.).then(|| match ((x + 100.) / 7.) as i32 % 2 {
                0 => [0.95, 0.9, 0.2],
                _ => [0.1, 0.1, 0.5],
            })
        }
    };
    let frame = |t: usize, jolt| scene().shot(SIZE, way(hand(t as f64), jolt), disk(t));
    let none = ([0.; 2], 0.);
    let mut clip: Vec<_> = (0..5).map(|t| frame(t, none)).collect();
    let truth = std::mem::replace(&mut clip[2], frame(2, MIDDLE));
    for fine in [false, true] {
        let got = draw(&clip, 2, high(fine), PLAIN);
        assert!(
            nearer(&clip[2], &got, &truth, 0) > 1.5,
            "the scene is mended"
        );
        // Where the disk is in this frame, and in the ones beside it.
        for t in 1..4 {
            let ([x, y], at) = (middle(t as f64), hand(t as f64).at);
            let [x, y] = [x - at[0], y - at[1]].map(|v| v.round() as i32);
            let part = IRect::new(x - 36, y - 36, x + 36, y + 36);
            let cut = |p: &Pixels| Pixels::new(part, |x, y| p.get(x, y));
            let better = nearer(&cut(&clip[2]), &cut(&got), &cut(&truth), 0);
            assert!(better > 1., "a ghost of the disk of frame {t}");
        }
    }
}

/// A cut right beside the jolted frame: only the frames of its own shot mend it.
#[test]
fn nothing_comes_from_another_shot() {
    if context().is_none() {
        return;
    }
    let other = |t: usize| {
        let c = Camera::at(-60., 70. + 2. * t as f64);
        scene().shot(SIZE, [c, c], nothing)
    };
    for (what, jolt) in [("large", LARGE), ("middle", MIDDLE)] {
        for before in [true, false] {
            let mut clip = pan(5);
            let truth = std::mem::replace(&mut clip[2], jolted(2, jolt));
            let own = clip.clone();
            let foreign = if before { 0..2 } else { 3..5 };
            foreign.for_each(|t| clip[t] = other(t));
            let got = draw(&clip, 2, vec![], PLAIN);
            eprint!("{what}, a cut before it {before}: ");
            assert!(nearer(&clip[2], &got, &truth, 40) > 4.5);
            // As at an end of the layer, where these frames are missing.
            let (from, to) = if before { (2, 5) } else { (0, 3) };
            let alone = draw(&own[from..to], 2 - from, vec![], PLAIN);
            assert!(
                apart(&got, &alone, 0) < 0.1 * apart(&clip[2], &truth, 0),
                "something of the other shot shows"
            );
        }
    }
}

/// Jolts that last: 5 frames mend two smeared ones in a row, 7 mend three, 9 four.
#[test]
fn blur_duration_is_how_long_a_jolt_may_last() {
    if context().is_none() {
        return;
    }
    let jolts = [MIDDLE, ([12., 5.], 0.), ([4., -14.], 0.), ([-11., -8.], 0.)];
    for (option, last) in [(1, 2), (2, 3), (3, 4)] {
        for long in [last, last + 1].into_iter().filter(|n| *n < 5) {
            let mut clip = pan(9);
            for i in 0..long {
                clip[3 + i] = jolted(3 + i, jolts[i]);
            }
            for i in 0..long {
                let got = draw(&clip, 3 + i, vec![(1, Value::Int(option))], PLAIN);
                eprint!("option {option}, {long} smeared, number {i}: ");
                let better = nearer(&clip[3 + i], &got, &sharp(3 + i), 24);
                assert!(better > 4.8 || long > last);
            }
        }
    }
}

/// At the ends of a layer there are frames on one side only, and with little memory for
/// pictures one alone.
#[test]
fn it_works_with_fewer_frames() {
    if context().is_none() {
        return;
    }
    for (frames, at, pictures) in [
        (5, 0, usize::MAX),
        (5, 4, usize::MAX),
        (5, 1, usize::MAX),
        (2, 0, usize::MAX),
        (2, 1, usize::MAX),
        (5, 2, 1),
        (5, 2, 0),
        (5, 2, 3),
    ] {
        let mut clip = pan(frames);
        clip[at] = jolted(at, MIDDLE);
        let got = draw(&clip, at, vec![], How { pictures, ..PLAIN });
        eprint!("frame {at} of {frames}, room for {pictures}: ");
        assert!(nearer(&clip[at], &got, &sharp(at), 24) > 4.8);
    }
    // Alone there is nothing to mend it with.
    let clip = [jolted(0, MIDDLE)];
    assert!(draw(&clip, 0, vec![], PLAIN).data == stored(&clip[0]).data);
    // Neither is there when all the others are the same picture.
    let clip = vec![jolted(0, MIDDLE); 5];
    assert!(draw(&clip, 2, vec![], PLAIN).data == stored(&clip[2]).data);
}

/// A clip of 15 frames per second in a composition of 30 shows each frame twice: the longer
/// durations reach the sharp ones.
#[test]
fn repeated_frames_are_not_taken_for_sharp_ones() {
    if context().is_none() {
        return;
    }
    let mut clip = pan(5);
    clip[2] = jolted(2, MIDDLE);
    let twice: Vec<_> = clip.iter().flat_map(|p| [p.clone(), p.clone()]).collect();
    for at in [4, 5] {
        let got = draw(&twice, at, vec![(1, Value::Int(2))], PLAIN);
        assert!(nearer(&clip[2], &got, &sharp(2), 24) > 4.8);
    }
}

/// `p` where `alpha` (of a pixel) lets it through.
fn masked(p: &Pixels, alpha: impl Fn(i32, i32) -> f32) -> Pixels {
    Pixels::new(p.rect, |x, y| {
        let a = alpha(x, y);
        p.get(x, y).map(|v| v * a)
    })
}

/// How much of the pixel at `x`, `y` an ellipse around `c` covers, its edge as soft as that.
fn ellipse(c: [f64; 2], [rx, ry]: [f64; 2], soft: f64) -> impl Fn(i32, i32) -> f32 {
    move |x, y| {
        let [u, v] = [
            (f64::from(x) + 0.5 - c[0]) / rx,
            (f64::from(y) + 0.5 - c[1]) / ry,
        ];
        ((1. - u.hypot(v)) * rx.min(ry) / soft + 0.5).clamp(0., 1.) as f32
    }
}

#[test]
fn transparent_layers() {
    if context().is_none() {
        return;
    }
    let mut clip = pan(5);
    let truth = std::mem::replace(&mut clip[2], jolted(2, MIDDLE));
    // A mask that stands still: neither side of it changes.
    let mask = ellipse([190., 100.], [130., 80.], 12.);
    let still: Vec<_> = clip.iter().map(|p| masked(p, &mask)).collect();
    let got = draw(&still, 2, vec![], PLAIN);
    let truth = masked(&truth, &mask);
    assert!(nearer(&still[2], &got, &truth, 0) > 3.);
    let same_alpha = |a: &Pixels, b: &Pixels| a.data.iter().zip(&b.data).all(|(a, b)| a[3] == b[3]);
    assert!(same_alpha(&got, &stored(&still[2])));

    // Something cut out of a shot: its outline is smeared as well.
    let cut = |t: usize, jolt: Jolt| {
        let steps = if jolt.0 == [0.; 2] { 1 } else { 24 };
        let mut sum = vec![[0f32; 4]; (SIZE[0] * SIZE[1]) as usize];
        for i in 0..steps {
            let part = (f64::from(i) + 0.5) / f64::from(steps) - 0.5;
            let c = hand(t as f64);
            let c = Camera::at(c.at[0] + jolt.0[0] * part, c.at[1] + jolt.0[1] * part);
            let shot = scene().shot(SIZE, [c, c], nothing);
            let mask = ellipse([190. - c.at[0], 100. - c.at[1]], [110., 70.], 2.);
            for (sum, c) in sum.iter_mut().zip(masked(&shot, mask).data) {
                for k in 0..4 {
                    sum[k] += c[k] / steps as f32;
                }
            }
        }
        Pixels {
            rect: IRect::from_size(SIZE[0], SIZE[1]),
            data: sum,
        }
    };
    let none = ([0.; 2], 0.);
    let mut clip: Vec<_> = (0..5).map(|t| cut(t, none)).collect();
    let truth = std::mem::replace(&mut clip[2], cut(2, MIDDLE));
    let got = draw(&clip, 2, vec![], PLAIN);
    assert!(nearer(&clip[2], &got, &truth, 0) > 2.7);
    let [own, mended, unsmeared] = [&clip[2], &got, &truth].map(|p| p.map(|c| [c[3]; 4]));
    assert!(nearer(&own, &mended, &unsmeared, 0) > 5., "its outline");
    for c in &got.data {
        assert!(c[3] <= 1. && c.iter().all(|v| *v >= 0.), "{c:?}");
        assert!(
            c[..3].iter().all(|v| *v <= c[3] + 1e-3),
            "{c:?}: brighter than white"
        );
    }

    // A hole there is in this frame alone, or in the others alone, is as it was.
    let mut clip = pan(5);
    clip[2] = jolted(2, MIDDLE);
    let hole = ellipse([200., 110.], [60., 40.], 2.);
    for own in [true, false] {
        let holed: Vec<_> = (clip.iter().enumerate())
            .map(|(t, p)| match (t == 2) == own {
                true => masked(p, |x, y| 1. - hole(x, y)),
                false => p.clone(),
            })
            .collect();
        let got = draw(&holed, 2, vec![], PLAIN);
        assert!(
            same_alpha(&got, &stored(&holed[2])),
            "a hole in this one: {own}"
        );
    }
}

/// 8 and 16 bpc, 32 bpc with lights brighter than white, and linear light.
#[test]
fn every_depth() {
    if context().is_none() {
        return;
    }
    let mut clip = pan(5);
    let truth = std::mem::replace(&mut clip[2], jolted(2, MIDDLE));
    for depth in [8, 16, 32] {
        let got = draw(&clip, 2, vec![], How { depth, ..PLAIN });
        assert!(nearer(&clip[2], &got, &truth, 24) > 4.8, "{depth} bpc");
    }
    let to_light = |p: &Pixels| p.map(|[r, g, b, a]| [r.powf(2.4), g.powf(2.4), b.powf(2.4), a]);
    let lit: Vec<_> = clip.iter().map(to_light).collect();
    let how = How {
        depth: 32,
        linear: true,
        ..PLAIN
    };
    let got = draw(&lit, 2, vec![], how);
    assert!(
        nearer(&lit[2], &got, &to_light(&truth), 24) > 4.2,
        "linear light"
    );
}

/// How steep the finest edges are.
fn detail(p: &Pixels) -> f32 {
    let r = p.rect.inflate(-24);
    let mut sum = 0.;
    for y in r.y0..r.y1 {
        for x in r.x0..r.x1 {
            let [a, b, c] = [p.get(x, y), p.get(x + 1, y), p.get(x, y + 1)];
            sum += (a[1] - b[1]).powi(2) + (a[1] - c[1]).powi(2);
        }
    }
    (sum / r.area() as f32).sqrt()
}

/// Strength: none, half of the way, all of it, and the detail exaggerated a little.
#[test]
fn strength() {
    if context().is_none() {
        return;
    }
    let mut clip = pan(5);
    let truth = std::mem::replace(&mut clip[2], jolted(2, MIDDLE));
    let own = stored(&clip[2]);
    let [none, half, all, more] =
        [0., 50., 100., 200.].map(|percent| draw(&clip, 2, of(3, percent), PLAIN));
    assert!(none.data == own.data);
    let middle = Pixels::new(all.rect, |x, y| {
        let (a, b) = (own.get(x, y), all.get(x, y));
        std::array::from_fn(|k| (a[k] + b[k]) / 2.)
    });
    assert!(apart(&half, &middle, 0) < 1e-3);
    let [d_own, d_true, d_all, d_more] = [&own, &truth, &all, &more].map(detail);
    eprintln!(
        "detail: {d_own:.4} smeared, {d_true:.4} true, {d_all:.4} at 100 %, {d_more:.4} at 200 %"
    );
    assert!(d_own < 0.5 * d_true && d_all > 0.8 * d_true && d_all < d_true);
    assert!(d_more > 1.1 * d_true && d_more < 1.6 * d_true, "a little");
    assert!(nearer(&own, &more, &truth, 24) > 2.2);
    assert!((light(&more, 24) / light(&truth, 24) - 1.).abs() < 0.04);
}

/// Shake Sensitivity: how much less sharp than its neighbours a frame has to be.
#[test]
fn shake_sensitivity() {
    if context().is_none() {
        return;
    }
    // From where on a smear of so many pixels is one.
    for (jolt, from) in [(([0.5, 2.], 0.), 50.), (([6., 2.], 0.), 25.), (LARGE, 10.)] {
        let mut clip = pan(5);
        let truth = std::mem::replace(&mut clip[2], jolted(2, jolt));
        for percent in [0., 10., 25., 50., 100.] {
            let got = draw(&clip, 2, of(4, percent), PLAIN);
            if percent < from {
                assert!(got.data == stored(&clip[2]).data, "{jolt:?} at {percent} %");
            } else {
                assert!(
                    nearer(&clip[2], &got, &truth, 24) > 1.3,
                    "{jolt:?} at {percent} %"
                );
            }
        }
    }
    // However sensitive, a frame that is as sharp as the others is.
    let got = draw(&pan(5), 2, of(4, 100.), PLAIN);
    assert!(got.data == stored(&sharp(2)).data);
}

/// The light goes up and down (a lamp that flickers, an aperture): the frame keeps its own.
#[test]
fn a_darker_frame_stays_as_dark() {
    if context().is_none() {
        return;
    }
    for by in [0.6f32, 0.8, 1.25] {
        let mut clip = pan(5);
        let dark = |p: Pixels| p.map(|[r, g, b, a]| [r * by, g * by, b * by, a]);
        let truth = dark(sharp(2));
        clip[2] = dark(jolted(2, MIDDLE));
        let got = draw(&clip, 2, vec![], How { depth: 32, ..PLAIN });
        assert!(nearer(&clip[2], &got, &truth, 24) > 4., "{by}");
        let brighter = light(&got, 24) / light(&truth, 24);
        assert!(
            (brighter - 1.).abs() < 0.02,
            "{by}: {brighter} times the light"
        );
    }
}

/// Grain in every frame.
#[test]
fn grain() {
    if context().is_none() {
        return;
    }
    let mut rng = Rng(7);
    let mut grained = |p: Pixels| Pixels {
        rect: p.rect,
        data: (p.data.iter())
            .map(|c| {
                let n = ((rng.next() + rng.next() + rng.next()) / 3. - 0.5) as f32 * 0.12;
                [c[0] + n, c[1] + n, c[2] + n, 1.].map(|v| v.clamp(0., 1.))
            })
            .collect(),
    };
    let mut clip: Vec<_> = pan(5).into_iter().map(&mut grained).collect();
    let got = draw(&clip, 2, vec![], PLAIN);
    assert!(got.data == stored(&clip[2]).data);
    clip[2] = grained(jolted(2, MIDDLE));
    let got = draw(&clip, 2, vec![], PLAIN);
    assert!(nearer(&clip[2], &got, &sharp(2), 24) > 3.1);
}

/// Layers of any size, and frames that are not of the size of this one.
#[test]
fn any_size() {
    if context().is_none() {
        return;
    }
    for size in [
        [1, 1],
        [15, 200],
        [16, 16],
        [17, 131],
        [400, 18],
        [3000, 20],
        [33, 1100],
    ] {
        let clip: Vec<_> = (0..5)
            .map(|t: i32| {
                let rect = IRect::from_size(size[0], size[1]);
                Pixels::new(rect, |x, y| {
                    // Lines, smeared in the middle frame.
                    let n = if t == 2 { 9 } else { 1 };
                    let at = |i: i32| (x + i + t).rem_euclid(13) < 6 || (y + i).rem_euclid(17) < 5;
                    let v = (0..n).filter(|i| at(*i)).count() as f32 / n as f32;
                    [v, v * 0.7, v * 0.4, 1.]
                })
            })
            .collect();
        for fine in [false, true] {
            let got = draw(&clip, 2, high(fine), PLAIN);
            assert_eq!(got.rect, clip[2].rect);
            assert!(got.data.iter().flatten().all(|v| v.is_finite()));
        }
    }
}
