//! 3D layers (2.5D, AE's Classic 3D renderer): grouping the layer stack into 3D
//! groups, projective layer geometry and per-pixel-exact depth order.
//!
//! * [`segments`] splits a comp's stack into what is composited by stacking order
//!   and contiguous runs of 3D layers ("3D bins", AE-CMP-406): 2D layers and
//!   adjustment layers break a run; cameras, lights and layers without pixels do
//!   not. A 3D pre-comp is one plane of the run (AE 26.2.1 sorts it by depth
//!   with the other 3D layers) unless effects, masks or a track matte flatten it.
//! * [`Homography`] is a planar projective map (a 3D layer seen through a camera,
//!   or a 2D affine), with the clipping and bounds the render graph needs for ROI
//!   negotiation.
//! * [`draw_order`] orders the layers of one 3D group back to front for the
//!   camera (AE-CMP-404), and [`depth_order`] splits those that pass through each other
//!   along the intersection line (AE-CMP-405), BSP style: every layer is a planar quad, so
//!   the order is exact per pixel. Each [`Fragment`] is a layer drawn with up to
//!   [`MAX_CLIPS`] half-planes in its own layer space. Only layers in one plane keep the
//!   stacking order; where they are cut is AE's, too ([`View::seam`]).

use glam::{DAffine2, DMat3, DMat4, DVec2, DVec3};

use crate::blend::MaskMode;
use crate::camera::{Camera, Projection};
use crate::geom::{IRect, Rect};
use crate::input::{LayerContent, RenderLayer};

/// Part of a comp's layer stack, bottom first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    /// A layer composited by stacking order (2D layers, adjustment layers).
    Layer(usize),
    /// A 3D group: layer indices, bottom of the stack first, rendered together
    /// in depth order and composited onto the layers below.
    Group(Vec<usize>),
}

/// The drawn layers of `layers` (top first, as in [`crate::RenderComp`]) from
/// the bottom of the stack up, with contiguous 3D layers grouped (AE-CMP-406).
/// Hidden and inactive layers are left out; layers without pixels (nulls,
/// cameras, lights) neither draw nor break a group.
pub fn segments(layers: &[RenderLayer]) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut group = Vec::new();
    for index in (0..layers.len()).rev() {
        let layer = &layers[index];
        if !layer.visible || !layer.active {
            continue;
        }
        let draws = layer.adjustment || !matches!(layer.content, LayerContent::None);
        if !draws {
            continue;
        }
        if layer.matrix_3d.is_some() && !layer.adjustment && layer.layer_styles.is_none() {
            // A 3D pre-comp with effects, masks or a track matte is flattened
            // and composited on its own (AE-CMP-406); a plain one sorts with
            // the group like any 3D layer (measured in AE 26.2.1).
            let flattened = matches!(layer.content, LayerContent::Comp(_))
                && (layer.effects.iter().any(|e| e.enabled)
                    || layer.masks.iter().any(|m| m.mode != MaskMode::None)
                    || layer.track_matte.is_some());
            if !flattened {
                group.push(index);
                continue;
            }
            if !group.is_empty() {
                out.push(Segment::Group(std::mem::take(&mut group)));
            }
            out.push(Segment::Group(vec![index]));
            continue;
        }
        if !group.is_empty() {
            out.push(Segment::Group(std::mem::take(&mut group)));
        }
        out.push(Segment::Layer(index));
    }
    if !group.is_empty() {
        out.push(Segment::Group(group));
    }
    out
}

/// A planar projective map `p ↦ (X/w, Y/w)` with `(X, Y, w) = M · (p, 1)`.
///
/// For a 3D layer seen through a camera `w` is the camera depth of the point
/// ([`crate::camera::Camera::plane_homography`]); affine maps have `w ≡ 1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Homography(pub DMat3);

impl Homography {
    /// An affine map as a homography.
    pub fn from_affine(a: &DAffine2) -> Self {
        Homography(DMat3::from_cols(
            a.matrix2.x_axis.extend(0.0),
            a.matrix2.y_axis.extend(0.0),
            a.translation.extend(1.0),
        ))
    }

    /// The affine map, when this is one (last row `(0, 0, 1)` up to rounding).
    pub fn as_affine(&self) -> Option<DAffine2> {
        let r = self.0.row(2);
        let scale = r.z.abs().max(1e-300);
        if r.x.abs() / scale > 1e-12 || r.y.abs() / scale > 1e-12 || r.z.abs() < 1e-300 {
            return None;
        }
        let m = self.0 * (1.0 / r.z);
        Some(DAffine2::from_cols(
            m.x_axis.truncate(),
            m.y_axis.truncate(),
            m.z_axis.truncate(),
        ))
    }

    /// `other` applied first, then `self`.
    pub fn then_after(&self, other: &Homography) -> Homography {
        Homography(self.0 * other.0)
    }

    /// `self` applied first, then the affine `a`.
    pub fn followed_by(&self, a: &DAffine2) -> Homography {
        Homography::from_affine(a).then_after(self)
    }

    /// `a` applied first, then `self`.
    pub fn preceded_by(&self, a: &DAffine2) -> Homography {
        self.then_after(&Homography::from_affine(a))
    }

    /// The homogeneous weight of `p` (camera depth for 3D layers).
    pub fn w(&self, p: DVec2) -> f64 {
        self.0.row(2).dot(p.extend(1.0))
    }

    /// The image of `p`; `None` where `w ≤ 0` (behind the camera).
    pub fn map(&self, p: DVec2) -> Option<DVec2> {
        let v = self.0 * p.extend(1.0);
        (v.z > 0.0).then(|| v.truncate() / v.z)
    }

    /// The inverse map (`None` when degenerate).
    pub fn inverse(&self) -> Option<Homography> {
        let det = self.0.determinant();
        (det.is_finite() && det.abs() > 1e-300).then(|| Homography(self.0.inverse()))
    }

    /// Whether the map is non-degenerate (the layer is not seen edge-on).
    pub fn is_invertible(&self) -> bool {
        let m = self.0;
        // Relative to the scale of the matrix, so tiny layers still count.
        let norm = m.x_axis.length() * m.y_axis.length() * m.z_axis.length();
        let det = m.determinant();
        det.is_finite() && norm > 0.0 && det.abs() > 1e-12 * norm
    }

    /// The part of `rect` (input space) that lies at `w ≥ near` and maps into
    /// `canvas` (output space), as a convex polygon in input space (empty when
    /// nothing is visible).
    pub fn visible(&self, rect: &Rect, canvas: &Rect, near: f64) -> Vec<DVec2> {
        if rect.is_empty() || canvas.is_empty() {
            return Vec::new();
        }
        let mut poly = rect.corners().to_vec();
        let [r0, r1, r2] = [self.0.row(0), self.0.row(1), self.0.row(2)];
        // w ≥ near, then X ≥ x0·w, X ≤ x1·w, Y ≥ y0·w, Y ≤ y1·w (w > 0 there).
        let planes = [
            r2 - DVec3::new(0.0, 0.0, near),
            r0 - canvas.x0 * r2,
            canvas.x1 * r2 - r0,
            r1 - canvas.y0 * r2,
            canvas.y1 * r2 - r1,
        ];
        for plane in planes {
            poly = clip_polygon(&poly, plane);
            if poly.len() < 3 {
                return Vec::new();
            }
        }
        poly
    }

