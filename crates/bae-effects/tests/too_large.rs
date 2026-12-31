//! Pictures larger than a graphics card makes them: a layer at a tenth of its size with tiles
//! around it, a collapsed pre-comp with a large layer in it. A frame that needs one is drawn all
//! the same, and looks as on a card that makes larger ones: here one of 512 texels to a side,
//! for pictures of up to 5400.

mod common;

use std::sync::Arc;

use bae_model::{BezierPath, PrimPath, Time, Value, layer_styles::RENDER_ID};
use bae_render::source::{SourceProvider, SourceRequest};
use bae_render::{
    CustomContent, DRAWN_COARSER, EffectLimit, EncodeContext, GpuImage, IRect, LayerContent,
    LayerSample, LayerSource, MaskMode, RenderComp, RenderEffect, RenderError, RenderLayer,
    RenderMask, RenderPurpose, RenderRequest, Renderer, Resolution, TrackMatte, TrackMatteMode,
    graph,
};
use common::{Pixels, context, instance};
use glam::{DAffine2, DMat4, DVec2, DVec3};

const SIDE: u32 = 512;
const SIZE: [u32; 2] = [96, 160];

fn path(name: &str) -> PrimPath {
    PrimPath::new(&format!("/comps/{name}")).unwrap()
}

fn solid(name: &str, color: [f32; 4], [width, height]: [u32; 2], at: [f64; 2]) -> RenderLayer {
    let content = LayerContent::Solid {
        color,
        width,
        height,
    };
    let mut layer = RenderLayer::new(path(name), content);
    layer.transform = DAffine2::from_translation(DVec2::from(at));
    layer
}

fn comp(name: &str, layers: Vec<RenderLayer>) -> RenderComp {
    let mut comp = RenderComp::new(path(name), SIZE[0], SIZE[1]);
    comp.layers = layers;
    comp
}

/// `scale` times as large, around the middle of the comp.
fn around_the_middle(scale: f64) -> DAffine2 {
    let middle = DVec2::new(f64::from(SIZE[0]), f64::from(SIZE[1])) / 2.0;
    DAffine2::from_translation(middle)
        * DAffine2::from_scale(DVec2::splat(scale))
        * DAffine2::from_translation(-middle)
}

/// A pre-comp with a few blocks of colour.
fn picture(name: &str) -> RenderLayer {
    let blocks = vec![
        solid("in/layers/a", [0.9, 0.2, 0.1, 1.0], [40, 60], [8.0, 12.0]),
        solid("in/layers/b", [0.1, 0.7, 0.3, 1.0], [50, 40], [36.0, 90.0]),
        solid("in/layers/c", [0.1, 0.2, 0.6, 1.0], [80, 150], [4.0, 4.0]),
    ];
    let content = LayerContent::Comp(Arc::new(comp("in", blocks)));
    RenderLayer::new(path(&format!("main/layers/{name}")), content)
}

fn fx(name: &str, effect: &str, params: Vec<(u32, Value)>) -> RenderEffect {
    let own = effect.replace(' ', "_");
    RenderEffect {
        path: path(&format!("main/layers/{name}/effects/{own}")),
        ..instance(effect, params)
    }
}

/// Thirty times as wide and as high.
fn tiles(name: &str) -> RenderEffect {
    let [x, y] = SIZE.map(|n| f64::from(n) / 2.0);
    let params = vec![
        (1, Value::Vec2([x, y])),
        (4, Value::Float(3000.0)),
        (5, Value::Float(3000.0)),
    ];
    fx(name, "ADBE Tile", params)
}

fn blur(name: &str) -> RenderEffect {
    fx(name, "ADBE Gaussian Blur 2", vec![(1, Value::Float(12.0))])
}

fn scaled(name: &str, percent: f64) -> RenderEffect {
    let middle = Value::Vec2(SIZE.map(|n| f64::from(n) / 2.0));
    let params = vec![(1, middle.clone()), (2, middle), (3, Value::Float(percent))];
    fx(name, "ADBE Geometry2", params)
}

