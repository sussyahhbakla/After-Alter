//! Camera-Shake Deblur: a frame that a jolt of the camera smeared gets the detail of the
//! sharp frames beside it. Whether it is smeared, which frames mend it, where they lie on it
//! and where they can be trusted is all found on the GPU (`deblur.wgsl`): nothing waits for an
//! answer. A sharp frame costs a look at two pictures of the layer, itself and the newest of
//! the others (what was found in the rest is kept), and a copy.

use std::{hash::BuildHasher, sync::Arc};

use bae_gpu::wgpu;
use bae_model::{EffectDef, Time};
use bae_render::{
    Effect, EffectParams, EncodeContext, FrameKey, GpuImage, IRect, RenderEffect, RenderError,
    Store,
    effect::{LayerDependency, effect_short},
};

use super::{before_effect, flow, has_picture};
use crate::{
    Builtin, EffectTarget, TargetEffect,
    catalog::DefBuilder,
    effects::{
        image_grid::{self, Extent},
        layer_input,
    },
    gpu::{self, Binding, Kernel, KernelKey, KernelSource, Resource, UniformWriter},
    params::Params,
    rust_builtin,
    target::{in_texel_space, texel_aligned},
};

const LABEL: &str = "bae.effects.deblur";
const BYTES: u32 = 416;
/// This frame and the others: four before it and four after it.
const FRAMES: usize = 9;

/// What a pass has besides the uniform: pictures it reads (1 to 9, 12), the one it draws,
/// and what all of them share (`state` in `deblur.wgsl`).
const DRAWN: u32 = 10;
const STATE: u32 = 11;
const TILE: [u32; 3] = [8, 8, 1];
/// Every pass: entry point, what it has, workgroup.
const PASSES: [(&str, &[u32], [u32; 3]); 23] = [
    ("measure", &[1, DRAWN], TILE),
    ("gather", &[1, DRAWN], TILE),
    ("decide", &[1, 2, 3, 4, 5, 6, 7, 8, 9, STATE], [1, 1, 1]),
    ("average", &[1, 2, 3, 4, 5, 6, 7, 8, 9, DRAWN, STATE], TILE),
    ("halve", &[1, DRAWN, STATE], TILE),
    ("pair", &[1, DRAWN, STATE], TILE),
    ("gate", &[DRAWN, STATE], TILE),
    ("agree", &[1, 2, DRAWN, STATE], TILE),
    ("sum", &[2, 3, STATE], TILE),
    ("solve", &[STATE], TILE),
    ("trace", &[1, STATE], TILE),
    ("stroke", &[STATE], TILE),
    ("calm", &[1, DRAWN, STATE], TILE),
    ("nudge", &[1, 2, STATE], TILE),
    ("settle", &[STATE], TILE),
    ("bring", &[1, DRAWN, STATE], TILE),
    ("lows", &[1, STATE], TILE),
    ("even", &[STATE], TILE),
    ("judge", &[1, DRAWN, STATE], TILE),
    ("soften", &[1, 2, DRAWN, STATE], TILE),
    ("lights", &[1, STATE, 12], TILE),
    ("gains", &[STATE], TILE),
    ("mend", &[1, 2, 3, 4, 5, 6, 7, 8, 9, DRAWN, STATE, 12], TILE),
];
/// What was measured in a frame: these are sums over it.
const SUMS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
/// The picture of that (`gather`).
const MEASURED: [u32; 2] = [8, 49];

