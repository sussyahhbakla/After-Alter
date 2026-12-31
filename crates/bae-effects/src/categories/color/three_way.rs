use crate::{
    Builtin, EffectTarget, Registry, TargetEffect, blur, catalog::DefBuilder,
    effects::sampled::Shader, gpu, params::Params, rust_builtin,
};
use bae_gpu::wgpu;
use bae_model::EffectDef;
use bae_render::{Effect, EffectParams, EncodeContext, GpuImage, IRect, RenderError};
use std::sync::Arc;

static SHADER: Shader = Shader {
    label: "bae.effects.three_way",
    source: &[
        crate::wgsl!("../../effects/sampled.wgsl"),
        crate::wgsl!("three_way.wgsl"),
    ],
};

pub(super) fn register(r: &mut Registry) {
    r.native(prewarm, [builtin()]);
}
fn prewarm(rt: &gpu::Runtime, format: wgpu::TextureFormat) -> Result<(), RenderError> {
    SHADER.kernel(rt, format)?;
    Ok(())
}
fn builtin() -> Builtin {
    let (def, names) = DefBuilder::stored("ADBE Three-Way Color Corrector").build();
    let mut fx = rust_builtin(
        (Arc::new(ThreeWay(def)), names),
        "three-way-color-corrector",
        "三向颜色校正器",
        &["three-way", "color", "三向校色"],
    );
    fx.info.param_options_zh = [
        (1, &["合成", "亮度", "蒙版", "色调范围"][..]),
        (3, &["水平", "垂直"][..]),
        (119, &["无", "反转限制颜色", "反转蒙版"][..]),
    ]
    .into_iter()
    .map(|(id, o)| (id, o.iter().map(|s| s.to_string()).collect()))
    .collect();
    fx
}

struct ThreeWay(EffectDef);
impl Effect for ThreeWay {
    fn def(&self) -> &EffectDef {
        &self.0
    }
    fn input_roi(&self, p: &EffectParams<'_>, roi: IRect) -> IRect {
        roi.inflate(blur::radius(Params::new(&self.0, p).f(114) * p.scale * 0.5))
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
impl TargetEffect for ThreeWay {
    fn encode(
        &self,
        t: &mut dyn EffectTarget,
        p: &EffectParams<'_>,
        input: &GpuImage,
        roi: IRect,
    ) -> Result<GpuImage, RenderError> {
        if roi.is_empty() {
            return Ok(input.clone());
        }
        let v = Params::new(&self.0, p);
        let sigma = v.f(114) * p.scale * 0.5;
        let mask = if blur::radius(sigma) > 0 {
            let read = self.input_roi(p, roi);
            let mut mask = SHADER.dispatch(t, v, read, input, [], [1, 0])?;
            let (rect, scale) = (mask.rect, mask.pixel_scale);
            let [w, h] = mask.texel_size();
            mask.rect = IRect::from_size(w, h);
            mask.pixel_scale = 1.;
            let mut result =
                blur::plan_gaussian(mask.rect, [sigma; 2], blur::Edge::Repeat, mask.rect)
                    .encode(t, &mask)?;
            result.rect = rect;
            result.pixel_scale = scale;
            Some(result)
        } else {
            None
        };
        SHADER.dispatch_last(t, v, roi, input, [mask.as_ref()], [0, 0])
    }
}
