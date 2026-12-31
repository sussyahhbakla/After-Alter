mod common;
use bae_model::Value;
use bae_render::IRect;
use common::*;

#[test]
fn ae_generator_burn_black_channel_on_white() {
    let Some(gpu) = context() else { return };
    let rect = IRect::from_size(4, 4);
    let src = Pixels::new(rect, |_, _| [0.5, 0., 0.75, 1.]);
    let out = run(
        &gpu,
        F32,
        builtin("ADBE Solid Composite"),
        vec![(4, Value::Int(11))],
        &src,
        rect,
        1.,
    );
    assert_eq!(out.get(1, 1), [1., 0., 1., 1.]);
}

#[test]
fn channel_aliases_preserve_alpha_and_share_blend_operations() {
    let Some(gpu) = context() else { return };
    let r = IRect::from_size(4, 3);
    let c = Pixels::new(r, |_, _| [0.125, 0.25, 0.375, 0.5]);
    let render = |name: &str, params| run(&gpu, F32, builtin(name), params, &c, r, 1.);
    let swap = render(
        "ADBE Set Channels",
        vec![(2, Value::Int(3)), (6, Value::Int(1))],
    );
    assert_eq!(swap.get(1, 1), [0.375, 0.25, 0.125, 0.5]);
    let gain = render(
        "ADBE Arithmetic",
        vec![(1, Value::Int(4)), (2, Value::Float(51.))],
    );
    assert!((gain.get(1, 1)[0] - 0.225).abs() < 0.00001);
    let opaque = render("ADBE Solid Composite", vec![]);
    assert_eq!(opaque.get(1, 1), [0.625, 0.75, 0.875, 1.]);
}

/// Solid Composite with Color [0.8, 0.5, 0.2] at 60 % on three colours in AE 26.2.1.
#[test]
fn solid_composite_blends_as_in_after_effects() {
    let Some(gpu) = context() else { return };
    let colors = [[242, 204, 26], [26, 64, 179], [187, 57, 94]];
    let input = Pixels::new(IRect::from_size(3, 1), |x, _| {
        let [r, g, b] = colors[x as usize].map(|v| v as f32 / 255.);
        [r, g, b, 1.]
    });
    // By Blending Mode: Color Dodge, Color Burn, Difference, a separator, Hue,
    // Saturation, Color and Luminosity.
    for (mode, want) in [
        (10, [[255, 255, 35], [136, 103, 104], [255, 99, 49]]),
        (11, [[222, 160, 0], [0, 0, 81], [213, 0, 0]]),
        (15, [[120, 127, 5], [96, 13, 148], [65, 20, 63]]),
        (17, colors),
        (18, [[202, 170, 24], [103, 110, 134], [211, 82, 118]]),
        (19, [[232, 157, 16], [218, 65, 65], [197, 99, 67]]),
        (20, [[208, 171, 0], [71, 109, 224], [212, 82, 119]]),
        (21, [[251, 190, 73], [88, 57, 57], [172, 75, 43]]),
    ] {
        let params = vec![
            (2, Value::Color([0.8, 0.5, 0.2, 1.])),
            (3, Value::Float(60.)),
            (4, Value::Int(mode)),
        ];
        let fx = builtin("ADBE Solid Composite");
        let out = run(&gpu, F32, fx, params, &input, input.rect, 1.);
        for (x, want) in want.into_iter().enumerate() {
            let got = out.get(x as i32, 0).map(|v| 255. * v);
            let near = (0..3).all(|i| (got[i] - want[i] as f32).abs() < 2.5);
            assert!(near && got[3] == 255., "{mode}: {got:?}, AE {want:?}");
        }
    }
}

#[test]
fn input_region_matches_the_sampling_operation() {
    let layer = IRect::new(-8, 4, 120, 68);
    let tile = IRect::new(10, 20, 14, 24);
    for (name, values, expected) in [
        ("ADBE Set Channels", vec![], tile),
        ("ADBE Arithmetic", vec![], tile),
    ] {
        let effect = instance(name, values);
        let params = bae_render::EffectParams {
            layer_bounds: layer,
            ..bae_render::EffectParams::new(&effect)
        };
        assert_eq!(
            builtin(name).effect().input_roi(&params, tile),
            expected,
            "{name}"
        );
    }
}

fn with_source(
    gpu: &std::sync::Arc<bae_gpu::GpuContext>,
    name: &str,
    params: Vec<(u32, Value)>,
    base: [f32; 4],
    source: &Pixels,
) -> [f32; 4] {
    let fx = builtin(name);
    let inst = instance(name, params);
    let p = bae_render::EffectParams {
        layer_bounds: source.rect,
        float: true,
        ..bae_render::EffectParams::new(&inst)
    };
    let dep = fx.effect().layer_dependencies(&p).pop().unwrap();
    let mut target = bae_effects::Standalone::new(gpu.clone(), F32);
    target.set_effect_inputs(vec![(dep, source.upload(gpu, F32))], vec![]);
    let input = Pixels::new(source.rect, |_, _| base).upload(gpu, F32);
    let out = fx.render(&mut target, &p, &input, source.rect).unwrap();
    target.finish().unwrap();
    Pixels::download(gpu, &out).get(0, 0)
}