    /// Bounding box of the images of `points` (which must have `w > 0`).
    pub fn image_bounds(&self, points: &[DVec2]) -> Rect {
        let mut r = Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in points {
            if let Some(q) = self.map(*p) {
                r.x0 = r.x0.min(q.x);
                r.y0 = r.y0.min(q.y);
                r.x1 = r.x1.max(q.x);
                r.y1 = r.y1.max(q.y);
            }
        }
        if r.x0 > r.x1 { Rect::default() } else { r }
    }

    /// Lengths of the images of the input's unit x and y vectors at `p` (the
    /// local axis scales; [`crate::geom::axis_scales`] for affine maps).
    pub fn axis_scales_at(&self, p: DVec2) -> DVec2 {
        let v = self.0 * p.extend(1.0);
        if v.z.abs() < 1e-300 {
            return DVec2::splat(f64::INFINITY);
        }
        let q = v.truncate() / v.z;
        let g = self.0.row(2).truncate();
        let jx = (self.0.x_axis.truncate() - q * g.x) / v.z;
        let jy = (self.0.y_axis.truncate() - q * g.y) / v.z;
        DVec2::new(jx.length(), jy.length())
    }

    /// The largest local axis scale over `points`.
    pub fn max_scale(&self, points: &[DVec2]) -> f64 {
        points
            .iter()
            .map(|p| self.axis_scales_at(*p).max_element())
            .fold(0.0, f64::max)
    }
}

/// Bounding box of `points` (empty rect for none).
pub fn points_bounds(points: &[DVec2]) -> Rect {
    if points.is_empty() {
        return Rect::default();
    }
    let mut r = Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in points {
        r.x0 = r.x0.min(p.x);
        r.y0 = r.y0.min(p.y);
        r.x1 = r.x1.max(p.x);
        r.y1 = r.y1.max(p.y);
    }
    r
}

/// `poly` clipped to the half-plane `plane · (p, 1) ≥ 0` (Sutherland–Hodgman).
fn clip_polygon(poly: &[DVec2], plane: DVec3) -> Vec<DVec2> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    let d = |p: DVec2| plane.dot(p.extend(1.0));
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (da, db) = (d(a), d(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            out.push(a + (b - a) * (da / (da - db)));
        }
    }
    out
}

/// Most half-planes a [`Fragment`] carries. Layers that would be cut more often
/// keep their last piece whole (sorted by its centre); this only matters for
/// many mutually intersecting layers.
pub const MAX_CLIPS: usize = 4;

/// A planar layer of a 3D group for [`depth_order`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    /// Layer space → comp space.
    pub matrix: DMat4,
    /// The layer's drawn rectangle in layer space (z = 0).
    pub rect: Rect,
}

/// One piece of a layer in drawing order.
#[derive(Clone, Debug, PartialEq)]
pub struct Fragment {
    /// Index into the plates given to [`depth_order`].
    pub item: usize,
    /// Half-planes `a·x + b·y + c ≥ 0` in the layer's space (`(a, b)` unit
    /// length, so the value is a distance in layer pixels) the piece is cut to,
    /// and in `[3]` how far (target pixels) its coverage reaches past the cut:
    /// the piece drawn first reaches one pixel under the piece drawn over it,
    /// which alone anti-aliases the cut, so a cut never leaves a see-through
    /// seam.
    pub clips: Vec<[f64; 4]>,
}

/// Off the plane of the first by no more than this (comp pixels), layers are in one plane.
const PLANE_EPS: f64 = 1e-5;

/// Where a 3D group is seen from. How near something is, is its zoom divided by how far away
/// it is, as large as it appears: for a flat layer that is linear on the screen.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// The point everything is seen from ([`Camera::eye`]).
    eye: DVec3,
    /// To the right and down on the screen, and away from the eye (comp space, unit length).
    right: DVec3,
    down: DVec3,
    along: DVec3,
    /// How far from the eye things are shown in their own size.
    zoom: f64,
    /// What [`Self::SAME`] and [`Self::HIGHER`] are multiplied by.
    unit: f64,
    /// Advanced 3D: layers are cut right where they meet.
    advanced: bool,
}

impl View {
    /// Layers that pass through each other nowhere are told apart from this much on. (AE
    /// 26.2.1: seen from 556 px away, 0.0001 px is told and 0.00001 px is not.)
    const SAME: f64 = 1e-7;
    /// How much nearer the higher of two layers that pass through each other counts (AE 26.2.1).
    const HIGHER: f64 = 1e-4;

    /// What `camera` sees, drawn by AE's Classic 3D renderer or the `advanced` one.
    pub fn of(camera: &Camera, advanced: bool) -> Self {
        let axis = |axis: glam::DVec4, or| axis.truncate().normalize_or(or);
        let (eye, along) = (camera.eye(), camera.direction());
        let (zoom, unit) = match camera.projection {
            Projection::Perspective => (camera.zoom.max(1e-9), 1.0),
            // (Its eye is far behind it. There, a pixel of depth counts as from 1000 px away.)
            Projection::Orthographic { scale } => {
                let far = along.dot(camera.position() - eye);
                (scale.max(1e-9) * far, 1000.0 / far)
            }
        };
        Self {
            eye,
            right: axis(camera.world.x_axis, DVec3::X),
            down: axis(camera.world.y_axis, DVec3::Y),
            along,
            zoom,
            unit,
            advanced,
        }
    }

    /// How far away `point` is.
    fn depth(&self, point: DVec3) -> f64 {
        self.along.dot(point - self.eye)
    }

    /// How far apart two layers may be at `depth` and count as in one plane.
    fn same(&self, depth: f64) -> f64 {
        Self::SAME * self.unit * depth * depth / self.zoom + 1e-9
    }

    /// How much farther away AE takes a layer in the plane `(normal, offset)` to be than it
    /// is: as if it were drawn a pixel farther right where its right is nearer than its left,
    /// and a pixel farther down where its bottom is nearer than its top.
    fn lag(&self, (normal, offset): (DVec3, f64)) -> f64 {
        let away = normal.dot(self.eye) + offset;
        let nearer = |to: DVec3| (-normal.dot(to) / away).max(0.0);
        nearer(self.right) + nearer(self.down)
    }

