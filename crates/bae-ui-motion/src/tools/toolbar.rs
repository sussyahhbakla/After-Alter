//! The Motion workspace's toolbar (the `ae` keymap's [`Toolbar`]): the Home button,
//! one button per tool group with AE's flyouts, and the active tool's options
//! (AE-UI-100).
//!
//! - Click a button: its tool (the group's last used member). Alt/Option-click: the
//!   next member. Press and hold, right-click or click the corner triangle: the
//!   flyout listing the group's tools with their shortcut.
//! - Double-click: Selection resets Scale of the selected layers to 100%, Rotation
//!   resets Rotation to 0°, Hand centers the composition, Zoom goes to 100%, a shape
//!   tool adds a shape (or mask) the size of the layer or comp.
//! - Holding a tool's shortcut switches only while the key is down
//!   ([`ToolState::spring`]).

use std::sync::Mutex;
use std::time::Duration;

use bae_model::{PrimPath, PrimType, Value};
use bae_motion::query;
use bae_ui::Accessible as _;
use bae_ui::color_picker::{self, ColorEdit};
use bae_ui::icons::{self, Icon};
use bae_ui::theme::{self, color};
use bae_ui::{Keymap, PanelContext, Toolbar, tr, widgets};
use egui::{Align2, Color32, Id, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;

use super::{
    AxisMode, FillRequest, GizmoMode, Group, Paint, PaintKind, SharedTools, Tool, ToolOptions,
    ViewRequest, ids,
};
use crate::common;
use crate::dialogs::gradient_editor::GradientEditor;
use crate::dialogs::paint_options::{self, PaintOptions};
use crate::dialogs::{self, Dialog};

/// Press-and-hold time that opens a group's flyout.
const FLYOUT_HOLD: f64 = 0.35;
const BUTTON: f32 = 24.0;
/// AE 26's toolbar separators: 2 pt wide, 22 pt tall, barely lighter than the bar.
const SEPARATOR: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
/// The line between the tools and the tool options (full height).
const TOOLS_END: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);

/// The shortcut action shown for a group (tooltips and flyouts).
fn group_action(group: Group) -> &'static str {
    match group {
        Group::Selection => ids::SELECTION,
        Group::Hand => ids::HAND,
        Group::Zoom => ids::ZOOM,
        Group::Orbit => ids::CAMERA_ORBIT,
        Group::Pan => ids::CAMERA_PAN,
        Group::Dolly => ids::CAMERA_DOLLY,
        Group::Rotation => ids::ROTATION,
        Group::PanBehind => ids::PAN_BEHIND,
        Group::Shape => ids::SHAPE,
        Group::Mesh => ids::PARAMETRIC_MESH,
        Group::Pen => ids::PEN,
        Group::Type => ids::TYPE,
        Group::Brush | Group::CloneStamp | Group::Eraser => ids::PAINT,
        Group::Roto => ids::ROTO_BRUSH,
        Group::Puppet => ids::PUPPET,
    }
}

fn shortcut_text(keymap: &Keymap, group: Group) -> Option<String> {
    let action = group_action(group);
    keymap.chords_for(action).next().map(|c| c.display())
}

#[derive(Default)]
struct ViewState {
    /// Group whose flyout is open.
    flyout: Option<Group>,
    /// It was opened by pressing and holding the button: the release is not a
    /// click that closes it.
    by_hold: bool,
}

/// The AE toolbar. Holds the [`SharedTools`] resource it was registered with.
pub struct AeToolbar {
    tools: SharedTools,
    view: Mutex<ViewState>,
    /// What the options bar shows about the selected layers, for the stage
    /// revision and selection it was worked out for: not looked up again
    /// every frame (with hundreds of layers selected that took a
    /// millisecond).
    selection: Mutex<Option<SelectionFacts>>,
}

/// [`AeToolbar::selection_facts`].
#[derive(Clone)]
struct SelectionFacts {
    revision: u64,
    layers: Vec<PrimPath>,
    /// The shape groups selected in them ([`group_targets`]).
    groups: Vec<PrimPath>,
    paint: SelectedPaint,
    any_3d: bool,
}

impl AeToolbar {
    pub fn new(tools: SharedTools) -> Self {
        AeToolbar {
            tools,
            view: Mutex::new(ViewState::default()),
            selection: Mutex::new(None),
        }
    }

    fn view(&self) -> std::sync::MutexGuard<'_, ViewState> {
        self.view.lock().unwrap()
    }

    /// The selected layers' paint and whether one is 3D, worked out again
    /// only when the stage or the selection changed.
    fn selection_facts(
        &self,
        stage: &bae_model::Stage,
        layers: &[PrimPath],
        groups: Vec<PrimPath>,
    ) -> SelectionFacts {
        let mut cached = self.selection.lock().unwrap();
        if let Some(facts) = cached
            .as_ref()
            .filter(|f| f.revision == stage.revision() && f.layers == layers && f.groups == groups)
        {
            return facts.clone();
        }
        let facts = SelectionFacts {
            revision: stage.revision(),
            layers: layers.to_vec(),
            paint: SelectedPaint::of(stage, layers, &groups),
            groups,
            any_3d: layers.iter().any(|l| common::is_3d(stage, l)),
        };
        *cached = Some(facts.clone());
        facts
    }
}

