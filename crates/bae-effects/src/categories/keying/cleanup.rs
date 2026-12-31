use crate::{
    Builtin, EffectTarget, TargetEffect,
    catalog::DefBuilder,
    common,
    effects::{layer_input, sampled::Shader, temporal},
    gpu,
    params::Params,
    rust_builtin,
};
use bae_gpu::wgpu;
use bae_model::{EffectDef, Time};
use bae_render::{
    Effect, EffectParams, EncodeContext, GpuImage, IRect, RenderError, effect::LayerDependency,
};
use std::sync::Arc;

static KEY: Shader = Shader {
    label: "bae.effects.difference_matte",
    source: &[
        crate::wgsl!("../../effects/sampled.wgsl"),
        crate::wgsl!("difference.wgsl"),
    ],
};
static WIRE: Shader = Shader {
    label: "bae.effects.wire_removal",
    source: &[
        crate::wgsl!("../../effects/sampled.wgsl"),
        crate::wgsl!("wire.wgsl"),
    ],
};

pub(super) fn prewarm(rt: &gpu::Runtime, format: wgpu::TextureFormat) -> Result<(), RenderError> {
    KEY.kernel(rt, format)?;
    WIRE.kernel(rt, format)?;
    Ok(())
}

enum Method {
    Key,
    Wire,
}
struct Cleanup {
    def: EffectDef,
    method: Method,
}

pub(super) fn builtins() -> [Builtin; 2] {
    let (def, names) = DefBuilder::stored("ADBE Difference Matte2").build();
    let mut key = rust_builtin(
        (
            Arc::new(Cleanup {
                def,
                method: Method::Key,
            }),
            names,
        ),
        "difference-matte",
        "差值遮罩",
        &["clean plate", "matte", "抠像"],
    );
    for (id, options) in [
        (1, &["最终输出", "仅限源", "仅限遮罩"][..]),
        (3, &["居中", "伸缩以适合"][..]),
    ] {
        key.info
            .param_options_zh
            .push((id, options.iter().map(|s| (*s).to_owned()).collect()));
    }

    let (def, names) = DefBuilder::stored("CC Simple Wire Removal").build();
    let wire = rust_builtin(
        (
            Arc::new(Cleanup {
                def,
                method: Method::Wire,
            }),
            names,
        ),
        "simple-wire-removal",
        "CC Simple Wire Removal",
        &["wire", "去线", "抠像"],
    );
    [key, wire]
}

impl Cleanup {
    fn dependency(&self, v: Params<'_>) -> Option<LayerDependency> {
        match self.method {
            Method::Key if v.popup(1) != 2 => layer_input::dependency(v.p, 2, true),
            Method::Wire if v.popup(3) == 2 && v.f(7) != 0. => {
                let dt = v.f(7) * v.p.time_step.as_seconds() * v.p.layer_time_scale;
                temporal::before_effect(v.p, v.p.comp_time + Time::from_seconds(dt))
            }
            _ => None,
        }
    }
}

impl Effect for Cleanup {
    /// It reads the time itself.
    fn varies_with_time(&self, _params: &bae_render::EffectParams<'_>) -> bool {
        true
    }

    fn def(&self) -> &EffectDef {
        &self.def
    }
    fn layer_dependencies(&self, p: &EffectParams<'_>) -> Vec<LayerDependency> {
        self.dependency(Params::new(&self.def, p))
            .into_iter()
            .collect()
    }
    fn input_roi(&self, p: &EffectParams<'_>, roi: IRect) -> IRect {
        if roi.is_empty() {
            return roi;
        }
        let v = Params::new(&self.def, p);
        let radius = match self.method {
            Method::Key if v.popup(1) != 2 && v.f(6) > 0. => v.f(6) * p.scale + 1.,
            // Displace reads (2 * half width + 1) / |axis . normal| from a
            // pixel inside the wire.
            Method::Wire if v.popup(3) >= 3 => {
                // (One that is not set is where its default is on the layer.)
                let layer = crate::effects::image_grid::layer_rect(p);
                let (origin, size) = match layer.is_empty() {
                    true => ([0.; 2], [640., 360.].map(|n| n * p.scale)),
                    false => (
                        [layer.x0, layer.y0].map(f64::from),
                        layer.size().map(f64::from),
                    ),
                };
                let at = |id| (v.def.param(id)).and_then(|q| v.render_point(q, origin, size));
                let line = match (at(1), at(2)) {
                    (Some(a), Some(b)) => [b[0] - a[0], b[1] - a[1]],
                    _ => [1., 0.],
                };
                let length = line[0].hypot(line[1]).max(1e-9);
                let across = if v.popup(3) == 4 {
                    (line[1] / length).abs()
                } else {
                    1.
                };
                (v.f(4) * p.scale + 1.) / across.max(0.05) + 2.
            }
            _ => 0.,
        };
        roi.inflate(radius.ceil() as i32)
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

impl TargetEffect for Cleanup {
    fn encode(
        &self,
        target: &mut dyn EffectTarget,
        p: &EffectParams<'_>,
        input: &GpuImage,
        roi: IRect,
    ) -> Result<GpuImage, RenderError> {
        if roi.is_empty() {
            return Ok(input.clone());
        }
        let v = Params::new(&self.def, p);
        let dep = self.dependency(v);
        let map = dep.as_ref().and_then(|d| target.effect_layer(d)).cloned();
        match self.method {
            Method::Key => {
                if v.popup(1) == 2 {
                    return Ok(input.clone());
                }
                let map = map.as_ref().or_else(|| {
                    (p.layer_bounds.is_empty() && p.value(2).is_none()).then_some(input)
                });
                let Some(map) = map else {
                    return Ok(input.clone());
                };
                let plate = common::feathered(target, map, v.f(6))?;
                let source = common::feathered(target, input, v.f(6))?;
                KEY.dispatch_last(target, v, roi, input, [Some(&plate), Some(&source)], [0, 0])
            }
            Method::Wire => WIRE.dispatch_last(target, v, roi, input, [map.as_ref()], [0, 0]),
        }
    }
}