    /// The plane that cuts a layer in the plane `cut` where it passes through one in the
    /// plane `by`, seen from the eye: beyond it, the layer is behind. `higher` is where
    /// the cut layer is in the stack: above the other, or below it. `None`: `by` itself.
    ///
    /// Measured in AE 26.2.1's Classic 3D to a hundredth of a pixel, for 24 directions of the seam,
    /// angles of 2 to 85 degrees and six distances and lenses (`tests/ae/README.md`).
    fn seam(&self, cut: (DVec3, f64), by: (DVec3, f64), higher: bool) -> Option<(DVec3, f64)> {
        if self.advanced {
            return None;
        }
        let away = by.0.dot(self.eye) + by.1;
        let more = match higher {
            true => Self::HIGHER,
            false => -Self::HIGHER,
        };
        let nearer = self.lag(by) - self.lag(cut) + more * self.unit;
        // How much nearer the layer is than the other, times how far away: that is linear.
        let normal = by.0 * (self.zoom / away) + self.along * nearer;
        let offset = by.1 * (self.zoom / away) - nearer * self.along.dot(self.eye);
        let length = normal.length() * away.signum();
        (length.is_finite() && length.abs() > 1e-12).then(|| (normal / length, offset / length))
    }
}

struct Poly {
    item: usize,
    points: Vec<DVec3>,
    clips: Vec<[f64; 4]>,
}

/// A plane and what lies in it; what is on either side of it, by place in the tree.
struct Node {
    normal: DVec3,
    offset: f64,
    on: Vec<Poly>,
    front: Option<usize>,
    back: Option<usize>,
}

/// Back-to-front drawing order of `plates` (bottom of the stack first), each within its
/// `bounds` on the screen: most by how far away they are, and [`depth_order`] for those that
/// overlap on the screen and in depth, which alone may pass through each other. (A plane has no end: sorted by planes only, two
/// thousand cards in a row were cut into four and a half thousand pieces.)
pub fn draw_order(plates: &[Plate], bounds: &[IRect], view: &View) -> Vec<Fragment> {
    let whole = |item: usize| Fragment {
        item,
        clips: Vec::new(),
    };
    // All in one plane (thousands of 3D layers mostly are): the stack is their order.
    if in_one_plane(plates.iter()) {
        return (0..plates.len()).map(whole).collect();
    }
    // Where each ends and begins, away from the camera. One that begins behind another's
    // end is behind it wherever both show.
    let mut far: Vec<(f64, f64, usize)> = (plates.iter().enumerate())
        .map(|(i, p)| {
            let at = p
                .rect
                .corners()
                .map(|c| view.depth(p.matrix.transform_point3(c.extend(0.0))));
            let end = at.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let begin = at.iter().copied().fold(f64::INFINITY, f64::min);
            (end, begin, i)
        })
        .collect();
    far.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.2.cmp(&b.2)));
    let n = far.len();
    let on: Vec<IRect> = far.iter().map(|f| bounds[f.2]).collect();
    // By this order, what overlaps in depth too: the last after it that it may pass through.
    // From the first to the last of them, what is between may have to be sorted with them.
    // (In one plane, the stack decides.)
    let begins_at = |i: usize| far[i].1 - view.same(far[i].1);
    let through = |i: usize, j: usize| far[j].0 >= begins_at(i) && meet(&on[i], &on[j]);
    // How near any of them up to a place begins: none before the first place where that is near
    // enough can go through one after it.
    let mut near = f64::INFINITY;
    let begins: Vec<f64> = (0..n)
        .map(|i| {
            near = near.min(begins_at(i));
            near
        })
        .collect();
    let earliest = |j: usize| begins.partition_point(|begin| far[j].0 < *begin);
    let mut last = vec![0; n];
    for i in 0..n {
        // (Those after it end nearer and nearer.)
        let end = i + far[i..].partition_point(|f| f.0 >= begins_at(i));
        last[i] = (i + 1..end)
            .rev()
            .find(|&j| meet(&on[i], &on[j]))
            .unwrap_or(0);
    }
    let mut out = Vec::with_capacity(n);
    let mut from = 0;
    while from < n {
        let (mut to, mut at) = (last[from], from);
        while at < to {
            at += 1;
            to = to.max(last[at]);
        }
        if to <= from {
            out.push(whole(far[from].2));
            from += 1;
            continue;
        }
        let earliest = |i: usize| earliest(from + i).saturating_sub(from);
        let through = |i: usize, j: usize| through(from + i, from + j);
        for together in sorted_together(&on[from..=to], earliest, through) {
            let mut items: Vec<usize> = together.iter().map(|i| far[from + i].2).collect();
            if let [one] = items[..] {
                out.push(whole(one));
                continue;
            }
            // Bottom of the stack first.
            items.sort_unstable();
            let some: Vec<Plate> = items.iter().map(|&i| plates[i]).collect();
            out.extend(depth_order(&some, view).into_iter().map(|f| Fragment {
                item: items[f.item],
                ..f
            }));
        }
        from = to + 1;
    }
    out
}

fn meet(a: &IRect, b: &IRect) -> bool {
    (a.x0 < b.x1) & (b.x0 < a.x1) & (a.y0 < b.y1) & (b.y0 < a.y1)
}

/// Which of `on` have to be sorted together, in drawing order: each is behind every later
/// one it meets, and an earlier one it is `through` (the earlier one first; none is before
/// the `earliest`) is behind it and in front of it. These are the strongly connected
/// components of that graph (Tarjan's, without recursion).
fn sorted_together(
    on: &[IRect],
    earliest: impl Fn(usize) -> usize,
    through: impl Fn(usize, usize) -> bool,
) -> Vec<Vec<usize>> {
    const NEW: usize = usize::MAX;
    let n = on.len();
    // What is in front of `i`, from place `at` on: the later ones, then the earlier ones it is
    // through.
    let next = |i: usize, at: usize| {
        let later = (at..n).find(|&j| meet(&on[i], &on[j]));
        if let Some(j) = later {
            return Some((j, j + 1));
        }
        // (From `n` on they are the earlier ones; at `n` it begins with them.)
        let from = match at.saturating_sub(n) {
            0 => earliest(i),
            from => from,
        };
        let earlier = (from..i).find(|&j| through(j, i));
        earlier.map(|j| (j, n + j + 1))
    };
    let (mut index, mut low, mut open) = (vec![NEW; n], vec![0; n], vec![false; n]);
    let (mut stack, mut found, mut count) = (Vec::new(), Vec::new(), 0);
    let mut path: Vec<(usize, usize)> = Vec::new();
    for start in 0..n {
        if index[start] == NEW {
            path.push((start, start + 1));
        }
        while let Some((i, at)) = path.last_mut() {
            let i = *i;
            if index[i] == NEW {
                (index[i], low[i], open[i]) = (count, count, true);
                count += 1;
                stack.push(i);
            }
            if let Some((j, then)) = next(i, *at) {
                *at = then;
                if index[j] == NEW {
                    path.push((j, j + 1));
                } else if open[j] {
                    low[i] = low[i].min(index[j]);
                }
                continue;
            }
            path.pop();
            if let Some(&(before, _)) = path.last() {
                low[before] = low[before].min(low[i]);
            }
            if low[i] == index[i] {
                let from = (stack.iter().rposition(|&k| k == i)).expect("on the stack");
                let all = stack.split_off(from);
                all.iter().for_each(|&k| open[k] = false);
                found.push(all);
            }
        }
    }
    // The first found has nothing in front of it.
    found.reverse();
    found
}

