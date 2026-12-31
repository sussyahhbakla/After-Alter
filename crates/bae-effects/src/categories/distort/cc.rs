use crate::{
    Builtin, Registry,
    catalog::DefBuilder,
    effects::sampled::{Bumped, STORE, Sampled, Shader, unchanged},
    gpu,
    ink::Area,
    rust_builtin,
};
use crate::{EffectTarget, TargetEffect};
use crate::{effects::image_grid, params::Params};
use bae_gpu::wgpu;
use bae_model::{EffectDef, Time};
use bae_render::{
    Effect, EffectParams, EncodeContext, GpuImage, IRect, RenderError, effect::LayerDependency,
};
use glam::DVec2;
use std::sync::Arc;

/// CC Ripple Pulse: the Pulse Level over the last Time Span, asked for at
/// [`PULSES`] delays (newest first) through `parameter_times`, fills the uniform
/// slots the shader reads the ripple from.
struct RipplePulse(Sampled);

const PULSES: usize = 256;
/// The first slot of the levels, four in each (the shader's `pulse_at`).
const PULSE_SLOT: usize = 169;

impl RipplePulse {
    fn delays(&self, p: &EffectParams<'_>) -> impl Iterator<Item = Time> {
        let span = Params::new(&self.0.def, p).f(3).max(0.);
        let (now, last) = (p.time, (PULSES - 1) as f64);
        (0..PULSES).map(move |i| now - Time::from_seconds(span * i as f64 / last))
    }
}

impl Effect for RipplePulse {
    /// It reads the time itself.
    fn varies_with_time(&self, _params: &bae_render::EffectParams<'_>) -> bool {
        true
    }

    fn def(&self) -> &EffectDef {
        self.0.def()
    }
    fn input_roi(&self, p: &EffectParams<'_>, roi: IRect) -> IRect {
        self.0.input_roi(p, roi)
    }
    fn output_bounds(&self, p: &EffectParams<'_>, input: IRect) -> IRect {
        self.0.output_bounds(p, input)
    }
    fn layer_dependencies(&self, p: &EffectParams<'_>) -> Vec<LayerDependency> {
        self.0.layer_dependencies(p)
    }
    fn parameter_ids(&self) -> &'static [u32] {
        &[2]
    }
    fn parameter_times(&self, p: &EffectParams<'_>) -> Vec<Time> {
        self.delays(p).collect()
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

impl TargetEffect for RipplePulse {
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
        let s = &self.0;
        let v = Params::new(&s.def, p);
        let level = v.f(2);
        s.shader.dispatch_at(
            "main",
            target,
            v,
            roi,
            input,
            [],
            [s.mode, 0],
            |u, header| {
                u.u32(STORE, p.store() as u32);
                // (A level that does not change has no samples.)
                for (i, t) in self.delays(p).enumerate() {
                    let sample = p
                        .parameter_samples
                        .get(i)
                        .filter(|sample| sample.time == t)
                        .or_else(|| p.parameter_samples.iter().find(|s| s.time == t));
                    let at = sample
                        .and_then(|sample| sample.values.iter().find(|(id, _)| *id == 2))
                        .and_then(|(_, value)| value.as_f64())
                        .unwrap_or(level);
                    u.f32(header + PULSE_SLOT * 16 + i * 4, at as f32);
                }
            },
        )
    }
}

fn layer(p: Params<'_>, roi: IRect) -> IRect {
    roi.union(&image_grid::layer_rect(p.p))
}

/// The output bounds of those that AE 26.2.1 draws past the layer's edges.
fn moved(v: Params<'_>, input: IRect) -> IRect {
    reach(v, input).unwrap_or(input)
}

