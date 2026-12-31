//! Pictures drawn, on Linux.
//!
//! Vello draws them, too, but it turns and slants them about their corner, decodes them anew in every
//! frame, does not make them smaller before it draws them small, and draws them once for the fill of a
//! text and once more for its stroke; `vello_cpu` draws none.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::Arc;

use bae_vector::Rgba;
use parking_lot::Mutex;
use skrifa::instance::NormalizedCoord;
use vello::Scene;
use vello::peniko::{
    Blob, Brush, Color, Fill, ImageAlphaType, ImageBrush, ImageData, ImageFormat, ImageQuality,
    ImageSampler, Mix,
};
use vello_cpu::color::PremulRgba8;
use vello_cpu::{ImageSource, Pixmap, RenderContext};

use super::*;
use crate::layout::{GlyphRun, PositionedGlyph};
use crate::look::{Look, is_plain, look};
use crate::render::{Paint, draw_from_font};

struct Picture {
    /// It, and smaller ones, each half as large as the one before.
    sizes: Vec<Arc<Pixmap>>,
    /// [`place`] of the first.
    place: Affine,
}

/// A [`Picture`] as Vello has it, which knows by the data what is on the card already.
struct Drawable {
    picture: Picture,
    images: Vec<ImageData>,
}

/// The pixels of a picture, not copied.
struct Pixels(Arc<Pixmap>);

impl AsRef<[u8]> for Pixels {
    fn as_ref(&self) -> &[u8] {
        self.0.data_as_u8_slice()
    }
}

/// The picture of `glyph` in the font of `run`, decoded once; `None`: it is of outlines in several
/// colours, or damaged.
fn picture(run: &GlyphRun, glyph: u32) -> Option<Arc<Drawable>> {
    /// About 25 MB.
    const MOST: usize = 256;
    type Known = BTreeMap<(u64, u32, u32), Option<Arc<Drawable>>>;
    static KNOWN: Mutex<Known> = Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock();
    let key = (run.font.data.id(), run.font.index, glyph);
    if known.len() >= MOST && !known.contains_key(&key) {
        known.clear();
    }
    let read = || {
        let font = FontRef::from_index(run.font.data.as_ref(), run.font.index).ok()?;
        let picture = Picture::of(&font, GlyphId::new(glyph))?;
        let image = |pixels: &Arc<Pixmap>| ImageData {
            data: Blob::new(Arc::new(Pixels(pixels.clone()))),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::AlphaPremultiplied,
            width: pixels.width().into(),
            height: pixels.height().into(),
        };
        let images = picture.sizes.iter().map(image).collect();
        Some(Arc::new(Drawable { picture, images }))
    };
    known.entry(key).or_insert_with(read).clone()
}

/// The pixels of a bitmap in a font; `None`: it is damaged, or larger than any emoji font has them.
fn decoded(bitmap: &BitmapGlyph<'_>) -> Option<Pixmap> {
    const MOST: u32 = 2048;
    let (width, height) = (bitmap.width, bitmap.height);
    if width == 0 || height == 0 || width.max(height) > MOST {
        return None;
    }
    let pixels: Vec<PremulRgba8> = match &bitmap.data {
        BitmapData::Bgra(data) => {
            let pixels = data.as_chunks::<4>().0.iter();
            pixels
                .map(|&[b, g, r, a]| PremulRgba8 { r, g, b, a })
                .collect()
        }
        BitmapData::Png(data) => {
            let mut decoder = png::Decoder::new(Cursor::new(*data));
            decoder.set_transformations(
                png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
            );
            let mut reader = decoder.read_info().ok()?;
            if reader.info().size() != (width, height) {
                return None;
            }
            let mut buffer = vec![0; reader.output_buffer_size()?];
            let info = reader.next_frame(&mut buffer).ok()?;
            let faded = |[r, g, b, a]: [u8; 4]| {
                let [r, g, b] = [r, g, b].map(|n| {
                    let n = u16::from(n) * u16::from(a);
                    ((n + 127) / 255) as u8
                });
                PremulRgba8 { r, g, b, a }
            };
            match info.color_type {
                png::ColorType::Rgba => {
                    let pixels = buffer.as_chunks::<4>().0.iter();
                    pixels.map(|pixel| faded(*pixel)).collect()
                }
                png::ColorType::GrayscaleAlpha => {
                    let pixels = buffer.as_chunks::<2>().0.iter();
                    pixels.map(|&[n, a]| faded([n, n, n, a])).collect()
                }
                _ => return None,
            }
        }
        BitmapData::Mask(_) => return None,
    };
    let (width, height) = (width as u16, height as u16);
    (pixels.len() == usize::from(width) * usize::from(height))
        .then(|| Pixmap::from_parts(pixels, width, height))
}

