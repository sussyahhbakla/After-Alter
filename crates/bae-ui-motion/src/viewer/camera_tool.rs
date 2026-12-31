//! The camera tools: Orbit (around the cursor, the scene or the camera's point
//! of interest), Pan (under the cursor, the point of interest) and Dolly
//! (towards the cursor, to the cursor, to the point of interest). With any of
//! them the middle button pans and the right button dollies.
//!
//! In Active Camera with a camera layer they move the camera layer (Position
//! and Point of Interest, one undo step per drag). Without one, and in Default,
//! they move the comp's default camera, which is in the project and in what is
//! rendered while no camera layer is on, one undo step per drag, too (AE
//! 26.2.1). The other views' cameras are the session's. Orthographic views pan
//! and dolly (zoom) but do not orbit.

use bae_anim::EvaluatedComp;
use bae_anim::glam::{DMat3, DMat4, DVec2, DVec3};
use bae_model::{PrimPath, Stage, Time, Value};
use bae_motion::query;
use bae_render::Camera;
use egui::{PointerButton, Pos2, Response, Ui, Vec2};
use serde_json::json;

use super::view3d::{View3d, ViewCamera, Views};
use crate::render::{self, View};
use crate::tools::Tool;

/// Orbit: degrees per point dragged.
const ORBIT_SPEED: f64 = 0.4;
/// Dolly: the distance shrinks by `exp(-DOLLY_SPEED)` per point dragged.
const DOLLY_SPEED: f64 = 0.005;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Orbit,
    Pan,
    /// Along the line to `pivot`, the point of interest following.
    Dolly,
    /// Towards the point of interest, which stays.
    DollyPoi,
}

/// What is moved.
enum Target {
    /// The session's camera of a view.
    View(View3d),
    /// A camera layer; `two_node`: it has a point of interest.
    Layer {
        path: PrimPath,
        parent: DMat4,
        two_node: bool,
    },
    /// The default camera of a comp.
    Comp { path: PrimPath, two_node: bool },
}

impl Target {
    /// The view its camera is of.
    fn view(&self) -> View3d {
        match self {
            Target::View(v) => *v,
            Target::Layer { .. } => View3d::Active,
            Target::Comp { .. } => View3d::Default,
        }
    }
}

pub(super) struct CameraDrag {
    target: Target,
    mode: Mode,
    start: ViewCamera,
    /// Orbit centre, the point that pans with the pointer, the dolly goal.
    pivot: DVec3,
    origin: Pos2,
    pub now: ViewCamera,
    /// A wheel dolly on the project's camera: notches add up into one gesture.
    wheel: Option<Wheel>,
}

/// Where a wheel dolly started, how far it has gone and its last notch.
#[derive(Clone, Copy, Debug)]
struct Wheel {
    at: Pos2,
    distance: f32,
    last: std::time::Instant,
}

/// A wheel dolly on the project's camera commits (one undo step) once the wheel
/// has rested this long; high-resolution wheels split a notch into events.
const WHEEL_REST: std::time::Duration = std::time::Duration::from_millis(300);

/// Position, point of interest and zoom of a perspective camera.
fn rig(c: ViewCamera) -> Option<(DVec3, DVec3, f64)> {
    match c {
        ViewCamera::Perspective {
            position,
            target,
            zoom,
        } => Some((position, target, zoom)),
        ViewCamera::Ortho { .. } => None,
    }
}

fn rotation(axis: DVec3, degrees: f64) -> DMat3 {
    DMat3::from_axis_angle(axis.normalize_or(DVec3::Y), degrees.to_radians())
}

