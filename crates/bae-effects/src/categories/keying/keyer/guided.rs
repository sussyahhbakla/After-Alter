//! RGB guided filtering of the matte. Both local regressions and the averaging
//! of their coefficients use the same separable box kernel.
use super::{Kind, Shader, filter, image_grid};
use crate::{EffectTarget, blur, params::Params};
use bae_render::{GpuImage, IRect, RenderError};

pub(super) fn radius(kind: Kind, v: Params<'_>) -> f64 {
    let mut r = match kind {
        Kind::Cleaner => v.f(6),
        Kind::Soft => v.f(36) + v.f(27) + if v.b(24) { v.f(25) } else { 0. },
        Kind::Hard => v.f(24),
        Kind::Keylight => unreachable!(),
    };
    if kind != Kind::Cleaner && v.b(11) {
        r += v.f(2);
    }
    r * v.p.scale
}

fn mean(
    target: &mut dyn EffectTarget,
    image: &GpuImage,
    r: f64,
    out: IRect,
) -> Result<GpuImage, RenderError> {
    let bounds = image_grid::pixel_rect(image.rect, 1. / image.pixel_scale);
    filter(
        target,
        image,
        blur::plan_box(bounds, [r; 2], 1, blur::Edge::Repeat, out),
    )
}

pub(super) fn encode(
    target: &mut dyn EffectTarget,
    kind: Kind,
    v: Params<'_>,
    input: &GpuImage,
    previous: Option<&GpuImage>,
    roi: IRect,
) -> Result<GpuImage, RenderError> {
    let mode = match kind {
        Kind::Cleaner => 0,
        Kind::Soft => 1,
        Kind::Hard => 2,
        Kind::Keylight => unreachable!(),
    };
    let shader = shader!("refine");
    let radius = radius(kind, v);
    if kind == Kind::Soft && v.b(26) {
        // View Edge Region shows the original matte expanded by Additional
        // Edge Radius, independent of the later feather and colour cleanup.
        let r = if v.b(24) { v.f(25) * v.p.scale } else { 0. };
        let halo = r.ceil() as i32;
        let rows = IRect::new(roi.x0, roi.y0 - halo, roi.x1, roi.y1 + halo);
        let horizontal = shader.dispatch(target, v, rows, input, [None; 3], [mode, 8])?;
        return shader.dispatch_last(target, v, roi, input, [Some(&horizontal)], [mode, 9]);
    }
    let finish =
        |target: &mut dyn EffectTarget, fit: Option<&GpuImage>, context: Option<&GpuImage>| {
            let stage = [mode, if fit.is_some() { 6 } else { 7 }];
            shader.dispatch_at(
                "main",
                target,
                v,
                roi,
                input,
                [previous, fit, context],
                stage,
                |u, header| {
                    u.u32(crate::effects::sampled::STORE, v.p.store() as u32);
                    if kind == Kind::Soft {
                        // Contrast raises the foreground weight to a power. A
                        // half-range shift scales the foreground odds by seven.
                        let power = 1. + (v.f(30) * 0.04).powi(2);
                        let gain = 49_f64.powf(v.f(33) * 0.01);
                        u.f32s(header + 30 * 16 + 4, &[power as f32, gain as f32]);
                    } else if kind == Kind::Cleaner {
                        // Inverse sigmoid control, normalized to fix both alpha
                        // endpoints. Compute the two constants once per pass.
                        let amount = (v.f(16) * 0.01).clamp(0., 1.);
                        let k = 2.5 + 2. * ((2. * amount - 1.) * 1.25_f64.tanh()).atanh();
                        if k >= 1e-4 {
                            u.f32s(header + 16 * 16 + 4, &[k as f32, (0.5 / k.tanh()) as f32]);
                        }
                    }
                },
            )
        };
    if radius <= 0. {
        return finish(target, None, None);
    }
    let grid = image_grid::grid_scale(v.p, input);
    let bounds = image_grid::pixel_rect(input.rect, 1. / grid);
    let halo = radius.ceil() as i32;
    let coeff_roi = roi.inflate(halo).intersect(&bounds);
    if coeff_roi.is_empty() {
        return finish(target, None, None);
    }
    let stats_roi = coeff_roi.inflate(halo).intersect(&bounds);
    let mut moments = |index| {
        let field = shader.dispatch(target, v, stats_roi, input, [None; 3], [mode, index])?;
        mean(target, &field, radius, coeff_roi)
    };
    let colour = moments(0)?;
    let squares = moments(1)?;
    let products = moments(2)?;
    let colour_alpha = moments(3)?;
    let coeff = shader.dispatch(
        target,
        v,
        coeff_roi,
        &colour,
        [Some(&squares), Some(&products), Some(&colour_alpha)],
        [mode, 4],
    )?;
    let averaged = mean(target, &coeff, radius, roi)?;
    // Key Cleaner only needs the edge statistics when a previous frame is available.
    let context = if kind != Kind::Cleaner || previous.is_some() {
        Some(shader.dispatch(
            target,
            v,
            roi,
            &colour,
            [Some(&squares), None, Some(&colour_alpha)],
            [mode, 5],
        )?)
    } else {
        None
    };
    finish(target, Some(&averaged), context.as_ref())
}
