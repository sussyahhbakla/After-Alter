//! What a blur that repeats its edges sees on an adjustment layer. AE's Gaussian Blur sees no
//! more than it is asked for: where the layer and its masks are, or what the effect after it
//! needs of that. Fast Box Blur sees all of the comp. The numbers are those of AE 26.2.1 at 32
//! bits (`sampleImage`, a row of a black comp with a white bar from 162 to 202), of a layer of
//! 320 x 180 or the size said.

mod common;

use std::sync::{Arc, Mutex};

use bae_model::{BezierPath, EffectDef, PrimPath, Value};
use bae_render::{
    BitDepth, Effect, EffectParams, EncodeContext, GpuImage, IRect, LayerContent, MaskMode,
    RenderComp, RenderEffect, RenderError, RenderLayer, RenderMask, RenderRequest,
};
use common::{Pixels, context, instance};
use glam::{DAffine2, DVec2};

const COLUMNS: [i32; 8] = [120, 140, 150, 157, 166, 176, 190, 200];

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

fn mask(rect: [f64; 4], feather: f32, expansion: f32, mode: MaskMode) -> RenderMask {
    let [x0, y0, x1, y1] = rect;
    let shape = BezierPath {
        closed: true,
        vertices: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
        in_tangents: vec![[0.0; 2]; 4],
        out_tangents: vec![[0.0; 2]; 4],
        ..Default::default()
    };
    RenderMask {
        path: PrimPath::new(&format!("/comps/main/layers/a/masks/m{x0}")).unwrap(),
        shape,
        mode,
        inverted: false,
        opacity: 1.0,
        feather: [feather; 2],
        expansion,
        linear_falloff: false,
        motion: Vec::new(),
    }
}

fn blur(repeats: bool) -> RenderEffect {
    let params = vec![(1, Value::Float(32.0)), (3, Value::Bool(repeats))];
    instance("ADBE Gaussian Blur 2", params)
}

fn boxes() -> RenderEffect {
    let params = vec![
        (1, Value::Float(12.0)),
        (2, Value::Float(3.0)),
        (4, Value::Bool(true)),
    ];
    instance("ADBE Box Blur2", params)
}

/// How far a value may be from AE's. Where something ends just before the cut, AE's blur is up
/// to 0.038 more beside it than ours, whose values do not depend on how near the cut is.
const FAR: f64 = 0.012;
const NEAR: f64 = 0.04;

