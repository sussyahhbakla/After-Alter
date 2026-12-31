//! Emoji drawn: characters that are pictures in their font (`fonts/emoji.ttf`, made by
//! `fonts/generate_bitmaps.py`), with both renderers. (On Linux: elsewhere they are left to Vello.)

#![cfg(target_os = "linux")]

use std::sync::Arc;

use bae_gpu::GpuContext;
use bae_model::{FillAndStroke, LineOrientation, PrimPath, PrimType, TextDocument, Value};
use bae_render::{LayerSource, testing};
use bae_text::render::TextSource;
use bae_text::{FontSystem, TextLayout, layout_text};
use bae_vector::render::{VectorBackend, VelloRenderer};

const SMILEY: &str = "\u{1f600}";
const HEART: &str = "\u{2764}";
const KEYCAP: &str = "1\u{fe0f}\u{20e3}";

const RED: [f32; 4] = [1., 0., 0., 1.];
const YELLOW: [f32; 4] = [1., 1., 0., 1.];
const BLUE: [f32; 4] = [0., 0., 1., 1.];
const GREEN: [f32; 4] = [0., 1., 0., 1.];
const NOTHING: [f32; 4] = [0.; 4];

/// 16 pixels of a picture are an em: here each is 10 wide and high.
const SIZE: f64 = 160.;

fn document(text: &str) -> TextDocument {
    TextDocument::new(text, "BAEFixtureEmoji", SIZE)
}

fn layout(doc: &TextDocument) -> TextLayout {
    layout_in(include_bytes!("fonts/emoji.ttf"), doc)
}

fn layout_in(font: &[u8], doc: &TextDocument) -> TextLayout {
    let mut fonts = FontSystem::without_system_fonts();
    assert_eq!(fonts.register_font_data(font.to_vec()).len(), 1);
    layout_text(&mut fonts, doc)
}

