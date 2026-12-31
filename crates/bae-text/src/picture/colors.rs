//! Pictures that are outlines in several colours (`COLR`, as in Windows' font of emoji), with
//! `vello_cpu`, which knows nothing of fonts. Vello has a painter of its own for them.

use kurbo::{Affine, BezPath, Rect, Shape as _};
use skrifa::color::{Brush, ColorPainter, ColorStop, CompositeMode, Extend, Transform};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::DrawSettings;
use skrifa::raw::types::{BoundingBox, Point};
use skrifa::{FontRef, GlyphId, MetadataProvider as _, color};
use vello::peniko::{self, BlendMode, Color, Compose, Gradient, Mix};
use vello_cpu::{PaintType, RenderContext};

use crate::outline::KurboPen;

/// Draws `glyph` where the font's units, y up, are `units`. `text`: the colour of what has that of the
/// text. What a damaged font says is drawn as far as it goes.
pub(super) fn draw(
    ctx: &mut RenderContext,
    font: &FontRef<'_>,
    glyph: GlyphId,
    location: LocationRef<'_>,
    units: Affine,
    text: Color,
) {
    let Some(picture) = font.color_glyphs().get(glyph) else {
        return;
    };
    let palettes = font.color_palettes();
    let palette = palettes.get(0);
    let mut painter = Painter {
        font,
        location,
        colors: palette.as_ref().map_or(&[], |palette| palette.colors()),
        text,
        units: vec![units],
        inside: vec![Rect::new(0., 0., ctx.width().into(), ctx.height().into())],
        layers: 0,
        ctx,
    };
    let _ = picture.paint(location, &mut painter);
    // (An error leaves some open.)
    for _ in 0..painter.layers {
        painter.ctx.pop_layer();
    }
    ctx.reset_paint_transform();
}

struct Painter<'a> {
    ctx: &'a mut RenderContext,
    font: &'a FontRef<'a>,
    location: LocationRef<'a>,
    colors: &'a [color::Color],
    text: Color,
    /// From the units of what is drawn now to the pixels, and those around.
    units: Vec<Affine>,
    /// The pixels inside of the innermost clip, and of those around.
    inside: Vec<Rect>,
    /// How many layers are open.
    layers: usize,
}

impl Painter<'_> {
    fn units(&self) -> Affine {
        self.units.last().copied().unwrap_or_default()
    }

    /// (Nothing for a glyph that is missing or damaged.)
    fn outline(&self, glyph: GlyphId) -> BezPath {
        let mut pen = KurboPen(BezPath::new());
        let settings = DrawSettings::unhinted(Size::unscaled(), self.location);
        let outline = self.font.outline_glyphs().get(glyph);
        match outline.map(|outline| outline.draw(settings, &mut pen)) {
            Some(Ok(_)) => pen.0,
            _ => BezPath::new(),
        }
    }

    fn color(&self, index: u16, alpha: f32) -> Color {
        let color = self.colors.get(usize::from(index));
        let color = color.map_or(self.text, |c| {
            Color::from_rgba8(c.red, c.green, c.blue, c.alpha)
        });
        color.multiply_alpha(alpha.clamp(0., 1.))
    }

    /// From now on `brush` is drawn, its own units being `units` of those of what is drawn.
    fn take(&mut self, brush: &Brush<'_>, units: Affine) {
        let point = |p: &Point<f32>| (f64::from(p.x), f64::from(p.y));
        let gradient = |gradient: Gradient, stops: &[ColorStop], extend: &Extend| {
            let stops: Vec<peniko::ColorStop> = stops
                .iter()
                .map(|s| (s.offset, self.color(s.palette_index, s.alpha)).into())
                .collect();
            let extend = match extend {
                Extend::Repeat => peniko::Extend::Repeat,
                Extend::Reflect => peniko::Extend::Reflect,
                _ => peniko::Extend::Pad,
            };
            PaintType::Gradient(gradient.with_extend(extend).with_stops(stops.as_slice()))
        };
        let mut at = units;
        let paint = match brush {
            Brush::Solid {
                palette_index,
                alpha,
            } => PaintType::Solid(self.color(*palette_index, *alpha)),
            Brush::LinearGradient {
                p0,
                p1,
                color_stops,
                extend,
            } => gradient(
                Gradient::new_linear(point(p0), point(p1)),
                color_stops,
                extend,
            ),
            Brush::RadialGradient {
                c0,
                r0,
                c1,
                r1,
                color_stops,
                extend,
            } => gradient(
                Gradient::new_two_point_radial(point(c0), *r0, point(c1), *r1),
                color_stops,
                extend,
            ),
            Brush::SweepGradient {
                c0,
                start_angle,
                end_angle,
                color_stops,
                extend,
            } => {
                // (Its angles go clockwise, where y goes up.)
                let center = Affine::translate(point(c0));
                at = at * center * Affine::FLIP_Y * center.inverse();
                let [from, to] = [start_angle, end_angle].map(|angle| angle.to_radians());
                gradient(
                    Gradient::new_sweep(point(c0), from, to),
                    color_stops,
                    extend,
                )
            }
        };
        self.ctx.set_paint_transform(at);
        self.ctx.set_paint(paint);
    }

    /// Only what is in `path` is drawn until [`ColorPainter::pop_clip`].
    fn clip(&mut self, path: &BezPath) {
        let units = self.units();
        let around = units.transform_rect_bbox(path.bounding_box());
        let around = around.intersect(self.inside.last().copied().unwrap_or(around));
        self.inside.push(around);
        self.ctx.set_transform(units);
        self.ctx.push_clip_layer(path);
        self.layers += 1;
    }
}

