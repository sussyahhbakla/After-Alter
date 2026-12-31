//! Channel Blur uses three fractional boxes per axis. Blur alpha first,
//! re-premultiply the straight colours with it, then filter RGB independently.
//! Each channel has its own pyramid level. All active channels at a given
//! stage share one horizontal and one vertical dispatch.
use std::sync::Arc;

use super::{BOX, near};
use crate::{
    EffectTarget, blur,
    common::STORED,
    effects::image_grid,
    gpu::{self, Binding, Kernel, KernelKey, KernelSource, Resource, Runtime, UniformWriter},
    params::Params,
};
use bae_gpu::wgpu;
use bae_render::{GpuImage, IRect, RenderError};

/// Eight taps each side per box. Beyond that, reduce before convolving.
const WEIGHTS: usize = 3 * 8 + 1;
const BYTES: u32 = (272 + WEIGHTS * 16) as u32;
const SOURCE: bae_gpu::Wgsl = crate::wgsl!("channels.wgsl");

fn pipeline(
    rt: &Runtime,
    format: wgpu::TextureFormat,
    entry: &'static str,
) -> Result<Arc<Kernel>, RenderError> {
    let key = KernelKey {
        owner: "bae.effects.channel-blur".into(),
        entry: entry.into(),
        variant: gpu::format_key(format),
    };
    rt.kernel(&key, || {
        let mut bindings = vec![(0, Binding::Uniform(BYTES))];
        let inputs = match entry {
            "horizontal" => 4,
            "vertical" => 1,
            _ => 2,
        };
        bindings.extend((1..=inputs).map(|i| (i, Binding::Texture)));
        bindings.push((5, Binding::Storage(format)));
        Ok(KernelSource {
            label: "bae.effects.channel-blur",
            wgsl: [STORED, SOURCE]
                .concat()
                .replace("WORKING_FORMAT", blur::format_name(format)?),
            entry,
            bindings,
            workgroup: [8, 8, 1],
        })
    })
}

pub(super) fn prewarm(rt: &Runtime, format: wgpu::TextureFormat) -> Result<(), RenderError> {
    for entry in ["horizontal", "vertical", "vertical_native", "resolve"] {
        pipeline(rt, format, entry)?;
    }
    Ok(())
}

fn dispatch(
    target: &mut dyn EffectTarget,
    entry: &'static str,
    offset: u32,
    inputs: &[&GpuImage],
    output: &GpuImage,
) -> Result<(), RenderError> {
    let rt = gpu::runtime(target.gpu());
    let kernel = pipeline(&rt, target.format(), entry)?;
    let views = inputs.iter().copied().chain([output]);
    let resources: Vec<_> = std::iter::once(Resource::Uniform)
        .chain(views.map(|image| Resource::View(&image.view)))
        .collect();
    let group = rt.bind_group(&kernel, &resources);
    gpu::dispatch(
        target.compute_pass(),
        &kernel,
        &group,
        &[offset],
        output.texel_size(),
    );
    Ok(())
}

/// Return the standard deviation for the pyramid planner. Below one box
/// pixel, use the measured short kernel directly on the native grid.
fn kernel(pixels: f64) -> (f64, Option<Vec<f32>>) {
    if pixels <= 0. {
        return (0., None);
    }
    if pixels >= BOX {
        return (blur::boxes_sigma(3, pixels / BOX), None);
    }
    let reach = pixels.ceil() as i32;
    let parts = (0..=reach).map(|i| {
        if i == 0 {
            1.
        } else {
            near(pixels / f64::from(i * i))
        }
    });
    let parts: Vec<f64> = parts.collect();
    let all = parts[0] + 2. * parts[1..].iter().sum::<f64>();
    let weights = parts.iter().map(|part| (part / all) as f32).collect();
    (1., Some(weights))
}

