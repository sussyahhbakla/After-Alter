//! What a scene hides is not drawn, and the picture is the same to the last bit as with all of
//! it drawn (`RenderRequest::whole_layers`): scenes with their ground at the bottom and over it
//! what is easily forgotten: 3D layers, track mattes, adjustment layers, in 8, 16 and 32 bits.

mod common;

use std::sync::Arc;

use bae_model::{PrimPath, Value};
use bae_render::{
    BitDepth, BlendMode, LayerContent, RenderComp, RenderEffect, RenderLayer, RenderRequest,
    RendererConfig, TrackMatte, TrackMatteMode, WorkFormat,
};
use common::{Pixels, context, instance};
use glam::{DAffine2, DMat4, DVec2, DVec3};

const SIZE: [u32; 2] = [96, 54];

fn solid(name: &str, color: [f32; 4], [width, height]: [u32; 2], at: [f64; 2]) -> RenderLayer {
    let path = PrimPath::new(&format!("/comps/main/layers/{name}")).unwrap();
    let content = LayerContent::Solid {
        color,
        width,
        height,
    };
    let mut layer = RenderLayer::new(path, content);
    layer.transform = DAffine2::from_translation(DVec2::from(at));
    layer
}

/// Two that leave an opaque picture opaque, one that may not, and one BAE does not have.
fn effect(kind: u64) -> RenderEffect {
    match kind {
        0 => instance("ADBE HUE SATURATION", vec![(5, Value::Float(-40.0))]),
        1 => instance("ADBE HUE SATURATION", vec![(6, Value::Float(30.0))]),
        2 => instance("ADBE Geometry2", vec![(2, Value::Vec2([60.0, 20.0]))]),
        _ => instance("nobody has this one", vec![]),
    }
}

/// What lies over the ground of a scene.
const OVER: [&str; 8] = [
    "a layer",
    "a 3D layer",
    "a layer behind a matte",
    "one behind an inverted matte",
    "an adjustment layer",
    "one that moves what is below",
    "a mode",
    "a hole",
];

