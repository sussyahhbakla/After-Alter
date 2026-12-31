mod common;
use bae_model::Value;
use bae_render::{EffectParams, IRect};
use common::*;

#[test]
fn optics_render_an_offset_tile_and_channel_blur_preserves_other_channels() {
    let Some(gpu) = context() else { return };
    let rect = IRect::new(2, 3, 26, 25);
    let roi = IRect::new(4, 5, 22, 20);
    let input = Pixels::new(rect, |x, _| {
        if x < 12 {
            [0.8, 0.2, 0.1, 1.]
        } else {
            [0.1, 0.7, 0.2, 1.]
        }
    });
    let out = run(
        &gpu,
        F16,
        builtin("ADBE Channel Blur"),
        vec![(1, Value::Float(12.))],
        &input,
        roi,
        1.,
    );
    assert!(out.get(11, 10)[0] < 0.78);
    assert!((out.get(11, 10)[1] - 0.2).abs() < 0.001);
    for (name, id, amount) in [
        ("ADBE Camera Lens Blur", 1, 8.),
        ("ADBE Bilateral", 1, 3.),
        ("ADBE Smart Blur", 1, 3.),
        ("CC Radial Blur", 2, 30.),
        ("CC Radial Fast Blur", 2, 30.),
        ("CS CrossBlur", 1, 4.),
        ("CC Vector Blur", 2, 20.),
    ] {
        let out = run(
            &gpu,
            F16,
            builtin(name),
            vec![(id, Value::Float(amount))],
            &input,
            roi,
            1.,
        );
        assert!(out.get(10, 10).iter().all(|v| v.is_finite()), "{name}");
    }
}

#[test]
fn lens_map_at_the_focal_distance_keeps_detail() {
    let Some(gpu) = context() else { return };
    let rect = IRect::from_size(24, 24);
    let input = Pixels::new(rect, |x, _| {
        if x == 12 {
            [1., 1., 1., 1.]
        } else {
            [0., 0., 0., 1.]
        }
    });
    let fx = builtin("ADBE Camera Lens Blur");
    let inst = instance(
        &fx.info.match_name,
        vec![(
            10,
            Value::PrimRef(bae_model::PrimPath::new("/Comp/Depth").unwrap()),
        )],
    );
    let p = EffectParams::new(&inst);
    let dep = fx.effect().layer_dependencies(&p).remove(0);
    let image = input.upload(&gpu, F16);
    let mut target = bae_effects::Standalone::new(gpu.clone(), F16);
    for (depth, focused) in [(0., true), (1., false)] {
        let map = Pixels::new(rect, |_, _| [depth, depth, depth, 1.]);
        target.set_effect_inputs(vec![(dep.clone(), map.upload(&gpu, F16))], vec![]);
        let out = fx.render(&mut target, &p, &image, rect).unwrap();
        target.submit();
        let result = Pixels::download(&gpu, &out);
        if focused {
            assert_close(&result, &input, rect, 0.001, "in-focus depth");
        } else {
            assert!(result.get(12, 12)[0] < 0.8);
            assert!(result.get(11, 12)[0] > 0.01);
        }
    }
}