/// [`layout`] with an animator that has these properties.
fn animated(doc: &TextDocument, attrs: &[(&'static str, Value)]) -> TextLayout {
    with_animator(layout(doc), attrs)
}

fn with_animator(mut layout: TextLayout, attrs: &[(&'static str, Value)]) -> TextLayout {
    let group = bae_anim::EvaluatedPrim {
        path: PrimPath::new("/animator").unwrap(),
        prim_type: Some(PrimType::TEXT_ANIMATOR),
        attrs: attrs.iter().cloned().collect(),
        children: Vec::new().into(),
    };
    bae_text::animator::apply_animators(&mut layout, &[group], Default::default());
    layout
}

/// A layer drawn, its colours premultiplied.
struct Drawn {
    x0: i32,
    y0: i32,
    width: usize,
    pixels: Vec<[f32; 4]>,
}

impl Drawn {
    /// The pixel at a place in the layer.
    fn at(&self, x: i32, y: i32) -> [f32; 4] {
        let (x, y) = (x - self.x0, y - self.y0);
        let inside = x >= 0 && y >= 0 && (x as usize) < self.width;
        let pixel = inside.then(|| y as usize * self.width + x as usize);
        (pixel.and_then(|at| self.pixels.get(at))).map_or(NOTHING, |p| *p)
    }
}

/// With `vello_cpu` and with Vello.
fn drawn(gpu: &Arc<GpuContext>, layout: TextLayout) -> [Drawn; 2] {
    let source = TextSource::new(Arc::new(layout));
    let bounds = source.bounds();
    [VectorBackend::Cpu, VectorBackend::Gpu].map(|backend| {
        let renderer = VelloRenderer::with_backend(gpu, backend).unwrap();
        let image = source.render_with(&renderer, gpu, bounds, 1.0).unwrap();
        let mut pixels = testing::read_pixels(gpu, &image).unwrap();
        if backend == VectorBackend::Gpu {
            for [r, g, b, a] in &mut pixels {
                [*r, *g, *b] = [*r * *a, *g * *a, *b * *a];
            }
        }
        Drawn {
            x0: image.rect.x0,
            y0: image.rect.y0,
            width: image.rect.size()[0] as usize,
            pixels,
        }
    })
}

fn close(a: [f32; 4], b: [f32; 4], by: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < by)
}

/// Asserts what is at some places, with both renderers.
fn check(gpu: &Arc<GpuContext>, what: &str, layout: TextLayout, places: &[([i32; 2], [f32; 4])]) {
    for (drawn, by) in drawn(gpu, layout).iter().zip(["the CPU", "Vello"]) {
        for &([x, y], color) in places {
            let is = drawn.at(x, y);
            assert!(close(is, color, 0.02), "{what}, {by}: {is:?} at {x}, {y}");
        }
    }
}

/// The middles of the smiley's quarters where it starts at (0, 0), and places it leaves empty.
const PLACES: [([i32; 2], [f32; 4]); 7] = [
    ([70, -90], RED),
    ([150, -90], YELLOW),
    ([70, -30], BLUE),
    ([150, -30], GREEN),
    ([20, -60], NOTHING),
    ([200, -60], NOTHING),
    ([110, -130], NOTHING),
];

fn moved(places: &[([i32; 2], [f32; 4])], by: [i32; 2]) -> Vec<([i32; 2], [f32; 4])> {
    let to = |([x, y], color): &([i32; 2], [f32; 4])| ([x + by[0], y + by[1]], *color);
    places.iter().map(to).collect()
}

fn faded(places: &[([i32; 2], [f32; 4])], by: f32) -> Vec<([i32; 2], [f32; 4])> {
    let faded = |(at, color): &([i32; 2], [f32; 4])| (*at, color.map(|n| n * by));
    places.iter().map(faded).collect()
}

/// Pictures are where their font puts them, in their colours, whatever kind of PNG they are.
#[test]
fn pictures_have_their_colours_and_places() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    check(&gpu, "a smiley", layout(&document(SMILEY)), &PLACES);
    let heart = [200. / 255., 0., 100. / 255., 1.].map(|n| n * 128. / 255.);
    check(
        &gpu,
        "a heart",
        layout(&document(HEART)),
        &[([110, -60], heart)],
    );
    let grey = [128. / 255.; 3];
    let grey = [grey[0], grey[1], grey[2], 1.];
    check(
        &gpu,
        "a keycap",
        layout(&document(KEYCAP)),
        &[([110, -60], grey)],
    );
    // The second one after the first's advance.
    let two = layout(&document(&format!("{SMILEY}{SMILEY}")));
    check(&gpu, "two", two, &moved(&PLACES, [200, 0]));
}

/// A picture is drawn once and has nothing of the text's fill and stroke but how opaque they are.
#[test]
fn a_picture_is_drawn_once() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let half = [200. / 255., 0., 100. / 255., 1.].map(|n| n * 128. / 255.);
    let places = [([110, -60], half)];
    for order in [
        FillAndStroke::PerCharacter,
        FillAndStroke::AllFillsOverAllStrokes,
        FillAndStroke::AllStrokesOverAllFills,
    ] {
        for (fill, stroke) in [(true, false), (true, true), (false, true)] {
            let mut doc = document(HEART);
            doc.style.fill_color = [0., 1., 0., f64::from(u8::from(fill))];
            doc.style.stroke_color = stroke.then_some([0., 1., 0., 1.]);
            doc.style.stroke_width = 8.;
            for over in [false, true] {
                doc.style.stroke_over_fill = over;
                let mut layout = layout(&doc);
                layout.fill_and_stroke = order;
                let what = format!("fill {fill}, stroke {stroke}, {order:?}, {over}");
                check(&gpu, &what, layout, &places);
            }
        }
    }
}

/// How opaque a character is, its fill or its stroke, its picture is.
#[test]
fn a_picture_fades_with_its_character() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let mut doc = document(SMILEY);
    let half = faded(&PLACES, 0.5);
    let opacity = [("animator:opacity", Value::Float(50.))];
    check(&gpu, "opacity", animated(&doc, &opacity), &half);
    let fill = [("animator:fill_opacity", Value::Float(50.))];
    check(&gpu, "fill opacity", animated(&doc, &fill), &half);
    doc.style.stroke_color = Some([1.; 4]);
    doc.style.stroke_width = 8.;
    check(
        &gpu,
        "opacity with a stroke",
        animated(&doc, &opacity),
        &half,
    );
}

/// Pictures go along with what is done to characters.
#[test]
fn a_picture_is_moved_scaled_and_slanted() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let mut doc = document(SMILEY);
    let by = [("animator:position", Value::Vec2([30., -40.]))];
    check(
        &gpu,
        "moved",
        animated(&doc, &by),
        &moved(&PLACES, [30, -40]),
    );

    doc.style.horizontal_scale = 200.;
    doc.style.vertical_scale = 50.;
    let to = |([x, y], color): &([i32; 2], [f32; 4])| ([x * 2, y / 2], *color);
    let places: Vec<_> = PLACES.iter().map(to).collect();
    check(&gpu, "stretched", layout(&doc), &places);

    // What is above the line leans to the right, by 10 degrees.
    let mut doc = document(SMILEY);
    doc.style.faux_italic = true;
    let lean = |([x, y], color): &([i32; 2], [f32; 4])| {
        (
            [x - (f64::from(*y) * 10f64.to_radians().tan()) as i32, *y],
            *color,
        )
    };
    let mut places: Vec<_> = PLACES.iter().map(lean).collect();
    // The corner that was the picture's before.
    places.push(([33, -118], NOTHING));
    check(&gpu, "slanted", layout(&doc), &places);
}

