#![cfg(feature = "media")]

use bae_gpu::transfer::ImageData;
use bae_gpu::wgpu::TextureFormat;
use bae_model::{FrameRate, PrimPath, Time, Value};
use bae_render::export::{ExportFormat, ExportJob, ExportSettings, export_frames};
use bae_render::fixture::SceneBuilder;
use bae_render::{
    AnimEvaluator, CompEvaluator, OutputAlpha, RenderPurpose, RenderRequest, Renderer,
};

const FPS: FrameRate = FrameRate::FPS_30;
const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn preview(renderer: &mut Renderer, scene: &SceneBuilder, comp: &PrimPath, frame: i64) -> Vec<u8> {
    let mut eval = AnimEvaluator::new(None).with_purpose(RenderPurpose::Preview);
    let comp = eval
        .evaluate(scene.stage(), comp, FPS.frame_to_time(frame))
        .unwrap();
    let request = RenderRequest {
        purpose: RenderPurpose::Preview,
        ..Default::default()
    };
    let result = renderer.render_frame(&comp, &request).unwrap();
    assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    renderer
        .read_rgba8(&result, OutputAlpha::Straight)
        .unwrap()
        .data
}

#[test]
fn stretched_footage_switches_boundaries_and_png_export() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    for (i, color) in [RED, BLUE].into_iter().enumerate() {
        bae_render::png_out::write_rgba8(
            &dir.path().join(format!("source_{i}.png")),
            &ImageData {
                width: 2,
                height: 2,
                format: TextureFormat::Rgba8Unorm,
                bytes_per_row: 8,
                data: color.repeat(4),
            },
        )
        .unwrap();
    }
    let mut scene = SceneBuilder::new();
    let comp = scene.comp("main", 2, 2, FPS, FPS.frame_to_time(6)).unwrap();
    let asset = scene
        .footage_asset(
            "source",
            &dir.path().join("source_0.png"),
            None,
            Some([2, 2]),
        )
        .unwrap();
    scene
        .set(&asset, "kind", Value::Enum("sequence".into()))
        .unwrap();
    scene
        .set(&asset, "frame_rate", Value::FrameRate(FPS))
        .unwrap();
    let layer = scene
        .layer(&comp, "source", "footage", Some(&asset))
        .unwrap();
    scene.set(&layer, "stretch", Value::Float(200.0)).unwrap();
    scene
        .set(&layer, "frame_blending", Value::Enum("frame_mix".into()))
        .unwrap();

    let mut renderer = Renderer::new(gpu);
    assert_eq!(preview(&mut renderer, &scene, &comp, 1), RED.repeat(4));
    scene
        .set(&comp, "frame_blending", Value::Bool(true))
        .unwrap();
    // At 200% stretch comp frame 1 lies halfway between red and blue.
    let mixed = preview(&mut renderer, &scene, &comp, 1);
    assert!(
        mixed
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[0].abs_diff(128) <= 1
                && p[1] == 0
                && p[2].abs_diff(128) <= 1
                && p[3] == 255),
        "{mixed:?}"
    );
    let first = preview(&mut renderer, &scene, &comp, 0);
    let last = preview(&mut renderer, &scene, &comp, 2);
    assert!(
        first[0] > 235 && first[2] < 20 && last[2] > 235 && last[0] < 20,
        "{first:?} {last:?}"
    );
    assert_eq!(preview(&mut renderer, &scene, &comp, 3), BLUE.repeat(4));

    scene
        .set(&comp, "frame_blending", Value::Bool(false))
        .unwrap();
    assert_eq!(preview(&mut renderer, &scene, &comp, 1), RED.repeat(4));
    scene
        .set(&comp, "frame_blending", Value::Bool(true))
        .unwrap();
    assert_eq!(preview(&mut renderer, &scene, &comp, 1), mixed);
    scene
        .set(&layer, "frame_blending", Value::Enum("off".into()))
        .unwrap();
    assert_eq!(preview(&mut renderer, &scene, &comp, 1), RED.repeat(4));
    scene
        .set(&layer, "frame_blending", Value::Enum("frame_mix".into()))
        .unwrap();

    // A reversed time-remap plays the same frames in the opposite order.
    scene.set(&layer, "stretch", Value::Float(100.0)).unwrap();
    scene
        .set(&layer, "time_remap_enabled", Value::Bool(true))
        .unwrap();
    scene
        .key(
            &layer,
            "time_remap",
            Time::ZERO,
            Value::Time(FPS.frame_to_time(1)),
        )
        .unwrap();
    scene
        .key(
            &layer,
            "time_remap",
            FPS.frame_to_time(2),
            Value::Time(Time::ZERO),
        )
        .unwrap();
    assert_eq!(preview(&mut renderer, &scene, &comp, 0), last);
    assert_eq!(preview(&mut renderer, &scene, &comp, 1), mixed);
    assert_eq!(preview(&mut renderer, &scene, &comp, 2), first);
    let path = dir.path().join("export.png");
    let job = ExportJob {
        stage: scene.stage(),
        comp: &comp,
        times: &[(Some(1), FPS.frame_to_time(1))],
        rate: FPS,
        request: &RenderRequest {
            purpose: RenderPurpose::Final,
            ..Default::default()
        },
        settings: &ExportSettings::new(ExportFormat::Png, &path),
        encoders: None,
        preview: None,
    };
    let out = export_frames(
        &mut renderer,
        &mut AnimEvaluator::new(None),
        &job,
        None,
        &mut |_| {},
    )
    .unwrap();
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(bae_render::png_out::read_rgba8(&path).unwrap().2, mixed);
}