/// The bits of a scene, and AE's red in [`COLUMNS`].
struct Case(&'static str, RenderLayer, [f64; 8]);

fn cases() -> Vec<Case> {
    let whole = |effects: Vec<RenderEffect>, masks: Vec<RenderMask>| {
        let mut layer = solid("a", [1.0; 4], [320, 180], [0.0; 2]);
        (layer.effects, layer.masks) = (effects, masks);
        layer
    };
    let wide = |width, effects| {
        let mut layer = solid("a", [1.0; 4], [width, 180], [0.0; 2]);
        layer.effects = effects;
        layer
    };
    let add = |rect, feather| mask(rect, feather, 0.0, MaskMode::Add);
    let box160 = [20.0, 16.0, 160.0, 164.0];
    // What is not under the layer stays: the bar.
    let bar = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let mut scaled = solid("a", [1.0; 4], [320, 360], [0.0; 2]);
    scaled.transform = DAffine2::from_scale(DVec2::splat(0.5));
    scaled.effects = vec![blur(true)];
    let mut turned = solid("a", [1.0; 4], [160, 160], [0.0; 2]);
    turned.transform = DAffine2::from_translation(DVec2::new(80.0, 90.0))
        * DAffine2::from_angle(30_f64.to_radians())
        * DAffine2::from_translation(DVec2::splat(-80.0));
    turned.effects = vec![blur(true)];
    let near = [-0.0753, 0.1061, 0.4008, 0.6296];
    let and = |a: [f64; 4], b: [f64; 4]| {
        let mut all = [0.0; 8];
        all[..4].copy_from_slice(&a);
        all[4..].copy_from_slice(&b);
        all
    };
    vec![
        Case(
            "all of the comp",
            whole(vec![blur(true)], vec![]),
            and(near, [0.8696, 0.9817, 0.9545, 0.7769]),
        ),
        Case(
            "a mask",
            whole(vec![blur(true)], vec![add(box160, 0.0)]),
            bar,
        ),
        Case(
            "a mask, and edges that are not repeated",
            whole(vec![blur(false)], vec![add(box160, 0.0)]),
            and([-0.0755, 0.1071, 0.4020, 0.6310], [1.0; 4]),
        ),
        Case(
            "a mask with some of the bar",
            whole(vec![blur(true)], vec![add([20.0, 16.0, 180.0, 164.0], 0.0)]),
            and(
                [-0.0761, 0.0997, 0.4034, 0.6378],
                [0.8898, 1.0068, 1.0, 1.0],
            ),
        ),
        Case(
            "a soft mask",
            whole(vec![blur(true)], vec![add(box160, 40.0)]),
            and(
                [-0.0750, 0.0940, 0.2848, 0.3446],
                [0.9559, 0.9977, 1.0005, 1.0],
            ),
        ),
        Case(
            "a mask that is grown",
            whole(
                vec![blur(true)],
                vec![mask(box160, 0.0, 10.0, MaskMode::Add)],
            ),
            and([-0.0801, 0.1234, 0.4287, 0.6666], [0.8991, 1.0, 1.0, 1.0]),
        ),
        Case(
            "two masks",
            whole(
                vec![blur(true)],
                vec![
                    add([20.0, 16.0, 60.0, 164.0], 0.0),
                    add([100.0, 16.0, 170.0, 164.0], 0.0),
                ],
            ),
            and([-0.0801, 0.1234, 0.4287, 0.6666], [0.8991, 1.0, 1.0, 1.0]),
        ),
        Case("half a layer", wide(160, vec![blur(true)]), bar),
        Case(
            "a layer that ends in the bar",
            wide(180, vec![blur(true)]),
            and(
                [-0.0763, 0.0999, 0.4045, 0.6396],
                [0.8922, 1.0030, 1.0, 1.0],
            ),
        ),
        Case("a scaled layer", scaled, bar),
        Case(
            "a turned layer",
            turned,
            and([-0.0752, 0.1034, 0.3996, 0.6289], [0.8722, 1.0, 1.0, 1.0]),
        ),
        Case(
            "boxes",
            wide(160, vec![boxes()]),
            and([0.0, 0.0479, 0.1983, 0.3813], [1.0; 4]),
        ),
        Case(
            "the edges are not repeated after it",
            wide(160, vec![blur(true), blur(false)]),
            and([-0.1056, 0.2667, 0.5029, 0.6692], [1.0; 4]),
        ),
        Case(
            "boxes after it",
            wide(160, vec![blur(true), boxes()]),
            and([-0.0434, 0.1648, 0.4023, 0.5803], [1.0; 4]),
        ),
        Case(
            "boxes before it",
            wide(160, vec![boxes(), blur(true)]),
            and([-0.0456, 0.1653, 0.2940, 0.3587], [1.0; 4]),
        ),
    ]
}

#[test]
fn a_blur_that_repeats_edges_sees_the_adjustment_layer_alone() {
    let Some(gpu) = context() else { return };
    let mut renderer = bae_render::Renderer::new(gpu.clone());
    let mut definitions = bae_model::EffectRegistry::new();
    bae_effects::register(&mut definitions, renderer.effects_mut());
    let mut wrong = Vec::new();
    for Case(what, mut layer, ae) in cases() {
        layer.adjustment = true;
        let mut comp = RenderComp::new(PrimPath::new("/comps/main").unwrap(), 320, 180);
        comp.layers = vec![
            solid("bar", [1.0; 4], [40, 180], [162.0, 0.0]),
            solid("black", [0.0, 0.0, 0.0, 1.0], [320, 180], [0.0; 2]),
        ];
        comp.layers.insert(0, layer);
        let request = RenderRequest {
            depth: BitDepth::Float32,
            ..RenderRequest::full()
        };
        let frame = renderer.render_frame(&comp, &request).unwrap();
        let got = Pixels::download(&gpu, &frame.image);
        // (What AE was asked for lies on the line between two pixels.)
        let red = |x| f64::from(got.get(x, 90)[0]);
        let red = COLUMNS.map(|x| (red(x) + red(x + 1)) / 2.0);
        let near = [
            "a mask with some of the bar",
            "a mask that is grown",
            "two masks",
            "a layer that ends in the bar",
            "boxes before it",
        ];
        let off = if near.contains(&what) { NEAR } else { FAR };
        println!("{what}: {red:.4?}");
        for ((x, got), ae) in COLUMNS.iter().zip(red).zip(ae) {
            if (got - ae).abs() > off {
                wrong.push(format!("{what}: {got:.4} at {x}, AE {ae}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What an effect on an adjustment layer draws beyond the comp is there for the next one: tiles
/// around the picture that is then shaken, a picture moved out and back. The colours are those
/// of AE 26.2.1.
#[test]
fn what_is_drawn_beyond_the_comp_is_there_for_the_next_effect() {
    let Some(gpu) = context() else { return };
    let mut renderer = bae_render::Renderer::new(gpu.clone());
    let mut definitions = bae_model::EffectRegistry::new();
    bae_effects::register(&mut definitions, renderer.effects_mut());
    let to = |x, y| instance("ADBE Geometry2", vec![(2, Value::Vec2([x, y]))]);
    let sized = |percent| {
        let params = vec![(3, Value::Float(percent)), (11, Value::Bool(true))];
        instance("ADBE Geometry2", params)
    };
    let tiles = |mirrored| {
        let params = vec![
            (4, Value::Float(150.0)),
            (5, Value::Float(150.0)),
            (6, Value::Bool(mirrored)),
        ];
        instance("ADBE Tile", params)
    };
    let params = vec![(1, Value::Float(20.0)), (3, Value::Bool(true))];
    let soft = instance("ADBE Gaussian Blur 2", params);
    let [blue, red, green] = [[0.1, 0.2, 0.6], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let [yellow, cyan, white] = [[1.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0; 3]];
    let at = |colors: [[f32; 3]; 6]| {
        let places = [
            (5, 5),
            (60, 100),
            (140, 100),
            (300, 100),
            (600, 300),
            (80, 340),
        ];
        places.into_iter().zip(colors).collect::<Vec<_>>()
    };
    let square = |name: &str, [r, g, b]: [f32; 3], x: f64, y: f64| {
        solid(name, [r, g, b, 1.0], [40, 40], [x - 20.0, y - 20.0])
    };
    let ground = solid("ground", [0.1, 0.2, 0.6, 1.0], [640, 360], [0.0; 2]);
    for (what, effects, ae) in [
        (
            "tiles, moved",
            vec![tiles(true), to(420.0, 220.0)],
            at([blue, red, red, blue, blue, blue]),
        ),
        (
            "tiles, blurred and moved",
            vec![tiles(false), soft, to(420.0, 220.0)],
            vec![
                ((60, 100), blue),
                ((140, 100), red),
                ((60, 340), yellow),
                ((220, 10), cyan),
            ],
        ),
        (
            "moved and back",
            vec![to(420.0, 220.0), to(220.0, 140.0)],
            at([blue, blue, blue, green, yellow, blue]),
        ),
        (
            "large and small",
            vec![sized(300.0), sized(40.0)],
            at([blue, blue, blue, green, blue, cyan]),
        ),
    ] {
        let mut layer = solid("a", [1.0; 4], [640, 360], [0.0; 2]);
        layer.adjustment = true;
        layer.effects = effects;
        let mut comp = RenderComp::new(PrimPath::new("/comps/main").unwrap(), 640, 360);
        comp.layers = vec![
            layer,
            square("white", white, 320.0, 200.0),
            square("cyan", cyan, 120.0, 330.0),
            square("yellow", yellow, 600.0, 300.0),
            square("green", green, 300.0, 120.0),
            square("red", red, 40.0, 60.0),
            ground.clone(),
        ];
        let frame = renderer
            .render_frame(&comp, &RenderRequest::full())
            .unwrap();
        let got = Pixels::download(&gpu, &frame.image);
        for ((x, y), [r, g, b]) in ae {
            let got = got.get(x, y);
            let near = (got.iter().zip([r, g, b, 1.0])).all(|(got, ae)| (got - ae).abs() < 0.01);
            assert!(near, "{what}: {got:?} at {x}, {y}, AE {r} {g} {b}");
        }
    }
}

/// What a [`Told`] was told that there is, what it got of that and what it was to draw.
type Noted = Arc<Mutex<Vec<[IRect; 3]>>>;

/// What a [`Told`] is like.
#[derive(Clone, Copy, PartialEq)]
enum Like {
    /// A SmartFX plug-in: it gets what it needs and is told of all there is.
    PlugIn,
    /// It draws whole pictures.
    Whole,
    /// It measures how all of the layer moves, and what it is to draw with that.
    Measures,
}

/// Notes that.
struct Told {
    def: EffectDef,
    like: Like,
    noted: Noted,
}

impl Effect for Told {
    fn def(&self) -> &EffectDef {
        &self.def
    }

    fn goes_by_all(&self) -> bool {
        self.like == Like::PlugIn
    }

    fn full_surface(&self) -> bool {
        self.like == Like::Whole
    }

    fn required_input(&self, params: &EffectParams<'_>, output: IRect, _: IRect) -> IRect {
        match self.like {
            Like::Measures => output.union(&params.layer_bounds),
            _ => output,
        }
    }

    fn render(
        &self,
        _ctx: &mut EncodeContext<'_>,
        params: &EffectParams<'_>,
        input: &GpuImage,
        output_roi: IRect,
    ) -> Result<GpuImage, RenderError> {
        let all = params.input_all.unwrap();
        (self.noted.lock().unwrap()).push([all, input.rect, output_roi]);
        Ok(input.clone())
    }
}

/// Tiles around the picture, an effect, and the picture shaken: how much of the tiles is made
/// goes by how far it is shaken, and what the effect makes of the picture does not. A plug-in
/// that lays its dots out from the corner of its input would have them jump about.
#[test]
fn what_an_effect_makes_of_a_picture_does_not_go_by_how_it_is_moved_after_it() {
    let Some(gpu) = context() else { return };
    let mut renderer = bae_render::Renderer::new(gpu.clone());
    let mut definitions = bae_model::EffectRegistry::new();
    bae_effects::register(&mut definitions, renderer.effects_mut());
    let noted = Noted::default();
    for (name, like) in [
        ("test.told", Like::PlugIn),
        ("test.whole", Like::Whole),
        ("test.measures", Like::Measures),
    ] {
        let def = EffectDef {
            match_name: name.into(),
            name: name.into(),
            category: String::new(),
            plugin: None,
            params: Vec::new(),
            thread_safe: true,
            gpu: true,
        };
        renderer.effects_mut().register(Arc::new(Told {
            def,
            like,
            noted: noted.clone(),
        }));
    }
    let mut draw = |effect: &str, tiles: f64, [x, y]: [f64; 2]| {
        let mut layer = solid("a", [1.0; 4], [320, 180], [0.0; 2]);
        layer.adjustment = true;
        let around = vec![(4, Value::Float(tiles)), (5, Value::Float(tiles))];
        let to = Value::Vec2([160.0 + x, 90.0 + y]);
        layer.effects = vec![
            instance("ADBE Tile", around),
            instance(effect, Vec::new()),
            instance("ADBE Geometry2", vec![(2, to)]),
        ];
        let mut comp = RenderComp::new(PrimPath::new("/comps/main").unwrap(), 320, 180);
        comp.layers = vec![
            layer,
            solid("b", [1.0, 0.5, 0.0, 1.0], [70, 40], [60.0, 50.0]),
            solid("c", [0.0, 0.8, 0.3, 1.0], [40, 70], [200.0, 80.0]),
            solid("ground", [0.1, 0.2, 0.6, 1.0], [320, 180], [0.0; 2]),
        ];
        let frame = renderer
            .render_frame(&comp, &RenderRequest::full())
            .unwrap();
        Pixels::download(&gpu, &frame.image)
    };
    for effect in ["ADBE OFMotionBlur", "ADBE Rolling Shutter", "CC Lens"] {
        let [a, b] = [[8, 4], [40, 20]].map(|by| (by, draw(effect, 150.0, by.map(f64::from))));
        let off = |x: i32, y: i32| {
            let [a, b] = [&a, &b].map(|([by_x, by_y], drawn)| drawn.get(x + by_x, y + by_y));
            a.iter().zip(b).any(|(a, b)| (a - b).abs() > 0.02)
        };
        let off = (0..156)
            .flat_map(|y| (0..276).map(move |x| (x, y)))
            .filter(|(x, y)| off(*x, *y));
        assert_eq!(off.count(), 0, "{effect}: pixels that are others");
    }
    for (tiles, by, all) in [
        (150.0, [8.0, 4.0], [-80, -45, 400, 225]),
        (150.0, [40.0, 20.0], [-80, -45, 400, 225]),
        (1000.0, [40.0, 20.0], [-1440, -810, 1760, 990]),
    ] {
        draw("test.told", tiles, by);
        let [said, got, _] = noted.lock().unwrap().pop().unwrap();
        let [x0, y0, x1, y1] = all;
        assert_eq!(
            said,
            IRect::new(x0, y0, x1, y1),
            "{tiles} % moved by {by:?}"
        );
        // The comp and what comes into it, not ten times that.
        assert!(got.width() < 480 && got.x0 <= -by[0] as i32, "{got:?}");
    }
    // One that draws whole pictures, or measures them, gets and draws the same part of them,
    // however little of it comes into the comp. (It is not asked again for a picture that is
    // there.)
    for effect in ["test.whole", "test.measures"] {
        for by in [[8.0, 4.0], [40.0, 20.0], [-30.0, 10.0]] {
            draw(effect, 1000.0, by);
        }
        let whole = std::mem::take(&mut *noted.lock().unwrap());
        let part = IRect::new(-80, -45, 400, 225);
        assert!(
            !whole.is_empty() && whole.iter().all(|w| *w == [part; 3]),
            "{effect}: {whole:?}"
        );
    }
}