fn kernel(
    rt: &gpu::Runtime,
    format: wgpu::TextureFormat,
    entry: &'static str,
) -> Result<Arc<Kernel>, RenderError> {
    let (_, slots, workgroup) = PASSES
        .into_iter()
        .find(|p| p.0 == entry)
        .expect("a pass of the table");
    let format = match entry {
        "measure" | "gather" => SUMS,
        _ => format,
    };
    let key = KernelKey {
        owner: Arc::from(LABEL),
        entry: Arc::from(entry),
        variant: gpu::format_key(format),
    };
    rt.kernel(&key, || {
        let kind = |slot: u32| match slot {
            DRAWN => Binding::Storage(format),
            STATE => Binding::ReadWriteBuffer,
            _ => Binding::Texture,
        };
        Ok(KernelSource {
            label: LABEL,
            wgsl: [
                image_grid::CHANNEL_MATH,
                crate::common::STORED,
                crate::wgsl!("../../shaders/image_grid.wgsl"),
                crate::wgsl!("flow_sampling.wgsl"),
                crate::wgsl!("deblur.wgsl"),
            ]
            .concat()
            .replace("WORKING_FORMAT", crate::blur::format_name(format)?),
            entry,
            bindings: std::iter::once((0, Binding::Uniform(BYTES)))
                .chain(slots.iter().map(|&slot| (slot, kind(slot))))
                .collect(),
            workgroup,
        })
    })
}

pub(crate) fn prewarm(rt: &gpu::Runtime, format: wgpu::TextureFormat) -> Result<(), RenderError> {
    for (entry, ..) in PASSES {
        kernel(rt, format, entry)?;
    }
    flow::prewarm(rt, format)
}

pub(crate) fn builtin() -> Builtin {
    let (def, names) = DefBuilder::stored("ADBE CameraShakeDeblur").build();
    rust_builtin(
        (Arc::new(Deblur { def }), names),
        "camera-shake-deblur",
        "摄像机抖动去模糊",
        &[
            "deblur",
            "shake",
            "jolt",
            "sharpen",
            "去模糊",
            "抖动",
            "晃动",
            "锐化",
        ],
    )
}

struct Deblur {
    def: EffectDef,
}

/// What the controls ask for.
#[derive(Clone, Copy)]
struct Settings {
    /// Frames looked at before this one, and after it.
    reach: i64,
    /// High Quality.
    fine: bool,
    /// 1: all of the detail there is.
    strength: f32,
    /// 0 to 1.
    sensitivity: f32,
}

impl Settings {
    /// `None`: they change nothing.
    fn of(v: Params<'_>) -> Option<Self> {
        let share = |id, most| (v.f(id).clamp(0., most) / 100.) as f32;
        let (strength, sensitivity) = (share(3, 200.), share(4, 100.));
        (strength > 0. && sensitivity > 0.).then(|| Self {
            reach: v.popup(1).clamp(1, 3) + 1,
            fine: v.popup(2) == 2,
            strength,
            sensitivity,
        })
    }
}

/// The most frames Blur Duration's option `duration` asks for.
pub(super) fn most_frames(duration: f64) -> usize {
    2 * (duration.clamp(1., 3.) as usize + 1)
}

/// A frame beside this one: its place among the frames (`deblur.wgsl`: the odd ones are
/// before, the even ones after, the nearest first) and its comp time.
type Beside = (usize, Time);

/// The frames up to `reach` away there is a picture of, as many as there is room for, and how
/// many there are. At the ends of the layer there are fewer.
fn beside(p: &EffectParams<'_>, reach: i64) -> (Vec<Beside>, usize) {
    let rate = p.frame_rate;
    let now = rate.time_to_frame(p.comp_time);
    let away = |by: i64| rate.frame_to_time(now + by) - rate.frame_to_time(now);
    let mut all: Vec<_> = (1..=reach)
        .flat_map(|by| [-by, by])
        .enumerate()
        .map(|(i, by)| (i + 1, p.comp_time + away(by)))
        .filter(|(_, time)| has_picture(p, *time))
        .collect();
    let asked = all.len();
    all.truncate(p.pictures.max(1));
    (all, asked)
}

impl Effect for Deblur {
    fn def(&self) -> &EffectDef {
        &self.def
    }

    /// It reads the time itself.
    fn varies_with_time(&self, p: &EffectParams<'_>) -> bool {
        Settings::of(Params::new(&self.def, p)).is_some()
    }

