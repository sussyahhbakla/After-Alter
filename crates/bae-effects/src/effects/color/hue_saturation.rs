//! Hue/Saturation (`ADBE HUE SATURATION`) as AE 26.2 renders it.
//!
//! AE keeps Master and six hue ranges (Reds … Magentas), each with its own
//! hue, saturation and lightness, in the Channel Range data (`param 3`, AE's
//! 45 big-endian integers: Master's three values, then per range its four
//! range points in degrees and its three values). Hue, Saturation and
//! Lightness (params 4–6) show the range Channel Control selects, so they
//! stand for that slot.
//!
//! BAE keeps the data as those 45 numbers so that it animates as AE's does,
//! straight per number (a range point going from 345° to 15° passes 180°).
//! While the data is keyframed it gives every slot's values, the shown one
//! included; otherwise Hue, Saturation and Lightness give the shown slot's.
//!
//! A range weighs a pixel by the input's hue (AE scales it to 0–359): 1
//! between the inner points, linear over the falloff outside them. Hue shifts add up (Master + Σ weight × range hue). Master
//! lightness moves towards white or black; a range's lightness moves the
//! colour within its own chroma (towards its largest or smallest channel).
//! Saturation scales the chroma about its mid-point: Master's gain 1 + s for
//! s ≤ 0 and 1 / (1 − s) above, times 1 + Σ weight × (range gain − 1), one
//! scaling limited to the channels' 0–1 range (not in 32 bpc).
use crate::catalog::DefBuilder;
use crate::gpu::UniformWriter;
use crate::params::Params;
use crate::target::{EffectTarget, TargetEffect};
use bae_anim::shown_sets::ChannelRange;
use bae_model::EffectDef;
use bae_render::{Effect, EffectParams, EncodeContext, GpuImage, IRect, RenderEffect, RenderError};

pub(super) const UNIFORM_BYTES: usize = 64 + 6 * 32;

/// Saturation `s` (−100..100) as a chroma gain minus one.
fn gain(s: f64) -> f64 {
    let s = s / 100.0;
    if s > 0.0 {
        1.0 / (1.0 - s.min(0.992)) - 1.0
    } else {
        s
    }
}

#[derive(Debug)]
pub(crate) struct HueSaturation(pub EffectDef);

impl HueSaturation {
    pub fn new() -> (Self, Vec<(u32, String)>) {
        let (mut def, zh) = DefBuilder::stored("ADBE HUE SATURATION").build();
        for p in &mut def.params {
            // AE: the values live in the Channel Range data, which animates;
            // the controls do not.
            if (4..=6).contains(&p.id) {
                p.flags.cannot_animate = true;
                p.flags.cannot_time_vary = true;
            }
        }
        (Self(def), zh)
    }

    /// Master and the ranges for these parameters: the Channel Range data,
    /// with the selected slot taken from Hue, Saturation and Lightness.
    fn channels(p: &Params<'_>) -> ChannelRange {
        let mut c = ChannelRange::from_value(p.raw(3)).unwrap_or_default();
        if !p.p.parameter_keys.iter().any(|k| k.id == 3) {
            c.values[(p.popup(2).clamp(1, 7) - 1) as usize] = [p.f(4), p.f(5), p.f(6)];
        }
        c
    }
}

impl Effect for HueSaturation {
    fn def(&self) -> &EffectDef {
        &self.0
    }
    // Whether the Channel Range data is keyframed decides where the shown
    // slot's values come from.
    fn parameter_keys(&self) -> bool {
        true
    }
    fn parameter_ids(&self) -> &'static [u32] {
        &[3]
    }
    fn keeps_opaque(&self, _: &RenderEffect) -> bool {
        true
    }
    fn render(
        &self,
        ctx: &mut EncodeContext<'_>,
        p: &EffectParams<'_>,
        input: &GpuImage,
        roi: IRect,
    ) -> Result<GpuImage, RenderError> {
        self.encode(ctx, p, input, roi)
    }
}