impl ColorPainter for Painter<'_> {
    fn push_transform(&mut self, by: Transform) {
        let by = [by.xx, by.yx, by.xy, by.yy, by.dx, by.dy].map(f64::from);
        self.units.push(self.units() * Affine::new(by));
    }

    fn pop_transform(&mut self) {
        self.units.pop();
    }

    fn push_clip_glyph(&mut self, glyph: GlyphId) {
        self.clip(&self.outline(glyph));
    }

    fn push_clip_box(&mut self, b: BoundingBox<f32>) {
        let [x0, y0, x1, y1] = [b.x_min, b.y_min, b.x_max, b.y_max].map(f64::from);
        self.clip(&Rect::new(x0, y0, x1, y1).to_path(0.));
    }

    fn pop_clip(&mut self) {
        self.inside.pop();
        self.pop_layer();
    }

    fn fill(&mut self, brush: Brush<'_>) {
        let inside = self.inside.last().copied().unwrap_or_default();
        self.take(&brush, self.units());
        self.ctx.set_transform(Affine::IDENTITY);
        self.ctx.fill_rect(&inside.expand());
    }

    fn fill_glyph(&mut self, glyph: GlyphId, brush_at: Option<Transform>, brush: Brush<'_>) {
        let by = brush_at.map_or(Affine::IDENTITY, |by| {
            Affine::new([by.xx, by.yx, by.xy, by.yy, by.dx, by.dy].map(f64::from))
        });
        self.take(&brush, by);
        self.ctx.set_transform(self.units());
        self.ctx.fill_path(&self.outline(glyph));
    }

    fn push_layer(&mut self, mode: CompositeMode) {
        // (Those that mix colours are drawn over what is there, as Vello does.)
        let compose = match mode {
            CompositeMode::Clear => Compose::Clear,
            CompositeMode::Src => Compose::Copy,
            CompositeMode::Dest => Compose::Dest,
            CompositeMode::DestOver => Compose::DestOver,
            CompositeMode::SrcIn => Compose::SrcIn,
            CompositeMode::DestIn => Compose::DestIn,
            CompositeMode::SrcOut => Compose::SrcOut,
            CompositeMode::DestOut => Compose::DestOut,
            CompositeMode::SrcAtop => Compose::SrcAtop,
            CompositeMode::DestAtop => Compose::DestAtop,
            CompositeMode::Xor => Compose::Xor,
            CompositeMode::Plus => Compose::Plus,
            _ => Compose::SrcOver,
        };
        self.ctx
            .push_blend_layer(BlendMode::new(Mix::Normal, compose));
        self.layers += 1;
    }

    fn pop_layer(&mut self) {
        if self.layers > 0 {
            self.ctx.pop_layer();
            self.layers -= 1;
        }
    }
}
