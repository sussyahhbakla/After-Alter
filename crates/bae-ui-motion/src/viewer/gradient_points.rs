//! A shape's gradients in the viewer (AE 26.2.1): while a shape group, a gradient in it or one of
//! their properties is selected, a dot at the gradient's Start Point and one at its End Point,
//! with a line between them (dashed for a stroke's), and a ring where a radial one's highlight
//! is. The Selection tool drags them, one undo step each.

use bae_anim::glam::{DMat4, DVec2};
use bae_anim::{EvaluatedComp, EvaluatedLayer, EvaluatedPrim};
use bae_model::{PrimPath, PrimType, Time, Value};
use bae_motion::query;
use bae_ui::PanelContext;
use bae_ui::theme;
use egui::{Color32, CursorIcon, Painter, Pos2, Response, Shape, Stroke, Ui};
use serde_json::json;

use super::effect_points::{Plane, PointsFrame};
use super::prefs::ViewerPrefs;
use crate::common;
use crate::render::{self, View};
use crate::session::SharedSession;
use crate::tools::Tool;

/// How far (points) from a dot it is still caught.
const HIT: f32 = 8.0;
const DOT: f32 = 3.5;
/// Whose preview a drag's is ([`crate::session::KeyPreview`]).
const OWNER: &str = "gradient points";
const RING: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Start,
    End,
    Highlight,
}

/// A gradient of the selection, in its group's space.
#[derive(Clone)]
struct Gradient {
    item: PrimPath,
    plane: Plane,
    stroke: bool,
    start: DVec2,
    end: DVec2,
    /// Highlight Length (0-1) and Angle (degrees), if it is radial.
    highlight: Option<(f64, f64)>,
    color: Color32,
}

impl Gradient {
    fn at(&self, part: Part) -> DVec2 {
        match part {
            Part::Start => self.start,
            Part::End => self.end,
            Part::Highlight => {
                let (length, angle) = self.highlight.unwrap_or_default();
                let turn = DVec2::from_angle(angle.to_radians());
                self.start + turn.rotate(self.end - self.start) * length
            }
        }
    }

    fn on_screen(&self, view: &View, part: Part) -> Option<Pos2> {
        let p = self.plane.seen(view, self.at(part).extend(0.0))?;
        Some(view.to_screen(p))
    }

    /// `part` dragged by `by`: what changes, the attribute first that the drag is of.
    fn dragged(&self, part: Part, mut by: DVec2, shift: bool) -> Vec<(&'static str, Value)> {
        if part != Part::Highlight {
            if shift {
                // Along the longer way only.
                if by.x.abs() >= by.y.abs() {
                    by.y = 0.0;
                } else {
                    by.x = 0.0;
                }
            }
            let attr = match part {
                Part::Start => "start_point",
                _ => "end_point",
            };
            return vec![(attr, Value::Vec2((self.at(part) + by).to_array()))];
        }
        let (radius, to) = (self.end - self.start, self.at(part) + by - self.start);
        if radius.length() < 1e-6 {
            return Vec::new();
        }
        let length = (to.length() / radius.length()).min(1.0) * 100.0;
        let mut angle = radius.angle_to(to).to_degrees();
        if !angle.is_finite() {
            angle = 0.0;
        }
        if shift {
            // On the line, before the start or after it.
            angle = if angle.abs() < 90.0 { 0.0 } else { 180.0 };
        }
        vec![
            ("highlight_length", Value::Float(length)),
            ("highlight_angle", Value::Float(angle)),
        ]
    }
}

struct Drag {
    of: Gradient,
    part: Part,
    from: DVec2,
}

#[derive(Default)]
pub(crate) struct GradientPoints {
    drag: Option<Drag>,
}

