//! Layer masks (docs/spec/ae/compositing-3d-color.md AE-CMP-036..045): which
//! masks count, how they combine, where the result can be non-zero, and the
//! geometry the GPU rasterises.
//!
//! Masks act on the layer's source in layer space, before effects and the layer
//! transform (AE-CMP-007). The render graph plans one [`MaskNode`] per masked
//! layer; the executor runs, per mask (`gpu/mask.wgsl`):
//!
//! 1. **Coverage.** The flattened path is accumulated as exact signed area per
//!    texel: every edge adds, to each texel of its rows, the part of the texel to
//!    its right (additive blending into an RG16F buffer). R holds the path's
//!    winding number, G the coverage of the Mask Expansion outline: the texels
//!    within `|expansion|` of the path ([`Outline`]), so growing is the union
//!    with it (a morphological dilation: rounded outer corners, and the whole
//!    layer once the distance reaches everywhere) and shrinking removes it
//!    from the inside (an erosion: sharp inner corners, nothing left once the
//!    distance passes the shape's inner radius). The resolve applies the fill
//!    rule, on the mask's whole area: also what lies outside the layer, so that
//!    a feather softens the mask's edges only (AE-CMP-041).
//! 2. **Feather.** A separable bell ([`feather_sigma`]),
//!    separately in x and y. Large feathers are rasterised and blurred at a
//!    reduced resolution (the result is smooth, so a bilinear upsample is
//!    indistinguishable) – the cost does not grow with the feather.
//! 3. **Combine.** `m = inverted ? 1 − cov : cov`, times the mask opacity, merged
//!    top to bottom into an accumulator with fixed-function blending: Add
//!    `acc + m − acc·m`, Subtract `acc·(1 − m)`, Intersect `acc·m`, Lighten
//!    `max`, Darken `min`, Difference `|acc − m|` (AE-CMP-038). The
//!    accumulator starts at 1 when the first mask intersects or darkens, else
//!    0; a first one that subtracts adds what is outside it. A single mask skips
//!    the accumulator: the layer draw applies `a + b·cov` itself.
//!
//! The layer draw then multiplies its alpha by the result (`composite.wgsl`); for
//! layers with effects, a layer-space composite applies the mask before the first
//! effect.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};

use bae_model::{BezierPath, PrimPath};
use kurbo::{BezPath, PathEl, Point};
use parking_lot::Mutex;
use rustc_hash::FxHasher;

use crate::blend::MaskMode;
use crate::geom::{IRect, Rect};
use crate::input::RenderMask;

/// Mask Feather → the standard deviation of its bell, both in pixels of AE's
/// raster (AE-CMP-041). Measured in AE 26.2.1 at 1 to 120 pixels: a straight
/// edge is AE's to two levels or so. The bell is three boxes in a row
/// ([`bell`]); below 3 pixels their widths are whole pixels'.
pub fn feather_sigma(feather: f64) -> f64 {
    const FEW: [f64; 4] = [0.0, 0.764, 1.149, 1.641];
    let f = feather.max(0.0);
    if f < 3.0 {
        let i = f as usize;
        FEW[i] + (FEW[i + 1] - FEW[i]) * f.fract()
    } else {
        0.3694 * f + 0.533
    }
}

/// Three boxes of twice the standard deviation in a row, `t` such widths from
/// the middle (`bell` in `mask.wgsl`).
fn bell(t: f32) -> f32 {
    let t = t.abs();
    if t < 0.5 {
        0.75 - t * t
    } else {
        0.5 * (1.5 - t).max(0.0).powi(2)
    }
}

/// Fill rule for self-intersecting mask paths: what the path goes around twice
/// is outside (AE 26.2.1, a pentagram; AE-CMP-045).
pub const MASK_EVEN_ODD: bool = true;

/// Largest raster side in texels (the coverage buffers are scaled down beyond
/// it); leaves room for the atlas gutters within an 8192-texel page.
const MAX_TEXELS: f64 = 8000.0;

/// A path edge in raster texels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskEdge {
    /// Start.
    pub p0: [f32; 2],
    /// End.
    pub p1: [f32; 2],
    /// Winding contribution: 1, or `1 / FEATHER_STEPS` for a variable-width
    /// feather contour.
    pub weight: f32,
}

/// Nested contours between the inner and outer variable-width feather
/// boundaries (AE-CMP-043): each adds `1 / FEATHER_STEPS` of winding, so the
/// coverage ramps across the band; the blur smooths the steps.
pub const FEATHER_STEPS: usize = 16;

/// Pixels from one sample of a path to the next for the feather contours, and the fewest and the
/// most samples of a segment.
const FEATHER_SAMPLE: f64 = 6.0;
const FEATHER_SAMPLES: (f64, f64) = (4.0, 400.0);

/// A feather point as (path parameter, signed radius: outward positive).
fn signed(f: &bae_model::FeatherPoint) -> (f64, f64) {
    let r = f.radius.abs();
    (
        f64::from(f.segment) + f.t,
        if f.inner || f.radius < 0.0 { -r } else { r },
    )
}

/// Widest outward and inward variable-width feather radii (pixels).
fn feather_reach(m: &RenderMask) -> (f64, f64) {
    m.shape.feather.iter().fold((0.0, 0.0), |(o, i), f| {
        let r = signed(f).1;
        (o.max(r), i.max(-r))
    })
}

/// A feather point beside a closed path: how far along the path, its radius, its tension.
#[derive(Clone, Copy)]
struct Reach {
    at: f64,
    radius: f64,
    tension: f64,
}

/// The feather's radius along a closed path. From one feather point to the next it goes along a
/// cubic whose handles are half as long as the way between them, shorter by the tension, and
/// point where the points on both sides of theirs lie (AE 26.2.1, from its pictures of 2 to 4
/// points on a straight side; to 1 px at 200).
struct Radii {
    /// How far along the path the points are, in order.
    points: Vec<f64>,
    /// Up to each of them, and on from the last.
    between: Vec<Between>,
    /// Where there are not two of them.
    alone: f64,
}

/// From one feather point to the next: where that begins, how far along the control points of
/// the cubic are, the last the whole way, and the radius at them.
struct Between {
    from: f64,
    along: [f64; 4],
    radius: [f64; 4],
}

fn cubic(t: f64, p: [f64; 4]) -> f64 {
    let c = 1.0 - t;
    c * c * c * p[0] + 3.0 * c * t * (c * p[1] + t * p[2]) + t * t * t * p[3]
}

impl Radii {
    /// Of feather points in order, on a path as long as `around`.
    fn new(points: &[Reach], around: f64) -> Self {
        let n = points.len();
        // (Before the first and after the last it goes on around the path.)
        let point = |i: isize| {
            let p = points[i.rem_euclid(n as isize) as usize];
            (p.at + around * i.div_euclid(n as isize) as f64, p.radius)
        };
        let slope = |i: isize| {
            let ((a, ra), (b, rb)) = (point(i - 1), point(i + 1));
            (rb - ra) / (b - a).max(1e-9)
        };
        let up_to = |next: isize| {
            let ((s0, r0), (s1, r1)) = (point(next - 1), point(next));
            let way = s1 - s0;
            let handle = |i: isize| {
                let tension = points[i.rem_euclid(n as isize) as usize].tension;
                0.5 * way * (1.0 - tension.clamp(0.0, 1.0))
            };
            let (h0, h1) = (handle(next - 1), handle(next));
            Between {
                from: s0,
                along: [0.0, h0, way - h1, way],
                radius: [r0, r0 + slope(next - 1) * h0, r1 - slope(next) * h1, r1],
            }
        };
        let last = if n < 2 { -1 } else { n as isize };
        Self {
            points: points.iter().map(|p| p.at).collect(),
            between: (0..=last).map(up_to).collect(),
            alone: points.first().map_or(0.0, |p| p.radius),
        }
    }

    /// The radius a length along the path.
    fn at(&self, at: f64) -> f64 {
        let next = self.points.partition_point(|p| *p <= at);
        let Some(Between {
            from,
            along,
            radius,
        }) = self.between.get(next)
        else {
            return self.alone;
        };
        let (at, way) = (at - from, along[3]);
        if way < 1e-9 {
            return radius[3];
        }
        // (Along the path it only goes forward: by its slope, halved where that leads out.)
        let (mut low, mut high, mut t) = (0.0, 1.0, at / way);
        for _ in 0..24 {
            let off = cubic(t, *along) - at;
            if off.abs() < 1e-9 * way {
                break;
            }
            if off < 0.0 {
                low = t;
            } else {
                high = t;
            }
            let c = 1.0 - t;
            let slope =
                c * c * along[1] + 2.0 * c * t * (along[2] - along[1]) + t * t * (way - along[2]);
            let by = t - off / (3.0 * slope);
            t = if slope > 0.0 && by > low && by < high {
                by
            } else {
                0.5 * (low + high)
            };
        }
        cubic(t, *radius).max(0.0)
    }
}

/// A point of a closed path.
#[derive(Clone, Copy)]
struct Sample {
    at: [f64; 2],
    /// Outward, of length 1.
    normal: [f64; 2],
    /// Where the path goes on to, of length 1.
    along: [f64; 2],
    /// Path parameter: segment index + t.
    u: f64,
    /// How far along the path, from the first vertex on.
    way: f64,
}