/// Frame blending through a pre-comp, as measured in AE 26.2.1 with comps of
/// its own for each case: the footage in it blends by its own comp's switch and
/// its own; the comp above and the pre-comp layer do not count. (Measured in one
/// comp that was switched back and forth it looked otherwise: AE writes the
/// outer comp's switch to the inner one, `comp.set_switch`.) The
/// footage is a box that jumps from left to right between its two frames,
/// stretched to 200%, so frame 1 is half way.
#[test]
fn precomp_switches_blend_the_footage_inside() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let (w, h) = (160usize, 90usize);
    for (i, left) in [20usize, 100].into_iter().enumerate() {
        let mut data = [40u8, 50, 90, 255].repeat(w * h);
        for y in 25..65 {
            for x in left..left + 40 {
                data[(y * w + x) * 4..][..4].copy_from_slice(&[255; 4]);
            }
        }
        bae_render::png_out::write_rgba8(
            &dir.path().join(format!("box_{i}.png")),
            &ImageData {
                width: w as u32,
                height: h as u32,
                format: TextureFormat::Rgba8Unorm,
                bytes_per_row: w as u32 * 4,
                data,
            },
        )
        .unwrap();
    }
    let mut scene = SceneBuilder::new();
    let end = FPS.frame_to_time(6);
    let inner = scene.comp("inner", w as u32, h as u32, FPS, end).unwrap();
    let asset = scene
        .footage_asset(
            "box",
            &dir.path().join("box_0.png"),
            None,
            Some([w as u32, h as u32]),
        )
        .unwrap();
    scene
        .set(&asset, "kind", Value::Enum("sequence".into()))
        .unwrap();
    scene
        .set(&asset, "frame_rate", Value::FrameRate(FPS))
        .unwrap();
    let footage = scene.layer(&inner, "box", "footage", Some(&asset)).unwrap();
    scene.set(&footage, "stretch", Value::Float(200.0)).unwrap();
    let main = scene.comp("main", w as u32, h as u32, FPS, end).unwrap();
    let pre = scene.layer(&main, "pre", "pre_comp", Some(&inner)).unwrap();
    let mode = |on: bool| Value::Enum(if on { "frame_mix" } else { "off" }.into());
    let mut renderer = Renderer::new(gpu);
    let mut frame = |scene: &mut SceneBuilder,
                     [inner_on, footage_on, main_on, pre_on]: [bool; 4]| {
        scene
            .set(&inner, "frame_blending", Value::Bool(inner_on))
            .unwrap();
        scene
            .set(&footage, "frame_blending", mode(footage_on))
            .unwrap();
        scene
            .set(&main, "frame_blending", Value::Bool(main_on))
            .unwrap();
        scene.set(&pre, "frame_blending", mode(pre_on)).unwrap();
        preview(&mut renderer, scene, &main, 1)
    };
    // The box's centre on the left and on the right.
    let mixed = |data: &[u8]| {
        let at = |x: usize| data[(45 * w + x) * 4];
        match (at(40), at(120)) {
            (l, r) if l > 250 && r < 60 => false,
            (l, r) if (120..175).contains(&l) && (120..175).contains(&r) => true,
            other => panic!("{other:?}"),
        }
    };
    for (switches, blends) in [
        // inner comp, footage, main comp, pre-comp layer
        ([true, true, true, true], true),
        ([true, true, true, false], true),
        ([true, true, false, false], true),
        ([true, true, false, true], true),
        ([false, true, true, true], false),
        ([true, false, true, true], false),
        ([false, false, true, true], false),
    ] {
        let data = frame(&mut scene, switches);
        assert_eq!(mixed(&data), blends, "{switches:?}");
    }
}