#[test]
fn a_lens_blur_map_gives_every_pixel_an_iris_of_its_own() {
    let Some(gpu) = context() else { return };
    let rect = IRect::new(-5, -3, 60, 40);
    let tile = IRect::new(13, 7, 41, 32);
    let input = Pixels::new(rect, |x, _| {
        if x >= 30 {
            [1., 0., 0., 1.]
        } else if x == 0 {
            [0., 0.25, 0., 0.5]
        } else {
            [0., 0., 0., 0.5]
        }
    });
    let depth = Pixels::new(rect, |x, _| {
        let d = f32::from(x >= 30);
        [d, d, d, 1.]
    });
    let fx = builtin("ADBE Camera Lens Blur");
    let inst = instance(
        &fx.info.match_name,
        vec![
            (1, Value::Float(20.)),
            (21, Value::Bool(true)),
            (
                10,
                Value::PrimRef(bae_model::PrimPath::new("/Comp/Depth").unwrap()),
            ),
        ],
    );
    let p = EffectParams {
        layer_bounds: rect,
        float: true,
        ..EffectParams::new(&inst)
    };
    let mut target = bae_effects::Standalone::new(gpu.clone(), F16);
    target.set_effect_inputs(
        vec![(
            fx.effect().layer_dependencies(&p).remove(0),
            depth.upload(&gpu, F16),
        )],
        vec![],
    );
    let image = input.upload(&gpu, F16);
    let mut render = |roi| {
        let out = fx.render(&mut target, &p, &image, roi).unwrap();
        target.finish().unwrap();
        Pixels::download(&gpu, &out)
    };
    let full = render(rect);
    assert_close(
        &full,
        &input,
        IRect::new(-4, 2, 5, 33),
        0.001,
        "focused line",
    );
    // (AE 26.2.1: what is in focus gets nothing from what is not beside it; that gets the
    // colours of both.)
    let sharp = full.get(29, 18);
    assert!(sharp[0] < 0.01 && sharp[3] < 0.51, "in focus {sharp:?}");
    let spill = full.get(30, 18);
    assert!((spill[0] - 0.62).abs() < 0.04, "out of focus {spill:?}");
    assert_close(&render(tile), &full, tile, 0.001, "depth tile");

    let flat = Pixels::new(rect, |_, _| [0.75, 0.375, 0., 0.75]);
    for name in ["ADBE Camera Lens Blur", "ADBE Bilateral", "ADBE Smart Blur"] {
        let mut params = vec![(1, Value::Float(24.))];
        if name == "ADBE Camera Lens Blur" {
            params.push((21, Value::Bool(true)));
        }
        let out = run(&gpu, F16, builtin(name), params, &flat, rect, 1.);
        assert_close(&out, &flat, rect, 0.001, name);
    }
}

/// AE 26.2.1, 32 bpc. A red impulse, then a step in straight colour and alpha.
#[test]
fn ae_channel_blur_filters_alpha_before_premultiplied_color() {
    let Some(gpu) = context() else { return };
    let fx = builtin("ADBE Channel Blur");
    let rect = IRect::new(-64, -4, 64, 5);
    let dot = Pixels::new(rect, |x, y| [f32::from(x == 0 && y == 0), 0., 0., 1.]);
    let horizontal = vec![(1, Value::Float(20.)), (6, Value::Int(2))];
    let line = run(&gpu, F32, fx, horizontal.clone(), &dot, rect, 1.);
    for (x, expected) in [(0, 0.04747168), (8, 0.03123432), (24, 0.00001402567)] {
        let actual = line.get(x, 0)[0];
        assert!((actual - expected).abs() < 1e-6, "x={x}: {actual}");
    }
    assert_eq!(line.get(0, 1)[0], 0.);
    for (amount, center) in [(0.5, 0.4125716), (1., 0.2470846), (2., 0.1082622)] {
        let result = run(
            &gpu,
            F32,
            fx,
            vec![(1, Value::Float(amount))],
            &dot,
            rect,
            1.,
        );
        assert!((result.get(0, 0)[0] - center).abs() < 1e-6);
    }
    let step = Pixels::new(rect, |x, _| {
        let (r, a) = if x < 0 {
            (200., 1.)
        } else {
            (60., 128. / 255.)
        };
        [a * r / 255., 0., 0., a]
    });
    let red = run(&gpu, F32, fx, horizontal, &step, rect, 1.);
    assert!((unpremultiply(red.get(0, 0))[0] - 0.8674).abs() < 0.0001);
    let both = vec![(1, Value::Float(20.)), (4, Value::Float(20.))];
    let result = run(&gpu, F32, fx, both, &step, rect, 1.);
    let pixel = unpremultiply(result.get(0, 0));
    assert!((pixel[0] - 0.5451).abs() < 0.0001, "{pixel:?}");
    assert!((pixel[3] - 0.7392).abs() < 0.0001, "{pixel:?}");
}