impl Toolbar for AeToolbar {
    fn ui(&self, ui: &mut Ui, cx: &mut PanelContext<'_>, keymap: &Keymap) {
        // Spring-loaded tools: back to the previous tool when the key is released.
        let pointer_pressed = ui.input(|i| i.pointer.any_pressed());
        let pending = self.tools.lock().spring(
            |action| {
                keymap
                    .chords_for(action)
                    .any(|c| ui.input(|i| i.key_down(c.key)))
            },
            pointer_pressed,
        );
        if pending {
            // Look at the key again soon even without input events.
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }

        // AE 26: 25 pt per tool, 7 more around each separator (after Home
        // and between the groups of tools).
        ui.spacing_mut().item_spacing.x = 1.0;
        let home = tr("Home Screen");
        if icons::button(ui, Icon::Home, BUTTON, false)
            .labeled(egui::WidgetType::Button, home)
            .on_hover_text(home)
            .clicked()
        {
            cx.invoke("app.home");
        }
        let divider = |ui: &mut Ui, gap: f32| {
            ui.add_space(gap);
            separator(ui, ui.cursor().left() - gap / 2.0 - 1.5);
        };
        divider(ui, 7.0);
        for group in Group::ALL {
            if matches!(
                group,
                Group::Orbit
                    | Group::Rotation
                    | Group::Shape
                    | Group::Brush
                    | Group::Roto
                    | Group::Puppet
            ) {
                divider(ui, 7.0);
            }
            self.group_button(ui, cx, keymap, group);
        }
        // The tool options after a wide gap, its line 24 pt after the last
        // tool and 19 pt before the options (AE).
        ui.add_space(22.0);
        let x = ui.cursor().left().round() + 1.0;
        let band = ui.max_rect().expand2(vec2(0.0, 4.0)).y_range();
        ui.painter()
            .rect_filled(Rect::from_x_y_ranges(x..=x + 2.0, band), 0.0, TOOLS_END);
        ui.add_space(22.0);
        self.options(ui, cx);
    }

    fn save_state(&self) -> Option<serde_json::Value> {
        Some(self.tools.lock().save())
    }

    fn load_state(&self, state: &serde_json::Value) {
        self.tools.lock().load(state);
    }
}

