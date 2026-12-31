//! The light of Camera Lens Blur in the shape of its iris, as After Effects 26.2.1
//! spreads it: the same all over the shape, and otherwise in a ring at its edge
//! (Diffraction Fringe). Both are summed row by row, so nothing between the rows'
//! ends is left out however wide it is.
use super::*;
use crate::gpu::{
    self, Binding, Kernel, KernelKey, KernelSource, Resource, Runtime, UniformWriter,
};
use bae_gpu::wgpu;
use glam::DMat2;

/// How far a corner's rounding reaches along the edge: a circle's, of a quarter.
const ROUND: f64 = 0.552_284_7;
/// The ring's width, of the radius and in pixels of the layer.
const RING: [f64; 2] = [0.075, 0.12];
/// As many as the shader has room for, and as wide as its groups are.
const SPANS: usize = 384;
const LANES: u32 = 256;
const HEADER: usize = 80;
const BYTES: u32 = (HEADER + SPANS * 16) as u32;
/// Rows from the middle of the shape to its first or last, at half the size and at each
/// smaller one: as fine as takes about the same time.
const ROWS: [f64; 2] = [80., 128.];

/// The shape in pixels around the light it comes from, y down.
pub(super) struct Iris {
    /// The whole of it, and what the ring leaves.
    shapes: [Vec<DVec2>; 2],
    /// What a pixel of each counts, for all of it together to be 1.
    weights: [f64; 2],
}

impl Iris {
    /// `scale`: the render's pixels in one of the layer.
    pub fn new(v: Params<'_>, scale: f64) -> Self {
        let round = v.f(4).clamp(0., 100.) * 0.01;
        let (sin, cos) = v.f(6).to_radians().sin_cos();
        let turn = DMat2::from_cols(DVec2::new(cos, sin), DVec2::new(-sin, cos));
        let place = turn * DMat2::from_diagonal(DVec2::new(v.f(5).max(0.01), 1.));
        Self::shaped(
            v.f(1),
            v.popup(3) as u32 + 2,
            round,
            place * scale,
            v.f(7).clamp(0., 500.) * 0.01,
        )
    }

    fn shaped(radius: f64, corners: u32, round: f64, place: DMat2, fringe: f64) -> Self {
        let half = std::f64::consts::PI / f64::from(corners);
        let (sin, cos) = half.sin_cos();
        // How far out the middle of an edge is; from there it goes as a curve to the
        // corner, which stays one.
        let middle = cos + (1. - cos) * round;
        let handle = ROUND * sin * round * middle;
        let steps = if round > 0. { 8 } else { 1 };
        let mut outline = Vec::with_capacity(2 * (corners * steps) as usize);
        for k in 0..corners {
            let out = std::f64::consts::FRAC_PI_2 + half * f64::from(2 * k + 1);
            let out = DVec2::from_angle(out);
            for i in 0..2 * steps {
                let t = f64::from(i) / f64::from(steps) - 1.;
                let (side, t) = (t.signum(), t.abs());
                let u = 1. - t;
                let along = 3. * u * t * (u * handle + t * sin) + t * t * t * sin;
                let far = u * u * (u + 3. * t) * middle + t * t * (3. * u + t) * cos;
                outline.push(out * far + out.perp() * along * side);
            }
        }
        let size = radius + 0.5;
        let ring = RING[0] * radius + RING[1];
        let inner = (1. - ring / (size * middle)).max(0.);
        let shapes = [1., inner].map(|part| {
            let place = place * (size * part);
            outline.iter().map(|&p| place * p).collect::<Vec<_>>()
        });
        // The ring's light to that of what it surrounds.
        let share = 1. / (1. - inner * inner) + 1.;
        let weights = [share * (share - fringe) + fringe * fringe, -fringe * fringe];
        let all: f64 = (shapes.iter().zip(weights))
            .map(|(shape, weight)| area(shape) * weight)
            .sum();
        Self {
            shapes,
            weights: weights.map(|w| w / all),
        }
    }