#[test]
fn ae_bilateral_blur_without_colorize_returns_gray_at_both_scales() {
    let Some(gpu) = context() else { return };
    let rect = IRect::from_size(60, 32);
    let source = Pixels::new(rect, |x, _| {
        if x < 30 {
            [0.4, 0.1, 0.05, 0.5]
        } else {
            [0., 0., 0.9, 1.]
        }
    });
    for radius in [3., 25.] {
        let params = vec![(1, Value::Float(radius)), (3, Value::Bool(false))];
        let out = run(
            &gpu,
            F16,
            builtin("ADBE Bilateral"),
            params,
            &source,
            rect,
            1.,
        );
        for (c, src) in out.data.iter().zip(&source.data) {
            assert_eq!(c[0], c[1]);
            assert_eq!(c[1], c[2]);
            assert_eq!(c[3], src[3]);
            assert!(c[0] > 0. && c[0] < c[3]);
        }
    }
}

#[test]
fn ae_smart_blur_threshold_is_per_channel_and_edges_face_right_and_down() {
    let Some(gpu) = context() else { return };
    let rect = IRect::from_size(48, 36);
    let input = Pixels::new(rect, |x, y| {
        if x < 24 && y < 18 {
            [62., 45., 40., 255.]
        } else {
            [6., 10., 19., 255.]
        }
        .map(|v| v / 255.)
    });
    let render = |mode: i64, radius, threshold| {
        let params = vec![
            (1, Value::Float(radius)),
            (2, Value::Float(threshold)),
            (3, Value::Int(mode)),
        ];
        run(
            &gpu,
            F16,
            builtin("ADBE Smart Blur"),
            params,
            &input,
            rect,
            1.,
        )
    };
    let mixed = render(1, 3., 50.);
    let [r, g, b, _] = mixed.get(23, 8).map(|v| v * 255.);
    assert!(
        (r - 62.).abs() < 3. && (g - 31.).abs() < 3. && (b - 31.).abs() < 3.,
        "{r} {g} {b}"
    );
    let wide = render(1, 50., 75.);
    assert!((wide.get(23, 8)[0] * 255. - 62.).abs() < 2.);
    let edges = render(2, 3., 25.);
    let overlay = render(3, 3., 25.);
    for (x, y) in [(23, 8), (10, 17)] {
        assert_eq!(edges.get(x, y), [1.; 4]);
        assert_eq!(overlay.get(x, y), [1.; 4]);
        assert_eq!(edges.get(x + 1, y + 1), [0., 0., 0., 1.]);
    }
}

#[test]
fn channel_blur_tiles_and_footage_keep_their_phase() {
    let Some(gpu) = context() else { return };
    let rect = IRect::new(-5, 7, 49, 44);
    let input = test_image(rect);
    for (dimensions, repeat, radii) in [
        (1, true, [2., 0., 7., 12.]),
        (1, false, [0., 8., 32., 80.]),
        (2, true, [0., 8., 32., 80.]),
        (3, true, [0., 8., 32., 80.]),
    ] {
        let roi = if repeat { rect } else { rect.inflate(3) };
        let mut params = vec![(5, Value::Bool(repeat)), (6, Value::Int(dimensions))];
        params.extend((1..=4).zip(radii.map(Value::Float)));
        let out = run(
            &gpu,
            F32,
            builtin("ADBE Channel Blur"),
            params.clone(),
            &input,
            roi,
            1.,
        );
        let tile = IRect::new(-1, 13, 22, 30);
        let part = run(
            &gpu,
            F32,
            builtin("ADBE Channel Blur"),
            params,
            &input,
            tile,
            1.,
        );
        assert_close(&part, &out, tile, 0.0001, "channel tile");
    }

    // A reduced-density source can start between native-grid coordinates. An
    // untouched colour ramp must keep its phase when another channel blurs.
    let source = Pixels::new(IRect::from_size(16, 12), |x, _| {
        [x as f32 / 16., 0.3, 0., 1.]
    });
    let mut image = source.upload(&gpu, F32);
    image.rect = IRect::new(-5, 3, 27, 27);
    image.pixel_scale = 2.;
    let roi = IRect::new(0, 8, 20, 22);
    let inst = instance("ADBE Channel Blur", vec![(2, Value::Float(8.))]);
    let p = EffectParams {
        layer_bounds: image.rect,
        float: true,
        ..EffectParams::new(&inst)
    };
    let mut target = bae_effects::Standalone::new(gpu.clone(), F32);
    let out = builtin("ADBE Channel Blur")
        .render(&mut target, &p, &image, roi)
        .unwrap();
    target.finish().unwrap();
    let want = Pixels::new(roi, |x, _| {
        [((x as f32 + 5.5) * 0.5 - 0.5) / 16., 0.3, 0., 1.]
    });
    assert_close(
        &Pixels::download(&gpu, &out),
        &want,
        roi,
        0.0001,
        "footage grid phase",
    );
}