/// Back-to-front drawing order of `plates` (bottom of the stack first) seen
/// from `view`, with layers that pass through each other split
/// along their intersection. Degenerate plates (zero area) are left out.
pub fn depth_order(plates: &[Plate], view: &View) -> Vec<Fragment> {
    let polys: Vec<Poly> = plates
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.rect.is_empty() && plane_of(p).is_some())
        .map(|(item, p)| Poly {
            item,
            points: p
                .rect
                .corners()
                .iter()
                .map(|c| p.matrix.transform_point3(c.extend(0.0)))
                .collect(),
            clips: Vec::new(),
        })
        .collect();
    if polys.len() <= 1 {
        return polys
            .into_iter()
            .map(|p| Fragment {
                item: p.item,
                clips: p.clips,
            })
            .collect();
    }
    let whole = |p: Poly| Fragment {
        item: p.item,
        clips: p.clips,
    };
    // (A few are sorted as fast as that is found out.)
    if polys.len() > 32 && in_one_plane(polys.iter().map(|p| &plates[p.item])) {
        return polys.into_iter().map(whole).collect();
    }
    let tree = build(polys, plates, view);
    in_order(tree, view.eye).into_iter().map(whole).collect()
}

/// Whether no corner of `plates` is off the plane of the first.
fn in_one_plane<'a>(mut plates: impl Iterator<Item = &'a Plate>) -> bool {
    let Some(first) = plates.next() else {
        return true;
    };
    plane_of(first).is_some_and(|(normal, offset)| {
        plates.all(|p| {
            let corners = p
                .rect
                .corners()
                .map(|c| p.matrix.transform_point3(c.extend(0.0)));
            corners
                .iter()
                .all(|c| (normal.dot(*c) + offset).abs() <= PLANE_EPS)
        })
    })
}

/// Unit normal and offset (`n · x + d = 0`) of a plate's plane.
fn plane_of(p: &Plate) -> Option<(DVec3, f64)> {
    let x = p.matrix.x_axis.truncate();
    let y = p.matrix.y_axis.truncate();
    let n = x.cross(y);
    let len = n.length();
    if !len.is_finite() || len < 1e-12 {
        return None;
    }
    let n = n / len;
    Some((n, -n.dot(p.matrix.w_axis.truncate())))
}

/// The tree of `polys`, its root first. It is as deep as there are layers when each is in
/// front of the last: nothing here calls itself.
fn build(polys: Vec<Poly>, plates: &[Plate], view: &View) -> Vec<Node> {
    let mut budget = plates.len() * 4 + 16;
    let mut tree: Vec<Node> = Vec::new();
    // What is still to be put in it, and where: in front of a node (`true`) or behind it.
    type Place = Option<(usize, bool)>;
    let mut open: Vec<(Vec<Poly>, Place)> = vec![(polys, None)];
    while let Some((polys, under)) = open.pop() {
        let mut polys = polys.into_iter();
        let Some(root) = polys.next() else { continue };
        let at = tree.len();
        match under {
            Some((node, true)) => tree[node].front = Some(at),
            Some((node, false)) => tree[node].back = Some(at),
            None => {}
        }
        let (node, front, back) = divide(root, polys, plates, view, &mut budget);
        tree.push(node);
        // (The front comes first: it takes of the budget before the back.)
        open.push((back, Some((at, false))));
        open.push((front, Some((at, true))));
    }
    tree
}

/// The plane of `root` with what of `polys` lies in it, and what is in front of it and
/// behind it.
fn divide(
    root: Poly,
    polys: impl Iterator<Item = Poly>,
    plates: &[Plate],
    view: &View,
    budget: &mut usize,
) -> (Node, Vec<Poly>, Vec<Poly>) {
    let plane = |item: usize| plane_of(&plates[item]).expect("degenerate plates filtered");
    let of_root = plane(root.item);
    let (normal, offset) = of_root;
    let root_item = root.item;
    let mut node = Node {
        normal,
        offset,
        on: vec![root],
        front: None,
        back: None,
    };
    let (mut front, mut back) = (Vec::new(), Vec::new());
    let away = normal.dot(view.eye) + offset;
    // Towards the eye: +1 or −1 (0 when the eye is on the plane).
    let towards_eye = away.signum();
    let off = |(normal, offset): (DVec3, f64), p: &DVec3| normal.dot(*p) + offset;
    let mut d: Vec<f64> = Vec::new();
    for poly in polys {
        d.clear();
        d.extend(poly.points.iter().map(|p| off(of_root, p)));
        // How far off the plane still counts as on it: along the ray through a point, the
        // plane is as much farther away as the eye is from the plane.
        let same = |p: &DVec3| {
            let depth = view.depth(*p).abs().max(1e-9);
            (view.same(depth) * away.abs() / depth).max(1e-9)
        };
        let mut sides = poly.points.iter().zip(&d).map(|(p, d)| (*d, same(p)));
        let pos = sides.clone().any(|(d, same)| d > same);
        let neg = sides.any(|(d, same)| d < -same);
        match (pos, neg) {
            (false, false) => node.on.push(poly),
            (true, false) => front.push(poly),
            (false, true) => back.push(poly),
            (true, true) => {
                // (Where the planes meet beside one of the layers, nothing is seen of it.)
                let of_poly = plane(poly.item);
                let of = |sign: f64| {
                    let mut root = node.on[0].points.iter();
                    root.any(|p| sign * off(of_poly, p) > 1e-9)
                };
                let seam = (of(1.0) && of(-1.0))
                    .then(|| view.seam(of_poly, of_root, poly.item > root_item))
                    .flatten()
                    .filter(|_| poly.item != root_item);
                let (normal, offset) = seam.unwrap_or(of_root);
                if let Some(seam) = seam {
                    d.clear();
                    d.extend(poly.points.iter().map(|p| off(seam, p)));
                    if d.iter().all(|d| *d >= 0.0) {
                        front.push(poly);
                        continue;
                    }
                    if d.iter().all(|d| *d <= 0.0) {
                        back.push(poly);
                        continue;
                    }
                }
                if poly.clips.len() >= MAX_CLIPS || *budget == 0 {
                    // Too many cuts: keep the piece whole, on its centre's side.
                    if d.iter().sum::<f64>() >= 0.0 {
                        front.push(poly);
                    } else {
                        back.push(poly);
                    }
                    continue;
                }
                *budget -= 1;
                let (f, b) = split(poly, &d, normal, offset, plates, towards_eye);
                front.extend(f);
                back.extend(b);
            }
        }
    }
    (node, front, back)
}