impl AeToolbar {
    fn group_button(&self, ui: &mut Ui, cx: &mut PanelContext<'_>, keymap: &Keymap, group: Group) {
        let (shown, selected) = {
            let t = self.tools.lock();
            (t.shown(group), t.current().group() == group)
        };
        let resp = icons::tool_button(ui, shown.icon(), BUTTON, selected).labeled_toggle(
            egui::WidgetType::RadioButton,
            tr(shown.name()),
            selected,
        );
        let several = group.members().len() > 1;
        if several {
            // Flyout marker in the lower right corner.
            let r = resp.rect;
            let c = if selected {
                Color32::WHITE
            } else {
                color::ICON_DIM
            };
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    pos2(r.right() - 1.5, r.bottom() - 5.5),
                    pos2(r.right() - 1.5, r.bottom() - 1.5),
                    pos2(r.right() - 5.5, r.bottom() - 1.5),
                ],
                c,
                Stroke::NONE,
            ));
        }
        let tip = match shortcut_text(keymap, group) {
            Some(k) => format!("{} ({k})", tr(shown.name())),
            None => tr(shown.name()).to_owned(),
        };
        let resp = resp.on_hover_text(tip);

        let flyout_id = Id::new(("ae_tool_flyout", group as u8));
        let mut open_flyout = false;
        if several {
            let held = resp.is_pointer_button_down_on()
                && ui.input(|i| {
                    i.pointer
                        .press_start_time()
                        .is_some_and(|t| i.time - t >= FLYOUT_HOLD)
                });
            if resp.is_pointer_button_down_on() && !held {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(FLYOUT_HOLD));
            }
            let on_triangle = resp.clicked()
                && resp.interact_pointer_pos().is_some_and(|p| {
                    p.x > resp.rect.right() - 7.0 && p.y > resp.rect.bottom() - 7.0
                });
            open_flyout = held || resp.secondary_clicked() || on_triangle;
        }
        if open_flyout {
            let mut v = self.view();
            v.flyout = Some(group);
            v.by_hold = resp.is_pointer_button_down_on();
            egui::Popup::open_id(ui.ctx(), flyout_id);
        }
        let flyout_open = egui::Popup::is_id_open(ui.ctx(), flyout_id);
        if resp.clicked() && !open_flyout {
            if flyout_open {
                // A click on the button closes its open flyout, except the
                // release of the press that opened it.
                if !std::mem::take(&mut self.view().by_hold) {
                    egui::Popup::close_id(ui.ctx(), flyout_id);
                }
            } else {
                let alt = ui.input(|i| i.modifiers.alt);
                let mut t = self.tools.lock();
                let tool = if alt && several {
                    t.next_in_group(group, true)
                } else {
                    shown
                };
                t.set(tool);
            }
        }
        if bae_ui::clicks::double_clicked(&resp) {
            let modifiers = ui.input(|i| i.modifiers);
            self.double_click(cx, shown, modifiers);
        }
        if several && egui::Popup::is_id_open(ui.ctx(), flyout_id) {
            let mut picked = None;
            let shown_popup = egui::Popup::from_response(&resp)
                .id(flyout_id)
                .kind(egui::PopupKind::Menu)
                .open_memory(None)
                // Closed below: the release that ends a press-and-hold must not
                // close the flyout it opened.
                .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
                .gap(2.0)
                .show(|ui| {
                    ui.set_min_width(220.0);
                    let key = shortcut_text(keymap, group).unwrap_or_default();
                    for &tool in group.members() {
                        let r = flyout_row(ui, tool, tool == shown, &key);
                        // Click a row, or press the button, move here and release.
                        let released_here = r.contains_pointer()
                            && ui.input(|i| i.pointer.primary_released());
                        if r.clicked() || released_here {
                            picked = Some(tool);
                        }
                    }
                });
            let popup_rect = shown_popup.map(|r| r.response.rect);
            let (clicked_at, escape) = ui.input(|i| {
                (
                    i.pointer
                        .any_click()
                        .then(|| i.pointer.interact_pos())
                        .flatten(),
                    i.key_pressed(egui::Key::Escape),
                )
            });
            let outside = clicked_at.is_some_and(|p| {
                !resp.rect.contains(p) && !popup_rect.is_some_and(|r| r.contains(p))
            });
            if let Some(tool) = picked {
                self.tools.lock().set(tool);
            }
            if picked.is_some() || outside || escape {
                egui::Popup::close_id(ui.ctx(), flyout_id);
                self.view().flyout = None;
            }
        }
    }

    /// Double-click on a tool button (AE-UI-306).
    fn double_click(&self, cx: &mut PanelContext<'_>, tool: Tool, modifiers: egui::Modifiers) {
        match tool {
            Tool::Selection => reset_selected(cx, "transform:scale"),
            Tool::Rotation => reset_selected(cx, "transform:rotation"),
            Tool::Hand => self.tools.lock().view_request = Some(ViewRequest::Center),
            Tool::Zoom => self.tools.lock().view_request = Some(ViewRequest::Actual),
            // Cmd/Ctrl double-click: center the anchor points in the layers'
            // content (AE tutorials T05@05:31).
            Tool::PanBehind if modifiers.command => {
                self.tools.lock().center_anchor_request = true;
            }
            t if t.is_shape() => {
                self.tools.lock().fill_request = Some(FillRequest {
                    tool: t,
                    shift: modifiers.shift,
                });
            }
            _ => {}
        }
    }

    fn options(&self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        let tool = self.tools.lock().current();
        let mut o = self.tools.lock().options.clone();
        let before = o.clone();
        ui.spacing_mut().item_spacing.x = 6.0;
        let session = common::session(cx.resources);
        let selected = session.lock().selected_layers.clone();
        let one_shape_layer = selected.len() == 1
            && query::layer_kind(cx.stage, &selected[0]).as_deref() == Some("shape");
        let groups = group_targets(cx.stage, &session.lock());
        let facts = self.selection_facts(cx.stage, &selected, groups);
        let paint = facts.paint;
        match tool.group() {
            Group::Selection
            | Group::Rotation
            | Group::PanBehind
            | Group::Orbit
            | Group::Pan
            | Group::Dolly => {
                // AE 26 dims the axis modes and hides the 3D gizmo modes
                // unless a 3D layer is selected.
                let any_3d = facts.any_3d;
                ui.add_enabled_ui(any_3d, |ui| axis_modes(ui, &mut o));
                if tool == Tool::Selection && any_3d {
                    divider_line(ui);
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (mode, icon, name) in [
                        (GizmoMode::Universal, Icon::Selection, "Universal"),
                        (GizmoMode::Position, Icon::PanCamera, "Position"),
                        (GizmoMode::Scale, Icon::Rectangle, "Scale"),
                        (GizmoMode::Rotation, Icon::Rotate, "Rotation"),
                    ] {
                        let on = o.gizmo == mode;
                        if icons::button(ui, icon, BUTTON, on)
                            .labeled_toggle(egui::WidgetType::RadioButton, tr(name), on)
                            .on_hover_text(tr("Toggle 3D Gizmo Mode"))
                            .clicked()
                        {
                            o.gizmo = mode;
                        }
                    }
                    ui.label(small(tr(match o.gizmo {
                        GizmoMode::Universal => "Universal",
                        GizmoMode::Position => "Position",
                        GizmoMode::Scale => "Scale",
                        GizmoMode::Rotation => "Rotation",
                    })));
                }
                divider_line(ui);
                if tool == Tool::Rotation {
                    let items = [tr("Orientation"), tr("Rotation")];
                    let mut i = usize::from(!o.rotation_sets_orientation);
                    ui.label(small(tr("Set:")));
                    if widgets::dropdown(ui, "rotation_sets", &mut i, &items, 90.0).changed() {
                        o.rotation_sets_orientation = i == 0;
                    }
                }
                if !tool.is_camera() {
                    snapping(ui, &mut o);
                }
                // AE 26: with a shape layer in the selection, the Selection
                // tool shows its fill, stroke and Add menu too.
                if tool == Tool::Selection && !paint.is_empty() {
                    divider_line(ui);
                    selection_paint_controls(ui, cx, &mut o, &paint);
                    add_menu(ui, cx, &o, !paint.is_empty());
                    auto_open(ui, cx, &mut o);
                }
            }
            Group::Shape | Group::Pen => {
                // AE shows the toggle always, usable with one shape layer.
                ui.add_enabled_ui(one_shape_layer, |ui| creates_toggle(ui, &mut o));
                // Fill and stroke apply to shapes, not masks.
                let shape_target = selected.is_empty() || (one_shape_layer && !o.creates_mask);
                ui.add_enabled_ui(shape_target, |ui| {
                    if paint.is_empty() {
                        match paint_controls(ui, &mut o, Mixed::default()) {
                            Some(Opens::Options(stroke)) => {
                                let paint = o.paint_mut(stroke).clone();
                                let d = PaintOptions::new(stroke, &[], &paint, Default::default());
                                dialogs::open(cx.resources, Dialog::PaintOptions(Box::new(d)));
                            }
                            Some(Opens::Editor(stroke)) => {
                                let d = GradientEditor::of_tool(o.paint_mut(stroke), stroke);
                                dialogs::open(cx.resources, Dialog::GradientEditor(Box::new(d)));
                            }
                            None => {}
                        }
                    } else {
                        selection_paint_controls(ui, cx, &mut o, &paint);
                    }
                });
                add_menu(ui, cx, &o, !paint.is_empty());
                if tool.is_pen() {
                    widgets::checkbox(ui, &mut o.roto_bezier, tr("RotoBezier"));
                } else {
                    widgets::checkbox(ui, &mut o.bezier_path, tr("Bezier Path"))
                        .on_hover_text(tr("Create new shape as a Bezier path"));
                }
                snapping(ui, &mut o);
                auto_open(ui, cx, &mut o);
            }
            Group::Type | Group::Brush | Group::CloneStamp | Group::Eraser => {
                auto_open(ui, cx, &mut o);
            }
            Group::Puppet => puppet_options(ui, cx, &session, tool, &selected, &mut o),
            Group::Hand | Group::Zoom | Group::Mesh | Group::Roto => {}
        }
        if o != before {
            self.tools.lock().options = o;
        }
    }
}

