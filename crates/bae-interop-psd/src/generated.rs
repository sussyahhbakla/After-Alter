//! Layered AEP footage for which the PSD stores instructions but no image.
use crate::{
    format::{LayerRecord, VersionedDescriptor, descriptor::Value as D},
    styles::{gradient_colors, number, obj, rgb},
};
use bae_model::{gradient::GradientColors, psd::PixelMask};

pub(super) enum Generated {
    Flat([f32; 4]),
    Linear {
        stops: GradientColors,
        direction: [f64; 2],
        offset: f64,
        smoothness: f64,
    },
}

impl Generated {
    pub(super) fn covers(layer: &LayerRecord, mask: PixelMask) -> bool {
        // A saved raster (including one on a shape) takes precedence. An
        // ordinary empty layer and a folder have no adjustment coverage.
        const TAGS: &[[u8; 4]] = &[
            *b"curv", *b"hue2", *b"hue ", *b"levl", *b"brit", *b"blnc", *b"expA", *b"phfl",
            *b"mixr", *b"nvrt", *b"post", *b"thrs", *b"grdm", *b"selc", *b"vibA", *b"blwh",
            *b"SoCo", *b"GdFl",
        ];
        mask == PixelMask::AfterEffects
            && layer.rect.is_empty()
            && layer.blocks.iter().any(|b| TAGS.contains(&b.key))
    }

    pub(super) fn read(
        layer: &LayerRecord,
        mask: PixelMask,
        width: u32,
        height: u32,
    ) -> Option<Self> {
        if !Self::covers(layer, mask) {
            return None;
        }
        let descriptor = |b: &crate::format::TaggedBlock| {
            VersionedDescriptor::parse_prefix(&b.data)
                .ok()
                .map(|(d, _)| d.descriptor)
        };
        if let Some(b) = layer.block(b"SoCo") {
            return Some(Self::Flat(
                rgb(obj(descriptor(b)?.get("Clr ")?)?)?.map(|v| v as f32),
            ));
        }
        let Some(block) = layer.block(b"GdFl") else {
            // With both switches off (adjustment and effects), AE shows a
            // full black source. The usual raster mask still limits its alpha.
            return Some(Self::Flat([0., 0., 0., 1.]));
        };
        let d = descriptor(block)?;
        if let Some(D::Enumerated { value, .. }) = d.get("Type")
            && !value.is("Lnr ")
        {
            return None;
        }
        let g = obj(d.get("Grad")?)?;
        let (sin, cos) = number(&d, "Angl").unwrap_or(0.).to_radians().sin_cos();
        let scale = number(&d, "Scl ").unwrap_or(100.) / 100.;
        let (w, h) = (f64::from(width), f64::from(height));
        let span = (w / cos.abs()).min(h / sin.abs()) * scale;
        if !span.is_finite() || span <= 0. {
            return None;
        }
        let reverse = matches!(d.get("Rvrs"), Some(D::Boolean(true)));
        let unit = if reverse { -1. / span } else { 1. / span };
        let direction = [cos * unit, -sin * unit];
        let shift = |k| {
            d.get("Ofst")
                .and_then(obj)
                .and_then(|o| number(o, k))
                .unwrap_or(0.)
                / 100.
        };
        let offset = 0.5
            - direction[0] * w * (0.5 + shift("Hrzn"))
            - direction[1] * h * (0.5 + shift("Vrtc"));
        Some(Self::Linear {
            stops: gradient_colors(g)?,
            direction,
            offset,
            smoothness: (number(g, "Intr").unwrap_or(4096.) / 4096.).clamp(0., 1.),
        })
    }

    pub(super) fn pixel(&self, x: i32, y: i32) -> [f32; 4] {
        match self {
            Self::Flat(color) => *color,
            Self::Linear {
                stops,
                direction,
                offset,
                smoothness,
            } => {
                // The fill starts on the first integer sample, not half a
                // pixel in. Full classic smoothing averages linear and cubic.
                let t = (offset + direction[0] * f64::from(x) + direction[1] * f64::from(y))
                    .clamp(0., 1.);
                let u = t + 0.5 * smoothness * (t * t * (3. - 2. * t) - t);
                let [r, g, b] = stops.color_at(u);
                [r, g, b, stops.alpha_at(t)].map(|v| v as f32)
            }
        }
    }
}