/// The shape groups of the selection: the selected ones and those around what else is selected.
fn groups(cx: &PanelContext<'_>, session: &SharedSession) -> Vec<PrimPath> {
    let s = session.lock();
    let groups = s
        .selected_groups
        .iter()
        .filter_map(|g| crate::session::group_prim(g));
    let props = s.selected_props.iter().map(|(p, _)| p.clone());
    let around = |path: PrimPath| {
        let mut at = Some(path);
        while let Some(path) = at {
            let ty = cx.stage.prim(&path)?.prim_type()?.clone();
            if ty == PrimType::SHAPE_GROUP {
                return Some(path);
            }
            at = path.parent();
        }
        None
    };
    groups.chain(props).filter_map(around).collect()
}

fn find(
    items: &[EvaluatedPrim],
    groups: &[PrimPath],
    layer: &EvaluatedLayer,
    m: DMat4,
    inside: bool,
    color: Color32,
    out: &mut Vec<Gradient>,
) {
    for item in items {
        let inside = inside || groups.contains(&item.path);
        let is = |ty: PrimType| item.prim_type.as_ref() == Some(&ty);
        let stroke = is(PrimType::GRADIENT_STROKE);
        if (stroke || is(PrimType::GRADIENT_FILL)) && inside {
            if item.get("enabled") == Some(&Value::Bool(false)) {
                continue;
            }
            let point = |attr: &str, d: [f64; 2]| match item.get(attr) {
                Some(Value::Vec2(v)) => DVec2::from_array(*v),
                _ => DVec2::from_array(d),
            };
            let number = |attr: &str| item.f64(attr).unwrap_or(0.0);
            let radial = item.get("gradient_type").and_then(|v| v.as_str()) == Some("radial");
            let scale = point("gradient_scale", [100.0; 2]) / 100.0;
            let turned = DMat4::from_rotation_z(number("gradient_rotation").to_radians())
                * DMat4::from_scale(scale.extend(1.0));
            out.push(Gradient {
                item: item.path.clone(),
                plane: Plane::inside(layer, m * turned),
                stroke,
                start: point("start_point", [0.0; 2]),
                end: point("end_point", [100.0, 0.0]),
                highlight: radial.then(|| {
                    (
                        number("highlight_length") / 100.0,
                        number("highlight_angle"),
                    )
                }),
                color,
            });
            continue;
        }
        let m = if is(PrimType::SHAPE_GROUP) {
            m * render::group_matrix(item)
        } else {
            m
        };
        find(&item.children, groups, layer, m, inside, color, out);
    }
}

fn paint(painter: &Painter, view: &View, g: &Gradient) {
    let [Some(a), Some(b)] = [Part::Start, Part::End].map(|p| g.on_screen(view, p)) else {
        return;
    };
    let line = Stroke::new(1.0, g.color.gamma_multiply(0.6));
    if g.stroke {
        painter.extend(Shape::dashed_line(&[a, b], line, 8.0, 8.0));
    } else {
        painter.line_segment([a, b], line);
    }
    for p in [a, b] {
        painter.circle_filled(p, DOT, g.color);
    }
    if g.highlight.is_some()
        && let Some(at) = g.on_screen(view, Part::Highlight)
    {
        painter.circle_stroke(at, RING, Stroke::new(1.0, g.color));
    }
}

/// The drag is over without an end of its own: the picture is the project's again.
fn drop_drag(state: &mut GradientPoints, session: &SharedSession) {
    if state.drag.take().is_some() {
        let mut s = session.lock();
        let unfinished = |k: &crate::session::KeyPreview| k.owner == OWNER && k.committed.is_none();
        if s.key_preview.as_ref().is_some_and(unfinished) {
            s.key_preview = None;
        }
    }
}