    /// Half its size.
    fn halved(mut self) -> Self {
        for p in self.shapes.iter_mut().flatten() {
            *p *= 0.5;
        }
        self.weights = self.weights.map(|w| w * 4.);
        self
    }

    /// Pixels from the middle to its sides, and up and down.
    fn reach(&self) -> DVec2 {
        (self.shapes[0].iter()).fold(DVec2::ZERO, |most, p| most.max(p.abs()))
    }

    /// How often to halve the picture before it is summed.
    fn halvings(&self) -> u32 {
        let reach = self.reach();
        let rows = reach.y.max(reach.x / 8.);
        if rows <= aperture::HALF_RADIUS + 1. {
            0
        } else if rows <= 2. * ROWS[0] {
            1
        } else {
            (rows / ROWS[1]).log2().ceil().max(2.) as u32
        }
    }

    /// The rows of both shapes: how far to the left and to the right of a pixel's
    /// centre its light comes from (as `iris.wgsl` has it), how far below, and what
    /// it counts.
    fn spans(&self) -> Vec<[f32; 4]> {
        // (As many rows at once as there is room for.)
        let mut slope = 1.8;
        loop {
            let mut all = Vec::with_capacity(SPANS);
            for (shape, weight) in self.shapes.iter().zip(self.weights) {
                if weight != 0. && area(shape) > 1e-9 {
                    rows(shape, weight, slope, &mut all);
                }
            }
            if all.len() <= SPANS || slope > 1e6 {
                all.truncate(SPANS);
                return all;
            }
            slope *= 4.;
        }
    }
}

fn area(shape: &[DVec2]) -> f64 {
    edges(shape).map(|(a, b)| 0.5 * a.perp_dot(b)).sum::<f64>()
}

fn edges(shape: &[DVec2]) -> impl Iterator<Item = (DVec2, DVec2)> {
    let next = shape.iter().cycle().skip(1);
    shape.iter().copied().zip(next.copied())
}

/// A part of the shape: its height, and its ends times that.
#[derive(Clone, Copy, Default)]
struct Row {
    height: f64,
    ends: [f64; 2],
}
impl Row {
    fn with(self, other: Self) -> Self {
        Self {
            height: self.height + other.height,
            ends: [0, 1].map(|i| self.ends[i] + other.ends[i]),
        }
    }
    fn end(self, i: usize) -> f64 {
        self.ends[i] / self.height
    }
    /// How far apart the ends of two are.
    fn step(self, other: Self) -> f64 {
        if self.height <= 0. || other.height <= 0. {
            return 0.;
        }
        let apart = [0, 1].map(|i| (self.end(i) - other.end(i)).abs());
        apart[0].max(apart[1])
    }
}

/// Two rows are one where their ends are not further apart than `slope`.
fn rows(shape: &[DVec2], weight: f64, slope: f64, all: &mut Vec<[f32; 4]>) {
    let ys = shape.iter().map(|p| p.y);
    let top = (ys.clone().fold(f64::MAX, f64::min) + 0.5).floor();
    let bottom = (ys.fold(f64::MIN, f64::max) + 0.5).floor();
    // By halves of a pixel, the first from `top - 0.5`.
    let mut halves = vec![Row::default(); 2 * (bottom - top) as usize + 2];
    for (a, b) in edges(shape) {
        let (side, low, high) = if b.y < a.y { (0, b, a) } else { (1, a, b) };
        if high.y - low.y <= 0. {
            continue;
        }
        let at = |y: f64| (2. * (y - top + 0.5)) as usize;
        for (i, half) in halves.iter_mut().enumerate().skip(at(low.y)) {
            let y = top - 0.5 + 0.5 * i as f64;
            let [y0, y1] = [low.y.max(y), high.y.min(y + 0.5)];
            if y1 <= y0 {
                break;
            }
            let along = (0.5 * (y0 + y1) - low.y) / (high.y - low.y);
            half.height += 0.5 * (y1 - y0);
            half.ends[side] += (y1 - y0) * (low.x + (high.x - low.x) * along);
        }
    }
    // Offsets the GPU's filter has exactly, whatever the pixel is.
    let mut put = |row: Row, y: f64| {
        if row.height > 1e-9 {
            // (From the light to where it goes; the other way round from there.)
            let [left, right] = [0, 1].map(|i| ((-row.end(i) - 0.5) * 256.).round() / 256.);
            all.push([left, right, -y, row.height * weight].map(|v| v as f32));
        }
    };
    // Where the outline is flat, a row's halves by themselves in a small shape; where it
    // is steep in a large one, two rows at once, from between them.
    let small = halves.len() < 48;
    let mut left = halves.as_chunks::<2>().0.iter().copied().peekable();
    let mut y = top;
    while let Some([a, b]) = left.next() {
        let row = a.with(b);
        let next = left.peek().copied().filter(|&[c, d]| {
            let full = [a, b, c, d].iter().all(|half| half.height > 0.499);
            !small && full && row.step(c.with(d)) < slope
        });
        if let Some([c, d]) = next {
            put(row.with(c.with(d)), y + 0.5);
            left.next();
            y += 1.;
        } else if small && a.step(b) > 0.4 {
            put(a, y);
            put(b, y);
        } else {
            put(row, y);
        }
        y += 1.;
    }
}

