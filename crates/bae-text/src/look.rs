//! Which glyphs the GPU path may leave to the renderer, and which it has to give it as
//! outlines.
//!
//! Vello draws a font's bitmap of a glyph wherever there is one, whatever the size of the
//! text. Those of emoji are pictures; the black and white ones that many fonts for Chinese,
//! Japanese and Korean carry for small text on a screen (SimSun, MS Gothic, Gulim) it leaves
//! out, or draws all but transparent, and says so in the log at most. After Effects draws the
//! outlines.

use std::cell::RefCell;
use std::sync::Arc;

use kurbo::BezPath;
use rustc_hash::FxHashMap;
use skrifa::bitmap::{BitmapData, BitmapGlyph};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::DrawSettings;
use skrifa::raw::TableProvider as _;
use skrifa::string::StringId;
use skrifa::{FontRef, GlyphId, MetadataProvider as _};

use crate::layout::{GlyphRun, PositionedGlyph, TextLayout};
use crate::outline::{KurboPen, glyph_outlines, run_of};

/// How a glyph gets into the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// The renderer takes its outline from the font.
    Font,
    /// The renderer takes a picture in its own colours from the font (emoji).
    Picture,
    /// Its outline, which the renderer has to be given: from the font it would take a bitmap
    /// that is no picture.
    Outline,
    /// The font has nothing for it that can be drawn.
    Nothing,
}

/// What is known of a font.
struct Known {
    /// No glyph has anything but an outline.
    plain: bool,
    glyphs: FxHashMap<u32, Look>,
    outlines: FxHashMap<Set, Option<Arc<BezPath>>>,
}

/// A glyph as a run sets it: its size and how it is widened, slanted and scaled, by their bits.
#[derive(PartialEq, Eq, Hash)]
struct Set {
    glyph: u32,
    sizes: [u32; 3],
    basis: [u64; 6],
    instance: Vec<i16>,
}

/// (Animated text asks for every glyph of every frame.)
fn known<T>(run: &GlyphRun, ask: impl FnOnce(&mut Known) -> T) -> T {
    thread_local! {
        static FONTS: RefCell<FxHashMap<(u64, u32), Known>> = RefCell::default();
    }
    FONTS.with_borrow_mut(|fonts| {
        if fonts.len() > 256 {
            fonts.clear();
        }
        let key = (run.font.data.id(), run.font.index);
        ask(fonts.entry(key).or_insert_with(|| Known {
            plain: font_of(run).is_some_and(|font| {
                let colors = font.colr().is_ok() && font.cpal().is_ok();
                !colors && font.bitmap_strikes().is_empty()
            }),
            glyphs: FxHashMap::default(),
            outlines: FxHashMap::default(),
        }))
    })
}

fn font_of(run: &GlyphRun) -> Option<FontRef<'_>> {
    FontRef::from_index(run.font.data.as_ref(), run.font.index).ok()
}

/// Whether the renderer takes the outline of every glyph from the run's font.
pub(crate) fn is_plain(run: &GlyphRun) -> bool {
    known(run, |font| font.plain)
}

pub(crate) fn look(run: &GlyphRun, glyph: u32) -> Look {
    known(run, |font| match font.plain {
        true => Look::Font,
        false => *(font.glyphs.entry(glyph)).or_insert_with(|| judge(run, glyph)),
    })
}

/// The outline of a glyph of `run`, at its place on the baseline ([`glyph_outlines`]). It is
/// worked out once: a text whose characters move is drawn anew in every frame.
pub(crate) fn outline(run: &GlyphRun, glyph: u32) -> Option<Arc<BezPath>> {
    /// Several times the characters of a long text.
    const MOST: usize = 8192;
    let set = Set {
        glyph,
        sizes: [run.font_size, run.embolden, run.skew_degrees].map(f32::to_bits),
        basis: run.basis.as_coeffs().map(f64::to_bits),
        instance: run.normalized_coords.clone(),
    };
    known(run, |font| {
        if font.outlines.len() >= MOST {
            font.outlines.clear();
        }
        let outline = font.outlines.entry(set).or_insert_with(|| {
            let at_start = PositionedGlyph {
                id: glyph,
                x: 0.0,
                y: 0.0,
                char_index: 0,
            };
            let outline = glyph_outlines(&run_of(run, at_start)).pop().flatten();
            outline.map(Arc::new)
        });
        outline.clone()
    })
}