    /// What it finds, it finds in all of the picture.
    fn full_surface(&self) -> bool {
        true
    }

    /// It takes the alpha of another frame only where that covers no more and no less.
    fn keeps_opaque(&self, _instance: &RenderEffect) -> bool {
        true
    }

    fn layer_dependencies(&self, p: &EffectParams<'_>) -> Vec<LayerDependency> {
        let Some(settings) = Settings::of(Params::new(&self.def, p)) else {
            return Vec::new();
        };
        let (frames, _) = beside(p, settings.reach);
        frames
            .into_iter()
            .filter_map(|(_, time)| before_effect(p, time))
            .collect()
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

impl TargetEffect for Deblur {
    fn encode(
        &self,
        target: &mut dyn EffectTarget,
        p: &EffectParams<'_>,
        input: &GpuImage,
        roi: IRect,
    ) -> Result<GpuImage, RenderError> {
        let settings = Settings::of(Params::new(&self.def, p));
        let Some(settings) = settings.filter(|_| !roi.is_empty()) else {
            return Ok(input.clone());
        };
        let (frames, asked) = beside(p, settings.reach);
        effect_short(p, &self.def.name, frames.len(), asked);
        let others: Vec<(Beside, GpuImage)> = frames
            .into_iter()
            .filter_map(|frame| {
                let image = target.effect_layer(&before_effect(p, frame.1)?)?;
                Some((frame, image.clone()))
            })
            .collect();
        let grid = image_grid::grid_scale(p, input);
        let area = if p.layer_bounds.is_empty() {
            image_grid::pixel_rect(input.rect, 1. / grid)
        } else {
            image_grid::extent(p, Extent::Grown)
        };
        if others.is_empty() || area.size().into_iter().any(|n| n < Grids::LEAST) {
            return Ok(input.clone());
        }
        in_texel_space(target, p, input, roi, |target, own, roi| {
            let grids = Grids::new(area.size(), settings.fine);
            let mut work = Work::new(target, p, grid, grids);
            work.uniform(p, area, roi, settings);
            let mut images: [_; FRAMES] = std::array::from_fn(|_| own.clone());
            let mut found = 0u32;
            let mut measured = std::array::from_fn(|_| None);
            measured[0] = Some(work.measured(own, input, p.comp_time, area)?);
            for ((place, time), image) in others {
                let here = work.on_grid(p, &image, grid)?;
                measured[place] = Some(work.measured(&here, &image, time, area)?);
                images[place] = here;
                found |= 1 << place;
            }
            work.mend(&images, measured, found, roi)
        })
    }
}

/// The grids a picture is worked on, in render pixels (`deblur.wgsl`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Grids {
    /// Pixels along a cell of the one the frames are compared on, and of the one the motion is
    /// looked for on.
    steps: [u32; 2],
    /// Cells of either.
    cells: [[u32; 2]; 2],
    /// Cells of the second along a field of motion.
    along: u32,
    /// Fields of motion.
    motions: [u32; 2],
    /// Fields of the smear, up to 8 a side.
    smears: [u32; 2],
}

impl Grids {
    /// The least pixels a side something can be found in.
    const LEAST: u32 = 16;
    /// The most texels of a side: three pictures beside each other go in a texture.
    const MOST: u32 = 8192;

    fn new([w, h]: [u32; 2], fine: bool) -> Self {
        let base = (f64::from(w.min(h)) / 270.).round().max(1.) as u32;
        let base = base.max(w.max(h).div_ceil(Self::MOST / 3));
        let steps = [2 * base, if fine { base } else { 2 * base }];
        let cells = steps.map(|step| [w, h].map(|n| n.div_ceil(step)));
        let longer = f64::from(w.max(h));
        Self {
            steps,
            cells,
            along: 16 * base / steps[1],
            motions: cells[0].map(|n| n.div_ceil(8)),
            smears: [w, h].map(|n| (8. * f64::from(n) / longer).round().max(1.) as u32),
        }
    }