fn kernel(rt: &Runtime, format: wgpu::TextureFormat) -> Result<Arc<Kernel>, RenderError> {
    let filtered = rt.filterable(format);
    let key = KernelKey {
        owner: "bae.effects.iris".into(),
        entry: "main".into(),
        variant: gpu::format_key(format),
    };
    rt.kernel(&key, || {
        let mut bindings = vec![
            (0, Binding::Uniform(BYTES)),
            (1, Binding::Texture),
            (2, Binding::Storage(format)),
        ];
        let mut read = image_grid::UNFILTERED;
        if filtered {
            bindings[1].1 = Binding::FilterableTexture;
            bindings.push((4, Binding::LinearSampler));
            read = image_grid::FILTERED;
        }
        Ok(KernelSource {
            label: "bae.effects.iris",
            wgsl: [
                image_grid::CHANNEL_MATH,
                common::STORED,
                crate::wgsl!("../../../shaders/image_grid.wgsl"),
                bae_gpu::Wgsl::plain(read),
                crate::wgsl!("iris.wgsl"),
            ]
            .concat()
            .replace("WORKING_FORMAT", blur::format_name(format)?),
            entry: "main",
            bindings,
            workgroup: [LANES, 1, 1],
        })
    })
}

pub(super) fn prewarm(rt: &Runtime, format: wgpu::TextureFormat) -> Result<(), RenderError> {
    kernel(rt, format)?;
    map::prewarm(rt, format)
}

/// How much of the layer's light `iris` brings to every pixel of `roi`, from `light`: in
/// its colours again where `v` says so.
fn spread(
    target: &mut dyn EffectTarget,
    v: Params<'_>,
    light: &GpuImage,
    iris: &Iris,
    roi: IRect,
    store: u32,
) -> Result<GpuImage, RenderError> {
    let rt = gpu::runtime(target.gpu());
    let kernel = kernel(&rt, target.format())?;
    let place = Place::new(v, light);
    let out = target.allocate(image_grid::pixel_rect(roi, place.grid), place.grid)?;
    let spans = iris.spans();
    let mut u = UniformWriter::with_size(BYTES as usize);
    image_grid::image_coords(&mut u, 0, light, place.grid);
    u.i32s(32, &image_grid::rect4(roi))
        .i32s(48, &image_grid::rect4(place.layer))
        .u32(64, spans.len() as u32)
        .u32(68, store)
        .u32(72, u32::from(v.b(21)))
        .u32(76, u32::from(v.b(22)))
        .f32s(HEADER, spans.as_flattened());
    let offset = gpu::push_uniform(&rt, &u);
    let resources = [
        Resource::Uniform,
        Resource::View(&light.view),
        Resource::View(&out.view),
        Resource::LinearSampler,
    ];
    let group = rt.bind_group(&kernel, &resources[..kernel.bindings.len()]);
    gpu::dispatch(
        target.compute_pass(),
        &kernel,
        &group,
        &[offset],
        roi.size(),
    );
    Ok(out)
}