#[test]
fn a_tall_png_keeps_its_layer_coordinates_at_both_ends() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("strip.png");
    let mut data = RED.repeat(16 * 15000);
    data.extend(BLUE.repeat(16 * 15000));
    bae_render::png_out::write_rgba8(
        &path,
        &ImageData {
            width: 16,
            height: 30000,
            format: TextureFormat::Rgba8Unorm,
            bytes_per_row: 64,
            data,
        },
    )
    .unwrap();
    let mut scene = SceneBuilder::new();
    let comp = scene.comp("main", 8, 8, FPS, FPS.frame_to_time(1)).unwrap();
    let asset = scene
        .footage_asset("strip", &path, None, Some([16, 30000]))
        .unwrap();
    let layer = scene
        .layer(&comp, "image", "footage", Some(&asset))
        .unwrap();
    scene
        .set(&layer, "transform:anchor_point", Value::Vec3([0.; 3]))
        .unwrap();
    let mut renderer = Renderer::new(gpu);
    for (offset, expected) in [(4., RED), (29988., BLUE)] {
        scene
            .set(
                &layer,
                "transform:position",
                Value::Vec3([-4., -offset, 0.]),
            )
            .unwrap();
        let pixels = preview(&mut renderer, &scene, &comp, 0);
        assert_eq!(&pixels[144..148], &expected);
    }
}