    /// Bytes of `state`: its head, the fields of the smear, and what is known of these and of
    /// those of the motion from two frames.
    fn state(&self) -> u64 {
        let [x, y] = self.motions.map(u64::from);
        16 * (2 + 64 + 2 * (4 * 64 + 12 * x * y))
    }
}

/// How far the vectors of a fit look around, in fields, and how much of the wide fit counts in
/// the closer one, in cells of the grid the frames are compared on.
const REACH: [f32; 2] = [4., 1.];
const KNOWN: f32 = 2.;
/// How many of these cells off a vector counts half, from one fit to the next (0: all count).
const ODD: [f32; 5] = [0., 4., 2., 1., 0.5];
/// Steps the smear takes to where the frames differ least, and then the motion.
const CLOSER: usize = 3;

struct Work<'a> {
    target: &'a mut dyn EffectTarget,
    rt: Arc<gpu::Runtime>,
    u: UniformWriter,
    state: wgpu::Buffer,
    grids: Grids,
    /// What was measured in a frame is kept under its layer, ...
    layer: bae_model::PrimPath,
    /// ... this grid, and the power that takes colours to light.
    scales: [f64; 2],
}

impl<'a> Work<'a> {
    fn new(
        target: &'a mut dyn EffectTarget,
        p: &EffectParams<'_>,
        grid: f64,
        grids: Grids,
    ) -> Self {
        let rt = gpu::runtime(target.gpu());
        let state = rt.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(LABEL),
            size: grids.state(),
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        Self {
            target,
            rt,
            u: UniformWriter::with_size(BYTES as usize),
            state,
            grids,
            layer: layer_input::own_layer(p).unwrap_or_else(|| p.effect.path.clone()),
            scales: [grid, p.light_gamma()],
        }
    }

    /// What is the same for every pass.
    fn uniform(&mut self, p: &EffectParams<'_>, area: IRect, roi: IRect, settings: Settings) {
        let grids = self.grids;
        let [grid, gamma] = self.scales;
        let [w, h] = area.size().map(|n| n as i32);
        let signed = |[x, y]: [u32; 2]| [x as i32, y as i32];
        // A pixel nothing is changed of is as it came, when that is how the result is written.
        let kept = if p.input.is(p.store()) {
            Store::All
        } else {
            p.store()
        };
        self.u
            .i32s(288, &[area.x0, area.y0, w, h])
            .i32s(304, &image_grid::rect4(roi))
            .i32s(320, &signed(grids.cells[0]))
            .i32s(328, &signed(grids.cells[1]))
            .i32s(336, &signed(grids.motions))
            .i32s(344, &signed(grids.smears))
            .i32s(352, &signed(grids.steps))
            .i32(360, grids.along as i32)
            .u32(376, p.store() as u32)
            .u32(380, kept as u32)
            .f32(384, gamma as f32)
            .f32(388, settings.strength)
            .f32(392, settings.sensitivity)
            .f32(396, (1. / grid) as f32);
    }

    /// One pass over `size` cells that reads `images` and draws `out`, if it draws.
    fn run(
        &mut self,
        entry: &'static str,
        images: &[&GpuImage],
        out: Option<&GpuImage>,
        size: [u32; 2],
    ) -> Result<(), RenderError> {
        let kernel = kernel(&self.rt, self.target.format(), entry)?;
        let mut images = images.iter().copied();
        let resources: Vec<_> = (kernel.bindings.iter())
            .map(|(_, kind)| match kind {
                Binding::Uniform(_) => Resource::Uniform,
                Binding::ReadWriteBuffer => Resource::Buffer(&self.state),
                Binding::Storage(_) => Resource::View(&out.expect("a picture to draw").view),
                _ => Resource::View(&images.next().expect("a picture to read").view),
            })
            .collect();
        let group = self.rt.bind_group(&kernel, &resources);
        let offset = gpu::push_uniform(&self.rt, &self.u);
        gpu::dispatch(self.target.compute_pass(), &kernel, &group, &[offset], size);
        Ok(())
    }