impl TargetEffect for HueSaturation {
    fn encode(
        &self,
        target: &mut dyn EffectTarget,
        p: &EffectParams<'_>,
        input: &GpuImage,
        roi: IRect,
    ) -> Result<GpuImage, RenderError> {
        // Written for full resolution: run on the input's texels.
        crate::target::in_texel_space(target, p, input, roi, |target, input, roi| {
            self.encode_texels(target, p, input, roi)
        })
    }
}

impl HueSaturation {
    fn encode_texels(
        &self,
        target: &mut dyn EffectTarget,
        p: &EffectParams<'_>,
        input: &GpuImage,
        roi: IRect,
    ) -> Result<GpuImage, RenderError> {
        let roi = roi.intersect(&input.rect);
        let how = p.store();
        let p = Params::new(&self.0, p);
        let colorize = p.b(7);
        let c = Self::channels(&p);
        if roi.is_empty() || (!colorize && c.values.iter().flatten().all(|v| *v == 0.0)) {
            return Ok(input.clone());
        }
        let input = crate::common::premultiplied(target, input)?;
        let out = super::output(target, "hue_saturation", roi, input.pixel_scale)?;
        let f = |id| p.f(id) as f32;
        let mut u = UniformWriter::with_size(UNIFORM_BYTES);
        let [h, s, l] = c.values[0];
        u.i32s(0, &[roi.x0 - input.rect.x0, roi.y0 - input.rect.y0])
            .u32(8, how as u32)
            .u32(12, u32::from(colorize))
            .f32s(
                16,
                &[
                    (h / 360.0) as f32,
                    (1.0 + gain(s)) as f32,
                    (l / 100.0) as f32,
                    0.0,
                ],
            )
            .f32s(32, &[f(8) / 360.0, f(9) / 100.0, f(10) / 100.0, 0.0]);
        for (r, (range, [h, s, l])) in c.ranges.iter().zip(&c.values[1..]).enumerate() {
            u.f32s(64 + r * 32, &range.map(|d| d as f32)).f32s(
                80 + r * 32,
                &[(h / 360.0) as f32, gain(*s) as f32, (l / 100.0) as f32, 0.0],
            );
        }
        super::dispatch(target, "hue_saturation", &u, &[&input], &out, roi.size())?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bae_model::Value;

    #[test]
    fn range_points_keep_their_order() {
        let mut c = ChannelRange::default();
        // Reds: 315, 345, 15, 45. The inner left stops at the inner right.
        c.move_point(0, 1, 30);
        assert_eq!(c.points(0), [315, 15, 15, 45]);
        // The outer left moves freely to the left, across 0°.
        c.move_point(0, 0, 300);
        assert_eq!(c.points(0), [300, 15, 15, 45]);
        // Reds' middle is all Reds.
        let c = ChannelRange {
            values: {
                let mut v = [[0.0; 3]; 7];
                v[1][0] = 90.0;
                v
            },
            ..ChannelRange::default()
        };
        assert_eq!(c.output(0.0)[0], 90.0);
        assert_eq!(c.output(180.0)[0], 180.0);
    }

    /// Halfway between two keyframes of the numbers, a point going from 345°
    /// to 15° is at 180° (AE interpolates the numbers, not around the circle),
    /// and values round to whole numbers as AE keeps them.
    #[test]
    fn interpolated_numbers_read_as_ae_reads_them() {
        let (a, mut b) = (ChannelRange::default(), ChannelRange::default());
        b.ranges[0][1] = 15;
        b.values[0] = [45.0, 0.0, 0.0];
        let (Value::FloatList(a), Value::FloatList(b)) = (a.to_value(), b.to_value()) else {
            unreachable!()
        };
        let half: Vec<f64> = a.iter().zip(&b).map(|(x, y)| x + (y - x) * 0.5).collect();
        let c = ChannelRange::from_value(Some(&Value::FloatList(half))).unwrap();
        assert_eq!(c.ranges[0][1], 180);
        assert_eq!(c.values[0][0], 23.0);
    }
}