#[test]
#[ignore = "generates a 1920 by 30000 scroll and compares native footage pixels"]
fn a_scrolling_grid_is_as_sharp_as_the_original_crops() {
    use std::time::Instant;
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let mut scene = SceneBuilder::new();
    let mut make = |name: &str, first: usize, height: u32| {
        let path = dir.path().join(format!("{name}.png"));
        let mut data = Vec::with_capacity(height as usize * 1920 * 4);
        for y in first..first + height as usize {
            let pair = if y % 2 == 0 { [RED, BLUE] } else { [BLUE, RED] };
            let mut row = pair.repeat(960);
            row[y % 1920] = [0, 255, 0, 255];
            data.extend_from_slice(row.as_flattened());
        }
        bae_render::png_out::write_rgba8(
            &path,
            &ImageData {
                width: 1920,
                height,
                format: TextureFormat::Rgba8Unorm,
                bytes_per_row: 1920 * 4,
                data,
            },
        )
        .unwrap();
        let comp = scene
            .comp(name, 1920, 1080, FPS, FPS.frame_to_time(30))
            .unwrap();
        let asset = scene
            .footage_asset(&format!("{name}_asset"), &path, None, Some([1920, height]))
            .unwrap();
        let layer = scene
            .layer(&comp, "image", "footage", Some(&asset))
            .unwrap();
        scene
            .set(&layer, "transform:anchor_point", Value::Vec3([0.; 3]))
            .unwrap();
        (comp, layer)
    };
    let long = make("long", 0, 30000);
    let controls = [0, 14461, 28920].map(|y| (y, make(&format!("crop{y}"), y, 1080)));
    let short = make("short", 0, 2400);
    let mut renderer = Renderer::new(gpu.clone());
    let library = bae_render::footage::shared_media_library(&gpu).unwrap();
    let mut draw = |renderer: &mut Renderer,
                    (comp, layer): &(PrimPath, PrimPath),
                    y: usize,
                    purpose: RenderPurpose| {
        scene
            .set(
                layer,
                "transform:position",
                Value::Vec3([0., -(y as f64), 0.]),
            )
            .unwrap();
        let comp = AnimEvaluator::new(None)
            .with_purpose(purpose)
            .evaluate(scene.stage(), comp, Time::ZERO)
            .unwrap();
        let frame = renderer
            .render_frame(
                &comp,
                &RenderRequest {
                    purpose,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(frame.warnings.is_empty(), "{:?}", frame.warnings);
        frame
    };
    for (y, control) in &controls {
        for purpose in [RenderPurpose::Preview, RenderPurpose::Final] {
            let expected = draw(&mut renderer, control, 0, purpose);
            let actual = draw(&mut renderer, &long, *y, purpose);
            let mut read = |frame: &bae_render::RenderedFrame| {
                renderer
                    .read_rgba8(frame, OutputAlpha::Straight)
                    .unwrap()
                    .data
            };
            let (a, b) = (read(&expected), read(&actual));
            assert_eq!(a.len(), b.len());
            assert_eq!(
                a.iter().zip(b).position(|(&x, y)| x != y),
                None,
                "first different byte at scroll {y} ({purpose:?})"
            );
        }
    }
    for (name, item) in [("ordinary", &short), ("oversized", &long)] {
        draw(&mut renderer, item, 0, RenderPurpose::Preview);
        gpu.wait_idle().unwrap();
        let before = library.cache().stats();
        let start = Instant::now();
        for y in 1..=12 {
            draw(&mut renderer, item, y, RenderPurpose::Preview);
        }
        gpu.wait_idle().unwrap();
        let after = library.cache().stats();
        eprintln!(
            "{name} scroll {:.3} ms/frame, {} new cached frames, {} bytes in media cache",
            start.elapsed().as_secs_f64() * 1000. / 12.,
            after.frames.saturating_sub(before.frames),
            after.bytes
        );
        assert_eq!(after.frames, before.frames);
    }
}

#[test]
fn scaled_scrolls_still_use_native_pixels_above_the_reduced_density() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let mut scene = SceneBuilder::new();
    let mut renderer = Renderer::new(gpu);
    let mut draw = |height: u32, scale: u32| {
        let name = format!("grid_{height}_{scale}");
        let path = dir.path().join(format!("{name}.png"));
        let data = [RED.repeat(128), BLUE.repeat(128)]
            .concat()
            .repeat(height as usize / 2);
        bae_render::png_out::write_rgba8(
            &path,
            &ImageData {
                width: 128,
                height,
                format: TextureFormat::Rgba8Unorm,
                bytes_per_row: 512,
                data,
            },
        )
        .unwrap();
        let comp = scene
            .comp(&name, 64, 64, FPS, FPS.frame_to_time(1))
            .unwrap();
        let asset = scene
            .footage_asset(&format!("{name}_asset"), &path, None, Some([128, height]))
            .unwrap();
        let layer = scene
            .layer(&comp, "image", "footage", Some(&asset))
            .unwrap();
        scene
            .set(&layer, "transform:anchor_point", Value::Vec3([0.; 3]))
            .unwrap();
        scene
            .set(&layer, "transform:position", Value::Vec3([0.; 3]))
            .unwrap();
        let s = f64::from(scale);
        scene
            .set(&layer, "transform:scale", Value::Vec3([s, s, 100.]))
            .unwrap();
        preview(&mut renderer, &scene, &comp, 0)
    };
    for scale in [70, 55] {
        let a = draw(128, scale);
        let b = draw(30000, scale);
        // Filtered samples can round one level apart on Metal. Keep the
        // unscaled preview and final-render comparisons above byte-exact.
        assert_eq!(a.len(), b.len());
        let max_delta = a
            .iter()
            .zip(&b)
            .map(|(&x, &y)| x.abs_diff(y))
            .max()
            .unwrap();
        assert!(
            max_delta <= 1,
            "scale {scale}, max channel delta {max_delta}"
        );
    }
}
