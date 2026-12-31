//! Photoshop shading of a layer's alpha silhouette.
mod edge;
mod native;
mod outline;
mod photoshop;

use crate::{Registry, gpu};
use bae_gpu::wgpu;
use bae_render::RenderError;

pub(crate) fn register(r: &mut Registry) {
    r.native(prewarm, photoshop::entries());
    r.native(prewarm, [native::builtin()]);
    // Windows' compiler takes half a minute for each of these: a package's are
    // compiled side by side.
    r.prewarm
        .extend([warm::<1>, warm::<3>, warm::<4>] as [crate::Prewarm; 3]);
}

fn warm<const ENTRY: usize>(
    rt: &gpu::Runtime,
    format: wgpu::TextureFormat,
) -> Result<(), RenderError> {
    let entry = native::Entry::ALL[ENTRY];
    if !is_drawn(entry) {
        return Ok(());
    }
    native::stack_kernel(rt, format, entry).map(drop)
}

/// Windows' old software card takes minutes for the large programs, and they are not used there
/// (`bae_model::layer_styles::without_a_card`).
fn is_drawn(entry: native::Entry) -> bool {
    use native::Entry::{Light, LightStroke};
    !bae_gpu::software_card::is_old() || matches!(entry, Light | LightStroke)
}

fn prewarm(rt: &gpu::Runtime, format: wgpu::TextureFormat) -> Result<(), RenderError> {
    edge::SHADER.kernel(rt, format)?;
    for entry in native::Entry::ALL.into_iter().filter(|e| is_drawn(*e)) {
        native::stack_kernel(rt, format, entry)?;
    }
    if rt.writes_r16f && format == wgpu::TextureFormat::Rgba16Float {
        crate::blur::prewarm_coverage(rt)?;
    } else {
        crate::blur::prewarm_smooth(rt, format)?;
    }
    native::SHADER.kernel_at(rt, format, "raw_values")?;
    native::SHADER.kernel_at(rt, format, "corners")?;
    Ok(())
}