/// `image`, half as large. Beyond its edges there is nothing.
fn halved(image: &Pixmap) -> Pixmap {
    let (width, height) = (image.width().div_ceil(2), image.height().div_ceil(2));
    let of_four = |(x, y): (u16, u16)| {
        let mut sum = [0u16; 4];
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| (2 * x + i, 2 * y + j)) {
            if x < image.width() && y < image.height() {
                let p = image.sample(x, y);
                let p = [p.r, p.g, p.b, p.a].map(u16::from);
                sum = std::array::from_fn(|i| sum[i] + p[i]);
            }
        }
        let [r, g, b, a] = sum.map(|n| ((n + 2) / 4) as u8);
        PremulRgba8 { r, g, b, a }
    };
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    Pixmap::from_parts(pixels.map(of_four).collect(), width, height)
}

/// From an em to the pixels, for `glyph` of `run`.
fn glyph_at(run: &GlyphRun, glyph: &PositionedGlyph, transform: Affine) -> Affine {
    let lean = f64::from(run.skew_degrees).to_radians().tan();
    transform
        * Affine::translate((f64::from(glyph.x), f64::from(glyph.y)))
        * run.basis
        * Affine::new([1.0, 0.0, -lean, 1.0, 0.0, 0.0])
        * Affine::scale(f64::from(run.font_size))
}

/// From the units of the font to an em, y down, for a glyph of outlines in several colours; `None`: it
/// is none.
fn units(font: &FontRef<'_>, glyph: GlyphId) -> Option<Affine> {
    let head = font.head().ok().filter(|_| is_colored(font, glyph))?;
    let unit = 1.0 / f64::from(head.units_per_em());
    unit.is_finite()
        .then_some(Affine::scale_non_uniform(unit, -unit))
}

impl Picture {
    /// Of a glyph; `None`: it is of outlines in several colours, or damaged.
    fn of(font: &FontRef<'_>, glyph: GlyphId) -> Option<Self> {
        if font.color_glyphs().get(glyph).is_some() {
            return None;
        }
        let bitmap = bitmap_of(font, glyph)?;
        let place = place(font, &bitmap)?;
        let mut sizes = vec![Arc::new(decoded(&bitmap)?)];
        while let Some(large) = sizes.last().filter(|p| p.width().max(p.height()) > 8) {
            let small = halved(large);
            sizes.push(Arc::new(small));
        }
        Some(Self { sizes, place })
    }

    /// Which of its sizes to take where `em` has a font size of 1, where that is and how to scale it;
    /// `None`: it is too thin to be seen.
    fn fitted(&self, em: Affine) -> Option<(usize, Affine, ImageQuality)> {
        let at = em * self.place;
        let scale = at.determinant().abs().sqrt();
        if !at.is_finite() || scale < 1e-4 {
            return None;
        }
        let halvings = (-scale.log2()).floor().max(0.0) as usize;
        let halvings = halvings.min(self.sizes.len() - 1);
        let larger = f64::from(1u32 << halvings);
        let quality = match scale * larger > 1.0 {
            true => ImageQuality::High,
            false => ImageQuality::Medium,
        };
        Some((halvings, at * Affine::scale(larger), quality))
    }

    fn draw_in(&self, ctx: &mut RenderContext, em: Affine) {
        let Some((size, at, quality)) = self.fitted(em) else {
            return;
        };
        let pixels = &self.sizes[size];
        ctx.set_transform(at);
        ctx.set_paint(vello_cpu::Image {
            image: ImageSource::Pixmap(pixels.clone()),
            sampler: ImageSampler::new().with_quality(quality),
        });
        let (width, height) = (pixels.width(), pixels.height());
        ctx.fill_rect(&Rect::new(0.0, 0.0, width.into(), height.into()));
    }
}

