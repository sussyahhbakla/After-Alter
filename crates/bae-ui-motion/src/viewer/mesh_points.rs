//! Mesh Warp's mesh over the picture (AE 26.2.1, docs/reference/ae/interaction/mesh-warp.md):
//! gray lines while the effect is selected. A click on a vertex selects it and shows its
//! handles, Shift adds and takes away, and a drag moves the selected vertices, or the one
//! handle; one undo step each.

use std::sync::Arc;

use bae_anim::glam::{DVec2, DVec3};
use bae_anim::{EvaluatedComp, EvaluatedLayer};
use bae_model::effect::mesh::{Mesh, P};
use bae_model::{PrimPath, Stage, Time, Value};
use bae_ui::PanelContext;
use egui::{Color32, Context, CursorIcon, Painter, Pos2, Rect, Response, Shape, Stroke, Ui, vec2};

use crate::common;
use crate::effects::warp_grid::{self, MESH};
use crate::render::{View, layer_bounds};
use crate::session::SharedSession;
use crate::tools::Tool;

use super::effect_points::{Plane, PointsFrame, Shown, in_comp};

const EFFECT: &str = "ADBE MESH WARP";
const ROWS: u32 = 1;
const COLUMNS: u32 = 2;
/// Pointer distance (points) that grabs a vertex or the tip of a handle.
const HIT: f32 = 6.0;
const LINES: Color32 = Color32::from_gray(179);

#[derive(Default)]
pub(super) struct MeshPoints {
    /// The effect whose vertices are selected, and which.
    effect: Option<PrimPath>,
    selected: Vec<usize>,
    drag: Option<Drag>,
}

/// What is being dragged: the selected vertices, or a handle of one.
struct Drag {
    /// The vertex and which of its points.
    grabbed: (usize, usize),
    /// The mesh when it began, and where the pointer was on the layer (0 to 1).
    start: Arc<Mesh>,
    from: P,
}

/// The mesh as the panel shows it.
struct Seen<'a> {
    effect: PrimPath,
    mesh: Arc<Mesh>,
    layer: &'a EvaluatedLayer,
    view: &'a View,
    /// The layer's corner and size.
    corner: DVec2,
    size: DVec2,
}

impl Seen<'_> {
    fn place(&self, p: P) -> Option<Pos2> {
        let at = self.corner + DVec2::from(p) * self.size;
        in_comp(self.layer, self.view, DVec3::new(at.x, at.y, 0.0)).map(|p| self.view.to_screen(p))
    }

    /// The place of the layer (0 to 1) that shows at `at`.
    fn under(&self, at: Pos2) -> Option<P> {
        let p = Plane::of(self.layer).under(self.view, at, 0.0)?;
        Some(((p.truncate() - self.corner) / self.size).to_array())
    }

    /// The nearest of `points` the pointer is on.
    fn hit(
        &self,
        at: Pos2,
        points: impl Iterator<Item = (usize, usize)>,
    ) -> Option<(usize, usize)> {
        points
            .filter_map(|(i, k)| Some((self.place(self.mesh.vertices[i][k])?.distance(at), (i, k))))
            .filter(|(far, _)| *far <= HIT)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, point)| point)
    }
}

/// The handles that go inwards: an edge leaves the vertex there.
fn handles(mesh: &Mesh, i: usize) -> impl Iterator<Item = (usize, usize)> + use<> {
    let [columns, rows] = mesh.size;
    let (c, r) = (i % columns, i / columns);
    let there = [r > 0, c + 1 < columns, r + 1 < rows, c > 0];
    (1..=4).filter(move |k| there[k - 1]).map(move |k| (i, k))
}