impl CameraDrag {
    #[allow(clippy::too_many_arguments)]
    fn new(
        tool: Tool,
        button: PointerButton,
        views: &mut Views,
        comp_path: &PrimPath,
        comp: &EvaluatedComp,
        size: DVec2,
        view: &View,
        pos: Pos2,
        read_only: bool,
    ) -> Option<Self> {
        let (target, start) = match comp
            .camera
            .and_then(|i| comp.layers.get(i))
            .filter(|_| views.current == View3d::Active)
        {
            Some(l) => {
                let c = l.camera.as_ref()?;
                let parent = l
                    .parent
                    .map_or(DMat4::IDENTITY, |p| comp.layers[p].world_matrix);
                let position = c.world_matrix.w_axis.truncate();
                let target = if c.two_node {
                    parent.transform_point3(c.point_of_interest)
                } else {
                    position + c.world_matrix.z_axis.truncate().normalize() * c.zoom
                };
                let start = ViewCamera::Perspective {
                    position,
                    target,
                    zoom: c.zoom,
                };
                let target = Target::Layer {
                    path: l.path.clone(),
                    parent,
                    two_node: c.two_node,
                };
                (target, start)
            }
            None => {
                let kept = comp.default_camera.as_ref();
                let of_comp = matches!(views.current, View3d::Active | View3d::Default);
                let target = if of_comp && !read_only {
                    Target::Comp {
                        path: comp_path.clone(),
                        two_node: kept.is_none_or(|c| c.two_node),
                    }
                } else {
                    // A project that may only be read is looked at from elsewhere all the same.
                    if views.current == View3d::Active {
                        views.switch(View3d::Default);
                    }
                    Target::View(views.current)
                };
                let v = target.view();
                (target, views.view_camera(v, size, comp.pixel_aspect, kept))
            }
        };
        let mode = match (button, tool) {
            (PointerButton::Middle, _) => Mode::Pan,
            (PointerButton::Secondary, _) => Mode::Dolly,
            (_, Tool::OrbitCursor | Tool::OrbitScene | Tool::OrbitPoi) => Mode::Orbit,
            (_, Tool::PanCursor | Tool::PanPoi) => Mode::Pan,
            (_, Tool::DollyPoi) => Mode::DollyPoi,
            _ => Mode::Dolly,
        };
        if mode == Mode::Orbit && rig(start).is_none() {
            return None;
        }
        let camera = start.camera(target.view());
        let q = view.to_comp(pos);
        let poi = match start {
            ViewCamera::Perspective { target, .. } => target,
            ViewCamera::Ortho { centre, .. } => centre,
        };
        let depth = camera.view().transform_point3(poi).z;
        let under_cursor = camera.unproject(q, depth, size);
        let pivot = match tool {
            _ if button != PointerButton::Primary => under_cursor,
            Tool::OrbitScene => scene_centre(comp, size),
            Tool::OrbitPoi | Tool::PanPoi | Tool::DollyPoi => poi,
            _ => under_cursor,
        };
        Some(CameraDrag {
            target,
            mode,
            start,
            pivot,
            origin: pos,
            now: start,
            wheel: None,
        })
    }

    /// Follow the pointer at `pos`.
    fn update(&mut self, pos: Pos2, view: &View, size: DVec2, reverse_dolly: bool) {
        let d: Vec2 = pos - self.origin;
        let (dx, dy) = (f64::from(d.x), f64::from(d.y));
        let dolly = if reverse_dolly { -(dx + dy) } else { dx + dy };
        let camera = self.start.camera(self.target.view());
        let pivot = self.pivot;
        self.now = match (self.mode, self.start) {
            (
                Mode::Orbit,
                ViewCamera::Perspective {
                    position,
                    target,
                    zoom,
                },
            ) => {
                let right = camera.world.x_axis.truncate();
                let r = rotation(DVec3::Y, -dx * ORBIT_SPEED) * rotation(right, dy * ORBIT_SPEED);
                ViewCamera::Perspective {
                    position: pivot + r * (position - pivot),
                    target: pivot + r * (target - pivot),
                    zoom,
                }
            }
            (Mode::Orbit, ortho) => ortho,
            (Mode::Pan, start) => {
                let q0 = view.to_comp(self.origin);
                let q1 = view.to_comp(pos);
                let depth = camera.view().transform_point3(pivot).z;
                let w = camera.unproject(q1, depth, size) - camera.unproject(q0, depth, size);
                match start {
                    ViewCamera::Perspective {
                        position,
                        target,
                        zoom,
                    } => ViewCamera::Perspective {
                        position: position - w,
                        target: target - w,
                        zoom,
                    },
                    ViewCamera::Ortho { centre, scale } => ViewCamera::Ortho {
                        centre: centre - w,
                        scale,
                    },
                }
            }
            (Mode::Dolly | Mode::DollyPoi, ViewCamera::Ortho { centre, scale }) => {
                let s = scale * (DOLLY_SPEED * dolly).exp();
                ViewCamera::Ortho {
                    centre: pivot - (pivot - centre) * scale / s,
                    scale: s,
                }
            }
            (
                mode,
                ViewCamera::Perspective {
                    position,
                    target,
                    zoom,
                },
            ) => {
                let to = pivot - position;
                let distance = to.length();
                let mut step = distance * (1.0 - (-DOLLY_SPEED * dolly).exp());
                if mode == Mode::DollyPoi {
                    // Not past the point of interest.
                    step = step.min(distance - 1.0);
                }
                let w = to.normalize_or_zero() * step;
                ViewCamera::Perspective {
                    position: position + w,
                    target: if mode == Mode::DollyPoi {
                        target
                    } else {
                        target + w
                    },
                    zoom,
                }
            }
        };
    }