/// Small ones have the colours of all their pixels, not of some.
#[test]
fn a_small_picture_is_made_of_all_its_pixels() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    // A picture of 20 by 16 pixels on 5 by 4.
    let mut doc = document(SMILEY);
    doc.style.font_size = 4.;
    for (drawn, by) in drawn(&gpu, layout(&doc)).iter().zip(["the CPU", "Vello"]) {
        let sum = |i: usize| drawn.pixels.iter().map(|p| p[i]).sum::<f32>();
        let is = [sum(0), sum(1), sum(2), sum(3)];
        // Each quarter has 8 by 6 pixels, sixteen of which are one here.
        let quarter = 48. / 16.;
        let wants = [2. * quarter, 2. * quarter, quarter, 4. * quarter];
        assert!(close(is, wants, 0.6), "{by}: {is:?}, not {wants:?}");
    }
}

/// In a column, too, the picture is whole and stands upright.
#[test]
fn a_picture_stands_upright_in_a_column() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let mut doc = document(&format!("{SMILEY}{SMILEY}"));
    doc.line_orientation = LineOrientation::Vertical;
    let layout = layout(&doc);
    // Two of 200 by 160, each as high as an em. (What is left of the advance is left of them.)
    let bounds = layout.bounds(true).unwrap();
    let sides = [bounds.x0, bounds.y0, bounds.x1, bounds.y1];
    assert_eq!(sides.map(f64::round), [-90., 0., 110., 320.]);
    let mut places = moved(&PLACES, [-100, 140]);
    places.extend(moved(&PLACES, [-100, 300]));
    check(&gpu, "a column", layout, &places);
}

/// The letters of `fonts/gradients.ttf`, whose pictures are outlines in several colours, where 10 of its
/// units are a pixel: "A" to "F", each 100 wide, in green.
const COLORED: [([i32; 2], [f32; 4]); 17] = [
    ([5, -40], NOTHING),
    ([30, -40], RED),
    ([70, -40], BLUE),
    // Around its middle.
    ([170, -60], RED),
    ([130, -60], GREEN),
    ([130, -20], BLUE),
    ([170, -20], YELLOW),
    // Inside and outside of a circle.
    ([250, -40], RED),
    ([215, -75], BLUE),
    // Its left half is cut out, and it is higher.
    ([330, -40], NOTHING),
    ([370, -5], NOTHING),
    ([370, -40], RED),
    ([370, -85], RED),
    // With half of a colour over it, in a box of its own.
    ([450, -40], [0.5, 0.5, 0., 1.]),
    ([495, -40], NOTHING),
    // The colour of the text.
    ([550, -40], [0., 0.5, 0., 0.5]),
    ([595, -40], NOTHING),
];

/// Pictures of outlines in several colours, as Windows' font of emoji has them.
#[test]
fn outlines_in_colours_are_drawn() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let font = include_bytes!("fonts/gradients.ttf");
    let mut doc = TextDocument::new("ABCDEF", "BAEFixtureGradients", 100.);
    doc.style.fill_color = GREEN.map(f64::from);
    let layout = || layout_in(font, &doc);
    check(&gpu, "gradients", layout(), &COLORED);
    let opacity = [("animator:opacity", Value::Float(50.))];
    let half = with_animator(layout(), &opacity);
    check(&gpu, "gradients, opacity", half, &faded(&COLORED, 0.5));

    // The interface draws them on their own.
    let file = skrifa::FontRef::from_index(font, 0).unwrap();
    for (glyph, letter) in (1..).zip(0..5) {
        let glyph = skrifa::GlyphId::new(glyph);
        assert!(bae_text::emoji::is_drawn(&file, glyph));
        let drawn = bae_text::emoji::drawn(&file, glyph, 100.).unwrap();
        let of_it = |([x, y], color): &([i32; 2], [f32; 4])| {
            let (x, y) = (x - letter * 100, y - drawn.at[1]);
            let inside = (10..90).contains(&x) && (0..drawn.size[1] as i32).contains(&y);
            inside.then(|| ((x - drawn.at[0]) as usize, y as usize, *color))
        };
        for (x, y, color) in COLORED.iter().filter_map(of_it) {
            let is = drawn.pixels[y * drawn.size[0] + x].map(|n| f32::from(n) / 255.);
            assert!(close(is, color, 0.02), "{letter}: {is:?} at {x}, {y}");
        }
    }
}