#[test]
fn smart_blur_edge_only_keeps_full_resolution_edges_at_wide_radii() {
    let Some(gpu) = context() else { return };
    let rect = IRect::from_size(40, 32);
    let input = Pixels::new(rect, |x, y| {
        if x == 17 || y == 9 {
            [0.9, 0.2, 0.1, 1.]
        } else {
            [0.1, 0.3, 0.6, 1.]
        }
    });
    let edges = |radius: f64| {
        let params = vec![(1, Value::Float(radius)), (3, Value::Int(2))];
        run(
            &gpu,
            F16,
            builtin("ADBE Smart Blur"),
            params,
            &input,
            rect,
            1.,
        )
    };
    assert_close(&edges(24.), &edges(15.), rect, 0.001, "edge only");
}

/// CC Cross Blur over 48 x 32 pixels, each of its own color, the lower half half there:
/// what its plug-in draws in AE 26.2.1, premultiplied, 8 bits. (Mode, Radius X and Y,
/// Repeat Edge Pixels.)
#[test]
fn cross_blur_lays_one_blur_over_the_other_as_in_ae() {
    let Some(gpu) = context() else { return };
    let rect = IRect::from_size(48, 32);
    let input = Pixels::new(rect, |x, y| {
        let alpha = if y < 16 { 1. } else { 128. / 255. };
        let [r, g, b] = [x * 5 % 256, y * 7 % 256, (x + y) * 3 % 256].map(|v| v as f32 / 255.);
        [r * alpha, g * alpha, b * alpha, alpha]
    });
    let points = [(5, 4), (24, 9), (40, 15), (24, 16), (11, 27)];
    #[rustfmt::skip]
    let cases = [
        (1, 12., 5., true, [[26, 28, 28, 255], [120, 63, 99, 255], [179, 92, 147, 229], [73, 66, 72, 155], [28, 95, 57, 128]]),
        (1, 12., 0., true, [[26, 28, 28, 255], [120, 63, 99, 255], [200, 105, 165, 255], [60, 56, 60, 128], [28, 95, 57, 128]]),
        (2, 6., 4., true, [[50, 56, 54, 255], [240, 126, 198, 255], [255, 185, 255, 255], [145, 133, 144, 218], [55, 190, 114, 192]]),
        (3, 0., 9., true, [[48, 55, 52, 255], [182, 109, 158, 255], [233, 150, 209, 255], [127, 115, 125, 220], [52, 154, 102, 192]]),
        (4, 0., 9., true, [[2, 3, 3, 255], [58, 16, 39, 255], [167, 55, 118, 255], [80, 70, 79, 220], [31, 129, 69, 192]]),
        (5, 14., 0., false, [[32, 28, 31, 255], [120, 63, 99, 255], [200, 105, 165, 255], [90, 84, 90, 192], [42, 142, 86, 191]]),
        (6, 5., 8., false, [[25, 28, 27, 255], [120, 62, 99, 255], [200, 100, 163, 255], [104, 91, 101, 220], [40, 135, 82, 185]]),
    ];
    for (mode, x, y, repeat, want) in cases {
        let params = vec![
            (1, Value::Float(x)),
            (2, Value::Float(y)),
            (3, Value::Int(mode)),
            (4, Value::Bool(repeat)),
        ];
        let fx = builtin("CS CrossBlur");
        let got = run_depth(&gpu, F32, fx, params, &input, rect, 1., false);
        for ((px, py), want) in points.into_iter().zip(want) {
            let c = got.get(px, py).map(|v| v * 255.);
            assert!(
                c.iter().zip(want).all(|(a, b)| (a - b as f32).abs() < 2.1),
                "mode {mode}, {x} x {y}, at {px}, {py}: {c:?}, AE {want:?}"
            );
        }
    }
}

