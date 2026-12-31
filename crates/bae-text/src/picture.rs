//! Characters that are pictures in their font (emoji): where they are, and drawn.
//!
//! The emoji of a Linux are bitmaps and nothing else. Whoever asks for their outlines, as for those of
//! other characters, learns that there is nothing: a text of an emoji alone was empty, and in others
//! they were cut off where the letters end.

#[cfg(feature = "render")]
mod colors;
#[cfg(feature = "render")]
mod draw;
#[cfg(all(feature = "render", target_os = "linux"))]
pub(crate) use draw::images;
#[cfg(all(feature = "render", target_os = "linux"))]
pub use draw::{Drawn, drawn, is_drawn};
#[cfg(feature = "render")]
pub(crate) use draw::{draw_cpu, encode};

use kurbo::{Affine, Rect};
use skrifa::bitmap::{BitmapData, BitmapFormat, BitmapGlyph, Origin};
use skrifa::instance::{LocationRef, Size};
use skrifa::metrics::BoundingBox;
use skrifa::raw::TableProvider as _;
use skrifa::string::StringId;
use skrifa::{FontRef, GlyphId, MetadataProvider as _};

/// Whether this is done here. (The other systems are as they were: Vello draws the pictures, and their
/// fonts have outlines, too.)
pub(crate) const HERE: bool = cfg!(target_os = "linux");

/// The largest picture `font` has of `glyph`. (Black and white bitmaps are none.)
fn bitmap_of<'a>(font: &FontRef<'a>, glyph: GlyphId) -> Option<BitmapGlyph<'a>> {
    let bitmap = font
        .bitmap_strikes()
        .glyph_for_size(Size::unscaled(), glyph);
    bitmap.filter(|b| !matches!(b.data, BitmapData::Mask(_)))
}

/// From the pixels of `bitmap` to its place on the baseline at a font size of 1, y down.
fn place(font: &FontRef<'_>, bitmap: &BitmapGlyph<'_>) -> Option<Affine> {
    let units = f64::from(font.head().ok()?.units_per_em());
    let pixel = 1.0 / f64::from(bitmap.ppem_y);
    let [mut x, mut y] = [bitmap.bearing_x, bitmap.bearing_y].map(|n| f64::from(n) / units);
    // (Apple moves its own by so much, whatever the font says.)
    let is_apples = || {
        let mut names = font.localized_strings(StringId::POSTSCRIPT_NAME);
        names.any(|name| name.chars().eq("AppleColorEmoji".chars()))
    };
    if font.bitmap_strikes().format() == Some(BitmapFormat::Sbix) && is_apples() {
        [x, y] = [0.0, -0.125];
    }
    x += f64::from(bitmap.inner_bearing_x) * pixel;
    y += f64::from(bitmap.inner_bearing_y) * pixel;
    if bitmap.placement_origin == Origin::BottomLeft {
        y += f64::from(bitmap.height) * pixel;
    }
    let place = Affine::new([pixel, 0.0, 0.0, pixel, x, -y]);
    (bitmap.ppem_y > 0.0 && place.is_finite()).then_some(place)
}

/// Where the picture of `glyph` is at a font size of 1, `[x_min, y_min, x_max, y_max]` (y up); `None`:
/// it is none, or `outline`, the box of its own outline, says it.
pub(crate) fn alone(
    font: &FontRef<'_>,
    glyph: GlyphId,
    location: LocationRef<'_>,
    outline: Option<BoundingBox>,
) -> Option<[f32; 4]> {
    let says_it = outline.is_some_and(|b| b.x_min < b.x_max || b.y_min < b.y_max);
    (HERE && !says_it).then(|| bounds(font, glyph, location))?
}

/// The same where the picture is drawn although the glyph has an outline: one of outlines in several
/// colours goes before it.
pub(crate) fn drawn_box(
    font: &FontRef<'_>,
    glyph: GlyphId,
    location: LocationRef<'_>,
    outline: Option<BoundingBox>,
) -> Option<[f32; 4]> {
    match HERE && is_colored(font, glyph) {
        true => bounds(font, glyph, location),
        false => alone(font, glyph, location, outline),
    }
}

/// Whether `glyph` is a picture of outlines in several colours.
fn is_colored(font: &FontRef<'_>, glyph: GlyphId) -> bool {
    font.color_glyphs().get(glyph).is_some() && font.cpal().is_ok()
}

fn bounds(font: &FontRef<'_>, glyph: GlyphId, location: LocationRef<'_>) -> Option<[f32; 4]> {
    let em = Size::new(1.0);
    let Some(color) = font.color_glyphs().get(glyph) else {
        let bitmap = bitmap_of(font, glyph)?;
        let pixels = Rect::new(0.0, 0.0, bitmap.width.into(), bitmap.height.into());
        let r = place(font, &bitmap)?.transform_rect_bbox(pixels);
        return Some([r.x0, -r.y1, r.x1, -r.y0].map(|n| n as f32));
    };
    // Outlines in several colours: the box the font gives them, or that of all, or of the outline for
    // who has no colours.
    let sides = |b: BoundingBox| [b.x_min, b.y_min, b.x_max, b.y_max];
    if let Some(clip) = color.bounding_box(location, em) {
        return Some(sides(clip));
    }
    let metrics = font.glyph_metrics(em, location);
    let colors = font.colr().ok()?;
    let layers = colors.v0_base_glyph(glyph).into_iter().flatten();
    let layers = layers.filter_map(|i| metrics.bounds(colors.v0_layer(i)?.0.into()));
    let around = |a: [f32; 4], b: [f32; 4]| {
        let [least, most] = [f32::min, f32::max];
        [
            least(a[0], b[0]),
            least(a[1], b[1]),
            most(a[2], b[2]),
            most(a[3], b[3]),
        ]
    };
    let own = metrics.bounds(glyph).filter(|b| b.y_max > b.y_min);
    let all = layers.map(sides).reduce(around);
    all.or_else(|| own.map(sides)).or_else(|| {
        let line = font.metrics(em, location);
        Some([
            0.0,
            line.descent,
            metrics.advance_width(glyph)?,
            line.ascent,
        ])
    })
}