/// Smallest reduction that fits all three boxes into the weight table.
fn factor_of(sigma: f64) -> i32 {
    let mut factor = 1;
    let limit = blur::boxes_sigma(3, ((WEIGHTS - 1) / 3) as f64);
    while sigma / f64::from(factor) > limit {
        factor *= 2;
    }
    factor
}

/// Support in render pixels, including reduction and reconstruction.
fn reach(blurriness: f64, scale: f64) -> i32 {
    let pixels = blurriness * scale;
    if pixels < BOX {
        return pixels.max(0.).ceil() as i32;
    }
    let factor = factor_of(blur::boxes_sigma(3, pixels / BOX));
    let around = if factor > 1 { 2 * factor } else { 0 };
    3 * (pixels / BOX).ceil() as i32 + around
}

/// Radius of the alpha pass followed by the widest colour pass.
pub(super) fn reaches(v: Params<'_>) -> [i32; 2] {
    let colors = (1..=3).map(|id| v.f(id)).fold(0., f64::max);
    [v.f(4), colors].map(|blurriness| reach(blurriness, v.p.scale))
}

pub(super) fn render(
    target: &mut dyn EffectTarget,
    v: Params<'_>,
    input: &GpuImage,
    roi: IRect,
) -> Result<GpuImage, RenderError> {
    let [r, g, b, alpha] = [1, 2, 3, 4].map(|id| v.f(id));
    if roi.is_empty() {
        return Ok(input.clone());
    }
    let colors = [r, g, b, 0.];
    let most = r.max(g).max(b);
    if alpha <= 0. || most <= 0. {
        let last = v.p.store() as u32;
        return blurred(target, v, input, roi, [r, g, b, alpha], last);
    }
    // Outside the source, only the requested output needs the new alpha.
    // Avoid allocating an entire blur diameter for a small tile.
    let source = image_grid::pixel_rect(input.rect, 1. / image_grid::grid_scale(v.p, input));
    let bounds = if v.b(5) { source } else { source.union(&roi) };
    let from = roi.inflate(reach(most, v.p.scale) + 2).intersect(&bounds);
    let first = blurred(
        target,
        v,
        input,
        from,
        [0., 0., 0., alpha],
        v.p.step() as u32,
    )?;
    blurred(target, v, &first, roi, colors, v.p.store() as u32)
}