fn judge(run: &GlyphRun, glyph: u32) -> Look {
    let Some(font) = font_of(run) else {
        return Look::Nothing;
    };
    let id = GlyphId::new(glyph);
    let colored = font.color_glyphs().get(id).is_some();
    if colored && font.cpal().is_ok() {
        return Look::Picture;
    }
    let bitmap = font.bitmap_strikes().glyph_for_size(Size::unscaled(), id);
    match bitmap {
        None if !colored => Look::Font,
        Some(bitmap) if is_picture(&bitmap) => Look::Picture,
        bitmap => match has_outline(&font, id) || bitmap.is_none_or(|b| is_blank(&b)) {
            true => Look::Outline,
            false => Look::Nothing,
        },
    }
}

/// Whether it can be drawn: with colours, as a picture has. (Vello takes no grey PNG, on Linux
/// [`crate::picture`] does.)
fn is_picture(bitmap: &BitmapGlyph<'_>) -> bool {
    /// Where a PNG says of which kind its colours are, and the kinds: RGB, a palette, RGBA; grey.
    const KIND: usize = 25;
    match &bitmap.data {
        BitmapData::Bgra(_) => true,
        BitmapData::Png(png) => match png.get(KIND) {
            Some(2 | 3 | 6) => true,
            Some(0 | 4) => crate::picture::HERE,
            _ => false,
        },
        BitmapData::Mask(_) => false,
    }
}

/// A space, say.
fn is_blank(bitmap: &BitmapGlyph<'_>) -> bool {
    match &bitmap.data {
        BitmapData::Mask(mask) => mask.data.iter().all(|byte| *byte == 0),
        _ => false,
    }
}

fn has_outline(font: &FontRef<'_>, id: GlyphId) -> bool {
    let mut pen = KurboPen(BezPath::new());
    let settings = DrawSettings::unhinted(Size::new(1000.0), LocationRef::default());
    let outline = font.outline_glyphs().get(id);
    outline.is_some_and(|o| o.draw(settings, &mut pen).is_ok()) && !pen.0.is_empty()
}