/// A picture for text that somebody else draws: the interface.
#[cfg(target_os = "linux")]
pub struct Drawn {
    /// Its upper left corner from the origin of the glyph, in pixels, y down.
    pub at: [i32; 2],
    /// Its width and its height in pixels.
    pub size: [usize; 2],
    /// Row by row, premultiplied.
    pub pixels: Vec<[u8; 4]>,
}

/// Whether `glyph` is a picture that [`drawn`] draws.
#[cfg(target_os = "linux")]
pub fn is_drawn(font: &FontRef<'_>, glyph: GlyphId) -> bool {
    units(font, glyph).is_some() || bitmap_of(font, glyph).is_some()
}

/// The picture of a glyph where an em is `size` pixels.
#[cfg(target_os = "linux")]
pub fn drawn(font: &FontRef<'_>, glyph: GlyphId, size: f32) -> Option<Drawn> {
    let outline = font.glyph_metrics(Size::new(1.0), LocationRef::default());
    let outline = outline.bounds(glyph);
    let bounds = drawn_box(font, glyph, LocationRef::default(), outline)?;
    let [left, low, right, high] = bounds.map(|n| f64::from(n) * f64::from(size));
    let bounds = Rect::new(left, -high, right, -low).expand();
    let (width, height) = (bounds.width(), bounds.height());
    if !(1.0..2048.0).contains(&width) || !(1.0..2048.0).contains(&height) {
        return None;
    }
    let (width, height) = (width as u16, height as u16);
    let mut ctx = RenderContext::new(width, height);
    let em = Affine::translate((-bounds.x0, -bounds.y0)) * Affine::scale(size.into());
    if let Some(units) = units(font, glyph) {
        // (Few have any of the text's colour, which is a light one there.)
        let at = LocationRef::default();
        colors::draw(&mut ctx, font, glyph, at, em * units, Color::WHITE);
    } else {
        Picture::of(font, glyph)?.draw_in(&mut ctx, em);
    }
    let mut pixels = Pixmap::new(width, height);
    ctx.render(&mut pixels, &mut vello_cpu::Resources::new());
    Some(Drawn {
        at: [bounds.x0 as i32, bounds.y0 as i32],
        size: [width.into(), height.into()],
        pixels: pixels.data_as_u8_slice().as_chunks().0.to_vec(),
    })
}

/// The characters of `text` that are pictures, as a drawing of shapes takes them, each with the index of
/// its character.
#[cfg(target_os = "linux")]
pub(crate) fn images(text: &crate::TextLayout) -> Vec<(usize, bae_vector::ImageDraw)> {
    let mut out = Vec::new();
    for run in text.runs.iter().filter(|run| !is_plain(run)) {
        for glyph in &run.glyphs {
            if look(run, glyph.id) != Look::Picture {
                continue;
            }
            let Some((picture, place)) = image(run, glyph.id) else {
                continue;
            };
            let style = text.styles.get(glyph.char_index);
            let own = style.map_or(Affine::IDENTITY, |s| s.transform);
            let image = bae_vector::ImageDraw {
                picture,
                transform: glyph_at(run, glyph, own) * place,
                opacity: 1.0,
            };
            out.push((glyph.char_index, image));
        }
    }
    out
}

/// The picture of `glyph` in the font of `run`, drawn once, and from its pixels to an em.
#[cfg(target_os = "linux")]
fn image(run: &GlyphRun, glyph: u32) -> Option<(Arc<bae_vector::Picture>, Affine)> {
    /// The pixels of an em: twice as many as the fonts' own pictures have.
    const EM: f32 = 256.0;
    /// About 30 MB.
    const MOST: usize = 64;
    type Known = BTreeMap<(u64, u32, u32), Option<(Arc<bae_vector::Picture>, Affine)>>;
    static KNOWN: Mutex<Known> = Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock();
    let key = (run.font.data.id(), run.font.index, glyph);
    if known.len() >= MOST && !known.contains_key(&key) {
        known.clear();
    }
    let draw = || {
        let font = FontRef::from_index(run.font.data.as_ref(), run.font.index).ok()?;
        let drawn = drawn(&font, GlyphId::new(glyph), EM)?;
        let straight = |[r, g, b, a]: [u8; 4]| {
            let of = |n: u8| (u32::from(n) * 255 / u32::from(a).max(1)).min(255) as u8;
            [of(r), of(g), of(b), a]
        };
        let pixels = drawn.pixels.into_iter().flat_map(straight).collect();
        let picture = bae_vector::Picture::new(drawn.size.map(|n| n as u32), pixels, true)?;
        let [x, y] = drawn.at.map(f64::from);
        let place = Affine::scale(1.0 / f64::from(EM)) * Affine::translate((x, y));
        Some((Arc::new(picture), place))
    };
    known.entry(key).or_insert_with(draw).clone()
}

