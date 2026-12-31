//! Set Matte (ADBE Set Matte3).

use crate::{
    Builtin,
    catalog::DefBuilder,
    effects::sampled::{Sampled, Shader, unchanged},
    gpu, rust_builtin,
};
use bae_gpu::wgpu;
use bae_render::RenderError;
use std::sync::Arc;

const MATCH_NAME: &str = "ADBE Set Matte3";
static MATTE: Shader = Shader {
    label: "bae.effects.set_matte",
    source: &[
        crate::wgsl!("../../effects/sampled.wgsl"),
        crate::wgsl!("set_matte.wgsl"),
    ],
};

pub(crate) fn builtin() -> Builtin {
    let (def, zh) = DefBuilder::stored(MATCH_NAME).build();
    rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                shader: &MATTE,
                mode: 0,
                inputs: &[(1, true)],
                read: unchanged,
                bounds: unchanged,
            }),
            zh,
        ),
        "set-matte",
        "设置遮罩",
        &["matte", "alpha", "channel", "遮罩", "通道"],
    )
}

pub(crate) fn prewarm(rt: &gpu::Runtime, format: wgpu::TextureFormat) -> Result<(), RenderError> {
    MATTE.kernel(rt, format)?;
    Ok(())
}