/// What is read around a pixel's iris: texels of the smallest picture it is summed in.
pub(super) fn padding(v: Params<'_>, mapped: bool) -> i32 {
    let iris = Iris::new(v, v.p.scale);
    if mapped {
        return (0.25 * iris.reach().max_element()) as i32 + 8;
    }
    match iris.halvings() {
        0 => 2,
        halvings => 3 << halvings.min(20),
    }
}

/// The grid a step works on, and the layer in it.
struct Place {
    grid: f64,
    layer: IRect,
}
impl Place {
    fn new(v: Params<'_>, input: &GpuImage) -> Self {
        let grid = image_grid::grid_scale(v.p, input);
        let layer = if v.p.layer_bounds.is_empty() {
            image_grid::pixel_rect(input.rect, 1. / grid)
        } else {
            image_grid::layer_rect(v.p)
        };
        Self { grid, layer }
    }
}

/// The whole effect.
pub(super) fn lens(
    target: &mut dyn EffectTarget,
    v: Params<'_>,
    input: &GpuImage,
    map: Option<&GpuImage>,
    roi: IRect,
) -> Result<GpuImage, RenderError> {
    let radius = v.f(1) * v.p.scale;
    if roi.is_empty() || radius <= 0. {
        return Ok(input.clone());
    }
    let shader = shader!("lens");
    let grid = image_grid::grid_scale(v.p, input);
    let source = image_grid::pixel_rect(input.rect, 1. / grid);
    let light = shader.dispatch(target, v, source, input, [], [0, 0])?;
    let mut iris = Iris::new(v, v.p.scale);
    if let Some(map) = map {
        let away = shader.dispatch(target, v, source, input, [Some(map)], [1, 0])?;
        return map::render(target, v, &light, &away, &iris, roi);
    }
    let halvings = iris.halvings();
    if halvings == 0 {
        return spread(target, v, &light, &iris, roi, v.p.store() as u32);
    }
    let (mut light, mut out, mut scale) = (light, roi, v.p.scale);
    for _ in 0..halvings {
        light = image_grid::half_level(target, &light, IRect::EMPTY, grid, v.b(21))?;
        out = aperture::half_rect(out).inflate(1);
        iris = iris.halved();
        scale *= 0.5;
    }
    let small = EffectParams { scale, ..*v.p };
    let stage = Params::new(v.def, &small);
    let spread = spread(target, stage, &light, &iris, out, v.p.step() as u32)?;
    shader.dispatch_last(target, v, roi, input, [Some(&spread)], [2, 0])
}

/// With a blur map: `iris_map.wgsl`.
mod map {
    use super::*;

    const LEVEL_AT: usize = 176;
    const LEVELS: usize = 12;
    const AREAS: usize = LEVEL_AT + LEVELS * 32;
    /// The parts of the iris' height the areas are of.
    const PARTS: usize = 128;
    const BYTES: u32 = (AREAS + (PARTS + 2) * 16) as u32;
    /// So many texels up and down are enough of an iris.
    const ROWS: f64 = 16.;

    fn kernel(
        rt: &Runtime,
        format: wgpu::TextureFormat,
        entry: &'static str,
    ) -> Result<Arc<Kernel>, RenderError> {
        let key = KernelKey {
            owner: "bae.effects.iris-map".into(),
            entry: entry.into(),
            variant: gpu::format_key(format),
        };
        rt.kernel(&key, || {
            let mut bindings = vec![(0, Binding::Uniform(BYTES)), (1, Binding::Texture)];
            if entry != "add_up" {
                bindings.extend([(2, Binding::Texture), (3, Binding::Storage(format))]);
            }
            bindings.push((4, Binding::ReadWriteBuffer));
            if entry == "resolve" {
                bindings.push((5, Binding::Texture));
            }
            Ok(KernelSource {
                label: "bae.effects.iris-map",
                wgsl: [
                    image_grid::CHANNEL_MATH,
                    common::STORED,
                    crate::wgsl!("../../../shaders/image_grid.wgsl"),
                    crate::wgsl!("iris_map.wgsl"),
                ]
                .concat()
                .replace("WORKING_FORMAT", blur::format_name(format)?),
                entry,
                bindings,
                workgroup: if entry == "add_up" {
                    [64, 1, 1]
                } else {
                    [8, 8, 1]
                },
            })
        })
    }