fn seen<'a>(
    (ctx, stage, now): (&Context, &Stage, Time),
    shown: &'a Shown,
    comp: &'a EvaluatedComp,
    view: &'a View,
) -> Option<Seen<'a>> {
    let mut layers = common::layers_in(comp, &shown.layers);
    layers.find_map(|layer| {
        let mine = |e: &&bae_anim::EvaluatedEffect| {
            e.match_name == EFFECT && shown.effects.contains(&e.path)
        };
        let effect = layer.effects.iter().find(mine)?;
        let count = |id| {
            let n = effect.param(id).and_then(Value::as_f64).unwrap_or(7.0);
            n.round().max(1.0) as usize
        };
        let cells = [count(COLUMNS), count(ROWS)];
        // (The effects of a text or a shape work in the size of the composition.)
        let own = (!layer.effects_in_comp_space()).then(|| layer_bounds(layer));
        let whole = DVec2::new(comp.width.into(), comp.height.into());
        let (low, high) = own.flatten().unwrap_or((DVec2::ZERO, whole));
        Some(Seen {
            effect: effect.path.clone(),
            mesh: warp_grid::mesh(ctx, stage, &effect.path, effect.param(MESH), cells, now),
            layer,
            view,
            corner: low,
            size: high - low,
        })
        .filter(|s| s.size.min_element() > 0.0)
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn frame(
    state: &mut MeshPoints,
    ui: &Ui,
    resp: &Response,
    cx: &mut PanelContext<'_>,
    session: &SharedSession,
    shown: &Shown,
    comp: &EvaluatedComp,
    view: &View,
    tool: Tool,
    painter: &Painter,
    now: Time,
) -> PointsFrame {
    let mut out = PointsFrame {
        owns: false,
        cursor: None,
    };
    let Some(seen) = seen((ui.ctx(), cx.stage, now), shown, comp, view) else {
        *state = MeshPoints::default();
        return out;
    };
    if state.effect.as_ref() != Some(&seen.effect) {
        *state = MeshPoints {
            effect: Some(seen.effect.clone()),
            ..MeshPoints::default()
        };
    }
    let count = seen.mesh.vertices.len();
    state.selected.retain(|i| *i < count);
    paint(painter, &seen, &state.selected);
    if tool != Tool::Selection {
        state.drag = None;
        return out;
    }
    let grab = |at: Pos2, selected: &[usize]| {
        // (A handle lies on top of what is under it.)
        let handles = selected.iter().flat_map(|i| handles(&seen.mesh, *i));
        (seen.hit(at, handles)).or_else(|| seen.hit(at, (0..count).map(|i| (i, 0))))
    };
    let (pressed, origin, shift, down) = ui.input(|i| {
        let p = &i.pointer;
        (
            p.primary_pressed(),
            p.press_origin(),
            i.modifiers.shift,
            p.primary_down(),
        )
    });
    if state.drag.is_none()
        && let Some(at) = origin.filter(|_| resp.hovered())
        && (pressed || resp.drag_started_by(egui::PointerButton::Primary))
    {
        match grab(at, &state.selected) {
            Some((i, k)) => {
                if k == 0 {
                    let known = state.selected.iter().position(|s| *s == i);
                    match known {
                        Some(n) if shift => _ = state.selected.remove(n),
                        Some(_) => {}
                        None => {
                            if !shift {
                                state.selected.clear();
                            }
                            state.selected.push(i);
                        }
                    }
                }
                state.drag = seen.under(at).map(|from| Drag {
                    grabbed: (i, k),
                    start: seen.mesh.clone(),
                    from,
                });
            }
            None if pressed => state.selected.clear(),
            None => {}
        }
    }
    if let Some(d) = &state.drag {
        out.owns = true;
        out.cursor = Some(CursorIcon::Move);
        let at = resp.interact_pointer_pos().or(resp.hover_pos());
        if (resp.dragged() || resp.drag_stopped())
            && let Some([x, y]) = at.and_then(|p| seen.under(p))
        {
            let by = [x - d.from[0], y - d.from[1]];
            let mut mesh = Mesh::clone(&d.start);
            match d.grabbed {
                (_, 0) => state.selected.iter().for_each(|i| mesh.move_vertex(*i, by)),
                (i, k) => mesh.move_handle(i, k, by, seen.size.to_array()),
            }
            warp_grid::put(ui.ctx(), cx, session, &seen.effect, now, mesh, !down);
        }
        if !down {
            state.drag = None;
        }
    } else if let Some(p) = resp.hover_pos()
        && grab(p, &state.selected).is_some()
    {
        out.cursor = Some(CursorIcon::Move);
    }
    out
}

fn paint(painter: &Painter, seen: &Seen<'_>, selected: &[usize]) {
    let stroke = Stroke::new(2.0, LINES);
    for edge in seen.mesh.edges() {
        painter.line(warp_grid::line(edge, |p| seen.place(p)), stroke);
    }
    for i in selected {
        let Some(at) = seen.place(seen.mesh.vertices[*i][0]) else {
            continue;
        };
        for (i, k) in handles(&seen.mesh, *i) {
            if let Some(tip) = seen.place(seen.mesh.vertices[i][k]) {
                painter.line_segment([at, tip], stroke);
                let corners = [(0.0, -5.0), (5.0, 0.0), (0.0, 5.0), (-5.0, 0.0)];
                let corners = corners.map(|(x, y)| tip + vec2(x, y)).to_vec();
                painter.add(Shape::convex_polygon(corners, LINES, Stroke::NONE));
            }
        }
        painter.rect_filled(Rect::from_center_size(at, vec2(8.0, 8.0)), 0.0, LINES);
    }
}