/// Encodes `glyphs` of `run`: the pictures among them here, with `others` what lies between them.
/// `color`: that of the text, as opaque as they are; `None`: this is not the pass to draw them in.
/// `clip`: around all that is drawn.
pub(crate) fn encode(
    scene: &mut Scene,
    run: &GlyphRun,
    transform: Affine,
    glyphs: &[PositionedGlyph],
    color: Option<Rgba>,
    mut clip: impl FnMut() -> Rect,
    mut others: impl FnMut(&mut Scene, &[PositionedGlyph]),
) {
    if !HERE || is_plain(run) {
        others(scene, glyphs);
        return;
    }
    let is_picture = |g: &PositionedGlyph| look(run, g.id) == Look::Picture;
    for glyphs in glyphs.chunk_by(|a, b| is_picture(a) == is_picture(b)) {
        if !is_picture(&glyphs[0]) {
            others(scene, glyphs);
            continue;
        }
        let Some([r, g, b, alpha]) = color else {
            continue;
        };
        for glyph in glyphs {
            if let Some(drawable) = picture(run, glyph.id) {
                let em = glyph_at(run, glyph, transform);
                if let Some((size, at, quality)) = drawable.picture.fitted(em) {
                    let brush = ImageBrush::new(drawable.images[size].clone());
                    let brush = brush.with_quality(quality).with_alpha(alpha);
                    scene.draw_image(&brush, at);
                }
                continue;
            }
            // Vello has its outlines, and no transparency for them.
            if alpha < 1.0 {
                scene.push_layer(Fill::NonZero, Mix::Normal, alpha, Affine::IDENTITY, &clip());
            }
            let brush = Brush::Solid(Color::new([r, g, b, 1.0]));
            let one = std::slice::from_ref(glyph);
            draw_from_font(scene, run, transform, one, &Paint::Fill(&brush));
            if alpha < 1.0 {
                scene.pop_layer();
            }
        }
    }
}

/// The same for one glyph with `vello_cpu`, whose transform is `transform`. `false`: it is none that is
/// drawn here.
pub(crate) fn draw_cpu(
    ctx: &mut RenderContext,
    run: &GlyphRun,
    transform: Affine,
    glyph: &PositionedGlyph,
    color: Option<Rgba>,
) -> bool {
    if !HERE || is_plain(run) || look(run, glyph.id) != Look::Picture {
        return false;
    }
    let drawable = picture(run, glyph.id);
    let font = FontRef::from_index(run.font.data.as_ref(), run.font.index);
    let font = font.ok().filter(|_| drawable.is_none());
    let units = font.as_ref().and_then(|f| units(f, GlyphId::new(glyph.id)));
    if drawable.is_none() && units.is_none() {
        return false;
    }
    if let Some([r, g, b, alpha]) = color {
        // (It has no images that are more transparent than their pixels.)
        if alpha < 1.0 {
            ctx.push_opacity_layer(alpha.max(0.0));
        }
        let em = glyph_at(run, glyph, transform);
        if let Some(drawable) = drawable {
            drawable.picture.draw_in(ctx, em);
        } else if let (Some(font), Some(units)) = (&font, units) {
            let coords = run.normalized_coords.iter();
            let coords: Vec<_> = coords.map(|c| NormalizedCoord::from_bits(*c)).collect();
            let (glyph, at) = (GlyphId::new(glyph.id), LocationRef::new(&coords));
            colors::draw(ctx, font, glyph, at, em * units, Color::new([r, g, b, 1.0]));
        }
        ctx.set_transform(transform);
        if alpha < 1.0 {
            ctx.pop_layer();
        }
    }
    true
}