    pub fn prewarm(rt: &Runtime, format: wgpu::TextureFormat) -> Result<(), RenderError> {
        for entry in ["add_up", "spread", "resolve"] {
            kernel(rt, format, entry)?;
        }
        Ok(())
    }

    /// The areas of a shape `high` up and down from the middle, from its top to each part
    /// of it: between the middle and its left side, and its right one.
    fn areas(shape: &[DVec2], high: f64) -> Vec<[f64; 2]> {
        let mut all = vec![[0.; 2]; PARTS + 2];
        let part = 2. * high / PARTS as f64;
        for (a, b) in edges(shape) {
            let (side, low, up) = if b.y < a.y { (0, b, a) } else { (1, a, b) };
            if up.y - low.y <= 0. {
                continue;
            }
            for (i, area) in all[1..=PARTS].iter_mut().enumerate() {
                let y = part * i as f64 - high;
                let [y0, y1] = [low.y.max(y), up.y.min(y + part)];
                if y1 > y0 {
                    let along = (0.5 * (y0 + y1) - low.y) / (up.y - low.y);
                    area[side] += (y1 - y0) * (low.x + (up.x - low.x) * along);
                }
            }
        }
        for i in 1..all.len() {
            for side in 0..2 {
                all[i][side] += all[i - 1][side];
            }
        }
        all
    }

    /// What all the steps are told: `share` of the render's size, about `image`.
    fn told(
        v: Params<'_>,
        iris: &Iris,
        share: f64,
        image: &GpuImage,
        away: &GpuImage,
        roi: IRect,
    ) -> (UniformWriter, f64) {
        let place = Place::new(v, image);
        let mut u = UniformWriter::with_size(BYTES as usize);
        image_grid::image_coords(&mut u, 0, image, place.grid);
        image_grid::image_coords(&mut u, 32, away, place.grid);
        let highs = [0, 1].map(|i| iris.shapes[i].iter().fold(0f64, |h, p| h.max(p.y.abs())));
        u.i32s(96, &image_grid::rect4(roi))
            .i32s(112, &image_grid::rect4(place.layer))
            .u32(132, u32::from(v.b(21)))
            .u32(136, u32::from(v.b(22)))
            .f32(144, (highs[0] * share) as f32)
            .f32(148, (iris.weights[0] / (share * share)) as f32)
            .f32(152, (highs[1] * share) as f32)
            .f32(156, (iris.weights[1] / (share * share)) as f32)
            .f32(160, ROWS as f32);
        let [outer, inner] = [0, 1].map(|i| areas(&iris.shapes[i], highs[i].max(1e-9)));
        for (i, (outer, inner)) in outer.iter().zip(&inner).enumerate() {
            let area = [outer[0], outer[1], inner[0], inner[1]].map(|a| (a * share * share) as f32);
            u.f32s(AREAS + i * 16, &area);
        }
        (u, highs[0] * share)
    }

    fn sums_of(image: &GpuImage) -> u64 {
        let [w, h] = image.texel_size();
        (u64::from(w) + 1) * u64::from(h)
    }

    /// The pictures whose rows are summed, one after the other: how many sums there are.
    fn with_levels(u: &mut UniformWriter, levels: &[GpuImage], grid: f64) -> u64 {
        let mut base = 0;
        for (i, level) in levels.iter().enumerate() {
            let at = LEVEL_AT + i * 32;
            image_grid::image_coords(u, at, level, grid);
            u.u32(at + 12, base as u32);
            base += sums_of(level);
        }
        u.u32(140, levels.len() as u32);
        base
    }