/// Samples of a closed path, at a corner one for each of its sides; empty for an open or
/// degenerate path.
fn path_samples(path: &BezierPath) -> Vec<Sample> {
    let n = path.vertices.len();
    if !path.closed || n < 2 {
        return Vec::new();
    }
    let tangent = |list: &[[f64; 2]], i: usize| list.get(i).copied().unwrap_or([0.0, 0.0]);
    let mut samples: Vec<Sample> = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        let p0 = path.vertices[i];
        let o = tangent(&path.out_tangents, i);
        let t = tangent(&path.in_tangents, j);
        let p3 = path.vertices[j];
        let p1 = [p0[0] + o[0], p0[1] + o[1]];
        let p2 = [p3[0] + t[0], p3[1] + t[1]];
        let far = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        let long = far(p0, p1) + far(p1, p2) + far(p2, p3);
        let (fewest, most) = FEATHER_SAMPLES;
        let steps = (long / FEATHER_SAMPLE).clamp(fewest, most).ceil() as usize;
        for k in 0..=steps {
            // (Evenly along a straight one.)
            let s = match (path.is_straight(i), k as f64 / steps as f64) {
                (true, part) => path.t_at_part(i as u32, part),
                (false, t) => t,
            };
            let c = 1.0 - s;
            let at = |d: usize| {
                c * c * c * p0[d]
                    + 3.0 * c * c * s * p1[d]
                    + 3.0 * c * s * s * p2[d]
                    + s * s * s * p3[d]
            };
            let der = |d: usize| {
                3.0 * c * c * (p1[d] - p0[d])
                    + 6.0 * c * s * (p2[d] - p1[d])
                    + 3.0 * s * s * (p3[d] - p2[d])
            };
            // (At an end whose handle has no length the curve heads for the other handle.)
            let ways = [
                [der(0), der(1)],
                if s < 0.5 {
                    [p2[0] - p0[0], p2[1] - p0[1]]
                } else {
                    [p3[0] - p1[0], p3[1] - p1[1]]
                },
                [p3[0] - p0[0], p3[1] - p0[1]],
            ];
            let ahead = ways.into_iter().find(|v| v[0].hypot(v[1]) > 1e-9);
            let ahead = ahead.unwrap_or([1.0, 0.0]);
            let len = ahead[0].hypot(ahead[1]);
            let at = [at(0), at(1)];
            let way = samples.last().map_or(0.0, |s| s.way + far(s.at, at));
            samples.push(Sample {
                at,
                normal: [0.0; 2],
                along: [ahead[0] / len, ahead[1] / len],
                u: i as f64 + s,
                way,
            });
        }
    }
    // Outward normals: the right-hand normal of a positively oriented path.
    let area: f64 = (0..samples.len())
        .map(|i| {
            let (a, b) = (samples[i].at, samples[(i + 1) % samples.len()].at);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let side = if area >= 0.0 { 1.0 } else { -1.0 };
    for s in &mut samples {
        s.normal = [side * s.along[1], -side * s.along[0]];
    }
    samples
}

/// How far one can go from a point of a path, on one side of it, and still have it as the nearest
/// of the whole path; which sample of the path is in the way there; and from where to where that
/// one is nearer for sure ([`nearer`]).
#[derive(Clone, Copy)]
struct Room {
    far: f64,
    who: Option<u32>,
    taken: [f64; 2],
}

/// So near something has to be to a point `off` from the path to be nearer than where that point
/// comes from: by more than how far the way from one sample to the next is off the path.
fn nearer(off: f64) -> f64 {
    off.abs() * NEARER.0 - NEARER.1
}

const NEARER: (f64, f64) = (0.99, 0.05);

/// A point of a path from where its outlines are drawn, and to where.
struct Foot {
    at: [f64; 2],
    normal: [f64; 2],
    /// Outward and inward.
    room: [Room; 2],
}

/// A closed path ready for its outlines: all that is the same for each of them.
struct Beside {
    /// One for each sample.
    feet: Vec<Foot>,
    /// How far the outermost and the innermost outline are from each of them.
    ends: Vec<[f64; 2]>,
    /// Around a corner: after which sample, on which side (outward positive), what is between
    /// the sides.
    corners: Vec<(usize, f64, Vec<Foot>)>,
    near: Nearby,
    /// From so much room on, how the path goes from sample to sample does not matter.
    calm: f64,
}

impl Beside {
    /// `ends`: how far outward and inward the outlines go from a sample.
    fn new(samples: &[Sample], ends: impl Fn(&Sample) -> [f64; 2]) -> Self {
        let near = Nearby::new(samples);
        let calm = 3.6 * near.longest;
        let before = std::cell::Cell::new([None; 2]);
        let foot = |at: [f64; 2], normal: [f64; 2], [out, into]: [f64; 2]| {
            let room = |far: f64, normal: [f64; 2], before| match far > 0.0 {
                true => near.room(at, normal, far.max(calm), before),
                false => Room {
                    far: calm,
                    who: None,
                    taken: [f64::MAX, 0.0],
                },
            };
            let [ahead, behind] = before.get();
            let back = [-normal[0], -normal[1]];
            let room = [room(out, normal, ahead), room(into, back, behind)];
            before.set(room.map(|r| r.who));
            Foot { at, normal, room }
        };
        let ends: Vec<[f64; 2]> = samples.iter().map(ends).collect();
        let mut corners = Vec::new();
        for (i, a) in samples.iter().enumerate() {
            let b = &samples[(i + 1) % samples.len()];
            if (a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]) > 1e-9 {
                continue;
            }
            let turn = (a.normal[0] * b.normal[1] - a.normal[1] * b.normal[0])
                .atan2(a.normal[0] * b.normal[0] + a.normal[1] * b.normal[1]);
            let side: f64 = (0..2)
                .map(|d| (b.normal[d] - a.normal[d]) * (a.along[d] + b.along[d]))
                .sum();
            let steps = (turn.abs() / 0.2).ceil() as usize;
            let between = (1..steps).map(|k| {
                let (sin, cos) = (turn * k as f64 / steps as f64).sin_cos();
                let n = a.normal;
                let normal = [n[0] * cos - n[1] * sin, n[0] * sin + n[1] * cos];
                foot(a.at, normal, ends[i])
            });
            corners.push((i, side, between.collect()));
        }
        let feet = samples.iter().zip(&ends);
        Self {
            feet: feet.map(|(s, e)| foot(s.at, s.normal, *e)).collect(),
            ends,
            corners,
            near,
            calm,
        }
    }

    /// The point `off` from a foot, and whether that is the nearest of the path to it. `closer`:
    /// the segment that was closer to the point before, mostly it is to this one, too.
    fn point(&self, foot: &Foot, off: f64, closer: &mut usize) -> (Point, bool) {
        let q = [
            foot.at[0] + foot.normal[0] * off,
            foot.at[1] + foot.normal[1] * off,
        ];
        let room = foot.room[usize::from(off < 0.0)];
        let (far, least) = (off.abs(), nearer(off));
        let good = if room.far >= self.calm && far <= room.far {
            true
        } else if far > room.taken[0] && far < room.taken[1] || self.near.is_near(*closer, q, least)
        {
            false
        } else {
            let found = self.near.within(q, least);
            *closer = found.unwrap_or(*closer);
            found.is_none()
        };
        (Point::new(q[0], q[1]), good)
    }
}

/// The outlines beside a closed path that are `off` (outward positive) from the nearest point
/// of it, each `off` taken at that point: `f` of the way from the innermost to the outermost.
/// Around the outside of a corner they are round; where two sides of the path come together
/// inside, each ends where it meets the other.
fn outlines_beside(path: &Beside, f: f64) -> Vec<Vec<Point>> {
    let most = path.feet.len() + path.corners.iter().map(|c| c.2.len()).sum::<usize>();
    let mut points: Vec<Point> = Vec::with_capacity(most);
    // The parts that stay, from the first point of each to the last.
    let mut parts: Vec<(usize, usize)> = Vec::new();
    let mut closer = 0;
    let mut add = |foot: &Foot, off: f64| {
        let i = points.len();
        let (point, good) = path.point(foot, off, &mut closer);
        points.push(point);
        match parts.last_mut() {
            Some(last) if good && last.1 + 1 == i => last.1 = i,
            _ if good => parts.push((i, i)),
            _ => {}
        }
    };
    let mut corners = path.corners.iter().peekable();
    for (i, (foot, [out, into])) in path.feet.iter().zip(&path.ends).enumerate() {
        let off = -into + f * (into + out);
        add(foot, off);
        if let Some((_, side, between)) = corners.next_if(|c| c.0 == i)
            && side * off > 0.0
        {
            for foot in between {
                add(foot, off);
            }
        }
    }
    let n = points.len();
    match parts.first().copied() {
        Some((0, last)) if last + 1 == n => return vec![points],
        // (The one from the first point on is the last, or the end of it.)
        Some((0, last)) => {
            parts.remove(0);
            match parts.last_mut() {
                Some(end) if end.1 + 1 == n => end.1 = n + last,
                _ => parts.push((n, n + last)),
            }
        }
        _ => {}
    }
    let at = |i: usize| points[i % n];
    // Each goes on in the one it runs into, mostly the next.
    let runs_into = |k: usize| {
        let end = parts[k].1;
        let next = (k + 1) % parts.len();
        let others = (0..parts.len()).filter(|&m| m != next);
        let met = std::iter::once(next).chain(others).find_map(|m| {
            let start = parts[m].0 + n;
            crossing(at(end), at(end + 1), at(start - 1), at(start)).map(|p| (m, Some(p)))
        });
        met.unwrap_or((next, None))
    };
    let mut seen = vec![false; parts.len()];
    let mut outlines = Vec::new();
    for from in 0..parts.len() {
        let mut outline = Vec::new();
        let mut k = from;
        while !std::mem::replace(&mut seen[k], true) {
            let (start, end) = (parts[k].0, parts[k].1 + 1);
            outline.extend_from_slice(&points[start.min(n)..end.min(n)]);
            outline.extend_from_slice(&points[start.max(n) - n..end.max(n) - n]);
            let (next, corner) = runs_into(k);
            outline.extend(corner);
            k = next;
        }
        if outline.len() > 2 {
            outlines.push(outline);
        }
    }
    outlines
}

/// Where the line from `a` to `b` crosses the one from `c` to `d`.
fn crossing(a: Point, b: Point, c: Point, d: Point) -> Option<Point> {
    let (r, s) = (b - a, d - c);
    let den = r.cross(s);
    if den.abs() < 1e-12 {
        return None;
    }
    let (t, u) = ((c - a).cross(s) / den, (c - a).cross(r) / den);
    let on = |x: f64| (-1e-6..=1.0 + 1e-6).contains(&x);
    (on(t) && on(u)).then(|| a + r * t)
}

/// The segments of a path in boxes: [`Self::EACH`] after one another in each, and as many of
/// those in each of the large ones.
struct Nearby {
    /// Where each segment begins; the last is the first again.
    at: Vec<[f64; 2]>,
    boxes: Vec<[f64; 4]>,
    large: Vec<[f64; 4]>,
    /// The length of the longest segment.
    longest: f64,
}

impl Nearby {
    const EACH: usize = 16;

    fn new(samples: &[Sample]) -> Self {
        let mut at: Vec<[f64; 2]> = samples.iter().map(|s| s.at).collect();
        at.extend(at.first().copied());
        let last = at.len().saturating_sub(1);
        let around = |b: [f64; 4], p: &[f64; 4]| {
            let ([a, b, c, d], [e, f, g, h]) = (b, *p);
            [a.min(e), b.min(f), c.max(g), d.max(h)]
        };
        let nothing = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let boxes: Vec<[f64; 4]> = (0..last)
            .step_by(Self::EACH)
            .map(|i| {
                let there = at[i..=(i + Self::EACH).min(last)].iter();
                there.fold(nothing, |b, p| around(b, &[p[0], p[1], p[0], p[1]]))
            })
            .collect();
        let large = boxes.chunks(Self::EACH);
        let large = large.map(|c| c.iter().fold(nothing, around)).collect();
        let long = |w: &[[f64; 2]]| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        Self {
            longest: at.windows(2).map(long).fold(0.0, f64::max),
            at,
            boxes,
            large,
        }
    }

    /// The numbers of what is in the box `i`, of `all` things.
    fn inside(i: usize, all: usize) -> std::ops::Range<usize> {
        i * Self::EACH..((i + 1) * Self::EACH).min(all)
    }

    /// Whether the box `b` is closer to `p` than `distance`.
    fn reaches(b: &[f64; 4], p: [f64; 2], distance: f64) -> bool {
        let x = (b[0] - p[0]).max(p[0] - b[2]).max(0.0);
        let y = (b[1] - p[1]).max(p[1] - b[3]).max(0.0);
        x * x + y * y < distance * distance
    }

