//! Advanced Spill Suppressor (`ADBE Spill2`). Standard looks at the whole layer to
//! tell a green screen from a blue one.
use std::sync::Arc;

use bae_gpu::wgpu;
use bae_model::EffectDef;
use bae_render::{Effect, EffectParams, EncodeContext, GpuImage, IRect, RenderError};

use crate::effects::{
    color::auto::linked_color,
    image_grid,
    sampled::{STORE, Shader},
};
use crate::params::Params;
use crate::{Builtin, EffectTarget, TargetEffect, catalog::DefBuilder, gpu, rust_builtin};

static SHADER: Shader = Shader {
    label: "bae.effects.spill",
    source: &[
        crate::wgsl!("../../effects/sampled.wgsl"),
        crate::wgsl!("spill.wgsl"),
    ],
};

const SUPPRESSION: u32 = 1001;
/// Where the shader finds it.
const SLOT: usize = 200;

pub(super) fn prewarm(rt: &gpu::Runtime, format: wgpu::TextureFormat) -> Result<(), RenderError> {
    SHADER.kernel(rt, format).map(|_| ())
}

pub(super) fn builtin() -> Builtin {
    let (def, names) = DefBuilder::stored("ADBE Spill2").build();
    let mut fx = rust_builtin(
        (Arc::new(Spill { def }), names),
        "advanced-spill-suppressor",
        "Advanced Spill Suppressor",
        &["高级溢出抑制器"],
    );
    fx.info.param_options_zh = vec![(1, ["标准", "极致"].map(String::from).to_vec())];
    fx
}

struct Spill {
    def: EffectDef,
}

impl Effect for Spill {
    fn def(&self) -> &EffectDef {
        &self.def
    }
    fn input_roi(&self, p: &EffectParams<'_>, roi: IRect) -> IRect {
        match roi.is_empty() || Params::new(&self.def, p).popup(1) == 2 {
            true => roi,
            false => roi.union(&image_grid::layer_rect(p)),
        }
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

impl TargetEffect for Spill {
    fn encode(
        &self,
        target: &mut dyn EffectTarget,
        p: &EffectParams<'_>,
        input: &GpuImage,
        roi: IRect,
    ) -> Result<GpuImage, RenderError> {
        let v = Params::new(&self.def, p);
        let amount = v.f(SUPPRESSION) * 0.01;
        if roi.is_empty() || amount <= 0. {
            return Ok(input.clone());
        }
        // (1 is the average.)
        let all = match v.popup(1) {
            2 => None,
            _ => Some(linked_color(target, input, 1, 0.)?),
        };
        let aux = [all.as_ref()];
        SHADER.dispatch_at("main", target, v, roi, input, aux, [0, 0], |u, header| {
            u.f32(header + SLOT * 16, amount as f32)
                .u32(STORE, p.store() as u32);
        })
    }
}
