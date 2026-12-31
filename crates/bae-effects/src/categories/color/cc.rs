use crate::{
    Builtin, EffectTarget, Registry, TargetEffect,
    catalog::DefBuilder,
    effects::{color::auto, layer_input, sampled::Shader},
    gpu,
    params::Params,
    rust_builtin,
};
use bae_gpu::wgpu;
use bae_model::EffectDef;
use bae_render::{
    Effect, EffectParams, EncodeContext, GpuImage, IRect, RenderError, effect::LayerDependency,
};
use std::sync::Arc;

static SHADER: Shader = Shader {
    label: "bae.effects.color.cc",
    source: &[
        crate::wgsl!("../../effects/sampled.wgsl"),
        crate::wgsl!("../../shaders/generated_blend.wgsl"),
        crate::wgsl!("cc.wgsl"),
    ],
};

pub(super) fn register(registry: &mut Registry) {
    registry.native(prewarm, [color_link()]);
}

fn prewarm(rt: &gpu::Runtime, format: wgpu::TextureFormat) -> Result<(), RenderError> {
    SHADER.kernel(rt, format)?;
    Ok(())
}

fn color_link() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE Color Link").build();
    let mut builtin = rust_builtin(
        (Arc::new(ColorLink(def)), labels),
        "color-link",
        "颜色链接",
        &["Color Link", "颜色校正"],
    );
    builtin.info.param_options_zh.push((
        2,
        [
            "平均值",
            "中间值",
            "最亮值",
            "最暗值",
            "RGB 最大值",
            "RGB 最小值",
            "(-",
            "Alpha 平均值",
            "Alpha 中间值",
            "Alpha 最大值",
            "Alpha 最小值",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
    ));
    builtin.info.param_options_zh.push((
        5,
        [
            "正常",
            "(-",
            "相加",
            "相乘",
            "滤色",
            "叠加",
            "柔光",
            "强光",
            "(-",
            "颜色减淡",
            "颜色加深",
            "(-",
            "变暗",
            "变亮",
            "差值",
            "排除",
            "(-",
            "色相",
            "饱和度",
            "颜色",
            "发光度",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
    ));
    builtin
}

struct ColorLink(EffectDef);

impl Effect for ColorLink {
    fn def(&self) -> &EffectDef {
        &self.0
    }
    fn layer_dependencies(&self, p: &EffectParams<'_>) -> Vec<LayerDependency> {
        layer_input::dependency(p, 1, true).into_iter().collect()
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
impl TargetEffect for ColorLink {
    fn encode(
        &self,
        target: &mut dyn EffectTarget,
        p: &EffectParams<'_>,
        input: &GpuImage,
        roi: IRect,
    ) -> Result<GpuImage, RenderError> {
        let v = Params::new(&self.0, p);
        if roi.is_empty() || v.f(4) == 0. {
            return Ok(input.clone());
        }
        let map =
            layer_input::dependency(p, 1, true).and_then(|d| target.effect_layer(&d).cloned());
        let Some(map) = map else {
            return Ok(input.clone());
        };
        let sample = v.popup(2) as u32;
        // A half-float sum can put a uniform colour just below its own
        // integer level. Keep the two small tail-reduction textures in f32.
        let format = if matches!(sample, 3 | 4) {
            wgpu::TextureFormat::Rgba32Float
        } else {
            target.format()
        };
        let color = auto::linked_color(
            &mut crate::target::InFormat(target, format),
            &map,
            sample,
            (v.f(6) * 0.01) as f32,
        )?;
        SHADER.dispatch_last(target, v, roi, input, [Some(&color)], [0, 0])
    }
}
