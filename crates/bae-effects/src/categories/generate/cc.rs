use crate::categories::simulation::glue;
use crate::{Builtin, EffectTarget, Registry, TargetEffect, catalog::DefBuilder, rust_builtin};
use crate::{effects::image_grid, params::Params};
use bae_model::{EffectDef, Time};
use bae_render::RenderError;
use bae_render::{Effect, EffectParams, EncodeContext, GpuImage, IRect};
use std::sync::Arc;

fn layer(p: Params<'_>, roi: IRect) -> IRect {
    roi.union(&image_grid::layer_rect(p.p))
}

pub(super) fn register(registry: &mut Registry) {
    // (The particles' engine, which it draws with, has its own warm-up.)
    registry.native(|_, _| Ok(()), [cc_glue_gun()]);
}

fn cc_glue_gun() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Glue Gun").build();
    rust_builtin(
        (Arc::new(GlueGun(def)), labels),
        "cc-glue-gun",
        "CC Glue Gun",
        &["CC Glue Gun", "生成"],
    )
}

struct GlueGun(EffectDef);

impl Effect for GlueGun {
    /// It reads the time itself.
    fn varies_with_time(&self, _params: &bae_render::EffectParams<'_>) -> bool {
        true
    }

    fn def(&self) -> &EffectDef {
        &self.0
    }

    fn input_roi(&self, p: &EffectParams<'_>, roi: IRect) -> IRect {
        if roi.is_empty() {
            return roi;
        }
        layer(Params::new(&self.0, p), roi)
    }

    /// AE Lights: comp lights shade the stroke (and key the frame cache).
    fn uses_scene(&self, p: &EffectParams<'_>) -> bool {
        self.scene_lights(p)
    }

    fn scene_lights(&self, p: &EffectParams<'_>) -> bool {
        Params::new(&self.0, p).popup(28) == 2
    }

    /// Brush Position, at every frame so far.
    fn parameter_ids(&self) -> &'static [u32] {
        &[1]
    }

    fn parameter_times(&self, p: &EffectParams<'_>) -> Vec<Time> {
        glue::times(p, Params::new(&self.0, p).f(4))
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

impl TargetEffect for GlueGun {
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
        glue::render(&self.0, target, p, input, roi)
    }
}