/// Splits `poly` (signed distances `d` to the plane) into its front and back
/// pieces, each with the plane's trace as a new half-plane in layer space. The
/// piece on the far side from the eye (`towards_eye`: the eye's side) is drawn
/// first and reaches under the cut.
fn split(
    poly: Poly,
    d: &[f64],
    normal: DVec3,
    offset: f64,
    plates: &[Plate],
    towards_eye: f64,
) -> (Option<Poly>, Option<Poly>) {
    let m = plates[poly.item].matrix;
    // The plane's trace on the layer: n · (M · (x, y, 0, 1)) + offset.
    let line = DVec3::new(
        normal.dot(m.x_axis.truncate()),
        normal.dot(m.y_axis.truncate()),
        normal.dot(m.w_axis.truncate()) + offset,
    );
    let len = line.truncate().length();
    if len < 1e-12 {
        // Parallel planes cannot straddle; keep it on its centre's side.
        let side = d.iter().sum::<f64>() >= 0.0;
        return if side {
            (Some(poly), None)
        } else {
            (None, Some(poly))
        };
    }
    let line = line / len;
    let n = poly.points.len();
    let (mut fp, mut bp) = (Vec::with_capacity(n + 1), Vec::with_capacity(n + 1));
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (poly.points[i], poly.points[j]);
        let (da, db) = (d[i], d[j]);
        if da >= 0.0 {
            fp.push(a);
        }
        if da <= 0.0 {
            bp.push(a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            let x = a + (b - a) * (da / (da - db));
            fp.push(x);
            bp.push(x);
        }
    }
    let piece = |points: Vec<DVec3>, sign: f64| {
        (points.len() >= 3).then(|| {
            let mut clips = poly.clips.clone();
            let first = sign * towards_eye < 0.0;
            clips.push(
                (line * sign)
                    .extend(if first { 1.0 } else { 0.0 })
                    .to_array(),
            );
            Poly {
                item: poly.item,
                points,
                clips,
            }
        })
    };
    (piece(fp, 1.0), piece(bp, -1.0))
}