/// The Puppet tools' options. Mesh: Show draws the selected layers' meshes. The
/// numbers are those of the selected layers' Puppet effects or, with the
/// Overlap and Starch tools, of the selected pins; with none, a new one's.
fn puppet_options(
    ui: &mut Ui,
    cx: &mut PanelContext<'_>,
    session: &crate::session::SharedSession,
    tool: Tool,
    layers: &[PrimPath],
    o: &mut ToolOptions,
) {
    use bae_effects::effects::puppet::{DENSITY, EXPANSION};
    let param = bae_model::effect::param_attr;
    let stage = cx.stage;
    let now = session.lock().active_time();
    let effects: Vec<PrimPath> = layers
        .iter()
        .filter_map(|l| bae_motion::puppet::effect_on(stage, l))
        .collect();
    let number = |p: &PrimPath, attr: &str| {
        let kt = query::to_key_time(stage, p, now);
        query::sample_attr(stage, p, attr, kt)?.as_f64()
    };
    let legacy = effects
        .iter()
        .any(|e| bae_motion::puppet::is_legacy(stage, e));
    let kind = match tool {
        Tool::PuppetOverlap => "overlap",
        // The Advanced engine's Starch pins have no strength.
        Tool::PuppetStarch if legacy => "starch",
        _ => "",
    };
    let mut pins = crate::viewer::puppet_tool::selected_pins(stage, &session.lock());
    pins.retain(|p| {
        let v = stage
            .prim(p)
            .and_then(|v| query::static_value(&v, "pin_type"));
        v.as_ref().and_then(Value::as_str) == Some(kind)
    });
    ui.label(small(tr("Mesh:")));
    widgets::checkbox(ui, &mut o.puppet_show_mesh, tr("Show"))
        .on_hover_text(tr("Show the underlying structure used by the Puppet tool"));
    let expansion = param(EXPANSION);
    let density = param(DENSITY);
    type Number<'a> = (
        &'a mut f64,
        &'a [PrimPath],
        // Where it is and what it is when it is not set.
        (&'a str, f64),
        [&'static str; 2],
        std::ops::RangeInclusive<f64>,
    );
    let numbers: [Number<'_>; 2] = match kind {
        "overlap" => [
            (
                &mut o.puppet_in_front,
                &pins,
                ("in_front", 0.0),
                ["In Front:", "Relative occlusion level"],
                -100.0..=100.0,
            ),
            (
                &mut o.puppet_overlap_extent,
                &pins,
                ("extent", 15.0),
                ["Extent:", "Distance from the pin that In Front reaches"],
                0.0..=10_000.0,
            ),
        ],
        "starch" => [
            (
                &mut o.puppet_starch_amount,
                &pins,
                ("amount", 0.3),
                ["Amount:", "Strength of the starch"],
                -100.0..=100.0,
            ),
            (
                &mut o.puppet_starch_extent,
                &pins,
                ("extent", 15.0),
                ["Extent:", "Distance from the pin that the starch reaches"],
                0.0..=10_000.0,
            ),
        ],
        _ => [
            (
                &mut o.puppet_expansion,
                &effects,
                (&expansion, 3.0),
                [
                    "Expansion:",
                    "Expansion of intrinsic shape used for deformation",
                ],
                0.0..=100.0,
            ),
            (
                &mut o.puppet_density,
                &effects,
                (&density, 10.0),
                ["Density:", "Target mesh triangle density"],
                1.0..=100.0,
            ),
        ],
    };
    for (new, of, (attr, unset), [label, tip], range) in numbers {
        ui.label(small(tr(label))).on_hover_text(tr(tip));
        let id = ui.id().with(("puppet option", label));
        let held = ui.data(|d| d.get_temp::<f64>(id));
        let mut v = match (held, of.first()) {
            (Some(v), _) => v,
            (None, Some(p)) => number(p, attr).unwrap_or(unset),
            (None, None) => *new,
        };
        let whole = attr != "amount";
        let resp = ui
            .add(
                egui::DragValue::new(&mut v)
                    .range(range)
                    .speed(if whole { 0.25 } else { 0.01 })
                    .max_decimals(if whole { 0 } else { 2 })
                    .suffix(if attr == "in_front" { "%" } else { "" }),
            )
            .labeled(egui::WidgetType::DragValue, tr(label.trim_end_matches(':')))
            .on_hover_text(tr(tip));
        // Live while it is dragged, one undo step at the end.
        let busy = resp.dragged() || resp.has_focus();
        if resp.changed() || held.is_some() {
            *new = v;
            let values: Vec<_> = of.iter().map(|p| (p.clone(), Value::Float(v))).collect();
            crate::viewer::puppet_tool::edit_pins(cx, session, attr, &values, now, !busy);
            ui.data_mut(|d| {
                d.remove_temp::<f64>(id);
                if busy {
                    d.insert_temp(id, v);
                }
            });
        }
    }
    if kind.is_empty() {
        let tip = if cfg!(target_os = "macos") {
            "To record pin motion, Command-click and drag pins"
        } else {
            "To record pin motion, Ctrl-click and drag pins"
        };
        if widgets::link(ui, tr("Record Options"))
            .on_hover_text(tr(tip))
            .clicked()
        {
            crate::dialogs::open(
                cx.resources,
                crate::dialogs::Dialog::PuppetRecordOptions(o.puppet_record),
            );
        }
    }
}

/// AE's Add menu of the shape and pen tools: `(item id, English title)`;
/// `None` is a separator.
pub(crate) const ADD_MENU: &[Option<(&str, &str)>] = &[
    Some(("group", "Group (empty)")),
    Some(("rect", "Rectangle")),
    Some(("ellipse", "Ellipse")),
    Some(("polystar", "Polystar")),
    Some(("path", "Path")),
    None,
    Some(("fill", "Fill")),
    Some(("stroke", "Stroke")),
    Some(("gradient_fill", "Gradient Fill")),
    Some(("gradient_stroke", "Gradient Stroke")),
    None,
    Some(("merge", "Merge Paths")),
    Some(("offset", "Offset Paths")),
    Some(("pucker_bloat", "Pucker & Bloat")),
    Some(("repeater", "Repeater")),
    Some(("round_corners", "Round Corners")),
    Some(("trim", "Trim Paths")),
    Some(("twist", "Twist")),
    Some(("wiggle_paths", "Wiggle Paths")),
    Some(("wiggle_transform", "Wiggle Transform")),
    Some(("zig_zag", "Zig Zag")),
];

/// Where Add puts an item: the shape groups or items selected in the
/// Timeline, else the selected shape layers.
fn add_targets(stage: &bae_model::Stage, session: &crate::session::SharedSession) -> Vec<PrimPath> {
    let s = session.lock();
    let rows = group_targets(stage, &s);
    if !rows.is_empty() {
        return rows;
    }
    s.selected_layers
        .iter()
        .filter(|l| query::layer_kind(stage, l).as_deref() == Some("shape"))
        .cloned()
        .collect()
}

/// The selected shape groups [`add_targets`] adds to.
fn group_targets(stage: &bae_model::Stage, s: &crate::session::Session) -> Vec<PrimPath> {
    let in_shape = |p: &PrimPath| {
        query::owning_layer(stage, p)
            .is_some_and(|l| query::layer_kind(stage, &l).as_deref() == Some("shape"))
    };
    s.selected_groups
        .iter()
        .filter_map(|id| crate::session::group_prim(id))
        .filter(|p| in_shape(p) && query::layer_kind(stage, p).is_none())
        .collect()
}

/// The Add link and its menu (AE): one `shape.add_item` per pick.
/// `shape_layers`: a shape layer is selected ([`SelectedPaint`], kept per
/// selection: not every selected layer looked up each frame).
pub(crate) fn add_menu(
    ui: &mut Ui,
    cx: &mut PanelContext<'_>,
    o: &ToolOptions,
    shape_layers: bool,
) {
    let session = common::session(cx.resources);
    let enabled = shape_layers || !group_targets(cx.stage, &session.lock()).is_empty();
    ui.add_enabled_ui(enabled, |ui| {
        ui.label(small(tr("Add:")));
        let resp = icons::button(ui, Icon::PlayCircle, 20.0, false)
            .labeled(egui::WidgetType::Button, tr("Add"))
            .on_hover_text(tr("Add"))
            .on_disabled_hover_text(tr("Add"));
        common::popup_menu(&resp, &mut |ui| add_menu_items(ui, cx, o));
    });
}

/// The Add menu's items: a pick adds the item to the selected shape groups,
/// else to the selected shape layers (the Timeline's Contents row has the
/// same menu).
pub(crate) fn add_menu_items(ui: &mut Ui, cx: &mut PanelContext<'_>, o: &ToolOptions) {
    let mut picked = None;
    for entry in ADD_MENU {
        match entry {
            None => {
                ui.separator();
            }
            Some((id, title)) => {
                if ui.button(tr(title)).clicked() {
                    picked = Some(*id);
                    ui.close();
                }
            }
        }
    }
    let Some(item) = picked else {
        return;
    };
    let session = common::session(cx.resources);
    let targets = add_targets(cx.stage, &session);
    {
        let mut s = session.lock();
        for target in &targets {
            if let Some(layer) = query::owning_layer(cx.stage, target) {
                s.open_groups
                    .extend([layer.to_string(), format!("{layer}#contents")]);
                for group in target.ancestors().chain(std::iter::once(target.clone())) {
                    if cx
                        .stage
                        .prim(&group)
                        .is_some_and(|p| p.is_a(&PrimType::SHAPE_GROUP))
                    {
                        s.open_groups.push(format!("{layer}#{group}"));
                    }
                }
            }
        }
    }
    let mut params = json!({"targets": targets, "item": item});
    match item {
        "fill" => params["color"] = json!(o.fill.color),
        "stroke" => {
            params["color"] = json!(o.stroke.color);
            params["width"] = json!(o.stroke_width);
        }
        _ => {}
    }
    cx.invoke_with("shape.add_item", params);
}

fn small(text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .font(theme::body())
        .color(color::TEXT)
}

fn flyout_row(ui: &mut Ui, tool: Tool, current: bool, key: &str) -> Response {
    let w = ui.available_width().max(200.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click());
    let resp = resp.labeled_toggle(egui::WidgetType::RadioButton, tr(tool.name()), current);
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 2.0, color::ACCENT_DIM);
    }
    if current {
        p.rect_filled(
            Rect::from_min_size(rect.min + vec2(3.0, 9.0), vec2(4.0, 4.0)),
            1.0,
            color::TEXT_STRONG,
        );
    }
    icons::paint(
        p,
        Rect::from_min_size(rect.min + vec2(12.0, 3.0), vec2(16.0, 16.0)),
        tool.icon(),
        color::ICON,
    );
    p.text(
        rect.left_center() + vec2(36.0, 0.0),
        Align2::LEFT_CENTER,
        tr(tool.name()),
        theme::body(),
        color::TEXT_STRONG,
    );
    p.text(
        rect.right_center() - vec2(8.0, 0.0),
        Align2::RIGHT_CENTER,
        key,
        theme::body(),
        color::TEXT_DIM,
    );
    resp
}