    /// The picture of `size` texels a pass draws.
    fn draw(
        &mut self,
        entry: &'static str,
        images: &[&GpuImage],
        size: [u32; 2],
    ) -> Result<GpuImage, RenderError> {
        let out = self
            .target
            .allocate(IRect::from_size(size[0], size[1]), 1.)?;
        self.run(entry, images, Some(&out), size)?;
        Ok(out)
    }

    /// A frame of the layer in render pixels, as [`in_texel_space`] has the effect's input.
    fn on_grid(
        &mut self,
        p: &EffectParams<'_>,
        image: &GpuImage,
        grid: f64,
    ) -> Result<GpuImage, RenderError> {
        let rect = bae_render::graph::units(&image.rect.to_rect(), grid);
        if !texel_aligned(p, image) {
            return image_grid::sample_grid(self.target, image, rect, grid);
        }
        let mut here = image.clone();
        here.rect = rect;
        here.pixel_scale = 1.;
        Ok(here)
    }

    /// How sharp the frame at `time` is, `image` in render pixels and `source` as it came: kept,
    /// for the frames beside it.
    fn measured(
        &mut self,
        image: &GpuImage,
        source: &GpuImage,
        time: Time,
        area: IRect,
    ) -> Result<GpuImage, RenderError> {
        let key = source.content_key().map(|content| FrameKey {
            comp: self.layer.clone(),
            time,
            request: rustc_hash::FxBuildHasher.hash_one((
                LABEL,
                content,
                area,
                self.scales.map(f64::to_bits),
            )),
        });
        let known = key.clone().and_then(|key| self.target.cached_image(key));
        if let Some(known) = known {
            return Ok(known);
        }
        image_grid::image_coords(&mut self.u, 0, image, 1.);
        let blocks = area.size().map(|n| n.div_ceil(32));
        let mut picture = |[w, h]: [u32; 2]| {
            let rect = IRect::from_size(w, h);
            self.target.allocate_format(rect, 1., SUMS)
        };
        let sums = picture([7 * blocks[0], blocks[1]])?;
        let measured = picture(MEASURED)?;
        self.run("measure", &[image], Some(&sums), blocks.map(|n| 8 * n))?;
        self.run("gather", &[&sums], Some(&measured), MEASURED)?;
        // Every texel of a picture was read: enough for one submission (`EffectTarget::flush`).
        self.target.flush();
        if let Some(key) = key {
            self.target.remember_image(key, measured.clone());
        }
        Ok(measured)
    }

    /// The first of `images` with the detail of the others. `found`: which of them there are.
    fn mend(
        &mut self,
        images: &[GpuImage; FRAMES],
        measured: [Option<GpuImage>; FRAMES],
        found: u32,
        roi: IRect,
    ) -> Result<GpuImage, RenderError> {
        for (i, image) in images.iter().enumerate() {
            image_grid::image_coords(&mut self.u, 32 * i, image, 1.);
        }
        self.u.u32(368, found);
        let own = measured[0].clone();
        let measured = measured.map(|image| image.or_else(|| own.clone()));
        let measured: Vec<_> = measured.iter().flatten().collect();
        self.run("decide", &measured, None, [1, 1])?;

        let grids = self.grids;
        let [cells, finer] = grids.cells;
        let beside = |[w, h]: [u32; 2]| [3 * w, h];
        let mut frames: Vec<_> = images.iter().collect();
        let small = self.draw("average", &frames, beside(finer))?;
        let compared = match cells == finer {
            true => small.clone(),
            false => self.draw("halve", &[&small], beside(cells))?,
        };
        let gate = self.draw("gate", &[], finer.map(|n| n.div_ceil(8)))?;
        let motions = [self.track(&small, &gate, 0)?, self.track(&small, &gate, 1)?];
        for _ in 0..CLOSER {
            for source in 0..2 {
                self.u.u32(372, source);
                let fields = grids.smears.map(|n| 8 * n);
                self.run("trace", &[&compared], None, fields)?;
            }
            self.run("stroke", &[], None, grids.smears)?;
        }
        let fits = [
            self.fit(&small, &compared, &motions[0], 0)?,
            self.fit(&small, &compared, &motions[1], 1)?,
        ];
        let fits = self.draw("soften", &[&fits[0], &fits[1]], cells)?;
        for source in 0..2 {
            self.u.u32(372, source);
            self.run(
                "lights",
                &[&compared, &fits],
                None,
                grids.motions.map(|n| 8 * n),
            )?;
            self.run("gains", &[], None, grids.motions)?;
        }
        frames.push(&fits);
        let out = self.target.allocate(roi, 1.)?;
        self.run("mend", &frames, Some(&out), roi.size())?;
        Ok(out)
    }