    /// Whether segment `i` is closer to `p` than `distance`.
    fn is_near(&self, i: usize, p: [f64; 2], distance: f64) -> bool {
        let (a, b) = (self.at[i], self.at[i + 1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = dx * dx + dy * dy;
        let (x, y) = (p[0] - a[0], p[1] - a[1]);
        let t = match long > 0.0 {
            true => ((x * dx + y * dy) / long).clamp(0.0, 1.0),
            false => 0.0,
        };
        let (x, y) = (x - t * dx, y - t * dy);
        distance > 0.0 && x * x + y * y < distance * distance
    }

    /// A segment that is closer to `p` than `distance`.
    fn within(&self, p: [f64; 2], distance: f64) -> Option<usize> {
        if distance <= 0.0 {
            return None;
        }
        let large = self.large.iter().enumerate();
        large
            .filter(|(_, b)| Self::reaches(b, p, distance))
            .flat_map(|(i, _)| Self::inside(i, self.boxes.len()))
            .filter(|&i| Self::reaches(&self.boxes[i], p, distance))
            .flat_map(|i| Self::inside(i, self.at.len() - 1))
            .find(|&i| self.is_near(i, p, distance))
    }

    /// How large a circle on the side `normal` of the point `p` of the path can be that touches
    /// it there, with none of the path's samples in it: `most`, or less. `before`: which sample
    /// was in the way of the point before.
    fn room(&self, p: [f64; 2], normal: [f64; 2], most: f64, before: Option<u32>) -> Room {
        let mut room = Room {
            far: most,
            who: None,
            taken: [f64::MAX, 0.0],
        };
        let ask = |room: &mut Room, i: usize| {
            let v = [self.at[i][0] - p[0], self.at[i][1] - p[1]];
            let ahead = 2.0 * (v[0] * normal[0] + v[1] * normal[1]);
            let long = v[0] * v[0] + v[1] * v[1];
            if long < ahead * room.far {
                room.far = long / ahead;
                room.who = Some(i as u32);
            }
        };
        // (The smaller the circle, the fewer boxes are to be opened.)
        if let Some(i) = before {
            ask(&mut room, i as usize);
        }
        let middle = |far: f64| [p[0] + normal[0] * far, p[1] + normal[1] * far];
        for (i, large) in self.large.iter().enumerate() {
            if !Self::reaches(large, middle(room.far), room.far) {
                continue;
            }
            for i in Self::inside(i, self.boxes.len()) {
                if !Self::reaches(&self.boxes[i], middle(room.far), room.far) {
                    continue;
                }
                for i in Self::inside(i, self.at.len() - 1) {
                    ask(&mut room, i);
                }
            }
        }
        // Its distance from the point `d` out is below `nearer(d)` between the zeros of
        // (1 − a²) d² − (2 v·n − 2ab) d + v² − b².
        if let Some(i) = room.who {
            let v = [self.at[i as usize][0] - p[0], self.at[i as usize][1] - p[1]];
            let (a, b) = NEARER;
            let square = 1.0 - a * a;
            let ahead = 2.0 * (v[0] * normal[0] + v[1] * normal[1] - a * b);
            let rest = v[0] * v[0] + v[1] * v[1] - b * b;
            let root = (ahead * ahead - 4.0 * square * rest).max(0.0).sqrt();
            if root > 0.0 && ahead > 0.0 && rest > 0.0 {
                let near = 2.0 * rest / (ahead + root);
                let far = (ahead + root) / (2.0 * square);
                room.taken = [near.max(2.0 * b) * (1.0 + 1e-9), far * (1.0 - 1e-9)];
            }
        }
        room
    }
}

/// The sample of a closed path at parameter `u` (segment index + t), between its two
/// neighbours.
fn sample_at(samples: &[Sample], u: f64) -> Option<Sample> {
    let u = u.rem_euclid(samples.last()?.u.max(1.0));
    let k = samples.partition_point(|s| s.u < u);
    let (a, b) = (samples.get(k.saturating_sub(1))?, samples.get(k)?);
    let f = if b.u > a.u {
        (u - a.u) / (b.u - a.u)
    } else {
        1.0
    };
    let mix = |a: f64, b: f64| a + (b - a) * f;
    let near = if f < 0.5 { a } else { b };
    Some(Sample {
        at: [mix(a.at[0], b.at[0]), mix(a.at[1], b.at[1])],
        way: mix(a.way, b.way),
        u,
        ..*near
    })
}

/// Point and outward unit normal of a closed path at parameter `u` (segment index + t).
pub fn path_frame(path: &BezierPath, u: f64) -> Option<([f64; 2], [f64; 2])> {
    sample_at(&path_samples(path), u).map(|s| (s.at, s.normal))
}

/// Outlines of a closed path between its inner (`f` = 0) and outer (`f` = 1)
/// variable-width feather boundaries (its `feather` points), for one fraction after
/// the other, layer pixels. One can be in several parts, or nowhere.
pub fn feather_offsets(path: &BezierPath, fractions: &[f64]) -> Vec<Vec<Point>> {
    let samples = path_samples(path);
    if samples.is_empty() || path.feather.is_empty() {
        return Vec::new();
    }
    let around = samples.last().map_or(0.0, |s| s.way);
    let (mut outer, mut inner) = (Vec::new(), Vec::new());
    for f in &path.feather {
        let (u, r) = signed(f);
        let Some(s) = sample_at(&samples, u) else {
            continue;
        };
        let point = Reach {
            at: s.way,
            radius: r.abs(),
            tension: f.tension,
        };
        if r > 0.0 {
            outer.push(point);
        } else if r < 0.0 {
            inner.push(point);
        }
    }
    outer.sort_by(|a, b| a.at.total_cmp(&b.at));
    inner.sort_by(|a, b| a.at.total_cmp(&b.at));
    let [outer, inner] = [&outer, &inner].map(|points| Radii::new(points, around));
    let beside = Beside::new(&samples, |s| [&outer, &inner].map(|radii| radii.at(s.way)));
    let outlines = fractions.iter().flat_map(|f| outlines_beside(&beside, *f));
    outlines.collect()
}

/// The feather contours of a closed mask path, in layer pixels. Coverage
/// across the band is the share of contours around a point: evenly spaced
/// contours give Feather Falloff Linear's straight ramp; Smooth (AE's default)
/// spaces them by the inverse of smoothstep, so the ramp is `3t² − 2t³` (both
/// measured in AE 26.2.1 across a 30 px feather point, 2026-12-02).
pub fn feather_contours(m: &RenderMask) -> Vec<Vec<Point>> {
    feather_contours_of(m, &m.shape)
}

/// The paths a mask's coverage averages: its motion-blur samples, or its path.
fn shapes(m: &RenderMask) -> Vec<&BezierPath> {
    if m.motion.is_empty() {
        vec![&m.shape]
    } else {
        m.motion.iter().collect()
    }
}

/// [`feather_contours`] of one of the mask's paths (a motion-blur sample).
fn feather_contours_of(m: &RenderMask, shape: &BezierPath) -> Vec<Vec<Point>> {
    let fractions: Vec<f64> = (1..=FEATHER_STEPS)
        .map(|k| {
            let y = (k as f64 - 0.5) / FEATHER_STEPS as f64;
            if m.linear_falloff {
                y
            } else {
                // t with 3t² − 2t³ = y.
                0.5 - ((1.0 - 2.0 * y).asin() / 3.0).sin()
            }
        })
        .collect();
    feather_offsets(shape, &fractions)
}

/// How a mask's expansion outline modifies its coverage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Expansion {
    /// No expansion.
    None,
    /// Union with the outline (expansion > 0).
    Grow,
    /// Minus the outline (expansion < 0).
    Shrink,
}

/// Mask Expansion's outline: the raster's texels within `distance` of the
/// path, as tiles. A tile wholly within the distance is covered; a tile on
/// its boundary lists the path segments that can be nearest to its texels,
/// and the GPU takes the distance to them per texel, anti-aliased over one
/// texel. Tiles wholly beyond the distance are left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outline {
    /// The Mask Expansion in layer pixels.
    pub distance: f32,
    /// The tiles within reach of the distance.
    pub tiles: Vec<OutlineTile>,
    /// Path segments `[x0, y0, x1, y1]` in layer pixels from the raster's
    /// origin: the boundary tiles' lists one after the other.
    pub segments: Vec<[f32; 4]>,
}

/// One tile of an [`Outline`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OutlineTile {
    /// Its texels `x0, y0, x1, y1` in the raster.
    pub texels: [u32; 4],
    /// First of its segments and how many (none: wholly within the distance).
    pub segments: [u32; 2],
}

/// Largest side (texels) of an outline tile on the boundary.
const OUTLINE_TILE: u32 = 16;

/// Distance from `p` to the segment `s` (`[x0, y0, x1, y1]`).
fn point_segment(p: [f64; 2], s: &[f64; 4]) -> f64 {
    let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p[0] - s[0]) * dx + (p[1] - s[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - s[0] - t * dx).hypot(p[1] - s[1] - t * dy)
}

/// Distance from `p` to the rectangle `r` (`[x0, y0, x1, y1]`).
fn point_rect(p: [f64; 2], r: &[f64; 4]) -> f64 {
    let dx = (r[0] - p[0]).max(p[0] - r[2]).max(0.0);
    let dy = (r[1] - p[1]).max(p[1] - r[3]).max(0.0);
    dx.hypot(dy)
}

fn corners(r: &[f64; 4]) -> [[f64; 2]; 4] {
    [[r[0], r[1]], [r[2], r[1]], [r[0], r[3]], [r[2], r[3]]]
}