/// Where the effects that only move a picture put one covering `ink`, from the
/// maps in `cc.wgsl` (`None`: not one of these).
pub(crate) fn reach(v: Params<'_>, ink: IRect) -> Option<IRect> {
    let layer = image_grid::layer_rect(v.p);
    let (origin, size) = (
        [f64::from(layer.x0), f64::from(layer.y0)],
        layer.size().map(f64::from),
    );
    let point = |id| {
        let at = v
            .def
            .param(id)
            .and_then(|p| v.render_point(p, origin, size));
        DVec2::from_array(at.unwrap_or_default())
    };
    let ink = Area::of(ink).grown(DVec2::splat(0.5));
    let along = |d: DVec2| ink.grown(d.abs());
    let drawn = match v.def.match_name.as_str() {
        "CC Bender" => {
            let axis = point(4) - point(5);
            let unit = if v.b(3) {
                axis.length() * 0.005
            } else {
                DVec2::from_array(size).length() * 0.0025
            };
            // Bend goes on past Top, the farthest at a corner of the layer.
            let up = |x: f64, y: f64| {
                let corner = DVec2::new(origin[0] + x * size[0], origin[1] + y * size[1]);
                2. * (corner - point(5)).dot(axis) / axis.length_squared() - 1.
            };
            let ups = [up(0., 0.), up(1., 0.), up(0., 1.), up(1., 1.)];
            let most = ups.into_iter().fold(1., f64::max);
            along(axis.normalize_or_zero().perp() * v.f(1) * unit * most)
        }
        "CC Ripple Pulse" => {
            let level = |s: &bae_render::effect::ParameterSample| {
                let value = s.values.iter().find(|(id, _)| *id == 2);
                value.and_then(|(_, v)| v.as_f64()).unwrap_or(v.f(2))
            };
            let levels = v.p.parameter_samples.iter().map(level);
            let (lo, hi) = levels.fold((v.f(2), v.f(2)), |(lo, hi), l| (lo.min(l), hi.max(l)));
            ink.grown(DVec2::splat((hi - lo) * 0.01 * v.f(4).abs() * v.p.scale))
        }
        "CC Slant" => {
            let amount = v.f(1) * 0.01;
            let angle = amount * std::f64::consts::FRAC_PI_2;
            let (lean, stretch) = if v.b(2) {
                (amount, 1.)
            } else {
                (angle.sin(), angle.cos())
            };
            let floor = point(4).y;
            let height = v.f(3) * 0.01 * stretch;
            ink.mapped(|q| {
                let y = q.y - floor;
                DVec2::new(q.x - y * lean, floor + y * height)
            })
        }
        "CC Smear" => along((point(2) - point(1)) * v.f(3) * 0.01),
        "CC Split" | "CC Split 2" => {
            let gap = if v.def.match_name == "CC Split" {
                v.f(3)
            } else {
                v.f(3).max(v.f(4))
            };
            along((point(2) - point(1)).perp() * gap * 0.01 * 0.5)
        }
        _ => return None,
    };
    Some(drawn.pixels())
}

static SHADER: Shader = Shader {
    label: "bae.effects.distort.cc",
    source: &[
        crate::wgsl!("../../effects/sampled.wgsl"),
        crate::wgsl!("../../effects/surface_lights.wgsl"),
        crate::wgsl!("../../effects/smeared.wgsl"),
        crate::wgsl!("cc.wgsl"),
    ],
};

pub(super) fn register(registry: &mut Registry) {
    registry.native(
        prewarm,
        [
            cc_bender(),
            cc_blobbylize(),
            cc_flo_motion(),
            cc_ripple_pulse(),
            cc_slant(),
            cc_smear(),
            cc_split(),
            cc_split_2(),
        ],
    );
}

fn prewarm(rt: &gpu::Runtime, format: wgpu::TextureFormat) -> Result<(), RenderError> {
    SHADER.kernel(rt, format)?;
    Ok(())
}

fn cc_bender() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Bender").build();
    rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                shader: &SHADER,
                mode: 0,
                inputs: &[],
                read: layer,
                bounds: moved,
            }),
            labels,
        ),
        "cc-bender",
        "CC Bender",
        &["CC Bender", "扭曲"],
    )
}

fn cc_blobbylize() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Blobbylize").build();
    rust_builtin(
        (
            Arc::new(Bumped(
                Sampled {
                    lights: Some(22),
                    def,
                    shader: &SHADER,
                    mode: 1,
                    inputs: &[(2, true)],
                    read: layer,
                    bounds: unchanged,
                },
                false,
            )),
            labels,
        ),
        "cc-blobbylize",
        "CC Blobbylize",
        &["CC Blobbylize", "扭曲"],
    )
}

fn cc_flo_motion() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Flo Motion").build();
    rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                shader: &SHADER,
                mode: 2,
                inputs: &[],
                read: layer,
                bounds: unchanged,
            }),
            labels,
        ),
        "cc-flo-motion",
        "CC Flo Motion",
        &["CC Flo Motion", "扭曲"],
    )
}

fn cc_ripple_pulse() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Ripple Pulse").build();
    rust_builtin(
        (
            Arc::new(RipplePulse(Sampled {
                lights: None,
                def,
                shader: &SHADER,
                mode: 3,
                inputs: &[],
                read: layer,
                bounds: unchanged,
            })),
            labels,
        ),
        "cc-ripple-pulse",
        "CC Ripple Pulse",
        &["CC Ripple Pulse", "扭曲"],
    )
}

fn cc_slant() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Slant").build();
    rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                shader: &SHADER,
                mode: 4,
                inputs: &[],
                read: layer,
                bounds: moved,
            }),
            labels,
        ),
        "cc-slant",
        "CC Slant",
        &["CC Slant", "扭曲"],
    )
}

fn cc_smear() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Smear").build();
    rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                shader: &SHADER,
                mode: 5,
                inputs: &[],
                read: layer,
                bounds: moved,
            }),
            labels,
        ),
        "cc-smear",
        "CC Smear",
        &["CC Smear", "扭曲"],
    )
}

fn cc_split() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Split").build();
    rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                shader: &SHADER,
                mode: 6,
                inputs: &[],
                read: layer,
                bounds: unchanged,
            }),
            labels,
        ),
        "cc-split",
        "CC Split",
        &["CC Split", "扭曲"],
    )
}

fn cc_split_2() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Split 2").build();
    rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                shader: &SHADER,
                mode: 7,
                inputs: &[],
                read: layer,
                bounds: unchanged,
            }),
            labels,
        ),
        "cc-split-2",
        "CC Split 2",
        &["CC Split 2", "扭曲"],
    )
}