fn mask(name: &str, inset: f64, feather: f32) -> RenderMask {
    let [x, y] = SIZE.map(|n| f64::from(n) - inset);
    let shape = BezierPath {
        closed: true,
        vertices: vec![[inset, inset], [x, inset], [x, y], [inset, y]],
        in_tangents: vec![[0.0; 2]; 4],
        out_tangents: vec![[0.0; 2]; 4],
        ..Default::default()
    };
    RenderMask {
        path: path(&format!("main/layers/{name}/masks/m")),
        shape,
        mode: MaskMode::Add,
        inverted: false,
        opacity: 1.0,
        feather: [feather; 2],
        expansion: 0.0,
        linear_falloff: false,
        motion: Vec::new(),
    }
}

/// A tenth of its size, with tiles around it.
fn tiled(name: &str) -> RenderLayer {
    let mut layer = picture(name);
    layer.effects = vec![tiles(name)];
    layer.transform = around_the_middle(0.1);
    layer
}

/// A pre-comp with Collapse Transformations, a tenth of its size, with a layer in it twenty times
/// as large as the comp.
fn collapsed(name: &str) -> RenderLayer {
    let mut large = picture("in/large");
    large.transform = around_the_middle(20.0);
    let content = LayerContent::Comp(Arc::new(comp("large", vec![large])));
    let mut layer = RenderLayer::new(path(&format!("main/layers/{name}")), content);
    layer.continuous = true;
    layer.transform = around_the_middle(0.1);
    layer
}

/// Everything here needs a picture ten times as large as the comp, and is shown at a tenth.
fn scenes() -> Vec<(&'static str, Vec<RenderLayer>)> {
    let ground = || solid("main/layers/z", [0.3, 0.3, 0.3, 1.0], SIZE, [0.0; 2]);
    let one = |layer: RenderLayer| vec![layer, ground()];
    let with = |mut layer: RenderLayer, change: &dyn Fn(&mut RenderLayer)| {
        change(&mut layer);
        one(layer)
    };
    let limit = |effect: RenderEffect, mask: Option<RenderMask>, opacity: f32| EffectLimit {
        effect: effect.path,
        mask,
        opacity,
    };
    let samples = |at: DAffine2, matrix_3d: Option<DMat4>| -> Arc<[LayerSample]> {
        let moved = |i: i32| LayerSample {
            transform: DAffine2::from_translation(DVec2::new(f64::from(i), 0.0)) * at,
            matrix_3d,
        };
        (-4..4).map(moved).collect()
    };
    let turned = {
        let middle = DVec3::new(f64::from(SIZE[0]), f64::from(SIZE[1]), 0.0) / 2.0;
        DMat4::from_translation(middle)
            * DMat4::from_rotation_y(0.3)
            * DMat4::from_scale(DVec3::new(0.1, 0.1, 1.0))
            * DMat4::from_translation(-middle)
    };
    let mut matted = vec![
        solid("main/layers/a", [0.9, 0.8, 0.1, 1.0], SIZE, [0.0; 2]),
        tiled("m"),
        ground(),
    ];
    matted[1].visible = false;
    matted[0].track_matte = Some(TrackMatte {
        layer: 1,
        mode: TrackMatteMode::Luma,
    });
    vec![
        ("tiles", one(tiled("a"))),
        (
            "tiles, blurred",
            with(tiled("a"), &|l| l.effects.push(blur("a"))),
        ),
        (
            "tiles, half blurred",
            with(tiled("a"), &|l| {
                l.effects.push(blur("a"));
                l.effect_limits = vec![limit(blur("a"), None, 0.5)];
            }),
        ),
        (
            "tiles, blurred within a mask",
            with(tiled("a"), &|l| {
                l.effects.push(blur("a"));
                l.effect_limits = vec![limit(blur("a"), Some(mask("a", 10.0, 0.0)), 1.0)];
            }),
        ),
        (
            "tiles, all of them for an effect",
            with(tiled("a"), &|l| {
                l.effects.push(fx("a", "ADBE OFMotionBlur", Vec::new()));
            }),
        ),
        (
            "tiles, all of them, then Transform",
            with(tiled("a"), &|l| {
                l.transform = DAffine2::IDENTITY;
                let all = fx("a", "ADBE OFMotionBlur", Vec::new());
                l.effects.extend([all, scaled("a", 10.0)]);
            }),
        ),
        (
            "tiles, then Transform",
            with(tiled("a"), &|l| {
                l.transform = DAffine2::IDENTITY;
                l.effects.push(scaled("a", 10.0));
            }),
        ),
        (
            "tiles, then Transform, then a blur",
            with(tiled("a"), &|l| {
                l.transform = around_the_middle(0.9);
                l.effects.extend([scaled("a", 10.0), blur("a")]);
                l.masks = vec![mask("a", 5.0, 0.0)];
            }),
        ),
        (
            "tiles of what a soft mask leaves",
            with(tiled("a"), &|l| l.masks = vec![mask("a", 12.0, 20.0)]),
        ),
        (
            "tiles that move",
            with(tiled("a"), &|l| {
                l.motion_samples = samples(l.transform, None);
            }),
        ),
        (
            "tiles in space",
            with(tiled("a"), &|l| l.matrix_3d = Some(turned)),
        ),
        (
            "tiles with a style",
            with(tiled("a"), &|l| {
                l.effects = vec![tiles("a"), blur("a")];
                l.layer_styles = Some(RenderEffect {
                    path: l.path.child("layer_styles").unwrap(),
                    ..instance(
                        RENDER_ID,
                        vec![
                            (900, Value::Bool(true)),
                            (902, Value::Color([0.0, 0.0, 1.0, 1.0])),
                        ],
                    )
                });
            }),
        ),
        ("tiles as a matte", matted),
        ("collapsed", one(collapsed("a"))),
        (
            "collapsed, with a mask",
            with(collapsed("a"), &|l| l.masks = vec![mask("a", -300.0, 90.0)]),
        ),
        (
            "collapsed, blurred",
            with(collapsed("a"), &|l| l.effects = vec![blur("a")]),
        ),
        (
            "collapsed, moving",
            with(collapsed("a"), &|l| {
                l.motion_samples = samples(l.transform, None);
            }),
        ),
    ]
}