/// Nearest and farthest distance from the rectangle `r` to the segment `s`
/// (the farthest at a corner: the distance to a segment is convex).
fn rect_segment(r: &[f64; 4], s: &[f64; 4]) -> (f64, f64) {
    let to_corners = corners(r).map(|c| point_segment(c, s));
    let far = to_corners.iter().copied().fold(0.0, f64::max);
    // Liang–Barsky: does the segment touch the rectangle?
    let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let mut touches = true;
    for (p, q) in [
        (-dx, s[0] - r[0]),
        (dx, r[2] - s[0]),
        (-dy, s[1] - r[1]),
        (dy, r[3] - s[1]),
    ] {
        if p == 0.0 {
            touches &= q >= 0.0;
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    if touches && t0 <= t1 {
        return (0.0, far);
    }
    // Apart, two convex shapes are nearest at a vertex of one of them.
    let near = to_corners
        .into_iter()
        .chain([point_rect([s[0], s[1]], r), point_rect([s[2], s[3]], r)])
        .fold(f64::INFINITY, f64::min);
    (near, far)
}

/// The [`Outline`] of the path `segments` (layer pixels from the raster's
/// origin) at `distance` on a raster of `texels` at `pixel_scale`: a quadtree
/// over the texel centres, keeping per node only the segments that can be
/// nearest to one of them within reach of the distance.
fn outline(
    segments: &[[f64; 4]],
    distance: f64,
    pixel_scale: [f64; 2],
    texels: [u32; 2],
) -> Outline {
    let mut out = Outline {
        distance: distance as f32,
        ..Outline::default()
    };
    // Coverage ramps over one texel across the distance, and counts the cells
    // it touches (see `mask.wgsl`).
    let margin = (0.5 + 1.0 / 16.0) * pixel_scale[0].max(pixel_scale[1]);
    let (lo, hi) = (distance - margin, distance + margin);
    let mut stack: Vec<([u32; 4], Vec<u32>)> = Vec::new();
    if texels[0] > 0 && texels[1] > 0 && !segments.is_empty() {
        stack.push((
            [0, 0, texels[0], texels[1]],
            (0..segments.len() as u32).collect(),
        ));
    }
    while let Some((t, candidates)) = stack.pop() {
        // The texel centres' bounds, in layer pixels.
        let centres = [
            (f64::from(t[0]) + 0.5) * pixel_scale[0],
            (f64::from(t[1]) + 0.5) * pixel_scale[1],
            (f64::from(t[2]) - 0.5) * pixel_scale[0],
            (f64::from(t[3]) - 0.5) * pixel_scale[1],
        ];
        let reach: Vec<(f64, f64)> = candidates
            .iter()
            .map(|&i| rect_segment(&centres, &segments[i as usize]))
            .collect();
        let near = reach.iter().map(|r| r.0).fold(f64::INFINITY, f64::min);
        // Every centre has a segment at most this far.
        let far = reach.iter().map(|r| r.1).fold(f64::INFINITY, f64::min);
        if near >= hi {
            continue;
        }
        if far <= lo {
            out.tiles.push(OutlineTile {
                texels: t,
                segments: [0, 0],
            });
            continue;
        }
        // A segment farther than `far` from every centre is nobody's nearest.
        let keep: Vec<u32> = candidates
            .iter()
            .zip(&reach)
            .filter(|(_, r)| r.0 <= far.min(hi))
            .map(|(i, _)| *i)
            .collect();
        let (w, h) = (t[2] - t[0], t[3] - t[1]);
        if w <= OUTLINE_TILE && h <= OUTLINE_TILE {
            out.tiles.push(OutlineTile {
                texels: t,
                segments: [out.segments.len() as u32, keep.len() as u32],
            });
            out.segments
                .extend(keep.iter().map(|&i| segments[i as usize].map(|v| v as f32)));
            continue;
        }
        let xm = if w > OUTLINE_TILE { t[0] + w / 2 } else { t[2] };
        let ym = if h > OUTLINE_TILE { t[1] + h / 2 } else { t[3] };
        for (x0, x1) in [(t[0], xm), (xm, t[2])] {
            for (y0, y1) in [(t[1], ym), (ym, t[3])] {
                if x0 < x1 && y0 < y1 {
                    stack.push(([x0, y0, x1, y1], keep.clone()));
                }
            }
        }
    }
    out
}

/// One mask, rasterised and feathered on its own buffer.
#[derive(Clone, Debug)]
pub struct MaskRaster {
    /// Mode (how it merges into the masks above).
    pub mode: MaskMode,
    /// Mask value `m = value[0] + value[1] · coverage` (inversion and opacity).
    pub value: [f32; 2],
    /// Expansion outline usage.
    pub expansion: Expansion,
    /// The expansion outline (empty without expansion).
    pub outline: Outline,
    /// Edges in raster texels.
    pub edges: Vec<MaskEdge>,
    /// Right bound of all edges (texels, at most the raster width): the edge
    /// quads reach the texel containing it, beyond which windings cancel.
    pub xmax: f32,
    /// Raster region in layer pixels.
    pub rect: IRect,
    /// Layer pixels per raster texel along x and y (reduced separately for
    /// large feathers).
    pub pixel_scale: [f64; 2],
    /// Gaussian sigma in raster texels (x, y); 0 = no feather on that axis.
    pub sigma: [f32; 2],
    /// The texels drawn (x0, y0, x1, y1 of the raster's texels): all of them
    /// for a layer shown whole; for a layer the view cuts off, the part it
    /// shows plus the blur's reach, snapped out to [`WINDOW_GRID`] texels.
    pub window: [u32; 4],
}

impl MaskRaster {
    /// Size in texels of what is drawn (the window).
    pub fn texels(&self) -> [u32; 2] {
        let [x0, y0, x1, y1] = self.window;
        [x1 - x0, y1 - y0]
    }

    /// The whole raster's size in texels.
    pub fn full_texels(&self) -> [u32; 2] {
        texels_xy(self.rect, self.pixel_scale)
    }

    /// The window covering `visible` (layer pixels): its texels plus what the
    /// feather and the bilinear reads reach, snapped out to [`WINDOW_GRID`]
    /// texels (it changes only when the visible part crosses a grid line).
    fn window_for(&self, visible: IRect) -> [u32; 4] {
        let reach = self.sigma.map(|s| kernel_radius(s) as i64 + 2);
        let full = self.full_texels();
        let origin = [f64::from(self.rect.x0), f64::from(self.rect.y0)];
        let lo = [visible.x0, visible.y0];
        let hi = [visible.x1, visible.y1];
        let mut w = [0u32; 4];
        for i in 0..2 {
            let a =
                ((f64::from(lo[i]) - origin[i]) / self.pixel_scale[i]).floor() as i64 - reach[i];
            let b = ((f64::from(hi[i]) - origin[i]) / self.pixel_scale[i]).ceil() as i64 + reach[i];
            w[i] = snap_down(a).clamp(0, i64::from(full[i])) as u32;
            w[i + 2] = snap_up(b).clamp(i64::from(w[i]), i64::from(full[i])) as u32;
        }
        w
    }
}

/// Grid (texels of a raster, from its origin) the window of a layer cut off
/// by the view snaps out to.
pub const WINDOW_GRID: i64 = 128;

fn snap_down(v: i64) -> i64 {
    v.div_euclid(WINDOW_GRID) * WINDOW_GRID
}

fn snap_up(v: i64) -> i64 {
    (v + WINDOW_GRID - 1).div_euclid(WINDOW_GRID) * WINDOW_GRID
}

/// The mask stage of a layer.
#[derive(Clone, Debug)]
pub struct MaskNode {
    /// The layer.
    pub layer: PrimPath,
    /// Active masks, top first.
    pub rasters: Vec<MaskRaster>,
    /// Initial accumulator value (1 when the first mask subtracts, intersects or
    /// darkens).
    pub init: f32,
    /// Accumulator region in layer pixels (with one mask, the raster itself is
    /// the output and this is unused).
    pub rect: IRect,
    /// Layer pixels per accumulator texel.
    pub pixel_scale: f64,
    /// The accumulator texels drawn ([`MaskRaster::window`]).
    pub window: [u32; 4],
}

impl MaskNode {
    /// The output is the single raster's coverage (the draw applies its value)
    /// rather than a combined accumulator.
    pub fn is_single(&self) -> bool {
        self.rasters.len() == 1
    }
}

/// The masks of a layer that affect its alpha (closed, mode not None), and how
/// they start.
pub(crate) struct MaskStack<'a> {
    masks: Vec<Cow<'a, RenderMask>>,
    init: f32,
}

impl<'a> MaskStack<'a> {
    /// `None` when no mask affects alpha (AE-CMP-036: open paths and None masks
    /// never do).
    pub fn new(masks: &'a [RenderMask]) -> Option<Self> {
        let mut masks: Vec<Cow<'_, RenderMask>> = masks
            .iter()
            .filter(|m| m.mode != MaskMode::None && m.shape.closed)
            .map(Cow::Borrowed)
            .collect();
        let first = masks.first_mut()?;
        // The first of all taken away from the layer is what is left added: its
        // opacity is that of the rest, and inside nothing stays (AE 26.2.1).
        if first.mode == MaskMode::Subtract {
            let first = first.to_mut();
            first.mode = MaskMode::Add;
            first.inverted = !first.inverted;
        }
        let init = match first.mode {
            MaskMode::Intersect | MaskMode::Darken => 1.0,
            _ => 0.0,
        };
        Some(Self { masks, init })
    }

    /// What the layer draw applies to the node's output: `M = a + b · v`.
    pub fn output_value(&self) -> [f32; 2] {
        match self.masks.as_slice() {
            // With one mask the accumulator is `init` merged with `m`: `m`.
            [only] => mask_value(only),
            _ => [0.0, 1.0],
        }
    }

    /// Layer-space bounds (`unit` layer pixels at most to a pixel of AE's
    /// raster) outside which the combined mask is 0, `None` when it
    /// can be non-zero anywhere (inverted masks, a first one that subtracts).
    pub fn support(&self, unit: f64) -> Option<Rect> {
        let mut acc: Option<Rect> = if self.init > 0.0 {
            None
        } else {
            Some(Rect::default())
        };
        for m in &self.masks {
            let own = mask_support(m, unit);
            acc = match m.mode {
                MaskMode::Add | MaskMode::Lighten | MaskMode::Difference => match (acc, own) {
                    (Some(a), Some(b)) => Some(union(&a, &b)),
                    _ => None,
                },
                MaskMode::Intersect | MaskMode::Darken => match (acc, own) {
                    (Some(a), Some(b)) => Some(intersect(&a, &b)),
                    (None, b) => b,
                    (a, None) => a,
                },
                MaskMode::Subtract | MaskMode::None => acc,
            };
        }
        acc
    }

    /// Hash of everything that affects the result.
    pub fn hash_into(&self, h: &mut impl Hasher) {
        self.masks.len().hash(h);
        for m in &self.masks {
            m.hash_into(h);
        }
    }

    /// Plans the GPU work for an output covering `visible` (layer pixels) at
    /// `pixel_scale` layer pixels per texel (`unit` to a pixel AE draws the
    /// masks by, [`touched`]), of a layer whose output would
    /// cover `full` were it shown whole.
    ///
    /// The rasters are planned for `full` and only their window over
    /// `visible` is drawn: a layer the view cuts off gets the very texels it
    /// would have shown whole, whatever the cut. Rasters too large to plan
    /// whole are planned for `visible` instead (feathered ones snapped out to
    /// [`WINDOW_GRID`] layer pixels, so they change less often).
    pub fn plan(
        &self,
        layer: &PrimPath,
        full: IRect,
        visible: IRect,
        pixel_scale: f64,
        unit: f64,
    ) -> MaskNode {
        let side = |r: IRect| f64::from(r.width().max(r.height()).max(1));
        if side(full) / pixel_scale <= MAX_TEXELS {
            let rasters: Option<Vec<MaskRaster>> = self
                .masks
                .iter()
                .map(|m| {
                    let (mut r, resized) = plan_raster(m, full, pixel_scale, unit);
                    r.window = r.window_for(visible);
                    (!resized).then_some(r)
                })
                .collect();
            if let Some(rasters) = rasters {
                let acc = crate::source::texels_for(full, pixel_scale);
                let mut window = [0u32; 4];
                for i in 0..2 {
                    let (lo, hi) = if i == 0 {
                        (visible.x0 - full.x0, visible.x1 - full.x0)
                    } else {
                        (visible.y0 - full.y0, visible.y1 - full.y0)
                    };
                    let a = (f64::from(lo) / pixel_scale).floor() as i64 - 1;
                    let b = (f64::from(hi) / pixel_scale).ceil() as i64 + 1;
                    window[i] = snap_down(a).clamp(0, i64::from(acc[i])) as u32;
                    window[i + 2] =
                        snap_up(b).clamp(i64::from(window[i]), i64::from(acc[i])) as u32;
                }
                return MaskNode {
                    layer: layer.clone(),
                    rasters,
                    init: self.init,
                    rect: full,
                    pixel_scale,
                    window,
                };
            }
        }
        let pixel_scale = pixel_scale.max(side(visible) / MAX_TEXELS);
        let snapped = IRect::new(
            snap_down(i64::from(visible.x0)) as i32,
            snap_down(i64::from(visible.y0)) as i32,
            snap_up(i64::from(visible.x1)) as i32,
            snap_up(i64::from(visible.y1)) as i32,
        )
        .intersect(&full);
        let rasters = self
            .masks
            .iter()
            .map(|m| {
                let feathered = sigma_px(m, unit).iter().any(|s| *s > 0.0);
                let region = if feathered { snapped } else { visible };
                let (mut r, _) = plan_raster(m, region, pixel_scale, unit);
                let [w, h] = r.full_texels();
                r.window = [0, 0, w, h];
                r
            })
            .collect();
        let [w, h] = crate::source::texels_for(visible, pixel_scale);
        MaskNode {
            layer: layer.clone(),
            rasters,
            init: self.init,
            rect: visible,
            pixel_scale,
            window: [0, 0, w, h],
        }
    }
}

/// `m = a + b · coverage` of one mask (AE-CMP-039/040).
fn mask_value(m: &RenderMask) -> [f32; 2] {
    let opacity = m.opacity.clamp(0.0, 1.0);
    if m.inverted {
        [opacity, -opacity]
    } else {
        [0.0, opacity]
    }
}

/// Feather sigmas in layer pixels, `unit` of them to a pixel of AE's raster.
fn sigma_px(m: &RenderMask, unit: f64) -> [f64; 2] {
    // Variable-width feather: at least enough blur to smooth its contour steps.
    let (out, inn) = feather_reach(m);
    let steps = 0.5 * (out + inn) / FEATHER_STEPS as f64;
    // (Out of an expression or a damaged project it may be anything: what is
    // added to it still has to be a pixel's coordinate.)
    const FAR: f64 = 1e7;
    m.feather.map(|f| {
        (feather_sigma(f64::from(f) / unit) * unit)
            .max(steps)
            .min(FAR)
    })
}

/// Bounds where one mask's value can be non-zero (`None`: anywhere).
fn mask_support(m: &RenderMask, unit: f64) -> Option<Rect> {
    if m.opacity <= 0.0 {
        return Some(Rect::default());
    }
    if m.inverted {
        return None;
    }
    Some(geometry_support(m, unit).unwrap_or_default())
}

/// Bounds of a mask's (expanded, feathered) coverage, ignoring inversion and
/// opacity; `None` for an empty path.
fn geometry_support(m: &RenderMask, unit: f64) -> Option<Rect> {
    let b = shapes(m)
        .into_iter()
        .filter_map(path_bounds)
        .reduce(|a, b| union(&a, &b))?;
    let s = sigma_px(m, unit);
    // (Between feather points the band can be a little wider than at both.)
    let grow = f64::from(m.expansion).max(0.0) + 1.25 * feather_reach(m).0 + unit.max(1.0);
    Some(Rect::new(
        b.x0 - grow - 3.0 * s[0],
        b.y0 - grow - 3.0 * s[1],
        b.x1 + grow + 3.0 * s[0],
        b.y1 + grow + 3.0 * s[1],
    ))
}

/// Bounds of a path's vertices and control points (contains the curve).
pub(crate) fn path_bounds(path: &BezierPath) -> Option<Rect> {
    let mut r = Rect::new(
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    let mut add = |p: [f64; 2]| {
        if p[0].is_finite() && p[1].is_finite() {
            r.x0 = r.x0.min(p[0]);
            r.y0 = r.y0.min(p[1]);
            r.x1 = r.x1.max(p[0]);
            r.y1 = r.y1.max(p[1]);
        }
    };
    for (i, v) in path.vertices.iter().enumerate() {
        add(*v);
        for list in [&path.in_tangents, &path.out_tangents] {
            if let Some(t) = list.get(i) {
                add([v[0] + t[0], v[1] + t[1]]);
            }
        }
    }
    (r.x0 <= r.x1 && r.y0 <= r.y1).then_some(r)
}

pub(crate) fn union(a: &Rect, b: &Rect) -> Rect {
    if a.is_empty() {
        return *b;
    }
    if b.is_empty() {
        return *a;
    }
    Rect::new(
        a.x0.min(b.x0),
        a.y0.min(b.y0),
        a.x1.max(b.x1),
        a.y1.max(b.y1),
    )
}

/// Intersection (empty rectangles stay empty).
pub(crate) fn intersect(a: &Rect, b: &Rect) -> Rect {
    let r = Rect::new(
        a.x0.max(b.x0),
        a.y0.max(b.y0),
        a.x1.min(b.x1),
        a.y1.min(b.y1),
    );
    if r.is_empty() { Rect::default() } else { r }
}

/// [`kurbo::flatten`] of a path anywhere: points nothing can be drawn at come
/// to the edge of what can ([`bae_model::drawable`]).
pub fn flatten(
    path: impl IntoIterator<Item = PathEl>,
    tolerance: f64,
    callback: impl FnMut(PathEl),
) {
    let near = |p: Point| Point::new(bae_model::drawable(p.x), bae_model::drawable(p.y));
    let path = path.into_iter().map(|el| match el {
        PathEl::MoveTo(p) => PathEl::MoveTo(near(p)),
        PathEl::LineTo(p) => PathEl::LineTo(near(p)),
        PathEl::QuadTo(a, p) => PathEl::QuadTo(near(a), near(p)),
        PathEl::CurveTo(a, b, p) => PathEl::CurveTo(near(a), near(b), near(p)),
        PathEl::ClosePath => PathEl::ClosePath,
    });
    kurbo::flatten(path, tolerance, callback);
}

/// The sub-paths of `path` as AE 26.2.1 draws them, `unit` layer pixels to a
/// pixel of its raster: a curve is halved until its control points lie within
/// 0.07 pixels of the thirds of its chord (measured; the longer way plus half
/// the shorter). Closed, no point twice.
pub fn polygons(path: &BezPath, unit: f64) -> Vec<Vec<Point>> {
    /// Curves so long are out of all bounds ([`bae_model::drawable`]).
    const HALVINGS: u32 = 12;
    let flat = 0.07 * unit;
    let mut out: Vec<Vec<Point>> = Vec::new();
    let mut last = Point::ZERO;
    let add = |out: &mut Vec<Vec<Point>>, p: Point| {
        if let Some(points) = out.last_mut()
            && points.last() != Some(&p)
        {
            points.push(p);
        }
    };
    for el in path.iter() {
        match el {
            PathEl::MoveTo(p) => {
                out.push(vec![p]);
                last = p;
            }
            PathEl::LineTo(p) => {
                add(&mut out, p);
                last = p;
            }
            PathEl::CurveTo(a, b, p) => {
                let mut left = vec![([last, a, b, p], 0)];
                while let Some((c, depth)) = left.pop() {
                    let off = |q: Point, near: Point, far: Point| {
                        let x = (q.x - (2.0 * near.x + far.x) / 3.0).abs();
                        let y = (q.y - (2.0 * near.y + far.y) / 3.0).abs();
                        x.max(y) + 0.5 * x.min(y)
                    };
                    let far = off(c[1], c[0], c[3]).max(off(c[2], c[3], c[0]));
                    if depth >= HALVINGS || (depth > 0 && far <= flat) {
                        add(&mut out, c[3]);
                        continue;
                    }
                    let [ab, bc, cd] = [0, 1, 2].map(|i| c[i].midpoint(c[i + 1]));
                    let (abc, bcd) = (ab.midpoint(bc), bc.midpoint(cd));
                    let half = abc.midpoint(bcd);
                    left.push(([half, bcd, cd, c[3]], depth + 1));
                    left.push(([c[0], ab, abc, half], depth + 1));
                }
                last = p;
            }
            // (Masks have no quadratic curves.)
            PathEl::QuadTo(_, p) => {
                add(&mut out, p);
                last = p;
            }
            PathEl::ClosePath => {}
        }
    }
    out.iter_mut().for_each(close);
    out.retain(|points| points.len() > 1);
    out
}

/// No point twice in a row in the closed line `points`.
fn close(points: &mut Vec<Point>) {
    points.dedup();
    while points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
}

/// AE's coverage counts 16 × 16 cells of a pixel, each one the shape touches
/// (26.2.1, measured: the rule is its own values to a level or so, whatever
/// the angle). That is the shape grown by half a cell all around; an edge
/// along the pixels reaches the next line between cells, and stays where it
/// is on one. The edges of `points` so moved, joined; `unit`: layer pixels to
/// a pixel.
fn touched(points: &[Point], unit: f64, mut edge: impl FnMut(Point, Point)) {
    let n = points.len();
    let after = |i: usize| if i + 1 < n { i + 1 } else { 0 };
    let next = |i: usize| points[after(i)];
    let area: f64 = (0..n)
        .map(|i| points[i].x * next(i).y - next(i).x * points[i].y)
        .sum();
    let side = if area < 0.0 { -1.0 } else { 1.0 };
    let cell = unit / 16.0;
    // `v` moved out (`way`: -1, 1) to a line between cells. On one, the cells
    // to the right and below are touched too, but for a whole pixel's.
    let snap = |v: f64, way: f64| {
        let line = (v / cell).round();
        if (v / cell - line).abs() > 1e-6 {
            (way * v / cell).ceil() * way * cell
        } else if way > 0.0 && line.rem_euclid(16.0) != 0.0 {
            (line + 1.0) * cell
        } else {
            line * cell
        }
    };
    let moved = |i: usize| {
        let (a, b) = (points[i], next(i));
        // The outward normal.
        let (nx, ny) = (side * (b.y - a.y), side * (a.x - b.x));
        if nx.abs() <= 1e-9 * ny.abs() {
            let y = snap(a.y, ny.signum());
            (Point::new(a.x, y), Point::new(b.x, y), Some(true))
        } else if ny.abs() <= 1e-9 * nx.abs() {
            let x = snap(a.x, nx.signum());
            (Point::new(x, a.y), Point::new(x, b.y), Some(false))
        } else {
            let out = kurbo::Vec2::new(nx.signum(), ny.signum()) * (0.5 * cell);
            (a + out, b + out, None)
        }
    };
    let edges: Vec<_> = (0..n).map(moved).collect();
    for i in 0..n {
        let (a, mut b, along) = edges[i];
        let (mut c, _, then) = edges[after(i)];
        let before = &edges[if i > 0 { i - 1 } else { n - 1 }];
        let mut a = a;
        // Where an edge across and one down meet, they meet in a corner.
        let corner = |flat: &Point, up: &Point| Point::new(up.x, flat.y);
        match (along, then) {
            (Some(true), Some(false)) => (b, c) = (corner(&b, &c), corner(&b, &c)),
            (Some(false), Some(true)) => (b, c) = (corner(&c, &b), corner(&c, &b)),
            _ => {}
        }
        match (before.2, along) {
            (Some(true), Some(false)) => a = corner(&before.1, &a),
            (Some(false), Some(true)) => a = corner(&a, &before.1),
            _ => {}
        }
        edge(a, b);
        if b != c {
            edge(b, c);
        }
    }
}

/// AE's vertex + relative-tangent form as a kurbo path (one closed sub-path).
pub fn to_bez_path(path: &BezierPath) -> BezPath {
    let mut out = BezPath::new();
    let n = path.vertices.len();
    if n == 0 {
        return out;
    }
    let point = |p: [f64; 2]| Point::new(bae_model::drawable(p[0]), bae_model::drawable(p[1]));
    let tangent = |list: &[[f64; 2]], k: usize| list.get(k).copied().unwrap_or([0.0, 0.0]);
    out.move_to(point(path.vertices[0]));
    let segments = if path.closed { n } else { n - 1 };
    for i in 0..segments {
        let j = (i + 1) % n;
        let (v0, v1) = (path.vertices[i], path.vertices[j]);
        let o = tangent(&path.out_tangents, i);
        let t = tangent(&path.in_tangents, j);
        if o == [0.0, 0.0] && t == [0.0, 0.0] {
            out.line_to(point(v1));
        } else {
            out.curve_to(
                point([v0[0] + o[0], v0[1] + o[1]]),
                point([v1[0] + t[0], v1[1] + t[1]]),
                point(v1),
            );
        }
    }
    if path.closed {
        out.close_path();
    }
    out
}

/// Plans one mask's raster for an output `region` (layer px) at `pixel_scale`.
/// The raster of `m` covering `region`, and whether it had to be reduced to
/// fit [`MAX_TEXELS`].
fn plan_raster(m: &RenderMask, region: IRect, pixel_scale: f64, unit: f64) -> (MaskRaster, bool) {
    if m.shape.feather.is_empty() {
        return make_raster(m, region, pixel_scale, unit);
    }
    let mut h = FxHasher::default();
    m.hash_shape_into(&mut h);
    region.hash(&mut h);
    [pixel_scale, unit].map(f64::to_bits).hash(&mut h);
    let key = h.finish();
    let kept = LAST_RASTERS.lock().get(key);
    let (mut raster, resized) = kept.unwrap_or_else(|| {
        let made = make_raster(m, region, pixel_scale, unit);
        LAST_RASTERS.lock().keep(key, &made);
        made
    });
    (raster.mode, raster.value) = (m.mode, mask_value(m));
    (raster, resized)
}

/// The last rasters of masks with feather points: their outlines take a while, and mostly they
/// are the same in the next frame.
static LAST_RASTERS: Mutex<LastRasters> = Mutex::new(LastRasters(VecDeque::new()));

/// By what they are made of, the one used last at the end.
struct LastRasters(VecDeque<(u64, (MaskRaster, bool))>);

impl LastRasters {
    /// So many of them at most, with so many edges (20 bytes each).
    const MOST: (usize, usize) = (64, 1 << 20);

    fn get(&mut self, key: u64) -> Option<(MaskRaster, bool)> {
        let i = self.0.iter().position(|(k, _)| *k == key)?;
        let found = self.0.remove(i)?;
        let raster = found.1.clone();
        self.0.push_back(found);
        Some(raster)
    }

    fn keep(&mut self, key: u64, made: &(MaskRaster, bool)) {
        self.0.push_back((key, made.clone()));
        let edges = |kept: &(u64, (MaskRaster, bool))| kept.1.0.edges.len();
        let mut all: usize = self.0.iter().map(edges).sum();
        while self.0.len() > Self::MOST.0 || all > Self::MOST.1 {
            all -= self.0.pop_front().as_ref().map_or(0, edges);
        }
    }
}

fn make_raster(m: &RenderMask, region: IRect, pixel_scale: f64, unit: f64) -> (MaskRaster, bool) {
    let sigma = sigma_px(m, unit);
    // Reduce each axis so its sigma keeps 3–6 texels: the blur costs at most
    // 37 taps per pass whatever the feather, on a buffer a fraction of the size.
    let mut reduce = sigma.map(|s| (s / pixel_scale / 3.0).floor().max(1.0));
    // Coverage needed: the output region plus the blur's reach, clipped to where
    // this mask can be non-zero.
    let support = geometry_support(m, unit);
    let rect_for = |reduce: [f64; 2]| {
        let mx = (3.0 * sigma[0] + 2.0 * pixel_scale * reduce[0]).ceil() as i32;
        let my = (3.0 * sigma[1] + 2.0 * pixel_scale * reduce[1]).ceil() as i32;
        let mut rect = IRect::new(
            region.x0 - mx,
            region.y0 - my,
            region.x1 + mx,
            region.y1 + my,
        );
        if let Some(s) = support {
            rect = rect.intersect(&s.round_out());
        }
        on_texels(rect, pixel_scale)
    };
    let mut rect = rect_for(reduce);
    let side = [
        f64::from(rect.width().max(1)),
        f64::from(rect.height().max(1)),
    ];
    let resized = (0..2).any(|i| side[i] / (pixel_scale * reduce[i]) > MAX_TEXELS);
    if resized {
        for i in 0..2 {
            reduce[i] = reduce[i].max((side[i] / (MAX_TEXELS * pixel_scale)).ceil());
        }
        rect = rect_for(reduce);
    }
    let empty = rect.is_empty();
    if empty {
        // Nothing to rasterise: a 1-texel buffer of zero coverage.
        rect = IRect::new(region.x0, region.y0, region.x0 + 1, region.y0 + 1);
    }
    let ps = [pixel_scale * reduce[0], pixel_scale * reduce[1]];
    let [tw, th] = texels_xy(rect, ps);
    let (ox, oy) = (f64::from(rect.x0), f64::from(rect.y0));
    let to_texel = |p: Point| [((p.x - ox) / ps[0]) as f32, ((p.y - oy) / ps[1]) as f32];

    let mut edges = Vec::new();
    let mut expansion_outline = Outline::default();
    let mut xmax = f32::NEG_INFINITY;
    // Motion blur: every sample's path at 1/N of the winding, so the coverage
    // is their average.
    let samples = shapes(m);
    let share = 1.0 / samples.len().max(1) as f32;
    for (k, shape) in samples.into_iter().enumerate() {
        let mut contours = if empty {
            Vec::new()
        } else {
            feather_contours_of(m, shape)
        };
        let weight = match contours.is_empty() {
            true => share,
            false => share / FEATHER_STEPS as f32,
        };
        if !empty {
            let path = to_bez_path(shape);
            // As finely as AE's raster has them, or a feather's coarser one.
            let fine = unit.max(ps[0].min(ps[1])).max(2e-3);
            edges.reserve(contours.iter().map(Vec::len).sum());
            let mut edge = |a: Point, b: Point| {
                let (p0, p1) = (to_texel(a), to_texel(b));
                if p0[1] == p1[1] {
                    return;
                }
                // Every edge counts for the right bound (edges right of the raster
                // still close the winding of the texels left of them).
                xmax = xmax.max(p0[0].max(p1[0]));
                let (ylo, yhi) = (p0[1].min(p1[1]), p0[1].max(p1[1]));
                if yhi <= 0.0 || ylo >= th as f32 || p0[0].min(p1[0]) >= tw as f32 {
                    return;
                }
                edges.push(MaskEdge { p0, p1, weight });
            };
            if contours.is_empty() {
                contours = polygons(&path, fine);
            } else {
                contours.iter_mut().for_each(close);
            }
            // (Fill closes every sub-path.)
            for points in contours.iter().filter(|points| points.len() > 1) {
                touched(points, unit, &mut edge);
            }
            // The expansion outline: of the frame's path only.
            if m.expansion.abs() > 1e-6 && k == 0 {
                let mut segments: Vec<[f64; 4]> = Vec::new();
                let (mut start, mut last) = (Point::ZERO, Point::ZERO);
                let mut segment = |a: Point, b: Point| {
                    if a != b {
                        segments.push([a.x - ox, a.y - oy, b.x - ox, b.y - oy]);
                    }
                };
                // In few lines: every texel near it looks for the nearest, and
                // AE's own outline is no closer to the curve (AE-CMP-044).
                let tolerance = (0.05 * ps[0].min(ps[1])).max(1e-4);
                flatten(path.iter(), tolerance, |el| match el {
                    PathEl::MoveTo(p) => {
                        segment(last, start);
                        (start, last) = (p, p);
                    }
                    PathEl::LineTo(p) => {
                        segment(last, p);
                        last = p;
                    }
                    PathEl::ClosePath => {
                        segment(last, start);
                        last = start;
                    }
                    PathEl::QuadTo(..) | PathEl::CurveTo(..) => {}
                });
                // The fill closes open sub-paths: so does the outline.
                segment(last, start);
                expansion_outline = outline(&segments, f64::from(m.expansion.abs()), ps, [tw, th]);
                if m.expansion < 0.0 {
                    // Taken away: its cells are the ones the rest leaves.
                    expansion_outline.distance *= -1.0;
                }
            }
        }
    }
    let expansion = if empty || m.expansion.abs() <= 1e-6 {
        Expansion::None
    } else if m.expansion > 0.0 {
        Expansion::Grow
    } else {
        Expansion::Shrink
    };
    (
        MaskRaster {
            mode: m.mode,
            value: mask_value(m),
            expansion,
            outline: expansion_outline,
            edges,
            xmax: xmax.clamp(-1.0, tw as f32),
            rect,
            pixel_scale: ps,
            sigma: [(sigma[0] / ps[0]) as f32, (sigma[1] / ps[1]) as f32],
            window: [0, 0, tw, th],
        },
        resized,
    )
}

/// `rect` out to whole texels of `pixel_scale` pixels, counted from the
/// layer's corner: rasters then share their texels with the layer's picture
/// at a reduced resolution.
pub fn on_texels(rect: IRect, pixel_scale: f64) -> IRect {
    let texel = pixel_scale.round();
    if !(2.0..=4096.0).contains(&texel) || (pixel_scale - texel).abs() > 1e-6 || rect.is_empty() {
        return rect;
    }
    let texel = texel as i32;
    let down = |v: i32| v.div_euclid(texel) * texel;
    IRect::new(
        down(rect.x0),
        down(rect.y0),
        -down(-rect.x1),
        -down(-rect.y1),
    )
}

/// Texels covering `rect` (pixels) at `pixel_scale` pixels per texel per axis.
pub fn texels_xy(rect: IRect, pixel_scale: [f64; 2]) -> [u32; 2] {
    let n = |v: u32, s: f64| ((f64::from(v) / s.max(1e-9)) - 1e-9).ceil().max(0.0) as u32;
    [
        n(rect.width(), pixel_scale[0]),
        n(rect.height(), pixel_scale[1]),
    ]
}

/// Normalised Gaussian kernel radius (taps each side) for `sigma` texels.
pub fn kernel_radius(sigma: f32) -> u32 {
    if sigma < 0.05 {
        0
    } else {
        (3.0 * sigma).ceil() as u32
    }
}

/// `1 / Σ w(i)` for the shader's weights `w(i) = bell(i / 2σ)`, `|i| ≤ radius`.
pub fn kernel_norm(sigma: f32) -> f32 {
    let r = kernel_radius(sigma) as i32;
    if r == 0 {
        return 1.0;
    }
    let sum: f32 = (-r..=r).map(|i| bell(i as f32 / (2.0 * sigma))).sum();
    1.0 / sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect_path(x0: f64, y0: f64, x1: f64, y1: f64) -> BezierPath {
        BezierPath {
            vertices: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
            in_tangents: vec![[0.0, 0.0]; 4],
            out_tangents: vec![[0.0, 0.0]; 4],
            closed: true,
            feather: Vec::new(),
        }
    }

    fn mask(mode: MaskMode, shape: BezierPath) -> RenderMask {
        RenderMask {
            path: PrimPath::new("/comps/c/layers/l/masks/m").unwrap(),
            shape,
            mode,
            inverted: false,
            opacity: 1.0,
            feather: [0.0, 0.0],
            expansion: 0.0,
            linear_falloff: false,
            motion: Vec::new(),
        }
    }

    /// Vertices of a damaged project, or out of an expression: a few lines,
    /// not more of them than there is memory for.
    #[test]
    fn a_path_to_nowhere_is_cut_into_few_lines() {
        let far = [1e200, f64::INFINITY];
        let path = BezierPath {
            vertices: vec![[0.0, 0.0], far, [f64::NAN, 5.0]],
            in_tangents: vec![[-1e300, 3.0]; 3],
            out_tangents: vec![[4.0, 1e300]; 3],
            closed: true,
            feather: Vec::new(),
        };
        let mut lines = 0;
        flatten(to_bez_path(&path).iter(), 0.05, |el| {
            if let PathEl::MoveTo(p) | PathEl::LineTo(p) = el {
                assert!(p.x.is_finite() && p.y.is_finite());
            }
            lines += 1;
        });
        assert!((4..200_000).contains(&lines), "{lines}");
    }

    /// The radius between feather points, along the top of a rectangle of 1800 by 600 (AE
    /// 26.2.1: its pictures' half-way line).
    #[test]
    fn feather_radii_go_as_after_effects() {
        let around = 4800.0;
        let on = |part: f64, radius: f64, tension: f64| Reach {
            at: part * 1800.0,
            radius,
            tension,
        };
        let near = |points: &[Reach], ae: &[(f64, f64)], within: f64| {
            for &(part, radius) in ae {
                let got = Radii::new(points, around).at(part * 1800.0);
                assert!((got - radius).abs() < within, "{part}: {got}, not {radius}");
            }
        };
        let two = |tension| [on(0.3, 20.0, tension), on(0.7, 80.0, tension)];
        let ae = [
            (0.38, 23.2),
            (0.46, 37.9),
            (0.5, 49.5),
            (0.54, 61.1),
            (0.62, 75.9),
        ];
        near(&two(0.0), &ae, 0.8);
        let ae = [
            (0.34, 25.4),
            (0.42, 37.5),
            (0.5, 49.6),
            (0.58, 61.7),
            (0.66, 73.8),
        ];
        near(&two(1.0), &ae, 1.0);
        let three = [on(0.2, 40.0, 0.0), on(0.5, 100.0, 0.0), on(0.8, 60.0, 0.0)];
        let ae = [
            (0.211, 39.7),
            (0.345, 66.7),
            (0.478, 98.7),
            (0.611, 92.5),
            (0.745, 63.1),
        ];
        near(&three, &ae, 1.0);
        let four = [
            on(0.1, 40.0, 0.0),
            on(0.3, 100.0, 0.0),
            on(0.5, 60.0, 0.0),
            on(0.9, 120.0, 0.0),
        ];
        let ae = [
            (0.245, 89.3),
            (0.378, 89.1),
            (0.511, 59.8),
            (0.645, 77.3),
            (0.778, 111.7),
        ];
        near(&four, &ae, 1.0);
    }

    /// A closed path of `n` vertices around the middle of a picture of `size`, with a feather
    /// point on each `every`th side; `seed` says how it goes, `rough` (up to 1) how far in and out.
    fn some_path(
        n: usize,
        size: [f64; 2],
        every: usize,
        most: f64,
        rough: f64,
        seed: u64,
    ) -> BezierPath {
        let mut state = seed;
        let mut any = |low: f64, high: f64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            low + (high - low) * (state >> 33) as f64 / f64::from(1u32 << 31)
        };
        let way = std::f64::consts::TAU / n as f64;
        let mut path = BezierPath {
            closed: true,
            ..Default::default()
        };
        for i in 0..n {
            let far = 0.365 + rough * any(-0.115, 0.115);
            let (sin, cos) = (way * (i as f64 + any(-0.3, 0.3))).sin_cos();
            let at = [cos * far * size[0], sin * far * size[1]];
            let long = any(0.0, 0.5) * way;
            // (Some sides are straight, some corners sharp.)
            let along = match i % 3 {
                0 => [0.0; 2],
                _ => [-sin * long * far * size[0], cos * long * far * size[1]],
            };
            path.vertices.push(at);
            path.out_tangents.push(along);
            path.in_tangents.push(along.map(|v| -v * any(0.2, 1.0)));
            if i % every == 0 {
                path.feather.push(bae_model::FeatherPoint {
                    segment: i as u32,
                    t: any(0.0, 1.0),
                    radius: any(0.0, most),
                    tension: any(0.0, 1.0),
                    inner: any(0.0, 1.0) < 0.7,
                    ..Default::default()
                });
            }
        }
        path
    }

    /// What a path has ready for all its outlines says of every point of each what asking the
    /// whole path would: whether where it comes from is the nearest.
    #[test]
    fn feather_outlines_are_as_if_the_whole_path_was_asked() {
        let (mut points, mut off_limits) = (0, 0);
        for seed in 0..60 {
            let size = [[1920.0, 1080.0], [300.0, 200.0], [90.0, 700.0]][seed as usize % 3];
            let most = [12.0, 60.0, 400.0, 1500.0][seed as usize % 4];
            let (n, every) = (3 + seed as usize % 9, 1 + seed as usize % 3);
            let path = some_path(n, size, every, most, 1.0, seed);
            let samples = path_samples(&path);
            let far = |s: &Sample| {
                let wave = 0.5 + 0.5 * (s.way * 0.01).sin();
                [
                    most * wave,
                    most * (1.0 - wave) * f64::from(seed as u32 % 2),
                ]
            };
            let beside = Beside::new(&samples, far);
            let of_corner = beside.corners.iter();
            let of_corner = of_corner.flat_map(|c| c.2.iter().map(|foot| (foot, beside.ends[c.0])));
            let feet = beside.feet.iter().zip(beside.ends.iter().copied());
            let mut closer = 0;
            for (i, (foot, [out, into])) in feet.chain(of_corner).enumerate() {
                for f in [0.0, 0.03, 0.2, 0.5, 0.7, 0.97, 1.0] {
                    let off = -into + f * (into + out);
                    let (q, good) = beside.point(foot, off, &mut closer);
                    let least = nearer(off);
                    let sides = beside.near.at.windows(2);
                    let mut sides = sides.map(|w| [w[0][0], w[0][1], w[1][0], w[1][1]]);
                    let asked = !sides.any(|s| point_segment([q.x, q.y], &s) < least);
                    assert_eq!(good, asked, "path {seed}, foot {i}, {off} off");
                    points += 1;
                    off_limits += usize::from(!good);
                }
            }
        }
        // (Both kinds are there.)
        assert!(
            points > 100_000 && off_limits > points / 20,
            "{off_limits} of {points}"
        );
    }

    /// How long the outlines of one frame take. Run with
    /// `cargo test --release -p bae-render feather_outlines_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "benchmark"]
    fn feather_outlines_cost() {
        let fractions: Vec<f64> = (1..=FEATHER_STEPS).map(|k| k as f64 / 17.0).collect();
        for (name, n, every, rough) in [
            ("4 points", 4, 1, 1.0),
            ("100 points, as from Roto", 100, 1, 0.1),
            ("100 vertices, 10 points", 100, 10, 0.1),
            ("100 points, all thorns", 100, 1, 1.0),
        ] {
            let path = some_path(n, [3840.0, 2160.0], every, 320.0, rough, 7);
            let round = |_| {
                let begun = std::time::Instant::now();
                let points: usize = feather_offsets(&path, &fractions)
                    .iter()
                    .map(Vec::len)
                    .sum();
                (begun.elapsed().as_secs_f64() * 1000.0, points)
            };
            let mut rounds: Vec<(f64, usize)> = (0..41).map(round).collect();
            rounds.sort_by(|a, b| a.0.total_cmp(&b.0));
            let samples = path_samples(&path);
            let far = |_: &Sample| [100.0, 320.0];
            let middle = |f: &dyn Fn()| {
                let mut rounds: Vec<f64> = (0..21)
                    .map(|_| {
                        let begun = std::time::Instant::now();
                        f();
                        begun.elapsed().as_secs_f64() * 1000.0
                    })
                    .collect();
                rounds.sort_by(f64::total_cmp);
                rounds[10]
            };
            let ready = middle(&|| drop(std::hint::black_box(Beside::new(&samples, far))));
            let beside = Beside::new(&samples, far);
            let one = middle(&|| drop(std::hint::black_box(outlines_beside(&beside, 0.3))));
            eprintln!("PERF   as wide everywhere: ready {ready:.3} ms, one outline {one:.3} ms");
            let alone = middle(&|| drop(std::hint::black_box(path_samples(&path))));
            let m = mask(MaskMode::Add, path.clone());
            let region = IRect::new(-2, -2, 3842, 2162);
            let whole = middle(&|| drop(std::hint::black_box(make_raster(&m, region, 1.0, 1.0))));
            let again = middle(&|| drop(std::hint::black_box(plan_raster(&m, region, 1.0, 1.0))));
            eprintln!("PERF   all of a frame {whole:.3} ms, the path unchanged {again:.3} ms");
            eprintln!(
                "PERF {name} at 4K: {:.3} ms, {} points, {} samples, those alone {alone:.3} ms",
                rounds[20].0,
                rounds[20].1,
                samples.len()
            );
        }
    }

    /// The outlines of a feather band end where they meet at a corner inside, and go around it
    /// outside (AE 26.2.1); where the band is wider than the shape there is none.
    #[test]
    fn feather_outlines_are_clean_at_corners() {
        let band = |radius: f64, f: f64| {
            let (w, h) = (300.0, 160.0);
            let path = BezierPath {
                vertices: vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
                in_tangents: vec![[0.0; 2]; 4],
                out_tangents: vec![[0.0; 2]; 4],
                closed: true,
                feather: vec![bae_model::FeatherPoint {
                    segment: 0,
                    t: 0.5,
                    radius: radius.abs(),
                    tension: 0.0,
                    hold: false,
                    inner: radius < 0.0,
                    corner_angle: 0.0,
                }],
            };
            let area = |line: &Vec<Point>| {
                let next = line.iter().cycle().skip(1);
                let twice: f64 = line
                    .iter()
                    .zip(next)
                    .map(|(a, b)| a.x * b.y - b.x * a.y)
                    .sum();
                twice / 2.0
            };
            let outlines = feather_offsets(&path, &[f]);
            (outlines.len(), outlines.iter().map(area).sum::<f64>())
        };
        let near = |(parts, area): (usize, f64), expected: f64| {
            assert!(
                parts == 1 && (area / expected - 1.0).abs() < 2e-3,
                "{parts}: {area}"
            );
        };
        near(band(-40.0, 0.5), 260.0 * 120.0);
        near(band(-40.0, 0.0), 220.0 * 80.0);
        near(
            band(40.0, 1.0),
            300.0 * 160.0 + 920.0 * 40.0 + std::f64::consts::PI * 1600.0,
        );
        assert_eq!(band(-100.0, 0.0).0, 0);
    }

    /// The raster kept from the last frame is the one that would be made, whatever changed.
    #[test]
    fn a_kept_feather_raster_follows_its_mask() {
        let region = IRect::new(-2, -2, 302, 202);
        let mut m = mask(MaskMode::Add, some_path(5, [300.0, 200.0], 1, 30.0, 0.5, 3));
        let same = |m: &RenderMask, region: IRect, pixel_scale: f64| {
            for _ in 0..2 {
                let (kept, resized) = plan_raster(m, region, pixel_scale, 1.0);
                let (made, too) = make_raster(m, region, pixel_scale, 1.0);
                assert_eq!(resized, too);
                assert_eq!(format!("{kept:?}"), format!("{made:?}"));
            }
        };
        same(&m, region, 1.0);
        same(&m, region, 0.5);
        same(&m, IRect::new(20, 10, 150, 120), 1.0);
        (m.opacity, m.inverted, m.mode) = (0.4, true, MaskMode::Subtract);
        same(&m, region, 1.0);
        m.feather = [6.0, 2.0];
        same(&m, region, 1.0);
        m.expansion = -3.0;
        same(&m, region, 1.0);
        m.linear_falloff = true;
        same(&m, region, 1.0);
        m.shape.feather[1].radius += 1.0;
        same(&m, region, 1.0);
        m.shape.vertices[2][0] += 0.25;
        same(&m, region, 1.0);
        m.motion = vec![
            m.shape.clone(),
            some_path(5, [300.0, 200.0], 1, 30.0, 0.5, 4),
        ];
        same(&m, region, 1.0);
    }

    /// Only so many are kept, the ones used last.
    #[test]
    fn only_the_last_feather_rasters_are_kept() {
        let m = mask(MaskMode::Add, rect_path(0.0, 0.0, 100.0, 100.0));
        let made = make_raster(&m, IRect::new(0, 0, 120, 120), 1.0, 1.0);
        let mut last = LastRasters(VecDeque::new());
        for key in 0..100 {
            last.keep(key, &made);
            assert!(last.get(0).is_some(), "{key}");
        }
        assert_eq!(last.0.len(), LastRasters::MOST.0);
        assert!(last.get(1).is_none() && last.get(99).is_some());
        let mut large = made.clone();
        large.0.edges = vec![made.0.edges[0]; LastRasters::MOST.1 / 2 + 1];
        last.keep(200, &large);
        last.keep(201, &large);
        assert!(last.get(200).is_none() && last.get(201).is_some());
    }

    #[test]
    fn feather_points_make_nested_contours_out_to_their_radius() {
        let mut m = mask(MaskMode::Add, rect_path(0.0, 0.0, 100.0, 100.0));
        m.shape.feather = vec![bae_model::FeatherPoint {
            segment: 0,
            t: 0.5,
            radius: 20.0,
            ..Default::default()
        }];
        // Smooth (the default) spaces the contours closer in the middle of the
        // band (smoothstep's steep part), sparser at both ends.
        let smooth = feather_contours(&m);
        m.linear_falloff = true;
        let contours = feather_contours(&m);
        assert_eq!(contours.len(), FEATHER_STEPS);
        // One outward point: a constant radius; the outermost contour sits just
        // inside it, the innermost just outside the path.
        let reach = |c: &[Point]| {
            c.iter()
                .map(|p| (-p.y).max(p.x - 100.0))
                .fold(f64::MIN, f64::max)
        };
        let step = 20.0 / FEATHER_STEPS as f64;
        assert!((reach(&contours[FEATHER_STEPS - 1]) - (20.0 - step / 2.0)).abs() < 0.5);
        assert!((reach(&contours[0]) - step / 2.0).abs() < 0.5);
        assert!(reach(&smooth[0]) > reach(&contours[0]));
        assert!(reach(&smooth[FEATHER_STEPS - 1]) < reach(&contours[FEATHER_STEPS - 1]));
        // The raster draws them at 1/N winding each.
        let (r, _) = plan_raster(&m, IRect::new(-40, -40, 140, 140), 1.0, 1.0);
        assert!(
            r.edges
                .iter()
                .all(|e| (e.weight - 1.0 / FEATHER_STEPS as f32).abs() < 1e-6)
        );
        assert!(r.sigma[0] > 0.0);
    }

    #[test]
    fn only_closed_masks_with_a_mode_count() {
        let mut open = rect_path(0.0, 0.0, 10.0, 10.0);
        open.closed = false;
        let masks = [
            mask(MaskMode::None, rect_path(0.0, 0.0, 10.0, 10.0)),
            mask(MaskMode::Add, open),
        ];
        assert!(MaskStack::new(&masks).is_none());
    }

    #[test]
    fn start_value_and_single_mask_value() {
        let r = rect_path(0.0, 0.0, 10.0, 10.0);
        for (mode, init, value) in [
            (MaskMode::Add, 0.0, [0.0, 1.0]),
            // As an inverted mask that adds.
            (MaskMode::Subtract, 0.0, [1.0, -1.0]),
            (MaskMode::Intersect, 1.0, [0.0, 1.0]),
            (MaskMode::Lighten, 0.0, [0.0, 1.0]),
            (MaskMode::Darken, 1.0, [0.0, 1.0]),
            (MaskMode::Difference, 0.0, [0.0, 1.0]),
        ] {
            let masks = [mask(mode, r.clone())];
            let s = MaskStack::new(&masks).unwrap();
            assert_eq!(s.init, init, "{mode:?}");
            assert_eq!(s.output_value(), value, "{mode:?}");
        }
        let mut inv = mask(MaskMode::Add, r);
        inv.inverted = true;
        inv.opacity = 0.5;
        let masks = [inv];
        assert_eq!(MaskStack::new(&masks).unwrap().output_value(), [0.5, -0.5]);
        let mut first = masks[0].clone();
        first.mode = MaskMode::Subtract;
        let masks = [first];
        assert_eq!(MaskStack::new(&masks).unwrap().output_value(), [0.0, 0.5]);
    }

    #[test]
    fn support_bounds_follow_the_modes() {
        let a = mask(MaskMode::Add, rect_path(0.0, 0.0, 10.0, 10.0));
        let b = mask(MaskMode::Add, rect_path(20.0, 0.0, 30.0, 10.0));
        let masks = [a.clone(), b.clone()];
        let s = MaskStack::new(&masks).unwrap().support(1.0).unwrap();
        assert_eq!((s.x0, s.x1), (-1.0, 31.0));

        let mut i = b.clone();
        i.mode = MaskMode::Intersect;
        let masks = [a.clone(), i];
        assert!(
            MaskStack::new(&masks)
                .unwrap()
                .support(1.0)
                .unwrap()
                .is_empty()
        );

        let mut sub = a.clone();
        sub.mode = MaskMode::Subtract;
        let masks = [sub];
        assert!(MaskStack::new(&masks).unwrap().support(1.0).is_none());

        let mut inv = a.clone();
        inv.inverted = true;
        let masks = [inv];
        assert!(MaskStack::new(&masks).unwrap().support(1.0).is_none());

        let mut f = a;
        f.feather = [10.0, 0.0];
        f.expansion = 5.0;
        let masks = [f];
        let s = MaskStack::new(&masks).unwrap().support(1.0).unwrap();
        let grow = 5.0 + 1.0 + 3.0 * feather_sigma(10.0);
        assert!((s.x0 + grow).abs() < 1e-6 && (s.y0 + 6.0).abs() < 1e-6);
    }

    /// More feather than there are pixels: the mask still covers the layer.
    #[test]
    fn a_feather_of_any_size_has_a_raster() {
        let region = IRect::new(-50, -50, 1970, 1130);
        for feather in [1e6, 1e12, f32::MAX, f32::INFINITY, f32::NAN] {
            let mut m = mask(MaskMode::Add, rect_path(0.0, 0.0, 1920.0, 1080.0));
            m.feather = [feather, 20.0];
            let (raster, _) = plan_raster(&m, region, 1.0, 1.0);
            let (r, scale) = (raster.rect, raster.pixel_scale);
            let texels = [
                f64::from(r.width()) / scale[0],
                f64::from(r.height()) / scale[1],
            ];
            assert!(r.x0 <= 0 && r.x1 >= 1920, "{feather}: {r:?}");
            let fits = |t: f64| (1.0..=MAX_TEXELS + 1.0).contains(&t);
            assert!(texels.into_iter().all(fits), "{feather}: {texels:?}");
        }
    }

    #[test]
    fn raster_edges_are_in_texels_and_reduced_for_large_feathers() {
        let masks = [mask(MaskMode::Add, rect_path(10.0, 10.0, 90.0, 90.0))];
        let stack = MaskStack::new(&masks).unwrap();
        let node = stack.plan(
            &PrimPath::new("/c/l").unwrap(),
            IRect::new(0, 0, 100, 100),
            IRect::new(0, 0, 100, 100),
            1.0,
            1.0,
        );
        let r = &node.rasters[0];
        assert_eq!(r.pixel_scale, [1.0, 1.0]);
        assert_eq!(r.rect.x0, 9, "clipped to the mask's support");
        // Two vertical edges (the horizontal ones add nothing).
        assert_eq!(r.edges.len(), 2);
        assert_eq!(r.edges[0].p0, [81.0, 1.0]);

        let mut big = mask(MaskMode::Add, rect_path(10.0, 10.0, 90.0, 90.0));
        big.feather = [100.0, 100.0];
        let masks = [big];
        let node = MaskStack::new(&masks).unwrap().plan(
            &PrimPath::new("/c/l").unwrap(),
            IRect::new(0, 0, 100, 100),
            IRect::new(0, 0, 100, 100),
            1.0,
            1.0,
        );
        let r = &node.rasters[0];
        assert_eq!(r.pixel_scale, [12.0, 12.0]);
        assert!(r.sigma[0] >= 3.0 && r.sigma[0] < 6.0, "{:?}", r.sigma);

        // Different feathers reduce each axis on its own.
        let mut wide = mask(MaskMode::Add, rect_path(10.0, 10.0, 90.0, 90.0));
        wide.feather = [100.0, 4.0];
        let masks = [wide];
        let node = MaskStack::new(&masks).unwrap().plan(
            &PrimPath::new("/c/l").unwrap(),
            IRect::new(0, 0, 100, 100),
            IRect::new(0, 0, 100, 100),
            1.0,
            1.0,
        );
        assert_eq!(node.rasters[0].pixel_scale, [12.0, 1.0]);
    }

    #[test]
    fn expansion_adds_a_round_joined_outline() {
        let mut m = mask(MaskMode::Add, rect_path(10.0, 10.0, 30.0, 30.0));
        m.expansion = 4.0;
        let masks = [m];
        let node = MaskStack::new(&masks).unwrap().plan(
            &PrimPath::new("/c/l").unwrap(),
            IRect::new(0, 0, 40, 40),
            IRect::new(0, 0, 40, 40),
            1.0,
            1.0,
        );
        let r = &node.rasters[0];
        assert_eq!(r.expansion, Expansion::Grow);
        assert!(r.outline.tiles.len() > 1);
        assert_eq!(r.outline.distance, 4.0);
        // Out to 4 px from the edges, rounded at the corners.
        let at = |x: f64, y: f64| outline_at(r, [x, y]);
        assert_eq!(at(6.5, 20.5), 1.0);
        assert_eq!(at(5.5, 20.5), 0.0);
        assert_eq!(
            at(20.5, 20.5),
            0.0,
            "the middle is the fill's, beyond reach"
        );
        assert_eq!(at(8.5, 8.5), 1.0);
        assert_eq!(at(6.5, 6.5), 0.0, "rounded corner");
    }

    /// The outline's coverage of the texel at layer pixel `p`, as `mask.wgsl`
    /// computes it.
    fn outline_at(r: &MaskRaster, p: [f64; 2]) -> f64 {
        let o = [f64::from(r.rect.x0), f64::from(r.rect.y0)];
        let t = [0, 1].map(|i| ((p[i] - o[i]) / r.pixel_scale[i]).floor() as u32);
        r.outline
            .tiles
            .iter()
            .find(|tile| {
                (tile.texels[0]..tile.texels[2]).contains(&t[0])
                    && (tile.texels[1]..tile.texels[3]).contains(&t[1])
            })
            .map_or(0.0, |tile| {
                let [first, n] = tile.segments.map(|v| v as usize);
                let segments: Vec<[f64; 4]> = r.outline.segments[first..first + n]
                    .iter()
                    .map(|s| s.map(f64::from))
                    .collect();
                outline_cov(
                    &segments,
                    f64::from(r.outline.distance),
                    r.pixel_scale,
                    t,
                    n == 0,
                )
            })
    }

    /// `outline_cov` of `mask.wgsl`.
    fn outline_cov(
        segments: &[[f64; 4]],
        distance: f64,
        ps: [f64; 2],
        texel: [u32; 2],
        full: bool,
    ) -> f64 {
        if full {
            return 1.0;
        }
        let q = [0, 1].map(|i| (f64::from(texel[i]) + 0.5) * ps[i]);
        let (d, s) = segments
            .iter()
            .map(|s| (point_segment(q, s), s))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
        let len2 = (dx * dx + dy * dy).max(1e-20);
        let t = (((q[0] - s[0]) * dx + (q[1] - s[1]) * dy) / len2).clamp(0.0, 1.0);
        let v = [q[0] - s[0] - t * dx, q[1] - s[1] - t * dy];
        let step = if d > 1e-6 {
            (ps[0] * v[0]).hypot(ps[1] * v[1]) / d
        } else {
            ps[0].max(ps[1])
        };
        let grown = distance > 0.0;
        let c = ((distance.abs() - d) / step + 0.5).clamp(0.0, 1.0);
        let n = v.map(|v| if d > 1e-6 { v.abs() / d } else { 0.0 });
        if n[0].min(n[1]) < 1e-4 {
            return if grown {
                (c * 16.0 - 1e-3).ceil() / 16.0
            } else {
                (c * 16.0 + 1e-3).floor() / 16.0
            };
        }
        let cells = if c > 0.0 && c < 1.0 {
            (n[0] + n[1]) / 32.0
        } else {
            0.0
        };
        (if grown { c + cells } else { c - cells }).clamp(0.0, 1.0)
    }

    /// A closed polygon's segments.
    fn polygon(points: &[[f64; 2]]) -> Vec<[f64; 4]> {
        (0..points.len())
            .map(|i| {
                let (a, b) = (points[i], points[(i + 1) % points.len()]);
                [a[0], a[1], b[0], b[1]]
            })
            .collect()
    }

    #[test]
    fn outline_tiles_cover_what_lies_within_the_distance() {
        // A concave star: its outward offset folds in the notches, its inward
        // one past the arms' width.
        let star: Vec<[f64; 2]> = (0..10)
            .map(|i| {
                let a = std::f64::consts::PI * f64::from(i) / 5.0;
                let r = if i % 2 == 0 { 70.0 } else { 25.0 };
                [100.0 + r * a.cos(), 90.0 + r * a.sin()]
            })
            .collect();
        let segments = polygon(&star);
        for (distance, ps) in [
            (0.4, [1.0, 1.0]),
            (6.0, [1.0, 1.0]),
            (30.0, [1.0, 1.0]),
            (30.0, [2.0, 1.0]),
            (60.0, [1.0, 1.0]),
        ] {
            let texels = [(200.0 / ps[0]) as u32, (180.0 / ps[1]) as u32];
            let o = outline(&segments, distance, ps, texels);
            let r = MaskRaster {
                mode: MaskMode::Add,
                value: [0.0, 1.0],
                expansion: Expansion::Grow,
                outline: o,
                edges: Vec::new(),
                xmax: 0.0,
                rect: IRect::new(0, 0, 200, 180),
                pixel_scale: ps,
                sigma: [0.0, 0.0],
                window: [0, 0, texels[0], texels[1]],
            };
            let mut partial = 0;
            for y in 0..texels[1] {
                for x in 0..texels[0] {
                    let p = [(f64::from(x) + 0.5) * ps[0], (f64::from(y) + 0.5) * ps[1]];
                    let want = outline_cov(&segments, distance, ps, [x, y], false);
                    let got = outline_at(&r, p);
                    assert!(
                        (got - want).abs() < 1e-4,
                        "distance {distance}, scale {ps:?}, texel ({x}, {y}): {got} vs {want}"
                    );
                    partial += usize::from(want > 0.0 && want < 1.0);
                }
            }
            // Only the boundary tiles test segments.
            let tested: u32 = r
                .outline
                .tiles
                .iter()
                .filter(|t| t.segments[1] > 0)
                .map(|t| (t.texels[2] - t.texels[0]) * (t.texels[3] - t.texels[1]))
                .sum();
            assert!(partial > 0);
            assert!(
                (tested as usize) < 40 * partial.max(texels[0] as usize),
                "distance {distance}: {tested} texels tested"
            );
        }
        // Far past a small circle every texel is within reach: one covered tile.
        let circle: Vec<[f64; 2]> = (0..64)
            .map(|i| {
                let a = std::f64::consts::TAU * f64::from(i) / 64.0;
                [961.0 + 129.0 * a.cos(), 540.0 + 129.0 * a.sin()]
            })
            .collect();
        let o = outline(&polygon(&circle), 2000.0, [1.0, 1.0], [1920, 1080]);
        assert_eq!(o.tiles.len(), 1);
        assert_eq!(o.tiles[0].segments, [0, 0]);
        assert!(o.segments.is_empty());
    }

    #[test]
    fn kernel_weights_sum_to_one() {
        for sigma in [0.5f32, 1.0, 3.3, 7.9] {
            let r = kernel_radius(sigma) as i32;
            let n = kernel_norm(sigma);
            let sum: f32 = (-r..=r).map(|i| bell(i as f32 / (2.0 * sigma)) * n).sum();
            assert!((sum - 1.0).abs() < 1e-5);
        }
        assert_eq!(kernel_radius(0.0), 0);
    }
}