    /// The motion from this frame to the `source`th of those that mend, as the flow has it: its
    /// vectors, and the smooth fields that fit them best.
    fn track(
        &mut self,
        small: &GpuImage,
        gate: &GpuImage,
        source: u32,
    ) -> Result<GpuImage, RenderError> {
        let Grids {
            steps,
            cells: [_, finer],
            motions,
            ..
        } = self.grids;
        self.u.u32(372, source);
        let pair = self.draw("pair", &[small], finer)?;
        let region = finer.map(|n| n * steps[1]);
        let motion = flow::between_lights(
            self.target,
            pair.clone(),
            IRect::from_size(region[0], region[1]),
            steps[1] as f32,
            flow::Wanted {
                image: gate,
                origin: [0; 2],
                texel: 8 * steps[1],
            },
        )?
        .image;
        let sure = self.draw("agree", &[&pair, &motion], finer)?;
        let across = (steps[0] / steps[1]) as f32;
        for (closer, reach) in REACH.into_iter().enumerate() {
            self.u
                .i32(364, closer as i32)
                .f32(400, reach)
                .f32(404, KNOWN * across * across);
            for odd in ODD {
                self.u.f32(408, odd * steps[0] as f32);
                self.run("sum", &[&motion, &sure], None, motions.map(|n| 8 * n))?;
                self.run("solve", &[], None, motions)?;
            }
        }
        Ok(motion)
    }

    /// Where that frame lies on this one to a part of a cell (`motion` says it roughly), and how
    /// far it can be trusted in each cell.
    fn fit(
        &mut self,
        small: &GpuImage,
        compared: &GpuImage,
        motion: &GpuImage,
        source: u32,
    ) -> Result<GpuImage, RenderError> {
        let Grids {
            cells: [cells, finer],
            motions,
            ..
        } = self.grids;
        self.u.u32(372, source);
        let pair = self.draw("pair", &[small], finer)?;
        let calm = self.draw("calm", &[&pair], finer)?;
        for _ in 0..CLOSER {
            self.run("nudge", &[&calm, motion], None, motions.map(|n| 8 * n))?;
            self.run("settle", &[], None, motions)?;
        }
        let [w, h] = cells;
        let brought = self.draw_for("bring", compared, [2 * w, h], cells)?;
        self.run("lows", &[&brought], None, motions.map(|n| 8 * n))?;
        self.run("even", &[], None, motions)?;
        self.draw("judge", &[&brought], cells)
    }

    /// [`Self::draw`] for a pass that fills more texels than it is run over.
    fn draw_for(
        &mut self,
        entry: &'static str,
        image: &GpuImage,
        texels: [u32; 2],
        size: [u32; 2],
    ) -> Result<GpuImage, RenderError> {
        let out = self
            .target
            .allocate(IRect::from_size(texels[0], texels[1]), 1.)?;
        self.run(entry, &[image], Some(&out), size)?;
        Ok(out)
    }
}
