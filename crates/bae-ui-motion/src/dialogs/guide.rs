//! A guide in numbers (its right-click menu in the viewers, `viewer::guide_menu`): where it is, in
//! pixels or as a share of the picture, whether it lies or stands, and its color. And the name of
//! a guide template.

use bae_model::PrimPath;
use bae_ui::color_picker::{self, ColorEdit};
use bae_ui::dialog::{self, Choice, Outcome};
use bae_ui::{PanelContext, tr};
use egui::{Id, Ui};

use super::{Dialog, fields};
use crate::viewer::guide_menu;
use crate::viewer::guides::{Guide, guides_of, set_guides, size_of, usual_color};

/// Edit Guide.
#[derive(Clone, Debug)]
pub struct EditGuide {
    item: PrimPath,
    size: [u32; 2],
    /// The guide as it was.
    was: Guide,
    pub(crate) guide: Guide,
    /// Its place is shown as a share of the side.
    pub(crate) percent: bool,
    /// What a guide without a color of its own has (Preferences > Grids & Guides).
    usual: [f64; 3],
    /// The place opens edited.
    first: bool,
}

/// Save Guides as Template.
#[derive(Clone, Debug)]
pub struct GuideTemplate {
    item: PrimPath,
    pub(crate) name: String,
}

pub(crate) fn edit(cx: &PanelContext<'_>, item: &PrimPath, guide: Guide) {
    open(
        cx,
        Dialog::EditGuide(Box::new(EditGuide {
            item: item.clone(),
            size: size_of(cx.stage, item),
            was: guide,
            guide,
            percent: false,
            usual: usual_color(cx.resources),
            first: true,
        })),
    );
}

pub(crate) fn name_template(cx: &PanelContext<'_>, item: &PrimPath) {
    open(
        cx,
        Dialog::GuideTemplate(GuideTemplate {
            item: item.clone(),
            name: tr("My Guides").to_owned(),
        }),
    );
}

fn open(cx: &PanelContext<'_>, dialog: Dialog) {
    let dialogs = super::shared(cx.resources);
    let mut dialogs = dialogs.lock();
    if dialogs.open.is_none() {
        dialogs.open = Some(dialog);
    }
}

impl EditGuide {
    /// Returns whether the dialog stays open.
    pub(crate) fn ui(&mut self, ctx: &egui::Context, cx: &mut PanelContext<'_>) -> bool {
        let id = Id::new("bae-ui-motion.edit-guide");
        match dialog::window(ctx, id, tr("Edit Guide"), |ui| self.body(ui)) {
            Some(Outcome::Ok) => {
                self.accept(cx);
                false
            }
            Some(Outcome::Cancel) => false,
            Some(Outcome::None) => true,
            None => !dialog::closed_by_title_bar(ctx, id),
        }
    }

    /// The guide it was is this one now, wherever it is in the list. (Somebody else may have
    /// taken it away meanwhile: then there is nothing to change.)
    pub(crate) fn accept(&self, cx: &mut PanelContext<'_>) {
        let mut guides = guides_of(cx.stage, &self.item);
        let before = guides.clone();
        if let Some(there) = guides.iter_mut().find(|g| g.same_place(&self.was)) {
            *there = self.guide;
        }
        if guides != before {
            set_guides(cx, &self.item, &guides);
        }
    }

    fn body(&mut self, ui: &mut Ui) -> Outcome {
        fields::rows(ui);
        const FIELD: f32 = 130.0;
        let labels = ["Orientation:", "Units:", "Position:", "Color:"].map(tr);
        let column = dialog::widest(ui, &labels);
        ui.set_width(column + dialog::LABEL_GAP + FIELD + 60.0);
        dialog::row(ui, column, labels[0], |ui| {
            let mut which = usize::from(self.guide.vertical);
            let choices = ["Horizontal", "Vertical"].map(|t| Choice::Item(tr(t)));
            dialog::dropdown(ui, "orientation", &mut which, &choices, FIELD);
            self.guide.vertical = which == 1;
        });
        dialog::row(ui, column, labels[1], |ui| {
            let mut which = usize::from(self.percent);
            let choices = ["Pixels", "Percent"].map(|t| Choice::Item(tr(t)));
            dialog::dropdown(ui, "units", &mut which, &choices, FIELD);
            self.percent = which == 1;
        });
        dialog::row(ui, column, labels[2], |ui| {
            let one = match self.percent {
                true => self.guide.side(self.size) / 100.0,
                false => 1.0,
            };
            let unit = if self.percent { "%" } else { " px" };
            let mut at = self.guide.at / one;
            let (name, first) = (labels[2].trim_end_matches(':'), &mut self.first);
            let field = fields::value(
                ui,
                &mut at,
                -30_000.0..=30_000.0,
                2,
                unit,
                name,
                first,
                FIELD,
            );
            if field.changed() {
                self.guide.at = at * one;
            }
        });
        dialog::row(ui, column, labels[3], |ui| {
            let [r, g, b] = self.guide.color.unwrap_or(self.usual);
            let mut color = [r, g, b, 1.0];
            let size = egui::vec2(40.0, 22.0);
            let title = tr("Guide Color");
            let chosen = color_picker::color_button(ui, "color", &mut color, size, title, title);
            if let ColorEdit::Commit([r, g, b, _]) = chosen {
                self.guide.color = Some([r, g, b]).filter(|c| *c != self.usual);
            }
        });
        fields::buttons(ui, true)
    }
}

impl GuideTemplate {
    pub(crate) fn ui(&mut self, ctx: &egui::Context, cx: &PanelContext<'_>) -> bool {
        let id = Id::new("bae-ui-motion.guide-template");
        let title = tr("Save Guides as Template");
        let valid = guide_menu::can_be_named;
        match dialog::ask_name(ctx, id, title, tr("Name:"), &mut self.name, valid, None) {
            Outcome::Ok => {
                guide_menu::save(cx, &self.item, self.name.trim());
                false
            }
            Outcome::Cancel => false,
            Outcome::None => true,
        }
    }
}
