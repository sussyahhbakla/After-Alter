//! What an effect goes by whose sizes are in percent, or that maps or repeats its whole
//! picture, after one that drew around the layer. AE 26.2.1 (0 of 518400 pixels differ for each
//! of these): tiles of 150 % and then the effect are the same as the effect on a layer that is
//! as large as those tiles.

mod common;

use std::sync::Arc;

use bae_model::{PrimPath, Value};
use bae_render::{LayerContent, RenderComp, RenderEffect, RenderLayer, RenderRequest};
use common::{Pixels, context, instance};
use glam::{DAffine2, DVec2};

const SIZE: [u32; 2] = [320, 180];
/// Half as much more, and what that adds on the left and at the top.
const GROWN: [u32; 2] = [480, 270];
const AT: [f64; 2] = [80.0, 45.0];

fn solid(comp: &str, name: &str, color: [f32; 3], size: [u32; 2], at: [f64; 2]) -> RenderLayer {
    let path = PrimPath::new(&format!("/comps/{comp}/layers/{name}")).unwrap();
    let [r, g, b] = color;
    let content = LayerContent::Solid {
        color: [r, g, b, 1.0],
        width: size[0],
        height: size[1],
    };
    let mut layer = RenderLayer::new(path, content);
    layer.transform = DAffine2::from_translation(DVec2::from(at));
    layer
}

fn comp(name: &str, [width, height]: [u32; 2], layers: Vec<RenderLayer>) -> RenderComp {
    let path = PrimPath::new(&format!("/comps/{name}")).unwrap();
    let mut comp = RenderComp::new(path, width, height);
    comp.layers = layers;
    comp
}

/// `inner` as a layer of the comp `of`, with `effects`.
fn nested(of: &str, inner: RenderComp, at: [f64; 2], effects: Vec<RenderEffect>) -> RenderLayer {
    let path = PrimPath::new(&format!("/comps/{of}/layers/nested")).unwrap();
    let mut layer = RenderLayer::new(path, LayerContent::Comp(Arc::new(inner)));
    layer.transform = DAffine2::from_translation(DVec2::from(at));
    layer.effects = effects;
    layer
}

#[test]
fn an_effect_after_tiles_goes_by_all_of_them() {
    let Some(gpu) = context() else { return };
    let mut renderer = bae_render::Renderer::new(gpu.clone());
    let mut definitions = bae_model::EffectRegistry::new();
    bae_effects::register(&mut definitions, renderer.effects_mut());
    let mut draw = |comp: &RenderComp| {
        let frame = renderer.render_frame(comp, &RenderRequest::full()).unwrap();
        Pixels::download(&gpu, &frame.image)
    };
    let picture = || {
        let one = |name, color, at| solid("picture", name, color, [50, 34], at);
        let layers = vec![
            one("a", [1.0, 0.1, 0.0], [10.0, 20.0]),
            one("b", [0.0, 0.9, 0.2], [130.0, 60.0]),
            one("c", [1.0, 0.9, 0.0], [250.0, 130.0]),
            solid("picture", "ground", [0.1, 0.2, 0.6], SIZE, [0.0; 2]),
        ];
        comp("picture", SIZE, layers)
    };
    let tiles = || {
        let by = Value::Float(150.0);
        instance("ADBE Tile", vec![(4, by.clone()), (5, by)])
    };
    let number = |id, v| (id, Value::Float(v));
    for (name, params) in [
        ("ADBE Twirl", vec![number(1, 90.0), number(2, 30.0)]),
        ("ADBE Wave Warp", vec![number(2, 14.0), number(3, 37.0)]),
        ("ADBE Polar Coordinates", vec![number(1, 1.0)]),
        ("ADBE Ripple", vec![number(1, 60.0), number(6, 14.0)]),
        ("CC Cylinder", vec![]),
        ("CC Sphere", vec![]),
        ("CC Tiler", vec![number(1, 0.5)]),
        ("CC RepeTile", vec![]),
    ] {
        let after = nested(
            "main",
            picture(),
            AT,
            vec![tiles(), instance(name, params.clone())],
        );
        let large = comp(
            "large",
            GROWN,
            vec![nested("large", picture(), AT, vec![tiles()])],
        );
        let on_large = nested("main", large, [0.0; 2], vec![instance(name, params)]);
        let [after, on_large] = [after, on_large].map(|l| draw(&comp("main", GROWN, vec![l])));
        let (mut off, mut shown) = (0, 0);
        for y in 0..GROWN[1] as i32 {
            for x in 0..GROWN[0] as i32 {
                let [a, b] = [&after, &on_large].map(|drawn| drawn.get(x, y));
                off += u32::from(a.iter().zip(b).any(|(a, b)| (a - b).abs() > 0.02));
                shown += u32::from(b[3] > 0.5);
            }
        }
        assert!(shown > 2000, "{name}: {shown} pixels show");
        // (Edges that a hair decides.)
        assert!(off < 130, "{name}: {off} pixels are others");
    }
}

/// A picture that was moved leaves a part of its layer empty: what waves then comes into that,
/// as from a picture as large as the two.
#[test]
fn an_effect_after_a_move_draws_where_the_layer_was() {
    let Some(gpu) = context() else { return };
    let mut renderer = bae_render::Renderer::new(gpu.clone());
    let mut definitions = bae_model::EffectRegistry::new();
    bae_effects::register(&mut definitions, renderer.effects_mut());
    let one = || {
        let ground = solid("picture", "ground", [0.9, 0.6, 0.2], SIZE, [0.0; 2]);
        comp("picture", SIZE, vec![ground])
    };
    let to = Value::Vec2([240.0, 90.0]);
    let moved = instance("ADBE Geometry2", vec![(2, to)]);
    let waves = vec![
        (2, Value::Float(20.0)),
        (3, Value::Float(40.0)),
        (4, Value::Float(0.0)),
    ];
    let effects = vec![moved, instance("ADBE Wave Warp", waves)];
    let layer = nested("main", one(), [0.0; 2], effects);
    let request = RenderRequest::full();
    let frame = renderer.render_frame(&comp("main", GROWN, vec![layer]), &request);
    let drawn = Pixels::download(&gpu, &frame.unwrap().image);
    // Its left edge is at 80 and waves by 20 to each side.
    let there = (0..180).filter(|y| drawn.get(68, *y)[3] > 0.5).count();
    assert!(
        (20..90).contains(&there),
        "{there} of 180 rows reach that far"
    );
}