/// The scenes at time 0, or whatever time an effect asks for.
struct Still(RenderComp);

impl graph::CompFrames for Still {
    fn comp_at(&mut self, _: &PrimPath, _: Time) -> Result<Option<RenderComp>, RenderError> {
        Ok(Some(self.0.clone()))
    }
}

fn renderer(gpu: &Arc<bae_gpu::GpuContext>) -> Renderer {
    let mut renderer = Renderer::new(gpu.clone());
    let mut definitions = bae_model::EffectRegistry::new();
    bae_effects::register(&mut definitions, renderer.effects_mut());
    renderer
}

/// The picture of `layers`, and what it says of them.
fn draw(
    gpu: &bae_gpu::GpuContext,
    renderer: &mut Renderer,
    layers: Vec<RenderLayer>,
) -> (Pixels, Vec<(String, String)>) {
    let main = comp("main", layers);
    let request = RenderRequest::full();
    let frame = renderer
        .render_frame_with(&main, &request, Some(&mut Still(main.clone())))
        .unwrap();
    let said = frame.effect_failures.iter();
    let said = said.map(|f| (f.effect.clone(), f.message.clone()));
    (Pixels::download(gpu, &frame.image), said.collect())
}

/// The mean and the largest difference of a channel.
fn apart(a: &Pixels, b: &Pixels) -> (f32, f32) {
    let pixels = a.data.iter().zip(&b.data);
    let all: Vec<f32> = pixels
        .flat_map(|(a, b)| std::array::from_fn::<_, 4, _>(|i| (a[i] - b[i]).abs()))
        .collect();
    let most = all.iter().fold(0.0, |m: f32, v| m.max(*v));
    (all.iter().sum::<f32>() / all.len() as f32, most)
}