/// A toolbar separator whose left edge is at `x`: 2 × 22 pt, centered on
/// the bar (AE 26).
fn separator(ui: &Ui, x: f32) {
    let x = x.round();
    let y = ui.max_rect().center().y;
    ui.painter().rect_filled(
        Rect::from_x_y_ranges(x..=x + 2.0, y - 11.0..=y + 11.0),
        0.0,
        SEPARATOR,
    );
}

/// A separator between groups of tool options: right after the previous
/// item's spacing, 6 pt before the next item (AE).
fn divider_line(ui: &mut Ui) {
    separator(ui, ui.cursor().left());
    ui.add_space(8.0);
}

fn axis_modes(ui: &mut Ui, o: &mut ToolOptions) {
    ui.spacing_mut().item_spacing.x = 2.0;
    for (mode, icon, name) in [
        (AxisMode::Local, Icon::AxisLocal, "Local Axis Mode"),
        (AxisMode::World, Icon::AxisWorld, "World Axis Mode"),
        (AxisMode::View, Icon::AxisView, "View Axis Mode"),
    ] {
        let on = o.axis_mode == mode;
        if icons::button(ui, icon, BUTTON, on)
            .labeled_toggle(egui::WidgetType::RadioButton, tr(name), on)
            .on_hover_text(tr(name))
            .clicked()
        {
            o.axis_mode = mode;
        }
    }
}