/// The characters of `text`, which `layout` is of, that nothing draws, by font: its
/// PostScript name and they, each once.
pub(crate) fn undrawn(layout: &TextLayout, text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for run in layout.runs.iter().filter(|run| !is_plain(run)) {
        let missing = (run.glyphs.iter()).filter(|g| look(run, g.id) == Look::Nothing);
        let characters = missing.filter_map(|g| layout.chars.get(g.char_index));
        let mut characters = characters
            .flat_map(|c| text.chars().skip(c.source.start).take(c.source.len()))
            .filter(|c| !c.is_whitespace() && !c.is_control())
            .peekable();
        if characters.peek().is_none() {
            continue;
        }
        let name = font_of(run)
            .and_then(|font| font.localized_strings(StringId::POSTSCRIPT_NAME).next())
            .map_or_else(String::new, |name| name.to_string());
        let at = out.iter().position(|(font, _)| *font == name);
        let at = at.unwrap_or_else(|| {
            out.push((name, String::new()));
            out.len() - 1
        });
        for c in characters {
            if !out[at].1.contains(c) {
                out[at].1.push(c);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use bae_model::TextDocument;
    use kurbo::Affine;

    use super::*;
    use crate::FontSystem;
    use crate::outline::char_outlines;
    use bae_vector::render::VectorDraw as _;

    /// `text` in one of the fonts of `tests/fonts/generate_bitmaps.py`, and nothing else there.
    fn layout(font: &[u8], text: &str, size: f64) -> TextLayout {
        let mut fonts = FontSystem::without_system_fonts();
        let faces = fonts.register_font_data(font.to_vec());
        let doc = TextDocument::new(text, faces[0].postscript_name.clone(), size);
        crate::layout_text(&mut fonts, &doc)
    }

    const BITMAPS: &[u8] = include_bytes!("../tests/fonts/bitmaps.ttf");
    const OUTLINES: &[u8] = include_bytes!("../tests/fonts/outlines.ttf");
    const COLORS: &[u8] = include_bytes!("../tests/fonts/colors.ttf");

    fn looks(font: &[u8], text: &str) -> Vec<Look> {
        let layout = layout(font, text, 40.0);
        let of =
            |run: &GlyphRun| -> Vec<Look> { run.glyphs.iter().map(|g| look(run, g.id)).collect() };
        layout.runs.iter().flat_map(of).collect()
    }

    /// Only what the font has nothing but a bitmap for is not drawn; pictures stay pictures.
    #[test]
    fn a_bitmap_without_colours_is_no_picture() {
        use Look::{Font, Nothing, Outline, Picture};
        assert_eq!(looks(BITMAPS, "ABCD"), [Outline, Outline, Nothing, Font]);
        assert_eq!(looks(OUTLINES, "ABD"), [Font; 3]);
        assert_eq!(looks(COLORS, "AB"), [Picture, Font]);
        assert!(is_plain(&layout(OUTLINES, "A", 40.0).runs[0]));
        assert!(!is_plain(&layout(BITMAPS, "D", 40.0).runs[0]));
    }

    #[test]
    fn characters_nothing_draws_are_named_with_their_font() {
        let text = "CA C D";
        let missing = |font| undrawn(&layout(font, text, 40.0), text);
        let c = ("BAEFixtureBitmaps".to_owned(), "C".to_owned());
        assert_eq!(missing(BITMAPS), [c]);
        assert!(undrawn(&layout(BITMAPS, "AB D", 40.0), "AB D").is_empty());
        assert!(undrawn(&layout(COLORS, "AB", 40.0), "AB").is_empty());
    }

    /// Vello is given paths, at any size, and no bitmap to choose; the shapes, masks and paths
    /// made of the text are those of the font without bitmaps.
    #[test]
    fn a_font_with_bitmaps_is_drawn_by_its_outlines() {
        for size in [9.0, 12.0, 16.0, 70.0, 200.0] {
            let with = layout(BITMAPS, "ABD", size);
            let mut scene = vello::Scene::new();
            let all = kurbo::Rect::new(-1e4, -1e4, 1e4, 1e4);
            with.encode(&mut scene, Affine::IDENTITY, all);
            let resources = &scene.encoding().resources;
            let given = resources.glyphs.iter().map(|g| g.id).collect::<Vec<_>>();
            let d = with.runs[0].glyphs[2].id;
            assert_eq!(given, [d], "at {size} only D is left to Vello");
            assert_eq!(scene.encoding().n_paths, 1, "A and B, at {size}");
            assert!(!resources.patches.iter().any(is_image), "at {size}");
            let without = layout(OUTLINES, "ABD", size);
            assert_eq!(char_outlines(&with), char_outlines(&without));
            assert_eq!(with.bounds(true), without.bounds(true));
        }
    }

    /// The same for the fonts with such bitmaps that come with Windows, those that are there.
    #[test]
    fn the_bitmap_fonts_of_windows_are_drawn_by_their_outlines() {
        let mut fonts = FontSystem::new();
        let (han, kana, hangul) = ("第一篇章宋体漢字", "ひらカナ第一", "한글가나");
        for (font, text) in [
            ("SimSun", han),
            ("NSimSun", han),
            ("MingLiU", han),
            ("PMingLiU", han),
            ("MS-Gothic", kana),
            ("MS-PGothic", kana),
            ("MS-Mincho", kana),
            ("Gulim", hangul),
            ("Batang", hangul),
        ] {
            if fonts.resolve(font) == crate::FontMatch::Missing {
                continue;
            }
            let mut by_outline = 0;
            for size in [12.0, 16.0, 70.0, 200.0] {
                let layout = crate::layout_text(&mut fonts, &TextDocument::new(text, font, size));
                assert_eq!(undrawn(&layout, text), [], "{font} at {size}");
                let given = |run: &GlyphRun| {
                    let looks = run.glyphs.iter().map(|g| look(run, g.id));
                    looks.filter(|look| *look == Look::Outline).count()
                };
                by_outline += layout.runs.iter().map(given).sum::<usize>();
                let mut scene = vello::Scene::new();
                let all = kurbo::Rect::new(-1e4, -1e4, 1e4, 1e4);
                layout.encode(&mut scene, Affine::IDENTITY, all);
                let patches = &scene.encoding().resources.patches;
                assert!(!patches.iter().any(is_image), "{font} at {size}");
            }
            eprintln!("{font}: {by_outline} characters in four sizes had their outlines given");
        }
    }

    fn is_image(patch: &vello::low_level::vello_encoding::Patch) -> bool {
        use vello::low_level::vello_encoding::Patch;
        matches!(patch, Patch::Image { .. })
    }

    /// What a frame of an animated text costs before the graphics card: 200 characters of a
    /// Chinese font, each drawn on its own, taken from the font and by their outlines. Run with
    /// `cargo test --release -p bae-text --features render animated_text_costs -- --ignored --nocapture`.
    #[test]
    #[ignore = "benchmark"]
    fn animated_text_costs() {
        let mut fonts = FontSystem::new();
        let font = ["STSongti-SC-Regular", "SimSun", "NotoSansCJKsc-Regular"]
            .into_iter()
            .find(|name| fonts.resolve(name) != crate::FontMatch::Missing);
        let Some(font) = font else {
            eprintln!("no Chinese font here");
            return;
        };
        let text: String = (0..200)
            .map(|i| char::from_u32(0x5000 + i * 13).unwrap())
            .collect();
        let doc = TextDocument::new(text, font, 90.0);
        let layout = crate::layout_text(&mut fonts, &doc);
        let brush = vello::peniko::Brush::Solid(vello::peniko::Color::WHITE);
        let paint = crate::render::Paint::Fill(&brush);
        // (It keeps the glyphs it had, from frame to frame.)
        let mut resolver = vello::low_level::vello_encoding::Resolver::new();
        let mut frame = |by_outlines: bool, n: i32| {
            let begun = std::time::Instant::now();
            let mut scene = vello::Scene::new();
            for run in &layout.runs {
                for (i, g) in run.glyphs.iter().enumerate() {
                    let at = Affine::rotate(f64::from(n) * 0.01 + i as f64 * 0.1);
                    let one = std::slice::from_ref(g);
                    match by_outlines {
                        true => crate::render::draw_outlines(&mut scene, run, at, one, &paint),
                        false => crate::render::draw_from_font(&mut scene, run, at, one, &paint),
                    }
                }
            }
            let mut packed = Vec::new();
            resolver.resolve(scene.encoding(), &mut packed);
            (begun.elapsed().as_secs_f64() * 1000.0, packed.len())
        };
        for by_outlines in [false, true] {
            let first = frame(by_outlines, 0).0;
            let mut times: Vec<_> = (1..62).map(|n| frame(by_outlines, n)).collect();
            times.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (time, bytes) = times[30];
            eprintln!(
                "PERF {font}, 200 characters, {}: {time:.3} ms a frame, the first {first:.2} ms, {bytes} bytes",
                ["from the font", "by outlines"][usize::from(by_outlines)]
            );
        }
    }
}