fn blurred(
    target: &mut dyn EffectTarget,
    v: Params<'_>,
    input: &GpuImage,
    roi: IRect,
    amounts: [f64; 4],
    store: u32,
) -> Result<GpuImage, RenderError> {
    let grid = image_grid::grid_scale(v.p, input);
    let native = grid / input.pixel_scale;
    let kernels = amounts.map(|amount| kernel(amount * v.p.scale * native));
    let sigma = kernels.each_ref().map(|kernel| kernel.0);
    if roi.is_empty() || sigma == [0.; 4] {
        return Ok(input.clone());
    }
    let axes = [v.popup(6) != 3, v.popup(6) != 2];
    let repeat = v.b(5);
    let factors = sigma.map(factor_of);
    let mut source = input.clone();
    // Keep the phase of a reduced footage texture even when its world origin
    // falls between two native-grid coordinates.
    let origin = [input.rect.x0, input.rect.y0].map(|x| f64::from(x) / input.pixel_scale);
    let shift = origin.map(|x| x.round() - x);
    let [x, y] = origin.map(|x| x.round() as i32);
    let [width, height] = input.texel_size();
    source.rect = IRect::new(x, y, x + width as i32, y + height as i32);
    source.pixel_scale = 1.;
    let mut levels = vec![source];
    while (1 << (levels.len() - 1)) < *factors.iter().max().unwrap() {
        let next = blur::reduce_level(
            target,
            levels.last().unwrap(),
            axes.map(|active| if active { 2 } else { 1 }),
            repeat,
        )?;
        levels.push(next);
    }
    let textures = factors.map(|f| &levels[f.ilog2() as usize]);
    let mut uniforms = UniformWriter::with_size(BYTES as usize);
    let mut weights = [[0.; 4]; WEIGHTS];
    let mut largest_radius = 0;
    let mut vsize = [1; 2];
    for (c, &factor) in factors.iter().enumerate() {
        let xy = axes.map(|axis| if axis { factor } else { 1 });
        let (r, own) = match &kernels[c] {
            (_, Some(weights)) => (weights.len() as i32 - 1, weights.clone()),
            &(s, None) => {
                let shape = blur::Shape::Boxes;
                let s = shape.level_sigma(s, factor);
                let r = shape.radius(s);
                (r, shape.weights(s, r))
            }
        };
        // (Read between its texels one way it is read one further the other way too, at
        // no weight.)
        let further = i32::from(xy != [1, 1] || native != 1. || shift != [0., 0.]);
        let tile = |start: i32, end: i32, f: i32, shift: f64| {
            let k = native / f64::from(f);
            let offset = shift / f64::from(f);
            if k == 1. && offset == 0. {
                (start, end + further)
            } else {
                (
                    ((f64::from(start) + 0.5) * k + offset - 0.5).floor() as i32,
                    ((f64::from(end) - 0.5) * k + offset - 0.5).floor() as i32 + 2,
                )
            }
        };
        let (x0, x1) = tile(roi.x0, roi.x1, xy[0], shift[0]);
        let (y0, y1) = tile(roi.y0, roi.y1, xy[1], shift[1]);
        let rect = IRect::new(x0, y0, x1, y1);
        let at = c * 48;
        uniforms
            .i32s(at, &image_grid::rect4(textures[c].rect))
            .i32s(at + 16, &image_grid::rect4(rect))
            .i32s(at + 32, &[xy[0], xy[1], r, 0]);
        if r == 0 {
            weights[0][c] = 1.;
            continue;
        }
        largest_radius = largest_radius.max(r);
        let [w, h] = rect.size();
        vsize = [vsize[0].max(w), vsize[1].max(h)];
        for (row, w) in weights.iter_mut().zip(own) {
            row[c] = w;
        }
    }
    let halo = if axes[1] { largest_radius } else { 0 };
    let same_level = factors.iter().all(|f| *f == factors[0]);
    uniforms
        .i32s(192, &image_grid::rect4(roi))
        .i32s(208, &image_grid::rect4(levels[0].rect))
        .u32(224, u32::from(axes[0]))
        .u32(228, u32::from(axes[1]))
        .u32(232, u32::from(repeat))
        .u32(236, store)
        .f32(240, native as f32)
        .u32(244, u32::from(same_level))
        .i32(248, halo)
        .i32(252, if axes[0] { largest_radius } else { 0 })
        .f32s(256, &shift.map(|x| x as f32));
    for (i, w) in weights.iter().enumerate() {
        uniforms.f32s(272 + i * 16, w);
    }
    let offset = gpu::push_uniform(&gpu::runtime(target.gpu()), &uniforms);
    let sized = |target: &mut dyn EffectTarget, [w, h]: [u32; 2]| {
        target.allocate(IRect::from_size(w, h), 1.)
    };
    let across = sized(target, [vsize[0], vsize[1] + 2 * halo as u32])?;
    dispatch(target, "horizontal", offset, &textures, &across)?;
    let out = target.allocate(image_grid::pixel_rect(roi, grid), grid)?;
    if same_level && factors[0] == 1 && native == 1. && shift == [0., 0.] {
        dispatch(
            target,
            "vertical_native",
            offset,
            &[&across, &levels[0]],
            &out,
        )?;
        return Ok(out);
    }
    let both = sized(target, vsize)?;
    dispatch(target, "vertical", offset, &[&across], &both)?;
    dispatch(target, "resolve", offset, &[&both, &levels[0]], &out)?;
    Ok(out)
}