    /// `away`: how much of the iris every pixel has.
    pub fn render(
        target: &mut dyn EffectTarget,
        v: Params<'_>,
        light: &GpuImage,
        away: &GpuImage,
        iris: &Iris,
        roi: IRect,
    ) -> Result<GpuImage, RenderError> {
        let rt = gpu::runtime(target.gpu());
        let format = target.format();
        let grid = image_grid::grid_scale(v.p, light);
        let small = EffectParams {
            scale: v.p.scale * 0.5,
            ..*v.p
        };
        let half = Params::new(v.def, &small);
        let half_away = image_grid::half_level(target, away, IRect::EMPTY, grid, true)?;
        let mut levels = vec![image_grid::half_level(
            target,
            light,
            IRect::EMPTY,
            grid,
            v.b(21),
        )?];
        let out = aperture::half_rect(roi).inflate(1);
        let (mut u, high) = told(half, iris, 0.5, &levels[0], &half_away, out);
        let mut left = high / ROWS;
        while left > 1. && levels.len() < LEVELS {
            let last = levels.last().expect("the first is there");
            levels.push(image_grid::half_level(
                target,
                last,
                IRect::EMPTY,
                grid,
                v.b(21),
            )?);
            left *= 0.5;
        }
        // (A picture whose sums do not fit begins at the next size.)
        let most = rt.device.limits().max_storage_buffer_binding_size / 16;
        while levels.len() > 1 && levels.iter().map(sums_of).sum::<u64>() > most {
            levels.remove(0);
        }
        let whole = 2. * grid;
        let base = with_levels(&mut u, &levels, whole);
        let sums = rt.scratch("bae.effects.iris", base * 16);
        let add_up = kernel(&rt, format, "add_up")?;
        for (i, level) in levels.iter().enumerate() {
            image_grid::image_coords(&mut u, 0, level, whole);
            u.u32(164, i as u32);
            let offset = gpu::push_uniform(&rt, &u);
            let resources = [
                Resource::Uniform,
                Resource::View(&level.view),
                Resource::Buffer(&sums),
            ];
            let group = rt.bind_group(&add_up, &resources);
            let size = [64, level.texel_size()[1]];
            gpu::dispatch(target.compute_pass(), &add_up, &group, &[offset], size);
        }
        let spread = kernel(&rt, format, "spread")?;
        let halves = target.allocate(image_grid::pixel_rect(out, whole), whole)?;
        u.u32(128, v.p.step() as u32);
        let offset = gpu::push_uniform(&rt, &u);
        let resources = [
            Resource::Uniform,
            Resource::View(&levels[0].view),
            Resource::View(&half_away.view),
            Resource::View(&halves.view),
            Resource::Buffer(&sums),
        ];
        let group = rt.bind_group(&spread, &resources);
        gpu::dispatch(
            target.compute_pass(),
            &spread,
            &group,
            &[offset],
            out.size(),
        );

        let resolve = kernel(&rt, format, "resolve")?;
        let image = target.allocate(image_grid::pixel_rect(roi, grid), grid)?;
        let (mut u, _) = told(v, iris, 1., light, away, roi);
        image_grid::image_coords(&mut u, 64, &halves, grid);
        with_levels(&mut u, &levels, grid);
        u.u32(128, v.p.store() as u32);
        let offset = gpu::push_uniform(&rt, &u);
        let resources = [
            Resource::Uniform,
            Resource::View(&light.view),
            Resource::View(&away.view),
            Resource::View(&image.view),
            Resource::Buffer(&sums),
            Resource::View(&halves.view),
        ];
        let group = rt.bind_group(&resolve, &resources);
        gpu::dispatch(
            target.compute_pass(),
            &resolve,
            &group,
            &[offset],
            roi.size(),
        );
        Ok(image)
    }
}