#[test]
fn what_a_scene_hides_changes_no_pixel() {
    let Some(gpu) = context() else { return };
    let config = RendererConfig {
        frame_cache_bytes: 0,
        layer_cache: false,
        ..Default::default()
    };
    let mut renderer = bae_render::Renderer::with_config(gpu.clone(), config);
    let mut definitions = bae_model::EffectRegistry::new();
    bae_effects::register(&mut definitions, renderer.effects_mut());
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut random = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 20) % n
    };
    let mut left_out = [[0; OVER.len()]; 3];
    let mut seen = [[0; OVER.len()]; 3];
    for case in 0..1200 {
        let over = random(OVER.len() as u64) as usize;
        let mut layers = Vec::new();
        for i in 0..=random(2) {
            // (The first is what the case is about.)
            let kind = if i == 0 { over } else { random(5) as usize };
            let at = [
                random(60) as f64 + 0.5 * random(2) as f64,
                random(30) as f64,
            ];
            let alpha = [1.0, 0.6][random(2) as usize];
            let mut layer = solid(&format!("over{i}"), [0.9, 0.3, 0.1, alpha], [40, 22], at);
            match kind {
                0 => {}
                1 => {
                    let turned = DMat4::from_rotation_z(0.3 * random(3) as f64);
                    let to = DVec3::new(at[0], at[1], 0.0);
                    layer.matrix_3d = Some(DMat4::from_translation(to) * turned);
                }
                2 | 3 => {
                    let mut matte = solid(&format!("matte{i}"), [1.0; 4], [30, 30], at);
                    matte.visible = false;
                    let mode = [TrackMatteMode::Alpha, TrackMatteMode::AlphaInverted][kind - 2];
                    let layer_index = layers.len();
                    layer.track_matte = Some(TrackMatte {
                        layer: layer_index,
                        mode,
                    });
                    layers.push(matte);
                }
                4 | 5 => {
                    layer = solid(&format!("over{i}"), [1.0; 4], SIZE, [0.0; 2]);
                    layer.adjustment = true;
                    let which = [[0, 1, 3][random(3) as usize], 2][kind - 4];
                    layer.effects = vec![effect(which)];
                }
                6 => layer.blend_mode = BlendMode::Multiply,
                _ => layer.blend_mode = BlendMode::StencilAlpha,
            }
            layers.push(layer);
        }
        let mut ground = solid("ground", [0.2, 0.7, 0.4, 1.0], SIZE, [0.0; 2]);
        ground.effects = [vec![], vec![effect(0)], vec![effect(3)]][random(3) as usize].clone();
        layers.push(ground);
        let mut scene = RenderComp::new(PrimPath::new("/comps/scene").unwrap(), SIZE[0], SIZE[1]);
        scene.layers = layers;
        let mut cover = solid("cover", [0.0; 4], SIZE, [0.0; 2]);
        cover.content = LayerContent::Comp(Arc::new(scene));
        let mut above = solid("above", [0.3, 0.1, 0.9, 0.5], [30, 13], [8.3, 4.0]);
        if random(3) == 0 {
            above.matrix_3d = Some(DMat4::from_translation(DVec3::new(8.3, 4.0, 0.0)));
        }
        // (It says that nobody knows its effect, if it is drawn.)
        let mut below = solid("below", [1.0, 0.1, 0.5, 0.8], [60, 40], [20.0, 9.0]);
        below.effects = vec![instance("this is below", vec![])];
        let mut comp = RenderComp::new(PrimPath::new("/comps/main").unwrap(), SIZE[0], SIZE[1]);
        comp.layers = vec![
            above,
            cover,
            below,
            solid("floor", [1.0; 4], SIZE, [0.0; 2]),
        ];
        let depth = random(3) as usize;
        let request = RenderRequest {
            depth: [BitDepth::Bpc8, BitDepth::Bpc16, BitDepth::Float32][depth],
            format: [
                WorkFormat::Rgba16Float,
                WorkFormat::Rgba16Float,
                WorkFormat::Rgba32Float,
            ][depth],
            ..RenderRequest::full()
        };
        let mut draw = |whole_layers| {
            let request = RenderRequest {
                whole_layers,
                ..request
            };
            let frame = renderer.render_frame(&comp, &request).unwrap();
            let drawn = frame.warnings.iter().any(|w| w.contains("this is below"));
            (Pixels::download(&gpu, &frame.image), drawn)
        };
        let (left, drawn) = draw(false);
        let (whole, drawn_whole) = draw(true);
        assert!(drawn_whole, "case {case}: all of it is drawn");
        let bits = |p: &Pixels| {
            p.data
                .iter()
                .map(|c| c.map(f32::to_bits))
                .collect::<Vec<_>>()
        };
        let off = bits(&left)
            .iter()
            .zip(&bits(&whole))
            .position(|(a, b)| a != b);
        assert!(
            off.is_none(),
            "case {case}, {} over the ground, {:?}: {off:?} {:?}, all of it {:?}",
            OVER[over],
            request.depth,
            left.data[off.unwrap()],
            whole.data[off.unwrap()],
        );
        seen[depth][over] += 1;
        left_out[depth][over] += usize::from(!drawn);
    }
    println!("left out {left_out:?} of {seen:?}");
    // In 8 bits all but the last three hide what is below, in 16 and 32 nothing with
    // something over its ground does: it could be a bit less than opaque.
    for over in 0..OVER.len() {
        let most = seen[0][over];
        match over {
            0..=4 => assert_eq!(left_out[0][over], most, "{}", OVER[over]),
            6 => assert!(left_out[0][over] > 0, "{}", OVER[over]),
            _ => assert_eq!(left_out[0][over], 0, "{}", OVER[over]),
        }
        assert_eq!(
            [left_out[1][over], left_out[2][over]],
            [0; 2],
            "{}",
            OVER[over]
        );
    }
}
