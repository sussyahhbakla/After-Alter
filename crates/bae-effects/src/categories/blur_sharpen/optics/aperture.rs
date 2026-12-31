//! Use the native grid for Smart Blur and a half-size grid for wide Bilateral Blur.
use super::{Mode, Shader, image_grid};
use crate::{EffectTarget, params::Params};
use bae_render::{EffectParams, GpuImage, IRect, RenderError};

pub(super) const HALF_RADIUS: f64 = 16.;

pub(super) fn half_rect(r: IRect) -> IRect {
    IRect::new(
        r.x0.div_euclid(2),
        r.y0.div_euclid(2),
        (r.x1 + 1).div_euclid(2),
        (r.y1 + 1).div_euclid(2),
    )
}

pub(super) fn render(
    target: &mut dyn EffectTarget,
    v: Params<'_>,
    mode: Mode,
    input: &GpuImage,
    roi: IRect,
) -> Result<GpuImage, RenderError> {
    let radius = v.f(1) * v.p.scale;
    if roi.is_empty() || radius <= 0. {
        return Ok(input.clone());
    }
    if mode == Mode::Smart {
        return smart_blur(target, v, input, roi, radius);
    }
    let shader = shader!("bilateral");
    if radius < HALF_RADIUS {
        return shader.dispatch_last(target, v, roi, input, [], [0, 0]);
    }
    let grid = image_grid::grid_scale(v.p, input);
    let low_params = EffectParams {
        scale: v.p.scale * 0.5,
        ..*v.p
    };
    let working = image_grid::half_level(target, input, IRect::EMPTY, grid, true)?;
    let stage = Params::new(v.def, &low_params);
    let out = half_rect(roi).inflate(1);
    let filtered = shader.dispatch(target, stage, out, &working, [], [0, 0])?;
    let maps = [Some(&filtered), Some(&working)];
    shader.dispatch_last(target, v, roi, input, maps, [0, 1])
}

/// Smart Blur compares individual channels before averaging. A reduced source
/// would already mix the two sides of an edge before the threshold test.
fn smart_blur(
    target: &mut dyn EffectTarget,
    v: Params<'_>,
    input: &GpuImage,
    roi: IRect,
    radius: f64,
) -> Result<GpuImage, RenderError> {
    let shader = shader!("smart");
    let edges = v.popup(3) != 1;
    let extra = i32::from(edges);
    let read = IRect::new(roi.x0, roi.y0, roi.x1 + extra, roi.y1 + extra);
    let halo = (2. * radius).ceil() as i32;
    let rows = IRect::new(read.x0, read.y0 - halo, read.x1, read.y1 + halo);
    let layer = if v.p.layer_bounds.is_empty() {
        image_grid::pixel_rect(input.rect, 1. / input.pixel_scale)
    } else {
        image_grid::layer_rect(v.p)
    };
    let rows = rows.intersect(&layer);
    if rows.is_empty() {
        return Ok(input.clone());
    }
    let across = shader.dispatch(target, v, rows, input, [], [0, 0])?;
    if !edges {
        return shader.dispatch_last(target, v, roi, &across, [], [1, 0]);
    }
    let filtered = shader.dispatch(target, v, read, &across, [], [1, 0])?;
    shader.dispatch_last(target, v, roi, input, [Some(&filtered)], [2, 0])
}