/// A blur of 30000 pixels spreads its layer over fifty thousand. For an effect that has to see
/// all of that the layer is drawn coarser, instead of taking tens of gigabytes, and the frame
/// says so. (Nothing of its light is left in the comp then, as with a blur there is room for.)
#[test]
fn a_picture_without_room_is_drawn_coarser() {
    use bae_render::{LayerContent, RenderComp, RenderLayer, RenderRequest, Renderer};
    let Some(gpu) = context() else { return };
    let mut renderer = Renderer::new(gpu.clone());
    bae_effects::register(
        &mut bae_model::EffectRegistry::new(),
        renderer.effects_mut(),
    );
    let main = bae_model::PrimPath::new("/comps/room").unwrap();
    let mut comp = RenderComp::new(main.clone(), 64, 64);
    let solid = LayerContent::Solid {
        color: [1.0, 0.5, 0.2, 1.0],
        width: 64,
        height: 64,
    };
    let mut layer = RenderLayer::new(main.child("a").unwrap(), solid);
    let wide = vec![(1, Value::Float(30000.0)), (3, Value::Bool(false))];
    layer.effects = vec![
        instance("ADBE Gaussian Blur 2", wide),
        instance("ADBE AutoContrast", Vec::new()),
    ];
    comp.layers = vec![layer];
    let request = RenderRequest {
        purpose: bae_render::RenderPurpose::Final,
        ..RenderRequest::full()
    };
    let frame = renderer.render_frame(&comp, &request).unwrap();
    let said: Vec<_> = (frame.effect_failures.iter())
        .map(|f| (f.effect.as_str(), f.message.as_str()))
        .collect();
    assert_eq!(said, [("/comps/room/a", bae_render::DRAWN_COARSER)]);
    let middle = Pixels::download(&gpu, &frame.image).get(32, 32);
    assert!(middle[3] < 0.01, "the blur is there: {middle:?}");
}