#[test]
fn a_picture_that_is_too_large_is_drawn_coarser_and_looks_the_same() {
    let Some(gpu) = context() else { return };
    let (mut large, mut small, mut poor) = (renderer(&gpu), renderer(&gpu), renderer(&gpu));
    small.set_largest_side(SIDE);
    // Room for one of these pictures, not for several.
    poor.set_effect_room(8 * 2_000_000);
    let nothing = solid("main/layers/z", [0.3, 0.3, 0.3, 1.0], SIZE, [0.0; 2]);
    let (nothing, _) = draw(&gpu, &mut large, vec![nothing]);
    let mut wrong = Vec::new();
    for (what, layers) in scenes() {
        let (want, _) = draw(&gpu, &mut large, layers.clone());
        let (shows, _) = apart(&want, &nothing);
        for (card, renderer) in [("small", &mut small), ("poor", &mut poor)] {
            let (got, said) = draw(&gpu, renderer, layers.clone());
            let (mean, most) = apart(&got, &want);
            println!("{what}, {card}: {mean:.4}, {most:.3} at most; the layer {shows:.3}");
            // (All of the tiles are fifty times the comp: as coarse as the frame itself.)
            let coarse = card == "small" && what.starts_with("tiles, all of them");
            let good = match coarse {
                true => mean < 0.06 && said.len() == 1,
                false => mean < 0.012 && most < 0.35 && said.is_empty(),
            };
            if !good || shows < 0.02 {
                wrong.push(format!(
                    "{what}, {card}: {mean:.4} {most:.3} {shows:.3} {said:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Nothing that has room is planned otherwise.
#[test]
fn what_has_room_is_planned_as_ever() {
    let mut library = bae_render::EffectLibrary::default();
    bae_effects::register(&mut bae_model::EffectRegistry::new(), &mut library);
    let request = RenderRequest::full();
    for (what, layers) in scenes() {
        let main = comp("main", layers);
        let keys = |room: graph::Room| {
            let mut frames = Still(main.clone());
            let sources = &mut graph::NoSources;
            let planned =
                graph::build_in(&main, &request, sources, &library, Some(&mut frames), room)
                    .unwrap();
            let shows = room.side == SIDE && what.starts_with("tiles, all of them");
            assert_eq!(planned.coarse.is_empty(), !shows, "{what}");
            let nodes = planned.nodes.iter();
            nodes.map(|n| (n.key, n.rect)).collect::<Vec<_>>()
        };
        let room = |side| graph::Room {
            side,
            ..graph::Room::default()
        };
        let any = keys(graph::Room::default());
        assert_eq!(any, keys(room(8192)), "{what}");
        assert_ne!(any, keys(room(SIDE)), "{what}");
        // Little memory: only where nobody sees it.
        let little = |unseen| graph::Room {
            unseen,
            ..graph::Room::default()
        };
        assert_ne!(any, keys(little(400_000)), "{what}");
        assert_eq!(any, keys(little(20_000_000)), "{what}");
    }
    let mut layer = picture("a");
    layer.effects = vec![scaled("a", 1000.0), fx("a", "CC Ball Action", vec![])];
    let main = comp("main", vec![layer]);
    let nodes = |unseen| {
        let room = graph::Room {
            unseen,
            ..graph::Room::default()
        };
        let planned = graph::build_in(&main, &request, &mut graph::NoSources, &library, None, room);
        let nodes = planned.unwrap().nodes.into_iter();
        nodes.map(|n| (n.key, n.rect)).collect::<Vec<_>>()
    };
    assert_eq!(nodes(u64::MAX), nodes(100_000), "shown as large as it is");
}

/// One that is shown as large as it is has fewer pixels than the frame then, and the frame says
/// so of the layer: enlarged ten times, and then an effect that draws all of it at once.
#[test]
fn a_layer_that_is_visibly_coarser_is_named() {
    let Some(gpu) = context() else { return };
    let mut layer = picture("a");
    layer.effects = vec![scaled("a", 1000.0), fx("a", "CC Ball Action", vec![])];
    let (want, said) = draw(&gpu, &mut renderer(&gpu), vec![layer.clone()]);
    assert!(said.is_empty(), "{said:?}");
    let mut small = renderer(&gpu);
    small.set_largest_side(SIDE);
    let (got, said) = draw(&gpu, &mut small, vec![layer.clone()]);
    let name = "/comps/main/layers/a".to_owned();
    assert_eq!(said, [(name, DRAWN_COARSER.to_owned())]);
    let (mean, _) = apart(&got, &want);
    println!("{mean:.4} on the average");
    assert!(mean < 0.05, "{mean}");
    // Where a picture of the size asked for would take more memory than there is, too.
    let mut poor = renderer(&gpu);
    poor.set_effect_room(8 * u64::from(SIDE) * u64::from(SIDE));
    let (_, said) = draw(&gpu, &mut poor, vec![layer]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].1, DRAWN_COARSER);
}

/// A square layer in space with tiles five times as wide and three times as high around it, all of
/// which show (issue 3195: 4000 pixels a side, and in an export at full size the tiles were gone).
/// They are where they are with room for all, and in a frame of a third of the size; and as they
/// are drawn from fewer pixels than show, the frame says so.
#[test]
fn tiles_around_a_layer_in_space_are_there_in_an_export() {
    let Some(gpu) = context() else { return };
    let size = [480, 270];
    let blocks = vec![
        solid("in/layers/a", [0.9, 0.2, 0.1, 1.0], [60, 40], [10.0, 12.0]),
        solid("in/layers/b", [0.1, 0.7, 0.3, 1.0], [40, 50], [70.0, 60.0]),
        solid("in/layers/c", [0.1, 0.2, 0.6, 1.0], [125, 125], [0.0; 2]),
    ];
    let mut square = comp("in", blocks);
    (square.width, square.height) = (125, 125);
    let content = LayerContent::Comp(Arc::new(square));
    let mut layer = RenderLayer::new(path("main/layers/a"), content);
    layer.effects = vec![fx(
        "a",
        "ADBE Tile",
        vec![
            (1, Value::Vec2([62.5, 62.5])),
            (4, Value::Float(500.0)),
            (5, Value::Float(300.0)),
        ],
    )];
    let [w, h] = size.map(f64::from);
    layer.matrix_3d = Some(
        DMat4::from_translation(DVec3::new(w / 2.0, h / 2.0, 0.0))
            * DMat4::from_rotation_y(0.7)
            * DMat4::from_translation(DVec3::new(-62.5, -62.5, 0.0)),
    );
    let ground = solid("main/layers/z", [0.3, 0.3, 0.3, 1.0], size, [0.0; 2]);
    let main = |layers| RenderComp {
        width: size[0],
        height: size[1],
        ..comp("main", layers)
    };
    let export = |third: bool| RenderRequest {
        purpose: RenderPurpose::Final,
        resolution: match third {
            true => Resolution::Third,
            false => Resolution::Full,
        },
        ..RenderRequest::full()
    };
    let render = |renderer: &mut Renderer, comp: &RenderComp, third| {
        let mut frames = Still(comp.clone());
        let frame = renderer
            .render_frame_with(comp, &export(third), Some(&mut frames))
            .unwrap();
        let said: Vec<_> = (frame.effect_failures.iter())
            .map(|f| (f.effect.clone(), f.message.clone()))
            .collect();
        // (All of its texels, however many pixels each is.)
        let mut image = frame.image;
        let [w, h] = image.texel_size();
        image.rect = IRect::from_size(w, h);
        (Pixels::download(&gpu, &image), said)
    };
    let tiled = main(vec![layer.clone(), ground.clone()]);
    layer.effects.clear();
    let (bare, _) = render(&mut renderer(&gpu), &main(vec![layer, ground]), false);
    let (want, said) = render(&mut renderer(&gpu), &tiled, false);
    assert!(said.is_empty(), "{said:?}");
    let mut small = renderer(&gpu);
    small.set_largest_side(SIDE);
    let (got, said) = render(&mut small, &tiled, false);
    let name = "/comps/main/layers/a".to_owned();
    assert_eq!(said, [(name, DRAWN_COARSER.to_owned())]);
    let (off, _) = apart(&got, &want);
    let (tiles, _) = apart(&want, &bare);
    // The frame of a third of the size, each of its pixels as large as three.
    let (third, _) = render(&mut renderer(&gpu), &tiled, true);
    let wide = size[0].div_ceil(3) as usize;
    let mut sum = 0.0;
    for y in 0..size[1] as usize {
        for x in 0..size[0] as usize {
            let (a, b) = (
                got.data[y * size[0] as usize + x],
                third.data[y / 3 * wide + x / 3],
            );
            sum += (0..3).map(|i| (a[i] - b[i]).abs()).sum::<f32>() / 3.0;
        }
    }
    let small_frame = sum / (size[0] * size[1]) as f32;
    println!("{off:.4} from the fine one, {small_frame:.4} from the small one, tiles {tiles:.4}");
    assert!(tiles > 0.05, "they show: {tiles}");
    assert!(off < tiles / 8.0, "{off}");
    assert!(small_frame < tiles / 4.0, "{small_frame}");
}

/// A layer that another one's effect reads whole.
#[test]
fn a_layer_an_effect_reads_is_drawn_coarser() {
    let Some(gpu) = context() else { return };
    let mut read = tiled("b");
    read.visible = false;
    let mut reader = picture("a");
    let layer = Value::PrimRef(read.path.clone());
    let stage = bae_model::effect::layer_stage_id(1);
    reader.effects = vec![fx(
        "a",
        "ADBE Blend",
        vec![
            (1, layer),
            (stage, Value::Float(3.0)),
            (3, Value::Float(0.5)),
        ],
    )];
    let layers = vec![reader, read];
    let (want, _) = draw(&gpu, &mut renderer(&gpu), layers.clone());
    let mut small = renderer(&gpu);
    small.set_largest_side(SIDE);
    let (got, said) = draw(&gpu, &mut small, layers);
    let (mean, most) = apart(&got, &want);
    println!("{mean:.4} on the average, {most:.3} at most: {said:?}");
    // (It is ten times as large as here, and seen as large as it is.)
    assert!(mean < 0.08, "{mean}");
    assert!(said.iter().all(|(_, why)| why == DRAWN_COARSER), "{said:?}");
}

/// Something that makes pictures of its own, larger than the card makes them unless it is asked
/// for few pixels.
struct Wide;

impl LayerSource for Wide {
    fn size(&self) -> [u32; 2] {
        SIZE
    }

    fn content_hash(&self, _: Time) -> u64 {
        1
    }

    fn render(
        &self,
        ctx: &mut EncodeContext<'_>,
        request: &SourceRequest,
    ) -> Result<GpuImage, RenderError> {
        if request.scale > 0.3 {
            return Err(RenderError::TooLarge {
                width: 20000,
                height: 8,
                limit: 16384,
            });
        }
        bae_render::bars::ColorBars::new(SIZE, None).render(ctx, request)
    }
}

impl SourceProvider for Wide {
    fn id(&self) -> &str {
        "test.wide"
    }

    fn source(&self, _: &CustomContent) -> Result<Arc<dyn LayerSource>, RenderError> {
        Ok(Arc::new(Wide))
    }
}

/// What nobody knew of beforehand: all of the frame is coarser, and it is one all the same.
#[test]
fn a_frame_with_something_too_large_in_it_is_drawn() {
    let Some(gpu) = context() else { return };
    let mut renderer = renderer(&gpu);
    renderer.providers_mut().register(Arc::new(Wide));
    let content = LayerContent::Custom(CustomContent {
        provider: "test.wide".into(),
        prim: path("wide"),
        size: Some(SIZE),
        hash: 1,
        data: Arc::new(()),
    });
    let layers = vec![RenderLayer::new(path("main/layers/w"), content)];
    let (got, said) = draw(&gpu, &mut renderer, layers);
    assert_eq!(
        [got.rect.width(), got.rect.height()],
        SIZE,
        "as large as ever"
    );
    let name = "/comps/main/layers/w".to_owned();
    assert_eq!(said, [(name, DRAWN_COARSER.to_owned())]);
    assert!(got.data.iter().all(|p| p[3] > 0.99));
    // The next one is as fine as it can be.
    let red = solid("main/layers/r", [1.0, 0.0, 0.0, 1.0], [33, 160], [0.0; 2]);
    let (fine, said) = draw(&gpu, &mut renderer, vec![red]);
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(
        [fine.get(32, 80), fine.get(33, 80)],
        [[1.0, 0.0, 0.0, 1.0], [0.0; 4]]
    );
}
