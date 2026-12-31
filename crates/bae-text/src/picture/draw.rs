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
    /// The same for Vello, which knows by their data what it has on the card.
    images: Vec<ImageData>,
    /// [`place`] of the first.
    place: Affine,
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
fn picture(run: &GlyphRun, glyph: u32) -> Option<Arc<Picture>> {
    /// About 25 MB.
    const MOST: usize = 256;
    type Known = BTreeMap<(u64, u32, u32), Option<Arc<Picture>>>;
    static KNOWN: Mutex<Known> = Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock();
    let key = (run.font.data.id(), run.font.index, glyph);
    if known.len() >= MOST && !known.contains_key(&key) {
        known.clear();
    }
    let read = || {
        let font = FontRef::from_index(run.font.data.as_ref(), run.font.index).ok()?;
        let glyph = GlyphId::new(glyph);
        if font.color_glyphs().get(glyph).is_some() {
            return None;
        }
        let bitmap = bitmap_of(&font, glyph)?;
        let place = place(&font, &bitmap)?;
        let mut sizes = vec![Arc::new(decoded(&bitmap)?)];
        while let Some(large) = sizes.last().filter(|p| p.width().max(p.height()) > 8) {
            let small = halved(large);
            sizes.push(Arc::new(small));
        }
        let image = |pixels: &Arc<Pixmap>| ImageData {
            data: Blob::new(Arc::new(Pixels(pixels.clone()))),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::AlphaPremultiplied,
            width: pixels.width().into(),
            height: pixels.height().into(),
        };
        let images = sizes.iter().map(image).collect();
        Some(Arc::new(Picture {
            sizes,
            images,
            place,
        }))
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

impl Picture {
    /// Which of its sizes to take for `glyph` of `run`, where that is and how to scale it; `None`: it is
    /// too thin to be seen.
    fn fitted(
        &self,
        run: &GlyphRun,
        glyph: &PositionedGlyph,
        transform: Affine,
    ) -> Option<(usize, Affine, ImageQuality)> {
        let lean = f64::from(run.skew_degrees).to_radians().tan();
        let at = transform
            * Affine::translate((f64::from(glyph.x), f64::from(glyph.y)))
            * run.basis
            * Affine::new([1.0, 0.0, -lean, 1.0, 0.0, 0.0])
            * Affine::scale(f64::from(run.font_size))
            * self.place;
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
            if let Some(picture) = picture(run, glyph.id) {
                if let Some((size, at, quality)) = picture.fitted(run, glyph, transform) {
                    let brush = ImageBrush::new(picture.images[size].clone());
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
    let Some(picture) = picture(run, glyph.id) else {
        return false;
    };
    if let Some([.., alpha]) = color
        && let Some((size, at, quality)) = picture.fitted(run, glyph, transform)
    {
        let pixels = &picture.sizes[size];
        // (It has no images that are more transparent than their pixels.)
        if alpha < 1.0 {
            ctx.push_opacity_layer(alpha.max(0.0));
        }
        ctx.set_transform(at);
        ctx.set_paint(vello_cpu::Image {
            image: ImageSource::Pixmap(pixels.clone()),
            sampler: ImageSampler::new().with_quality(quality),
        });
        let (width, height) = (pixels.width(), pixels.height());
        ctx.fill_rect(&Rect::new(0.0, 0.0, width.into(), height.into()));
        ctx.set_transform(transform);
        if alpha < 1.0 {
            ctx.pop_layer();
        }
    }
    true
}
