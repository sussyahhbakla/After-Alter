//! Bezier Warp draws the layer forward. A fold can put two points of the
//! original picture at the same pixel, with the reversed face on top.
use super::{image_grid, point, style::Patch};
use crate::{
    EffectTarget,
    gpu::{self, Binding, Resource, Runtime, UniformWriter},
    params::Params,
};
use bae_gpu::wgpu;
use bae_render::{GpuImage, IRect, RenderError};
use glam::DVec2;

const LABEL: &str = "bae.effects.bezier-warp";
const BINDINGS: [(u32, Binding); 2] = [(0, Binding::Uniform(208)), (1, Binding::Texture)];

/// A bicubic patch with zero twist at each vertex. Each interior control
/// completes the parallelogram of a corner and its two adjoining handles.
pub(super) fn patch(p: Params<'_>, origin: DVec2, size: DVec2) -> Patch {
    let at = |id| point(p, id, origin, size);
    let [a, b, c, d, e, f, g, h, i, j, k, l] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12].map(at);
    [
        [a, l, k, j],
        [b, b + l - a, i + k - j, i],
        [c, c + e - d, h + f - g, h],
        [d, e, f, g],
    ]
}

/// Split at powers of two. For a cubic, the deviation from a chord is
/// bounded by max |second derivative| / (8 * segments^2). Control points
/// bound the derivative everywhere, even where an edge doubles back.
fn subdivisions(net: &Patch, quality: f64) -> u32 {
    let mut second: f64 = 0.;
    for i in 0..4 {
        for j in 1..3 {
            second = second.max((net[i][j - 1] - 2. * net[i][j] + net[i][j + 1]).length());
            second = second.max((net[j - 1][i] - 2. * net[j][i] + net[j + 1][i]).length());
        }
    }
    // A one-pixel chord tolerance at the default quality. Keep a minimum
    // subdivision for bilinear patches with straight sides but a mixed term.
    let tolerance = (8. - quality.clamp(1., 10.)).exp2();
    let needed = (6. * second / (8. * tolerance)).sqrt().ceil();
    (needed.clamp(4., 512.) as u32).next_power_of_two()
}

// As in the mesh renderer, hardware resolve is portable for RGBA16F
// but not for RGBA32F. Keep the latter at its full channel precision.
fn samples(format: wgpu::TextureFormat) -> u32 {
    if format == wgpu::TextureFormat::Rgba16Float {
        4
    } else {
        1
    }
}

pub(super) fn draw(
    target: &mut dyn EffectTarget,
    p: Params<'_>,
    input: &GpuImage,
    roi: IRect,
    origin: DVec2,
    size: DVec2,
) -> Result<GpuImage, RenderError> {
    let net = patch(p, origin, size);
    // AE stores the default handles at 33.33 and 66.66 percent. An
    // untouched patch still samples the exact pixel centres.
    let identity = net.iter().enumerate().all(|(i, column)| {
        column.iter().enumerate().all(|(j, &v)| {
            let at = |i: usize| [0., 0.3333, 0.6666, 1.][i];
            let expected = origin + size * DVec2::new(at(i), at(j));
            v.abs_diff_eq(expected, 0.001)
        })
    });
    if identity {
        return Ok(input.clone());
    }
    let grid = image_grid::grid_scale(p.p, input);
    let rt = gpu::runtime(target.gpu());
    let pipelines = pipelines(&rt, target.format())?;
    let out = target.allocate_drawn(image_grid::pixel_rect(roi, grid), grid, target.format())?;
    let count = samples(target.format());
    let msaa = (count > 1).then(|| {
        rt.device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some(LABEL),
                size: out.texture.size(),
                mip_level_count: 1,
                sample_count: count,
                dimension: wgpu::TextureDimension::D2,
                format: target.format(),
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    });
    let mesh = subdivisions(&net, p.f(14));
    let [w, h] = roi.size().map(|n| n as f32);
    let mut u = UniformWriter::with_size(208);
    image_grid::image_coords(&mut u, 0, input, grid);
    u.f32s(32, &[roi.x0 as f32, roi.y0 as f32, w, h])
        .f32s(
            48,
            &[
                origin.x as f32,
                origin.y as f32,
                size.x as f32,
                size.y as f32,
            ],
        )
        .u32(64, mesh)
        .u32(68, p.p.store() as u32);
    for (i, xy) in net.into_iter().flatten().enumerate() {
        u.f32s(80 + 8 * i, &[xy.x as f32, xy.y as f32]);
    }
    let offset = rt.uniform(&u.bytes);
    let group = rt.bind(
        &pipelines[0].get_bind_group_layout(0),
        &BINDINGS,
        &[Resource::Uniform, Resource::View(&input.view)],
        |_| true,
    );
    let mut pass = target
        .encoder()
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(LABEL),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: msaa.as_ref().unwrap_or(&out.view),
                depth_slice: None,
                resolve_target: msaa.is_some().then_some(&out.view),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: if msaa.is_some() {
                        wgpu::StoreOp::Discard
                    } else {
                        wgpu::StoreOp::Store
                    },
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    pass.set_viewport(0., 0., w, h, 0., 1.);
    pass.set_bind_group(0, &group, &[offset]);
    for pipeline in &pipelines {
        pass.set_pipeline(pipeline);
        pass.draw(0..2 * (mesh + 1), 0..mesh);
    }
    Ok(out)
}

pub(super) fn pipelines(
    rt: &Runtime,
    format: wgpu::TextureFormat,
) -> Result<[wgpu::RenderPipeline; 2], RenderError> {
    let mut made = rt.bezier.lock();
    if let Some((_, pair)) = made.iter().find(|(f, _)| *f == format) {
        return Ok(pair.clone());
    }
    let device = &rt.device;
    let invalid = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let failed = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let wgsl = [
        image_grid::CHANNEL_MATH,
        crate::common::STORED,
        crate::wgsl!("../../../shaders/image_grid.wgsl"),
        crate::wgsl!("bezier.wgsl"),
    ]
    .concat();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(LABEL),
        source: wgpu::ShaderSource::Wgsl(wgsl.into()),
    });
    let bindings = rt.layout(LABEL, &BINDINGS, wgpu::ShaderStages::VERTEX_FRAGMENT);
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(LABEL),
        bind_group_layouts: &[Some(&bindings)],
        immediate_size: 0,
    });
    let blendable = format != wgpu::TextureFormat::Rgba32Float
        || device
            .features()
            .contains(wgpu::Features::FLOAT32_BLENDABLE);
    let pair = [wgpu::Face::Back, wgpu::Face::Front].map(|face| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(LABEL),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                cull_mode: Some(face),
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: samples(format),
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: blendable.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    });
    let failed = pollster::block_on(failed.pop());
    if let Some(err) = pollster::block_on(invalid.pop()).or(failed) {
        return Err(RenderError::Other(format!("{LABEL}: {err}")));
    }
    made.push((format, pair.clone()));
    Ok(pair)
}
