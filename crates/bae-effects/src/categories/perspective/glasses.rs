//! AE's 3D Glasses (`ADBE 3D Glasses2`, Perspective): a left and a right view
//! combined for stereo viewing (side by side, over under, interlaced,
//! difference, anaglyphs). The stereo 3D rig's output comp uses it. Its
//! colours are measured from AE 26.2.1. Without a view it draws nothing.

use crate::{
    Builtin,
    catalog::DefBuilder,
    effects::image_grid,
    effects::sampled::{Sampled, Shader},
    gpu,
    params::Params,
    rust_builtin,
};
use bae_gpu::wgpu;
use bae_render::{IRect, RenderError};
use std::sync::Arc;

pub(crate) static SHADER: Shader = Shader {
    label: "bae.effects.perspective.3d_glasses",
    source: &[
        crate::wgsl!("../../effects/sampled.wgsl"),
        crate::wgsl!("glasses.wgsl"),
    ],
};

pub(super) fn prewarm(rt: &gpu::Runtime, format: wgpu::TextureFormat) -> Result<(), RenderError> {
    SHADER.kernel(rt, format)?;
    Ok(())
}

/// The views are read over the whole layer (the halves are squeezed).
fn whole_layer(p: Params<'_>, roi: IRect) -> IRect {
    roi.union(&image_grid::layer_rect(p.p))
}

pub(super) fn builtin() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE 3D Glasses2").build();
    rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                shader: &SHADER,
                mode: 0,
                inputs: &[(1, false), (2, false)],
                read: whole_layer,
                bounds: whole_layer,
            }),
            labels,
        ),
        "3d-glasses",
        "3D 眼镜",
        &["3D Glasses", "stereo", "anaglyph", "立体", "透视"],
    )
}