/// Snapping (AE-UI-357): layers snap while dragged in the viewer (Cmd/Ctrl
/// inverts it while held). The two options next to it (extend layer edges,
/// snap to features of collapsed and text layers) are not available yet.
fn snapping(ui: &mut Ui, o: &mut ToolOptions) {
    widgets::checkbox(ui, &mut o.snapping, tr("Snapping"));
    // AE's two snapping options, usable while Snapping is on: 24 pt buttons
    // 2 pt apart, 16 pt after the label.
    ui.add_space(10.0);
    ui.add_enabled_ui(o.snapping, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (flag, icon, name) in [
            (
                &mut o.snap_edges,
                Icon::SnapEdges,
                "Snap to edges extended beyond layer bounds",
            ),
            (
                &mut o.snap_features,
                Icon::SnapFeatures,
                "Snap to features inside collapsed compositions and text layers",
            ),
        ] {
            let on = *flag;
            if icons::button(ui, icon, BUTTON, on)
                .labeled_toggle(egui::WidgetType::Checkbox, tr(name), on)
                .on_hover_text(tr(name))
                .clicked()
            {
                *flag = !on;
            }
        }
    });
}

fn creates_toggle(ui: &mut Ui, o: &mut ToolOptions) {
    for (mask, icon, name) in [
        (false, Icon::Star, "Tool Creates Shape"),
        (true, Icon::MaskVisibility, "Tool Creates Mask"),
    ] {
        let on = o.creates_mask == mask;
        if icons::button(ui, icon, 20.0, on)
            .labeled_toggle(egui::WidgetType::RadioButton, tr(name), on)
            .on_hover_text(tr(name))
            .clicked()
        {
            o.creates_mask = mask;
        }
    }
}

fn color32(c: [f64; 4]) -> Color32 {
    let u = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(u(c[0]), u(c[1]), u(c[2]))
}

/// Which of the swatches stand for several different values (AE draws "?"
/// and the width "-").
#[derive(Clone, Copy, Default)]
struct Mixed {
    fill: bool,
    stroke: bool,
    width: bool,
}

/// What a click in them opens, for the stroke (else the fill).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Opens {
    /// Fill Options / Stroke Options.
    Options(bool),
    /// The Gradient Editor.
    Editor(bool),
}

/// Fill: [swatch] Stroke: [swatch] [width] px.
fn paint_controls(ui: &mut Ui, o: &mut ToolOptions, mixed: Mixed) -> Option<Opens> {
    let fill = paint_control(ui, &mut o.fill, false, mixed.fill);
    let stroke = paint_control(ui, &mut o.stroke, true, mixed.stroke);
    let mut w = egui::DragValue::new(&mut o.stroke_width)
        .range(0.0..=1000.0)
        .speed(0.25)
        .max_decimals(1)
        .suffix(format!(" {}", tr("px")));
    if mixed.width {
        w = w.custom_formatter(|_, _| "-".to_owned());
    }
    ui.add_enabled(mixed.width || o.stroke.kind != PaintKind::None, w)
        .labeled(egui::WidgetType::DragValue, tr("Stroke Width"))
        .on_hover_text(tr("Stroke Width"));
    fill.or(stroke)
}

/// The fills and strokes of the selected shape layers, or of the shape groups
/// selected in them: while one is selected, AE's swatches show them and edits
/// change them.
#[derive(Clone, Default)]
struct SelectedPaint {
    /// A shape layer is selected.
    any: bool,
    fills: Vec<PrimPath>,
    strokes: Vec<PrimPath>,
    /// What all `fills` are, all `strokes` are, and the stroke width they all
    /// have (`None`: they differ, or there are none), worked out with the
    /// rest: not every item looked up each frame.
    fill: Option<Paint>,
    stroke: Option<Paint>,
    stroke_width: Option<f64>,
}

impl SelectedPaint {
    fn of(stage: &bae_model::Stage, layers: &[PrimPath], groups: &[PrimPath]) -> Self {
        let shapes: Vec<PrimPath> = layers
            .iter()
            .filter(|l| query::layer_kind(stage, l).as_deref() == Some("shape"))
            .cloned()
            .collect();
        let any = !shapes.is_empty();
        let mut found = Self::under(stage, groups);
        if found.0.is_empty() && found.1.is_empty() {
            found = Self::under(stage, &shapes);
        }
        let (fills, strokes) = found;
        let stroke_width = match Self::common(stage, &strokes, "width") {
            Some(Value::Float(w)) => Some(w),
            // The default of a Stroke item without a width opinion.
            None if !strokes.is_empty()
                && strokes.iter().all(|p| {
                    stage
                        .prim(p)
                        .is_some_and(|prim| prim.value("width").is_none())
                }) =>
            {
                Some(2.0)
            }
            _ => None,
        };
        SelectedPaint {
            any,
            fill: Self::look(stage, &fills),
            stroke: Self::look(stage, &strokes),
            fills,
            strokes,
            stroke_width,
        }
    }

    /// The fills and the strokes in `roots`, solid or gradients.
    fn under(stage: &bae_model::Stage, roots: &[PrimPath]) -> (Vec<PrimPath>, Vec<PrimPath>) {
        let mut stack = roots.to_vec();
        let (mut fills, mut strokes) = (Vec::new(), Vec::new());
        while let Some(path) = stack.pop() {
            let Some(prim) = stage.prim(&path) else {
                continue;
            };
            let is = |types: [PrimType; 2]| prim.prim_type().is_some_and(|t| types.contains(t));
            if is([PrimType::FILL, PrimType::GRADIENT_FILL]) {
                fills.push(path);
            } else if is([PrimType::STROKE, PrimType::GRADIENT_STROKE]) {
                strokes.push(path);
            } else {
                stack.extend(prim.children().into_iter().rev());
            }
        }
        (fills, strokes)
    }