    /// The camera of the project's while it is dragged (the viewer shows it).
    pub fn project_camera(&self) -> Option<Camera> {
        (!matches!(self.target, Target::View(_))).then(|| self.now.camera(self.target.view()))
    }

    pub(super) fn paint_point(
        &self,
        painter: &egui::Painter,
        view: &View,
        mode: super::prefs::CameraPoint,
        pointer: Option<Pos2>,
    ) {
        use super::prefs::CameraPoint;
        if mode == CameraPoint::Hidden {
            return;
        }
        let Some(pivot) = view.project(self.pivot, true) else {
            return;
        };
        let ink = egui::Stroke::new(1.5, bae_ui::theme::color::ACCENT);
        painter.circle_stroke(pivot, 5.0, egui::Stroke::new(3.0, egui::Color32::BLACK));
        painter.circle_stroke(pivot, 5.0, ink);
        if mode == CameraPoint::Directional
            && let Some(pos) = pointer
        {
            let direction = pos - self.origin;
            if direction.length_sq() > 1.0 {
                painter.arrow(pivot, direction.normalized() * 17.0, ink);
            }
        }
    }

    /// The `attr.set_many` edits of the camera layer or the comp.
    fn commit(&self, stage: &Stage, time: Time) -> Vec<serde_json::Value> {
        let (Some((p0, t0, _)), Some((p1, t1, _))) = (rig(self.start), rig(self.now)) else {
            return Vec::new();
        };
        let (path, parent, two_node) = match &self.target {
            Target::View(_) => return Vec::new(),
            Target::Comp { path, two_node } => {
                let position = (p1 != p0).then_some(p1);
                let target = (*two_node && t1 != t0).then_some(t1);
                return super::view3d::default_camera_edits(path, position, target);
            }
            Target::Layer {
                path,
                parent,
                two_node,
            } => (path, parent, two_node),
        };
        let local = |p: DVec3| {
            let v = parent.inverse().transform_point3(p);
            Value::Vec3([v.x, v.y, v.z])
        };
        let t = query::to_key_time(stage, path, time);
        let mut out = Vec::new();
        let mut push = |attr: &str, from: DVec3, to: DVec3| {
            let (from, to) = (local(from), local(to));
            let v = crate::common::dragged_value(stage, path, attr, t, &from, to);
            out.push(json!({"path": path, "attr": attr, "time": t, "value": v}));
        };
        if p1 != p0 {
            push("transform:position", p0, p1);
        }
        if *two_node && t1 != t0 {
            push("transform:point_of_interest", t0, t1);
        }
        out
    }
}

