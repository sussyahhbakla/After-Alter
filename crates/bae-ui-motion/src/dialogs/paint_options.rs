//! AE's Fill Options and Stroke Options: what "Fill:" and "Stroke:" in the Tools panel open. The
//! type (None, Solid Color, Linear or Radial Gradient), the blending mode and the opacity of the
//! fills (strokes) of the selected shapes, shown while Preview is on and one undo step with OK;
//! of the shapes drawn next, too. Laid out as in AE 26.2.1.

use bae_model::{PrimPath, PrimType, Stage, Time};
use bae_ui::dialog::{self, Choice, Outcome};
use bae_ui::theme::{self, color};
use bae_ui::widgets::{self, HotNumber};
use bae_ui::{Accessible as _, PanelContext, tr};
use egui::{Color32, Id, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};

use super::live::{Commands, LivePreview};
use crate::tools::{Paint, PaintKind};

/// The blending modes a shape's paint has, in AE's groups.
const BLEND: &[&[&str]] = &[
    &["normal"],
    &[
        "darken",
        "multiply",
        "color_burn",
        "linear_burn",
        "darker_color",
    ],
    &["lighten", "screen", "color_dodge", "add", "lighter_color"],
    &[
        "overlay",
        "soft_light",
        "hard_light",
        "linear_light",
        "vivid_light",
        "pin_light",
        "hard_mix",
    ],
    &["difference", "exclusion"],
    &["hue", "saturation", "color", "luminosity"],
];

pub(crate) const KINDS: [(PaintKind, &str); 4] = [
    (PaintKind::None, "None"),
    (PaintKind::Solid, "Solid"),
    (PaintKind::LinearGradient, "Linear Gradient"),
    (PaintKind::RadialGradient, "Radial Gradient"),
];

/// Size of the controls under the title bar, and their insets.
const W: f32 = 246.0;
const H: f32 = 136.0;
const INSET: egui::Margin = egui::Margin {
    left: 20,
    right: 20,
    top: 18,
    bottom: 20,
};

/// The open dialog.
#[derive(Clone, Debug)]
pub struct PaintOptions {
    stroke: bool,
    /// The selected shapes' fills or strokes; none: only what is drawn next.
    items: Vec<PrimPath>,
    time: Time,
    before: Paint,
    pub(crate) paint: Paint,
    /// Something was chosen (`items` can differ from `before`).
    touched: bool,
    preview: bool,
    live: LivePreview,
}

/// The parameters of a `shape.set_paint` that makes `items` what `paint` is; `before`: what they
/// were, if that is known and only what is new is to be set.
pub(crate) fn set_paint(
    stage: &Stage,
    items: &[PrimPath],
    paint: &Paint,
    before: Option<&Paint>,
    time: Time,
) -> Value {
    let is = |ty: &PrimType| {
        let of = |i| Some(stage.prim(i)?.prim_type()? == ty);
        items.iter().any(|i| of(i) == Some(true))
    };
    let gradients = is(&PrimType::GRADIENT_FILL) || is(&PrimType::GRADIENT_STROKE);
    let solid = paint.kind == PaintKind::Solid;
    let opacity = before.is_none_or(|b| b.opacity != paint.opacity);
    let blend = before.is_none_or(|b| b.blend_mode != paint.blend_mode);
    json!({
        "items": items,
        "paint": paint.kind,
        "color": (solid && gradients).then_some(paint.color),
        "gradient": paint.kind.is_gradient().then_some(&paint.gradient),
        "opacity": opacity.then_some(paint.opacity),
        "blend_mode": blend.then_some(&paint.blend_mode),
        "time": time,
    })
}

impl PaintOptions {
    pub(crate) fn new(stroke: bool, items: &[PrimPath], paint: &Paint, time: Time) -> Self {
        PaintOptions {
            stroke,
            items: items.to_vec(),
            time,
            before: paint.clone(),
            paint: paint.clone(),
            touched: false,
            preview: true,
            live: LivePreview::default(),
        }
    }

    fn commands(&self, stage: &Stage) -> Commands {
        if self.items.is_empty() || !self.touched {
            return Vec::new();
        }
        let params = set_paint(
            stage,
            &self.items,
            &self.paint,
            Some(&self.before),
            self.time,
        );
        vec![("shape.set_paint", params)]
    }

    pub(crate) fn ui(&mut self, ctx: &egui::Context, cx: &mut PanelContext<'_>) -> bool {
        let id = Id::new("bae-ui-motion.paint-options");
        let title = if self.stroke {
            "Stroke Options"
        } else {
            "Fill Options"
        };
        let was = self.paint.clone();
        let shown = dialog::window_inset(ctx, id, tr(title), INSET, |ui| self.body(ui, id));
        self.touched |= self.paint != was;
        match shown {
            Some(Outcome::Ok) => {
                let commands = self.commands(cx.stage);
                self.live.finish(cx, commands);
                let tools = crate::tools::shared(cx.resources);
                *tools.lock().options.paint_mut(self.stroke) = self.paint.clone();
                false
            }
            Some(Outcome::None) => {
                if self.preview {
                    let commands = self.commands(cx.stage);
                    self.live.show(cx, commands);
                } else {
                    self.live.revert(cx);
                }
                true
            }
            Some(Outcome::Cancel) => {
                self.live.revert(cx);
                false
            }
            None => {
                let keep = !dialog::closed_by_title_bar(ctx, id);
                if !keep {
                    self.live.revert(cx);
                }
                keep
            }
        }
    }