/// What is in `tree`, the farthest from `eye` first.
fn in_order(mut tree: Vec<Node>, eye: DVec3) -> Vec<Poly> {
    enum Next {
        All(usize),
        InPlane(usize),
    }
    let mut out = Vec::new();
    let mut open = Vec::new();
    open.extend((!tree.is_empty()).then_some(Next::All(0)));
    while let Some(next) = open.pop() {
        match next {
            Next::InPlane(at) => out.append(&mut tree[at].on),
            Next::All(at) => {
                let node = &tree[at];
                // The half-space without the eye is farther away: it comes first.
                let (first, second) = match node.normal.dot(eye) + node.offset >= 0.0 {
                    true => (node.back, node.front),
                    false => (node.front, node.back),
                };
                open.extend(second.map(Next::All));
                open.push(Next::InPlane(at));
                open.extend(first.map(Next::All));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use bae_model::PrimPath;

    use super::*;
    use crate::camera::Camera;

    fn solid(name: &str) -> RenderLayer {
        RenderLayer::new(
            PrimPath::new(&format!("/comps/c/layers/{name}")).unwrap(),
            LayerContent::Solid {
                color: [1.0; 4],
                width: 10,
                height: 10,
            },
        )
    }

    fn three_d(name: &str) -> RenderLayer {
        let mut l = solid(name);
        l.matrix_3d = Some(DMat4::IDENTITY);
        l
    }

    #[test]
    fn segments_group_contiguous_3d_layers() {
        // Top first: a(3D) b(3D) null(2D, no pixels) c(2D) d(3D) e(3D, hidden) f(3D)
        let mut null = solid("null");
        null.content = LayerContent::None;
        let mut hidden = three_d("e");
        hidden.visible = false;
        let layers = vec![
            three_d("a"),
            three_d("b"),
            null,
            solid("c"),
            three_d("d"),
            hidden,
            three_d("f"),
        ];
        assert_eq!(
            segments(&layers),
            vec![
                Segment::Group(vec![6, 4]),
                Segment::Layer(3),
                Segment::Group(vec![1, 0]),
            ]
        );
        // Adjustment layers break groups even when 3D.
        let mut adj = three_d("adj");
        adj.adjustment = true;
        adj.content = LayerContent::None;
        let layers = vec![three_d("a"), adj, three_d("b")];
        assert_eq!(
            segments(&layers),
            vec![
                Segment::Group(vec![2]),
                Segment::Layer(1),
                Segment::Group(vec![0]),
            ]
        );
    }

    #[test]
    fn segments_sort_3d_precomps_with_other_layers() {
        let mut pre = three_d("pre");
        pre.content = LayerContent::Comp(std::sync::Arc::new(crate::RenderComp::new(
            PrimPath::new("/comps/inner").unwrap(),
            10,
            10,
        )));
        let layers = vec![three_d("a"), pre.clone(), three_d("b")];
        assert_eq!(segments(&layers), vec![Segment::Group(vec![2, 1, 0])]);
        // With a track matte it is flattened and composited on its own.
        let mut matted = pre;
        matted.track_matte = Some(crate::TrackMatte {
            layer: 0,
            mode: crate::TrackMatteMode::Alpha,
        });
        let layers = vec![three_d("a"), matted, three_d("b")];
        assert_eq!(
            segments(&layers),
            vec![
                Segment::Group(vec![2]),
                Segment::Group(vec![1]),
                Segment::Group(vec![0]),
            ]
        );
    }

    #[test]
    fn visible_part_clips_near_plane_and_canvas() {
        let cam = Camera::default_for(100, 100, 1.0);
        // A layer receding from z = 0 at its left edge through the camera plane.
        let m = DMat4::from_translation(DVec3::new(0.0, 0.0, 0.0))
            * DMat4::from_rotation_y(-80f64.to_radians());
        let h = Homography(cam.plane_homography(&m, DVec2::splat(100.0)));
        let rect = Rect::from_size(1000.0, 100.0);
        let canvas = Rect::from_size(100.0, 100.0);
        let poly = h.visible(&rect, &canvas, crate::camera::NEAR);
        assert!(poly.len() >= 3);
        for p in &poly {
            assert!(h.w(*p) >= crate::camera::NEAR - 1e-9);
            let q = h.map(*p).unwrap();
            assert!(q.x > -1e-6 && q.x < 100.0 + 1e-6, "{q}");
        }
        // Affine maps: just the canvas.
        let a = Homography::from_affine(&DAffine2::from_translation(DVec2::new(-50.0, 0.0)));
        let poly = a.visible(&Rect::from_size(100.0, 10.0), &canvas, 0.0);
        let b = points_bounds(&poly);
        assert!((b.x0 - 50.0).abs() < 1e-9 && (b.x1 - 100.0).abs() < 1e-9);
        assert!(a.as_affine().is_some());
        assert!(h.as_affine().is_none());
    }

    #[test]
    fn axis_scales_halve_at_double_distance() {
        let cam = Camera::default_for(100, 100, 1.0);
        let m = DMat4::from_translation(DVec3::new(0.0, 0.0, cam.zoom));
        let h = Homography(cam.plane_homography(&m, DVec2::splat(100.0)));
        let s = h.axis_scales_at(DVec2::new(30.0, 70.0));
        assert!((s - DVec2::splat(0.5)).length() < 1e-12, "{s}");
    }

    fn plate(z: f64, rot_y: f64) -> Plate {
        Plate {
            matrix: DMat4::from_translation(DVec3::new(0.0, 0.0, z))
                * DMat4::from_rotation_y(rot_y.to_radians())
                * DMat4::from_translation(DVec3::new(-50.0, -50.0, 0.0)),
            rect: Rect::from_size(100.0, 100.0),
        }
    }

    const EYE: DVec3 = DVec3::new(0.0, 0.0, -1000.0);

    fn from(eye: DVec3, turned: f64) -> View {
        let world = DMat4::from_translation(eye) * DMat4::from_rotation_y(turned);
        View::of(&Camera::new(world, 1000.0), false)
    }

    fn view() -> View {
        from(EYE, 0.0)
    }

    #[test]
    fn parallel_layers_sort_by_depth_not_stack() {
        // Bottom-of-stack plate is nearest the camera: it must be drawn last.
        let order = depth_order(
            &[plate(-100.0, 0.0), plate(0.0, 0.0), plate(100.0, 0.0)],
            &view(),
        );
        let items: Vec<usize> = order.iter().map(|f| f.item).collect();
        assert_eq!(items, vec![2, 1, 0]);
        assert!(order.iter().all(|f| f.clips.is_empty()));
        // Seen from behind the order flips.
        let order = depth_order(
            &[plate(-100.0, 0.0), plate(0.0, 0.0)],
            &from(DVec3::new(0.0, 0.0, 1000.0), std::f64::consts::PI),
        );
        assert_eq!(order.iter().map(|f| f.item).collect::<Vec<_>>(), vec![0, 1]);
    }

    #[test]
    fn coplanar_layers_keep_stacking_order() {
        let order = depth_order(
            &[plate(0.0, 0.0), plate(0.0, 0.0), plate(0.0, 0.0)],
            &view(),
        );
        assert_eq!(
            order.iter().map(|f| f.item).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
    }

    #[test]
    fn intersecting_layers_are_split() {
        // A flat plate and one turned 45° about y through the same centre.
        let plates = [plate(0.0, 0.0), plate(0.0, 45.0)];
        let order = depth_order(&plates, &view());
        assert_eq!(order.len(), 3, "{order:?}");
        // The turned plate is cut in two at its centre line x = 50. (AE has the cut a pixel
        // to the right there: its right side is the nearer one.)
        let cut: Vec<&Fragment> = order.iter().filter(|f| f.item == 1).collect();
        assert_eq!(cut.len(), 2);
        for f in &cut {
            let [a, b, c, _] = f.clips[0];
            assert!((b.abs()) < 1e-9 && (a.abs() - 1.0).abs() < 1e-9);
            let x = -c / a;
            assert!(x > 51.2 && x < 51.4, "{x}");
        }
        // Back half (left side, x < 50, which is pushed away from the eye)
        // first, then the flat plate, then the front half.
        let first = &order[0];
        let last = &order[2];
        assert_eq!((first.item, order[1].item, last.item), (1, 0, 1));
        let side = |f: &Fragment, x: f64| f.clips[0][0] * x + f.clips[0][2];
        assert!(side(first, 0.0) > 0.0, "{first:?}");
        assert!(side(last, 100.0) > 0.0, "{last:?}");
    }

    /// Where a ray from [`EYE`] hits `plate`: how far away, and where on it.
    fn hit(plate: &Plate, ray: DVec3) -> Option<(f64, DVec2)> {
        let back = plate.matrix.inverse();
        let (eye, ray) = (back.transform_point3(EYE), back.transform_vector3(ray));
        let away = -eye.z / ray.z;
        let at = (eye + ray * away).truncate();
        let r = &plate.rect;
        let inside = at.x > r.x0 && at.x < r.x1 && at.y > r.y0 && at.y < r.y1;
        (away.is_finite() && away > 0.0 && inside).then_some((away, at))
    }

    /// Cards in a row, each turned its own way, that never touch: none is cut, and all are
    /// drawn from the farthest to the nearest.
    #[test]
    fn layers_that_do_not_touch_are_not_cut() {
        let plates: Vec<Plate> = (0..60)
            .map(|i| plate(f64::from((i * 37) % 60) * 120.0, f64::from(i * 41)))
            .collect();
        let bounds = vec![IRect::new(0, 0, 100, 100); plates.len()];
        let order = draw_order(&plates, &bounds, &view());
        assert_eq!(order.len(), plates.len());
        assert!(order.iter().all(|f| f.clips.is_empty()));
        let middle = |f: &Fragment| {
            plates[f.item]
                .matrix
                .transform_point3(DVec3::new(50.0, 50.0, 0.0))
                .z
        };
        assert!(order.windows(2).all(|w| middle(&w[0]) > middle(&w[1])));
    }

    /// A few cards anywhere, some through each other: along any ray they are drawn from the
    /// farthest to the nearest.
    #[test]
    fn a_ray_meets_layers_in_their_order() {
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
        let mut random = |from: f64, to: f64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            from + (to - from) * ((seed >> 11) as f64 / (1u64 << 53) as f64)
        };
        let (mut rays, mut cut) = (0, 0);
        for _ in 0..400 {
            let plates: Vec<Plate> = (0..5)
                .map(|_| Plate {
                    matrix: DMat4::from_translation(DVec3::new(
                        random(-150.0, 150.0),
                        random(-150.0, 150.0),
                        random(-300.0, 300.0),
                    )) * DMat4::from_rotation_y(random(-1.4, 1.4))
                        * DMat4::from_rotation_x(random(-1.4, 1.4))
                        * DMat4::from_translation(DVec3::new(-150.0, -100.0, 0.0)),
                    rect: Rect::from_size(300.0, 200.0),
                })
                .collect();
            // On a screen through the origin.
            let bounds: Vec<IRect> = (plates.iter())
                .map(|p| {
                    let on = p.rect.corners().map(|c| {
                        let v = p.matrix.transform_point3(c.extend(0.0)) - EYE;
                        v.truncate() * 1000.0 / v.z
                    });
                    let r = points_bounds(&on);
                    let [x0, y0] = [r.x0, r.y0].map(|v| v.floor() as i32);
                    IRect::new(x0, y0, r.x1.ceil() as i32, r.y1.ceil() as i32)
                })
                .collect();
            let order = draw_order(&plates, &bounds, &view());
            cut += order.len() - plates.len();
            for _ in 0..40 {
                let at = [random(-250.0, 250.0), random(-250.0, 250.0)];
                let hits = |right: f64, down: f64| {
                    let ray = DVec3::new(at[0] + right, at[1] + down, 1000.0);
                    let ray = ray.normalize();
                    let mut hits: Vec<(f64, usize, DVec2)> = (plates.iter().enumerate())
                        .filter_map(|(item, p)| hit(p, ray).map(|(away, on)| (away, item, on)))
                        .collect();
                    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
                    hits
                };
                let through = hits(0.0, 0.0);
                // (A seam is up to a pixel to the right and down of where the layers meet, and
                // the higher layer has a little more.)
                let items = |hits: &[(f64, usize, DVec2)]| -> Vec<usize> {
                    hits.iter().map(|h| h.1).collect()
                };
                let around = [(-1.5, 0.0), (0.0, -1.5), (-1.5, -1.5), (0.5, 0.5)];
                let same = |(x, y): (f64, f64)| items(&hits(x, y)) == items(&through);
                let apart = through.windows(2).all(|w| w[0].0 - w[1].0 > 0.5);
                if !apart || !around.into_iter().all(same) {
                    continue;
                }
                let drawn = |(_, item, at): &(f64, usize, DVec2)| {
                    let shows = |f: &Fragment| {
                        let sides = |c: &[f64; 4]| c[0] * at.x + c[1] * at.y + c[2] >= 0.0;
                        f.item == *item && f.clips.iter().all(sides)
                    };
                    order
                        .iter()
                        .rposition(shows)
                        .expect("a piece of each shows")
                };
                let drawn: Vec<usize> = through.iter().map(drawn).collect();
                rays += usize::from(through.len() > 1);
                assert!(drawn.is_sorted(), "{through:?}: {drawn:?}");
            }
        }
        assert!(rays > 2000 && cut > 100, "{rays} rays, {cut} cuts");
    }

    #[test]
    fn clip_budget_limits_fragments() {
        // Many layers fanned around the same axis all intersect each other.
        let plates: Vec<Plate> = (0..12).map(|i| plate(0.0, f64::from(i) * 15.0)).collect();
        let order = depth_order(&plates, &view());
        assert!(order.len() <= plates.len() * 5 + 16, "{}", order.len());
        assert!(order.iter().all(|f| f.clips.len() <= MAX_CLIPS));
        // Every layer is still drawn.
        for i in 0..plates.len() {
            assert!(order.iter().any(|f| f.item == i));
        }
    }

    /// Each behind the last: the tree is as deep as there are layers, the stack is not.
    #[test]
    fn thousands_one_behind_the_other() {
        let plates: Vec<Plate> = (0..4000).map(|i| plate(f64::from(i) * 0.01, 0.0)).collect();
        let run = std::thread::Builder::new().stack_size(128 << 10);
        let order = run.spawn(move || depth_order(&plates, &view())).unwrap();
        let order: Vec<usize> = order.join().unwrap().iter().map(|f| f.item).collect();
        assert!(order.iter().copied().eq((0..4000).rev()), "{order:?}");
    }

    /// Two layers of 300 × 200 in the middle of a comp, the higher one `apart` behind the
    /// lower one, both turned by `degrees`: the one that is drawn last.
    fn nearest(camera: &Camera, middle: DVec3, apart: f64, degrees: f64) -> usize {
        let turned = DMat4::from_translation(middle) * DMat4::from_rotation_y(degrees.to_radians());
        let plates = [0.0, apart].map(|z| Plate {
            matrix: turned * DMat4::from_translation(DVec3::new(-150.0, -100.0, z)),
            rect: Rect::from_size(300.0, 200.0),
        });
        let bounds = [IRect::new(0, 0, 400, 300); 2];
        let order = draw_order(&plates, &bounds, &View::of(camera, false));
        assert_eq!(order.len(), 2, "not cut");
        order[1].item
    }

    /// Parallel layers are in their order however little apart; in one plane the stack
    /// decides. As AE 26.2.1 draws them, facing the camera, turned, and from behind.
    #[test]
    fn parallel_layers_are_in_order_however_near() {
        let camera = Camera::default_for(400, 300, 1.0);
        let middle = DVec3::new(200.0, 150.0, 0.0);
        for degrees in [0.0, 45.0, 80.0, 135.0, 180.0] {
            for apart in [0.0001, 0.001, 0.01, 0.1, 0.5, 0.99, 1.0, 1.01, 2.0] {
                let behind = usize::from(degrees > 90.0);
                let at = format!("{apart} apart, turned by {degrees}");
                assert_eq!(nearest(&camera, middle, apart, degrees), behind, "{at}");
                assert_eq!(
                    nearest(&camera, middle, -apart, degrees),
                    1 - behind,
                    "{at}"
                );
            }
            assert_eq!(nearest(&camera, middle, 0.0, degrees), 1, "{degrees}");
        }
        // What is too little for AE, too.
        assert_eq!(nearest(&camera, middle, 0.00001, 0.0), 1);
        let far = DVec3::new(200.0, 150.0, 4000.0);
        assert_eq!(nearest(&camera, far, 0.001, 0.0), 1);
        // A view without perspective tells them apart as well.
        let front = Camera::orthographic(crate::camera::OrthoView::Front, middle, 1.0);
        assert_eq!(nearest(&front, middle, 0.5, 0.0), 0);
        assert_eq!(nearest(&front, middle, 0.0, 0.0), 1);
    }

    /// Layers that lie in one plane, their places worked out through parents that are turned,
    /// moved and scaled (or a collapsed pre-comp), and through the way back from the comp to the
    /// parent, as an expression goes: each a little off by rounding, and still the stack decides.
    #[test]
    fn rounding_does_not_take_layers_out_of_their_plane() {
        let mut seed = 0x2545_F491_4F6C_DD1D_u64;
        let mut random = |from: f64, to: f64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            from + (to - from) * ((seed >> 11) as f64 / (1u64 << 53) as f64)
        };
        let camera = Camera::default_for(1920, 1080, 1.0);
        let mut off = 0;
        for _ in 0..500 {
            let mut turned =
                DMat4::from_translation(DVec3::new(960.0, 540.0, random(-900.0, 3000.0)));
            for _ in 0..3 {
                turned *= DMat4::from_rotation_y(random(-3.0, 3.0))
                    * DMat4::from_rotation_x(random(-3.0, 3.0))
                    * DMat4::from_scale(DVec3::splat(random(0.3, 1.7)))
                    * DMat4::from_translation(DVec3::new(
                        random(-90.0, 90.0),
                        random(-90.0, 90.0),
                        random(-90.0, 90.0),
                    ));
            }
            let back = turned.inverse();
            let plates: Vec<Plate> = (0..6)
                .map(|i| {
                    let at = DVec3::new(random(-300.0, 300.0), random(-300.0, 300.0), 0.0);
                    let at = match i % 2 {
                        0 => at,
                        _ => back.transform_point3(turned.transform_point3(at)),
                    };
                    Plate {
                        matrix: turned
                            * DMat4::from_translation(at)
                            * DMat4::from_rotation_z(random(-3.0, 3.0))
                            * DMat4::from_translation(DVec3::new(-200.0, -200.0, 0.0)),
                        rect: Rect::from_size(400.0, 400.0),
                    }
                })
                .collect();
            let (normal, offset) = plane_of(&plates[0]).unwrap();
            let corner = plates[5]
                .matrix
                .transform_point3(DVec3::new(400.0, 0.0, 0.0));
            off += usize::from(normal.dot(corner) + offset != 0.0);
            let bounds = vec![IRect::new(0, 0, 1920, 1080); plates.len()];
            for order in [
                draw_order(&plates, &bounds, &View::of(&camera, false)),
                depth_order(&plates, &View::of(&camera, true)),
            ] {
                assert!(order.iter().map(|f| f.item).eq(0..6), "{order:?}");
                assert!(order.iter().all(|f| f.clips.is_empty()));
            }
        }
        assert!(off > 200, "only {off} of 500 were off at all");
    }

    /// Where the seam of two layers through each other is on the screen, the lower one turned by
    /// the first of `turns` (degrees about z, y, x) and the higher one by the second: how far from
    /// the middle of the comp, towards `at` degrees (0 right, 90 down).
    fn seam(camera: &Camera, middle: DVec3, turns: [DVec3; 2], at: f64, advanced: bool) -> f64 {
        let plates = turns.map(|turn| Plate {
            matrix: DMat4::from_translation(middle)
                * DMat4::from_rotation_z(turn.x.to_radians())
                * DMat4::from_rotation_y(turn.y.to_radians())
                * DMat4::from_rotation_x(turn.z.to_radians())
                * DMat4::from_translation(DVec3::new(-150.0, -150.0, 0.0)),
            rect: Rect::from_size(300.0, 300.0),
        });
        let order = depth_order(&plates, &View::of(camera, advanced));
        let cut = order.iter().find(|f| !f.clips.is_empty()).expect("cut");
        let [a, b, c, _] = cut.clips[0];
        // The two places of the cut beside the layer's middle, on the screen.
        let foot = DVec2::new(a, b) * -(a * 150.0 + b * 150.0 + c) + DVec2::splat(150.0);
        let size = DVec2::new(middle.x, middle.y) * 2.0;
        let on = [-40.0, 40.0].map(|along| {
            let p = foot + DVec2::new(-b, a) * along;
            let p = plates[cut.item].matrix.transform_point3(p.extend(0.0));
            camera.project(p, size).expect("in front") - size / 2.0
        });
        let to = DVec2::from_angle(at.to_radians());
        let [p, q] = on.map(|p| to.dot(p));
        assert!((p - q).abs() < 0.03, "slanted: {p} and {q}");
        (p + q) / 2.0
    }

    /// Where layers cut each other in AE 26.2.1 (measured in pictures of 8 bits, by how much
    /// of the pixels at the seam is of each).
    #[test]
    fn layers_cut_each_other_where_aes_do() {
        let (x, y) = (
            |d: f64| DVec3::new(0.0, 0.0, d),
            |d: f64| DVec3::new(0.0, d, 0.0),
        );
        let flat = DVec3::ZERO;
        let small = Camera::default_for(400, 300, 1.0);
        let middle = DVec3::new(200.0, 150.0, 0.0);
        let near = |found: f64, aes: f64, what: &str| {
            assert!((found - aes).abs() < 0.02, "{what}: {found}, in AE {aes}");
        };
        for (lower, higher, at, aes) in [
            (flat, y(2.0), 0.0, -0.592),
            (flat, y(5.0), 0.0, 0.365),
            (flat, y(10.0), 0.0, 0.682),
            (flat, y(45.0), 0.0, 0.941),
            (flat, y(85.0), 0.0, 0.992),
            (flat, y(-2.0), 0.0, 1.592),
            (flat, y(-10.0), 0.0, 0.32),
            (flat, y(-45.0), 0.0, 0.059),
            (y(2.0), flat, 0.0, 2.588),
            (y(10.0), flat, 0.0, 1.314),
            (y(45.0), flat, 0.0, 1.055),
            (y(-2.0), flat, 0.0, -1.592),
            (y(-45.0), flat, 0.0, -0.055),
            (flat, x(-10.0), 90.0, 0.682),
            (flat, x(-2.0), 90.0, -0.592),
            (flat, x(10.0), 90.0, 0.32),
            (x(-10.0), flat, 90.0, 1.314),
            (x(10.0), flat, 90.0, -0.314),
            (y(-45.0), y(45.0), 0.0, 0.475),
            (y(45.0), y(-45.0), 0.0, 0.525),
            (y(30.0), y(50.0), 0.0, 0.906),
            (y(50.0), y(30.0), 0.0, 1.090),
        ] {
            let what = format!("{higher} through {lower}");
            near(seam(&small, middle, [lower, higher], at, false), aes, &what);
        }
        // Advanced 3D cuts them where they meet, whichever is higher.
        for turns in [
            [flat, y(5.0)],
            [flat, y(-45.0)],
            [y(5.0), flat],
            [y(-45.0), y(45.0)],
        ] {
            let found = seam(&small, middle, turns, 0.0, true);
            assert!(found.abs() < 1e-6, "{turns:?}: {found}");
        }
        // A seam in every direction: towards the nearer half, less what the higher one gets.
        for (degrees, aes) in [
            (0.0, 0.997),
            (15.0, 1.222),
            (30.0, 1.363),
            (45.0, 1.413),
            (75.0, 1.222),
            (105.0, 0.964),
            (135.0, 0.706),
            (165.0, 0.256),
            (180.0, -0.003),
            (225.0, -0.001),
            (270.0, -0.003),
            (315.0, 0.706),
        ] {
            let turned = DVec3::new(degrees, 45.0, 0.0);
            let square = Camera::default_for(400, 400, 1.0);
            let middle = DVec3::new(200.0, 200.0, 0.0);
            let found = seam(&square, middle, [flat, turned], degrees, false);
            near(found, aes - 0.0555, &format!("a seam at {degrees}"));
        }
        // From a wider comp's camera, through other lenses, and nearer to the camera.
        let wide = Camera::default_for(1920, 300, 1.0);
        let at = DVec3::new(960.0, 150.0, 0.0);
        near(
            seam(&wide, at, [flat, y(2.0)], 0.0, false),
            -6.639,
            "1920 wide",
        );
        near(
            seam(&wide, at, [y(2.0), flat], 0.0, false),
            8.635,
            "1920 wide",
        );
        for zoom in [200.0, 2000.0] {
            let eye = DVec3::new(200.0, 150.0, -555.5556);
            let lens = Camera::new(DMat4::from_translation(eye), zoom);
            near(
                seam(&lens, middle, [y(2.0), flat], 0.0, false),
                2.588,
                "a lens",
            );
        }
        let closer = middle - DVec3::Z * 300.0;
        near(
            seam(&small, closer, [y(2.0), flat], 0.0, false),
            1.729,
            "closer",
        );
    }

    /// In one plane, turned from the camera or not, the stack is the order.
    #[test]
    fn layers_in_one_plane_keep_the_stacks_order() {
        let turned = DMat4::from_translation(DVec3::new(0.0, 0.0, 50.0))
            * DMat4::from_rotation_y(0.8)
            * DMat4::from_rotation_x(-0.4);
        let plates: Vec<Plate> = (0..50)
            .map(|i| Plate {
                matrix: turned
                    * DMat4::from_translation(DVec3::new(f64::from(i * 37 % 50), 0.0, 0.0)),
                rect: Rect::from_size(40.0, 40.0),
            })
            .collect();
        let bounds = vec![IRect::new(-100, -100, 100, 100); plates.len()];
        let order = draw_order(&plates, &bounds, &view());
        assert!(order.iter().map(|f| f.item).eq(0..50));
        assert!(order.iter().all(|f| f.clips.is_empty()));
    }
}