/// The middle of the 3D layers' anchor points (the comp centre without any).
fn scene_centre(comp: &EvaluatedComp, size: DVec2) -> DVec3 {
    let points: Vec<DVec3> = comp
        .layers
        .iter()
        .filter(|l| render::is_3d(l))
        .map(|l| l.world_matrix.transform_point3(l.transform.anchor_point))
        .collect();
    if points.is_empty() {
        (size / 2.0).extend(0.0)
    } else {
        points.iter().sum::<DVec3>() / points.len() as f64
    }
}

/// One frame of a camera tool in the viewer: start, follow and finish drags.
#[allow(clippy::too_many_arguments)]
pub(super) fn frame(
    drag: &mut Option<CameraDrag>,
    resp: &Response,
    ui: &Ui,
    cx: &mut bae_ui::PanelContext<'_>,
    session: &crate::session::SharedSession,
    comp_path: &PrimPath,
    comp: &EvaluatedComp,
    size: DVec2,
    view: &View,
    tool: Tool,
    time: Time,
    wheel_notches: f32,
    reverse_drag: bool,
) {
    let read_only = bae_ui::ProjectReadOnly::of(cx.resources);
    if wheel_notches != 0.0
        && let Some(pos) = resp.hover_pos()
    {
        // One eighth-octave step, also continuous on high-resolution wheels.
        let step = (std::f64::consts::LN_2 / (8.0 * DOLLY_SPEED)) as f32 * wheel_notches;
        let now = std::time::Instant::now();
        match drag {
            // The wheel keeps turning: the same gesture goes on.
            Some(d) if d.wheel.is_some() => {
                let mut w = d.wheel.expect("wheel gesture");
                w.distance += step;
                w.last = now;
                d.wheel = Some(w);
                d.update(w.at + egui::vec2(0.0, w.distance), view, size, false);
            }
            Some(_) => {}
            None => {
                let mut s = session.lock();
                let views = s.views3d.entry(comp_path.clone()).or_default();
                if let Some(mut wheel) = CameraDrag::new(
                    Tool::DollyCursor,
                    PointerButton::Secondary,
                    views,
                    comp_path,
                    comp,
                    size,
                    view,
                    pos,
                    read_only,
                ) {
                    wheel.update(pos + egui::vec2(0.0, step), view, size, false);
                    match wheel.target {
                        Target::View(v) => views.set_camera(v, wheel.now),
                        // The project's camera previews through the gesture and
                        // commits once the wheel rests.
                        Target::Layer { .. } | Target::Comp { .. } => {
                            wheel.wheel = Some(Wheel {
                                at: pos,
                                distance: step,
                                last: now,
                            });
                            *drag = Some(wheel);
                        }
                    }
                }
            }
        }
    }
    if drag.is_none() && tool.is_camera() {
        for button in [
            PointerButton::Primary,
            PointerButton::Middle,
            PointerButton::Secondary,
        ] {
            if resp.drag_started_by(button)
                && let Some(pos) = ui.input(|i| i.pointer.press_origin())
            {
                let mut s = session.lock();
                let views = s.views3d.entry(comp_path.clone()).or_default();
                *drag = CameraDrag::new(
                    tool, button, views, comp_path, comp, size, view, pos, read_only,
                );
            }
        }
    }
    let Some(d) = drag.as_mut() else {
        return;
    };
    if let Some(w) = d.wheel {
        if w.last.elapsed() >= WHEEL_REST {
            let edits = d.commit(cx.stage, time);
            if !edits.is_empty() {
                cx.invoke_with("attr.set_many", json!({ "edits": edits }));
            }
            *drag = None;
        } else {
            ui.ctx().request_repaint_after(WHEEL_REST);
        }
        return;
    }
    if let Some(pos) = resp.interact_pointer_pos().or(resp.hover_pos()) {
        d.update(pos, view, size, reverse_drag);
    }
    if let Target::View(v) = d.target {
        session
            .lock()
            .views3d
            .entry(comp_path.clone())
            .or_default()
            .set_camera(v, d.now);
    }
    if !ui.input(|i| i.pointer.any_down()) {
        let edits = d.commit(cx.stage, time);
        if !edits.is_empty() {
            cx.invoke_with("attr.set_many", json!({ "edits": edits }));
        }
        *drag = None;
    }
}