    /// Chooses `kind` (tests, too).
    pub(crate) fn choose(&mut self, kind: PaintKind) {
        self.paint.kind = kind;
        self.touched = true;
    }

    fn body(&mut self, ui: &mut Ui, id: Id) -> Outcome {
        let (area, _) = ui.allocate_exact_size(vec2(W, H), Sense::hover());
        let o = area.min.to_vec2();
        let place =
            |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y) + o, vec2(w, h));
        let at = |r: Rect| egui::UiBuilder::new().max_rect(r);
        for (i, (kind, name)) in KINDS.into_iter().enumerate() {
            let r = place(i as f32 * 36.0, 0.0, 24.0, 24.0);
            let on = self.paint.kind == kind;
            let resp = ui
                .interact(r, id.with(("type", i)), Sense::click())
                .labeled_toggle(egui::WidgetType::RadioButton, tr(name), on)
                .on_hover_text(tr(name));
            if resp.clicked() {
                self.choose(kind);
            }
            kind_button(ui, r, kind, self.paint.kind == kind, resp.hovered());
        }
        let name = KINDS.iter().find(|(k, _)| *k == self.paint.kind);
        ui.painter().text(
            place(144.0, 0.0, 0.0, 28.0).left_center(),
            egui::Align2::LEFT_CENTER,
            tr(name.map_or("", |(_, n)| n)),
            theme::body(),
            color::TEXT,
        );
        let usable = self.paint.kind != PaintKind::None;
        ui.scope_builder(at(place(0.0, 37.0, 110.0, 24.0)), |ui| {
            dialog::enabled_ui(ui, usable, |ui| self.blend_menu(ui));
        });
        ui.scope_builder(at(place(122.0, 37.0, 124.0, 24.0)), |ui| {
            dialog::enabled_ui(ui, usable, |ui| {
                dialog::line(ui, 24.0, |ui| {
                    ui.label(tr("Opacity:"));
                    ui.add_space(6.0);
                    let number = HotNumber::new(&mut self.paint.opacity)
                        .range(0.0..=100.0)
                        .suffix(" %")
                        .label(tr("Opacity"));
                    ui.add_enabled(usable, number);
                });
            });
        });
        ui.scope_builder(at(place(0.0, 80.0, 120.0, 18.0)), |ui| {
            widgets::checkbox(ui, &mut self.preview, tr("Preview"));
        });
        ui.scope_builder(at(place(60.0, 112.0, W - 60.0, 24.0)), |ui| {
            dialog::button_row(ui, true, tr("OK"), tr("Cancel"))
        })
        .inner
    }

    fn blend_menu(&mut self, ui: &mut Ui) {
        let modes: Vec<&str> = BLEND.iter().flat_map(|g| g.iter().copied()).collect();
        let mut choices = Vec::new();
        for (i, group) in BLEND.iter().enumerate() {
            if i > 0 {
                choices.push(Choice::Separator);
            }
            let name = |m: &&'static str| crate::timeline::blend_mode_name(m).unwrap_or(*m);
            choices.extend(group.iter().map(|m| Choice::Item(name(m))));
        }
        let mut i = modes.iter().position(|m| *m == self.paint.blend_mode);
        let sel = i.get_or_insert(0);
        let resp = dialog::dropdown(ui, "blend_mode", sel, &choices, 110.0)
            .labeled(egui::WidgetType::ComboBox, tr("Blend Mode"));
        if resp.changed() {
            self.paint.blend_mode = modes[*sel].to_owned();
        }
    }
}

/// The button of a type: a small picture of it.
fn kind_button(ui: &Ui, r: Rect, kind: PaintKind, on: bool, hovered: bool) {
    if kind.is_gradient() {
        let radial = kind == PaintKind::RadialGradient;
        super::gradient_editor::type_button(ui, r, radial, on, hovered);
        return;
    }
    let p = ui.painter();
    let ground = match (on, hovered) {
        (true, _) => Color32::from_gray(0x4a),
        (false, true) => Color32::from_gray(0x33),
        (false, false) => Color32::TRANSPARENT,
    };
    p.rect_filled(r, 3.0, ground);
    let inner = Rect::from_center_size(r.center(), vec2(14.0, 10.0));
    if kind == PaintKind::None {
        p.rect_filled(inner, 1.0, Color32::WHITE);
        let line = Stroke::new(1.5, Color32::from_rgb(0xe0, 0x30, 0x30));
        p.line_segment([inner.left_bottom(), inner.right_top()], line);
    } else {
        p.rect_filled(inner, 1.0, Color32::from_gray(0x8d));
    }
    let line = Stroke::new(1.0, color::ICON);
    p.rect_stroke(inner, 1.0, line, egui::StrokeKind::Outside);
}

/// English strings of the dialog (i18n completeness test).
#[cfg(test)]
pub(crate) const STRINGS: &[&str] = &[
    "Fill Options",
    "Stroke Options",
    "None",
    "Solid",
    "Linear Gradient",
    "Radial Gradient",
    "Opacity:",
    "Opacity",
    "Blend Mode",
    "Preview",
];