#[test]
fn calculations_masks_the_second_layer_before_blending() {
    let Some(gpu) = context() else { return };
    let source = Pixels::new(IRect::from_size(4, 3), |_, _| [0., 0.5, 0., 0.5]);
    for (mode, expected) in [
        (1, [0.4375, 0.125, 0., 0.5625]),
        (2, [0., 0.125, 0., 0.125]),
        (31, [0.0625, 0., 0., 0.0625]),
    ] {
        let params = vec![(8, Value::Float(0.5)), (12, Value::Int(mode))];
        let got = with_source(
            &gpu,
            "ADBE Calculations",
            params,
            [0.5, 0., 0., 0.5],
            &source,
        );
        assert_eq!(got, expected, "mode {mode}");
    }
}

#[test]
fn channel_combiner_converts_the_whole_second_layer() {
    let Some(gpu) = context() else { return };
    let source = Pixels::new(IRect::from_size(4, 3), |_, _| [0.25, 0., 0., 0.25]);
    let params = vec![(2, Value::Bool(true))];
    let got = with_source(
        &gpu,
        "ADBE Channel Combiner",
        params,
        [0., 1., 0., 1.],
        &source,
    );
    assert_eq!(got, [0., 0.125, 0.25, 0.25]);
}

#[test]
fn compound_arithmetic_selects_whole_colors_and_uses_the_right_light_source() {
    let Some(gpu) = context() else { return };
    let source = Pixels::new(IRect::from_size(4, 3), |_, _| [0., 0.75, 0., 1.]);
    let base = [0.75, 0., 0., 1.];
    for (op, expected) in [
        (9, [0., 0.75, 0., 1.]),
        (10, base),
        (14, [0., 0.5, 0., 1.]),
        (15, [0.5, 0., 0., 1.]),
    ] {
        let got = with_source(
            &gpu,
            "ADBE Compound Arithmetic",
            vec![(2, Value::Int(op))],
            base,
            &source,
        );
        assert_eq!(got, expected, "operator {op}");
    }
}

#[test]
fn arithmetic_limits_blocks_and_slices_channels_at_zero() {
    let Some(gpu) = context() else { return };
    let rect = IRect::from_size(4, 3);
    let c = [0.125, 0., 0.375, 0.5];
    let black = [0., 0., 0., 0.5];
    let input = Pixels::new(rect, |_, _| c);
    for (op, want) in [
        (7, c),
        (8, black),
        (9, black),
        (10, c),
        (11, [0.5, 0., 0.5, 0.5]),
    ] {
        let params = vec![(1, Value::Int(op))];
        let got = run(
            &gpu,
            F32,
            builtin("ADBE Arithmetic"),
            params,
            &input,
            rect,
            1.,
        );
        assert_eq!(got.get(0, 0), want, "operator {op}");
    }
}

#[test]
fn color_link_averages_all_levels_and_keeps_sampled_alpha() {
    let Some(gpu) = context() else { return };
    let source = Pixels::new(IRect::from_size(4, 4), |x, _| {
        if x == 0 {
            [1., 0., 0., 1.]
        } else {
            [0., 0., 0., 0.]
        }
    });
    for (sample, expected) in [(1, [1., 0., 0., 1.]), (8, [0.25; 4])] {
        let params = vec![(2, Value::Int(sample)), (6, Value::Float(37.5))];
        let got = with_source(&gpu, "ADBE Color Link", params, [0.; 4], &source);
        assert!(
            got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.005),
            "{got:?}"
        );
    }
}

#[test]
fn color_link_uses_premultiplied_difference_and_preserves_uniform_shadows() {
    let Some(gpu) = context() else { return };
    let rect = IRect::from_size(16, 16);
    let source = Pixels::new(rect, |_, _| [6., 10., 19., 255.].map(|v| v / 255.));
    let name = "ADBE Color Link";
    let fx = builtin(name);
    let input = Pixels::new(rect, |_, _| [0.5, 0., 0., 0.5]).upload(&gpu, F16);
    for (mode, expected) in [
        (1, [6, 10, 19, 255]),
        (15, [122, 10, 19, 255]),
        (16, [6, 10, 19, 255]),
    ] {
        let inst = instance(name, vec![(2, Value::Int(4)), (5, Value::Int(mode))]);
        let p = bae_render::EffectParams {
            layer_bounds: rect,
            whole: true,
            ..bae_render::EffectParams::new(&inst)
        };
        let dep = fx.effect().layer_dependencies(&p).pop().unwrap();
        let mut target = bae_effects::Standalone::new(gpu.clone(), F16);
        target.set_effect_inputs(vec![(dep, source.upload(&gpu, F16))], vec![]);
        let out = fx.render(&mut target, &p, &input, rect).unwrap();
        target.finish().unwrap();
        let got = Pixels::download(&gpu, &out).get(0, 0);
        assert_eq!(
            got.map(|v| (v * 255.).round() as i32),
            expected,
            "mode {mode}"
        );
    }
}