/// Shows `item` with these values at `now`, and sets them when the drag has `ended`.
fn show(
    cx: &mut PanelContext<'_>,
    session: &SharedSession,
    item: &PrimPath,
    values: Vec<(&'static str, Value)>,
    now: Time,
    ended: bool,
) {
    if values.is_empty() {
        return;
    }
    let time = query::to_key_time(cx.stage, item, now);
    let auto_key = session.lock().auto_key;
    let edits: Vec<_> = (values.iter())
        .map(|(attr, value)| json!({"path": item, "attr": attr, "time": time, "value": value}))
        .collect();
    let spec = |(attr, value): (&'static str, Value)| {
        let set = bae_motion::keys::spec_with_value_at;
        bae_anim::AttrOverride {
            prim: item.clone(),
            attr: attr.into(),
            spec: set(cx.stage, item, attr, time, value, auto_key),
        }
    };
    let committed = ended.then(|| (cx.stage.revision(), std::time::Instant::now()));
    session.lock().key_preview = Some(crate::session::KeyPreview {
        owner: OWNER,
        specs: values.into_iter().map(spec).collect(),
        committed,
    });
    if ended {
        cx.invoke_with(
            "attr.set_many",
            json!({"edits": edits, "auto_key": auto_key}),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn frame(
    state: &mut GradientPoints,
    ui: &Ui,
    resp: &Response,
    cx: &mut PanelContext<'_>,
    session: &SharedSession,
    comp: &EvaluatedComp,
    view: &View,
    tool: Tool,
    painter: &Painter,
    prefs: &ViewerPrefs,
    now: Time,
) -> PointsFrame {
    let mut out = PointsFrame {
        owns: false,
        cursor: None,
    };
    let groups = groups(cx, session);
    if groups.is_empty() {
        drop_drag(state, session);
        return out;
    }
    let mut gradients = Vec::new();
    let layers = session.lock().selected_layers.clone();
    for layer in common::layers_in(comp, &layers) {
        if query::is_locked(cx.stage, &layer.path) {
            continue;
        }
        let label = (cx.stage.prim(&layer.path))
            .and_then(|v| query::static_value(&v, "label"))
            .and_then(|v| v.as_f64())
            .map_or(8, |v| v as usize);
        let color = prefs.handle_color(theme::label_color(label));
        let all = &layer.contents;
        find(
            all,
            &groups,
            layer,
            DMat4::IDENTITY,
            false,
            color,
            &mut gradients,
        );
    }
    for g in &gradients {
        paint(painter, view, g);
    }
    let there = |d: &Drag| gradients.iter().any(|g| g.item == d.of.item);
    if tool != Tool::Selection || !state.drag.as_ref().is_none_or(there) {
        drop_drag(state, session);
    }
    if tool != Tool::Selection {
        return out;
    }
    let near = |p: Pos2| {
        let parts = [
            (Part::Start, HIT),
            (Part::End, HIT),
            (Part::Highlight, RING + 2.0),
        ];
        parts.into_iter().find_map(|(part, hit)| {
            let mut of = gradients.iter().rev();
            let g = of.find(|g| {
                let there = part != Part::Highlight || g.highlight.is_some();
                there
                    && g.on_screen(view, part)
                        .is_some_and(|at| at.distance(p) <= hit)
            })?;
            Some((g, part))
        })
    };
    if state.drag.is_none() {
        let (pressed, origin) =
            ui.input(|i| (i.pointer.primary_pressed(), i.pointer.press_origin()));
        if let Some(origin) = origin.filter(|_| resp.hovered())
            && (pressed || resp.drag_started_by(egui::PointerButton::Primary))
            && let Some((g, part)) = near(origin)
            && let Some(from) = g.plane.under(view, origin, 0.0)
        {
            state.drag = Some(Drag {
                of: g.clone(),
                part,
                from: from.truncate(),
            });
        }
    }
    let Some(d) = &state.drag else {
        let over = resp.hover_pos().and_then(near);
        out.cursor = over.map(|_| CursorIcon::Move);
        return out;
    };
    out.owns = true;
    out.cursor = Some(CursorIcon::Move);
    let released = !ui.input(|i| i.pointer.primary_down());
    let at = resp.interact_pointer_pos().or(resp.hover_pos());
    let to = at.and_then(|p| d.of.plane.under(view, p, 0.0));
    if let Some(to) = to
        && (resp.dragged() || resp.drag_stopped())
    {
        let shift = ui.input(|i| i.modifiers.shift);
        let values = d.of.dragged(d.part, to.truncate() - d.from, shift);
        show(cx, session, &d.of.item, values, now, released);
    }
    if released {
        // (What was set is not taken back.)
        drop_drag(state, session);
    }
    out
}