/// What one pixel's light becomes (AE 26.2.1, 32 bits, "Use Linear Working Space" off):
/// millionths of it, so many pixels across and down from it.
#[test]
fn a_point_of_light_becomes_the_iris_as_in_after_effects() {
    let Some(gpu) = context() else { return };
    let set = |radius: f64, shape: i64, round: f64, fringe: f64| {
        vec![
            (1, Value::Float(radius)),
            (3, Value::Int(shape)),
            (4, Value::Float(round)),
            (7, Value::Float(fringe)),
            (21, Value::Bool(false)),
            (22, Value::Bool(false)),
        ]
    };
    let draw = |size: i32, params: &[(u32, Value)]| {
        let rect = IRect::new(-size, -size, size + 1, size + 1);
        let input = Pixels::new(rect, |x, y| [f32::from(x == 0 && y == 0), 0., 0., 1.]);
        let lens = builtin("ADBE Camera Lens Blur");
        run(&gpu, F32, lens, params.to_vec(), &input, rect, 1.)
    };
    // Small ones, pixel by pixel. The edge pixels are the iris' own part of each, to the
    // quarter of one that After Effects itself goes by.
    #[rustfmt::skip]
    let small: [(_, i32, [f32; 6]); 11] = [
        (set(5., 4, 0., 0.), 0, [12479., 12479., 12479., 12479., 12479., 3915.]),
        (set(5., 4, 0., 0.), 3, [12479., 12479., 12479., 12479., 9298., 1419.]),
        (set(5., 4, 0., 0.), 4, [12479., 12479., 10864., 3964., 0., 0.]),
        (set(5., 4, 0., 0.), 5, [11255., 5921., 343., 0., 0., 0.]),
        (set(5., 4, 100., 0.), 0, [10451., 10451., 10451., 10451., 10451., 10451.]),
        (set(5., 4, 100., 0.), 3, [10451., 10451., 10451., 10451., 10164., 1721.]),
        (set(5., 4, 100., 0.), 5, [10451., 9550., 6599., 1680., 0., 0.]),
        (set(5., 4, 100., 500.), 0, [7689., 7689., 7689., 7689., 7689., 14815.]),
        (set(2.5, 4, 0., 0.), 0, [41531., 41531., 41531., 5212., 0., 0.]),
        (set(1., 4, 100., 0.), 0, [136583., 134976., 0., 0., 0., 0.]),
        (set(1., 4, 100., 0.), 1, [134976., 80878., 0., 0., 0., 0.]),
    ];
    for (params, y, row) in small {
        let out = draw(12, &params);
        let most = 0.25 * row.into_iter().fold(0., f32::max);
        for (x, ae) in (0..).zip(row) {
            for (x, y) in [(x, y), (-x, y), (x, -y)] {
                let ours = out.get(x, y)[0] * 1e6;
                assert!(
                    (ours - ae).abs() < most,
                    "{params:?} at {x}, {y}: {ours}, AE {ae}"
                );
            }
        }
    }
    // Wide ones: as even as After Effects', without a grain, and as wide.
    let turned = [(5, Value::Float(2.)), (6, Value::Float(20.))];
    let with = |mut params: Vec<(u32, Value)>| {
        params.extend(turned.clone());
        params
    };
    #[rustfmt::skip]
    let wide = [
        (set(144., 1, 0., 0.), 36.814, 0.02, vec![[0, 0], [70, 0], [-103, -50], [45, 50], [0, 110], [0, -62]], vec![[97, 0], [68, 50], [0, -84], [0, 158]]),
        (set(144., 6, 0., 0.), 16.922, 0.02, vec![[0, 0], [130, 0], [114, 50], [0, -130]], vec![[155, 0], [134, 50]]),
        (set(144., 4, 50., 0.), 16.915, 0.02, vec![[0, 0], [126, 0], [120, 50], [80, -100]], vec![[145, 0], [139, 50], [102, 100]]),
        (set(144., 4, 100., 500.), 13.140, 0.02, vec![[0, 0], [122, 0], [-112, 50], [0, 122]], vec![[155, 0], [0, 155]]),
        // (The ring, eleven pixels of it: its middle.)
        (set(144., 4, 100., 500.), 27.701, 0.1, vec![[139, 0], [-130, 50], [0, -139]], vec![]),
        // (All but nothing within its ring, the least sure.)
        (set(144., 1, 0., 500.), -14.123, 0.04, vec![[0, 0], [50, 0], [-78, -50], [0, 90]], vec![[100, 0]]),
        (with(set(144., 4, 0., 0.)), 9.212, 0.02, vec![[0, 0], [215, 0], [150, -50], [232, 50], [-80, 100]], vec![[252, 0], [184, -50], [-118, 100]]),
    ];
    for (params, ae, most, inside, outside) in wide {
        let out = draw(300, &params);
        for [x, y] in inside {
            let ours = out.get(x, y)[0] * 1e6;
            let what = format!("{params:?} at {x}, {y}: {ours}, AE {ae}");
            assert!((ours / ae - 1.).abs() < most, "{what}");
        }
        // (To what adding up as many floats leaves.)
        for [x, y] in outside {
            let ours = out.get(x, y)[0] * 1e6;
            assert!(
                ours.abs() < 0.05,
                "{params:?} at {x}, {y}: {ours}, AE nothing"
            );
        }
    }
}

#[test]
fn wide_smart_blur_does_not_repeat_a_thin_line() {
    let Some(gpu) = context() else { return };
    let rect = IRect::from_size(384, 32);
    let source = Pixels::new(rect, |x, _| {
        let v = if x == 192 { 136. } else { 128. };
        [v / 255., v / 255., v / 255., 1.]
    });
    for radius in [25., 50., 100.] {
        let params = vec![(1, Value::Float(radius)), (2, Value::Float(100.))];
        let out = run(
            &gpu,
            F32,
            builtin("ADBE Smart Blur"),
            params,
            &source,
            rect,
            1.,
        );
        // At this contrast all taps see the line. A second peak large
        // enough to survive rounding to 8 bpc would show a ghost.
        for x in 0..384 {
            let v = out.get(x, 16)[0] * 255.;
            assert!((v - 128.).abs() < 0.5, "radius {radius} at {x} gave {v}");
        }
    }
}