    /// No shape layer is selected.
    fn is_empty(&self) -> bool {
        !self.any
    }

    /// The value every item in `items` has for `attr`, if they agree.
    fn common(stage: &bae_model::Stage, items: &[PrimPath], attr: &str) -> Option<Value> {
        let mut values = items
            .iter()
            .map(|p| stage.prim(p).and_then(|prim| prim.value(attr).cloned()));
        let first = values.next()??;
        values.all(|v| v.as_ref() == Some(&first)).then_some(first)
    }

    /// What `items` are, if they are all of one type and color. The opacity
    /// and the blending mode are the first one's.
    fn look(stage: &bae_model::Stage, items: &[PrimPath]) -> Option<Paint> {
        let first = item_paint(stage, items.first()?)?;
        let same = |p: &PrimPath| {
            let other = item_paint(stage, p)?;
            let colors = match first.kind {
                PaintKind::None => true,
                PaintKind::Solid => other.color == first.color,
                _ => other.gradient == first.gradient,
            };
            (other.kind == first.kind && colors).then_some(())
        };
        items[1..]
            .iter()
            .all(|p| same(p).is_some())
            .then_some(first)
    }
}

/// What a fill or stroke of a shape is; `None`: its color is not one (it has
/// keyframes).
fn item_paint(stage: &bae_model::Stage, item: &PrimPath) -> Option<Paint> {
    use bae_motion::shape_paint::{Paint as Type, paint_of};
    let view = stage.prim(item)?;
    let value = |attr: &str| query::static_value(&view, attr);
    let kind = match paint_of(stage, item)? {
        Type::None => PaintKind::None,
        Type::Solid => PaintKind::Solid,
        Type::LinearGradient => PaintKind::LinearGradient,
        Type::RadialGradient => PaintKind::RadialGradient,
    };
    let mut paint = Paint {
        kind,
        opacity: value("opacity").and_then(|v| v.as_f64()).unwrap_or(100.0),
        ..Paint::default()
    };
    if let Some(mode) = value("blend_mode").as_ref().and_then(|v| v.as_str()) {
        paint.blend_mode = mode.to_owned();
    }
    if kind == PaintKind::Solid {
        let Some(Value::Color(c)) = view.value("color") else {
            return None;
        };
        paint.color = *c;
    } else if kind.is_gradient() {
        let t = query::to_key_time(stage, item, bae_model::Time::ZERO);
        paint.gradient = (&crate::dialogs::gradient_editor::colors_of(stage, item, t)).into();
    }
    Some(paint)
}

/// Fill and stroke of the selected shapes: shows what they have in common
/// ("?" when they differ or there are none) and changes every one of them as
/// one undo step, as AE does. The next shape drawn is like them.
fn selection_paint_controls(
    ui: &mut Ui,
    cx: &mut PanelContext<'_>,
    o: &mut ToolOptions,
    paint: &SelectedPaint,
) {
    let (fill, stroke, width) = (&paint.fill, &paint.stroke, paint.stroke_width);
    for (stroke, look) in [(false, fill), (true, stroke)] {
        if let Some(look) = look {
            o.paint_mut(stroke).adopt(look);
        }
    }
    o.stroke_width = width.unwrap_or(o.stroke_width);
    let mut before = o.clone();
    let mixed = Mixed {
        fill: fill.is_none(),
        stroke: stroke.is_none(),
        width: width.is_none(),
    };
    let opens = paint_controls(ui, o, mixed);
    let time = common::session(cx.resources).lock().active_time();
    let items = |stroke: bool| if stroke { &paint.strokes } else { &paint.fills };
    match opens {
        // (Several different ones have no gradient to edit.)
        Some(Opens::Editor(stroke)) if !(if stroke { mixed.stroke } else { mixed.fill }) => {
            dialogs::gradient_editor(cx, items(stroke), time);
        }
        Some(Opens::Editor(stroke) | Opens::Options(stroke)) => {
            let d = PaintOptions::new(stroke, items(stroke), o.paint_mut(stroke), time);
            dialogs::open(cx.resources, Dialog::PaintOptions(Box::new(d)));
        }
        None => {}
    }
    let mut edits = Vec::new();
    let mut edit = |items: &[PrimPath], attr: &str, value: Value| {
        for p in items {
            edits.push(json!({
                "path": p,
                "attr": attr,
                "time": query::to_key_time(cx.stage, p, time),
                "value": value,
            }));
        }
    };
    let mut types = Vec::new();
    for stroke in [false, true] {
        let (was, is, items) = (before.paint_mut(stroke), o.paint_mut(stroke), items(stroke));
        if items.is_empty() {
            continue;
        }
        if is.kind != was.kind {
            let mut params = paint_options::set_paint(cx.stage, items, is, Some(&*was), time);
            if is.color != was.color {
                params["color"] = json!(is.color);
            }
            types.push(params);
        } else if is.color != was.color {
            edit(items, "color", Value::Color(is.color));
        }
    }
    if o.stroke_width != before.stroke_width {
        edit(&paint.strokes, "width", Value::Float(o.stroke_width));
    }
    for params in types {
        cx.invoke_with("shape.set_paint", params);
    }
    if !edits.is_empty() {
        cx.invoke_with("attr.set_many", json!({ "edits": edits }));
    }
}

/// AE 26's last tool options: Toggle the Properties panel and Auto-Open Panel.
fn auto_open(ui: &mut Ui, cx: &mut PanelContext<'_>, o: &mut ToolOptions) {
    divider_line(ui);
    let name = tr("Toggle the Properties panel");
    if icons::button(ui, Icon::AutoOpen, BUTTON, false)
        .labeled(egui::WidgetType::Button, name)
        .on_hover_text(name)
        .clicked()
    {
        cx.invoke_with(
            bae_ui::action::ids::OPEN_PANEL,
            json!({"id": "properties", "toggle": true}),
        );
    }
    widgets::checkbox(ui, &mut o.auto_open_panels, tr("Auto-Open Panel"))
        .on_hover_text(tr("Automatically open the utility panel for this tool."));
}

fn paint_control(ui: &mut Ui, paint: &mut Paint, stroke: bool, mixed: bool) -> Option<Opens> {
    let (id, label, options, color_name) = if stroke {
        ("stroke", "Stroke:", "Stroke Options", "Stroke Color")
    } else {
        ("fill", "Fill:", "Fill Options", "Fill Color")
    };
    // The label opens Fill / Stroke Options (type, blend mode, opacity).
    let link = widgets::link(ui, tr(label)).on_hover_text(tr(options));
    let mut opens = link.clicked().then_some(Opens::Options(stroke));
    // The swatch: Alt/Option-click cycles the type, a click edits the color
    // or the gradient.
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 16.0), Sense::click());
    #[cfg(test)]
    ui.data_mut(|d| {
        d.insert_temp(Id::new(("swatch", stroke)), rect);
        d.insert_temp(Id::new(("options", stroke)), link.rect);
    });
    let hex = {
        let c = color32(paint.color);
        format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
    };
    // Several different values: AE shows "?".
    let gradient = match paint.kind {
        PaintKind::LinearGradient => Some("Linear Gradient"),
        PaintKind::RadialGradient => Some("Radial Gradient"),
        _ => None,
    };
    let value = match gradient {
        _ if mixed => "?",
        Some(name) => tr(name),
        None => hex.as_str(),
    };
    let resp = resp
        .labeled_value(egui::WidgetType::ColorButton, tr(color_name), value)
        .on_hover_text(tr(color_name));
    paint_swatch(ui, rect, paint, stroke, mixed, resp.hovered());
    let alt = ui.input(|i| i.modifiers.alt);
    if resp.clicked() && alt {
        paint.kind = paint.kind.next();
        return opens;
    }
    let edits_gradient = resp.clicked() && gradient.is_some();
    if edits_gradient {
        opens = Some(Opens::Editor(stroke));
    }
    let mut rgba = paint.color;
    let picker = Id::new(("paint_color", id));
    let edit = color_picker::swatch_picker(
        ui.ctx(),
        picker,
        resp.clicked() && !edits_gradient,
        tr(color_name),
        &mut rgba,
    );
    // Changed with OK only: one step to undo.
    if let ColorEdit::Commit([r, g, b, _]) = edit {
        paint.color = [r, g, b, 1.0];
        if paint.kind == PaintKind::None {
            paint.kind = PaintKind::Solid;
        }
    }
    opens
}

fn paint_swatch(ui: &Ui, rect: Rect, paint: &Paint, stroke: bool, mixed: bool, hovered: bool) {
    let p = ui.painter();
    let c = color32(paint.color);
    match paint.kind {
        // AE: the selection's items differ (or there are none).
        _ if mixed => {
            p.rect_filled(rect, 1.0, color::APP_BG);
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "?",
                egui::FontId::proportional(rect.height() - 2.0),
                color::TEXT_STRONG,
            );
        }
        PaintKind::None => {
            p.rect_filled(rect, 1.0, color::BUTTON_ON);
            p.line_segment(
                [rect.left_bottom(), rect.right_top()],
                Stroke::new(1.5, Color32::from_rgb(220, 30, 30)),
            );
        }
        PaintKind::LinearGradient | PaintKind::RadialGradient => {
            let g = paint.gradient.parse();
            if paint.kind == PaintKind::LinearGradient {
                crate::panels::paint_gradient(p, rect, &g);
            } else {
                paint_radial(p, rect, &g);
            }
            if stroke {
                p.rect_filled(rect.shrink(4.0), 0.0, color::PANEL);
            }
        }
        _ if stroke => {
            p.rect_filled(rect, 1.0, c);
            p.rect_filled(rect.shrink(4.0), 0.0, color::PANEL);
        }
        _ => {
            p.rect_filled(rect, 1.0, c);
        }
    }
    let border = if hovered {
        color::TEXT_STRONG
    } else {
        theme::field_border()
    };
    p.rect_stroke(
        rect,
        1.0,
        Stroke::new(1.0, border),
        egui::StrokeKind::Outside,
    );
}

/// A radial gradient's colors, from the middle of `r` to its sides.
fn paint_radial(p: &egui::Painter, r: Rect, g: &bae_model::gradient::GradientColors) {
    const N: (u32, u32) = (16, 10);
    let mut mesh = theme::true_color_mesh(p.ctx());
    for y in 0..=N.1 {
        for x in 0..=N.0 {
            let part = vec2(x as f32 / N.0 as f32, y as f32 / N.1 as f32);
            let at = r.min + part * r.size();
            let far = (at - r.center()).length() / (r.width() / 2.0);
            let [cr, cg, cb] = color_picker::to_8bit(g.color_at(f64::from(far)));
            let c = Color32::from_rgb(cr, cg, cb);
            mesh.vertices.push(theme::true_color_vertex(at, c));
            if x > 0 && y > 0 {
                let i = y * (N.0 + 1) + x;
                let up = i - N.0 - 1;
                mesh.add_triangle(up - 1, up, i);
                mesh.add_triangle(up - 1, i, i - 1);
            }
        }
    }
    p.add(mesh);
}

/// Double-clicking Selection / Rotation: reset Scale / Rotation of the selected
/// layers at the current time (one undo step).
fn reset_selected(cx: &mut PanelContext<'_>, attr: &str) {
    let session = common::session(cx.resources);
    let (layers, time) = {
        let s = session.lock();
        (s.selected_layers.clone(), s.active_time())
    };
    let edits: Vec<serde_json::Value> = layers
        .iter()
        .filter(|l| cx.stage.has_prim(l))
        .map(|l| {
            let value = if attr == "transform:scale" {
                Value::Vec3([100.0, 100.0, 100.0])
            } else {
                Value::Float(0.0)
            };
            json!({
                "path": l,
                "attr": attr,
                "time": query::to_key_time(cx.stage, l, time),
                "value": value,
            })
        })
        .collect();
    if !edits.is_empty() {
        cx.invoke_with("attr.set_many", json!({ "edits": edits }));
    }
}
