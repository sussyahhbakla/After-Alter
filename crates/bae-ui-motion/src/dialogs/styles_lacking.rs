//! Render's question where some layer styles will not be in the file, as the computer has no
//! graphics card ([`crate::styles_lacking`]).

use bae_ui::{PanelContext, tr};

/// The open question.
#[derive(Clone, Debug)]
pub struct StylesLacking {
    layers: usize,
}

/// Asks before the queued items are rendered without styles of so many layers.
pub(crate) fn ask(cx: &PanelContext<'_>, layers: usize) {
    super::open(
        cx.resources,
        super::Dialog::StylesLacking(StylesLacking { layers }),
    );
}

const ONE: &str = "This computer has no graphics card, so some styles of 1 layer will be missing in the file. Render anyway?";
const MORE: &str = "This computer has no graphics card, so some styles of {n} layers will be missing in the file. Render anyway?";
const DRAWN: &str = "Drop shadows without noise, colour overlays and strokes in one colour are drawn, the others are not.";

impl StylesLacking {
    /// Draws the question; returns whether it stays open.
    pub(super) fn ui(&self, ctx: &egui::Context, cx: &PanelContext<'_>) -> bool {
        use bae_ui::dialog::{self, Outcome};
        let id = egui::Id::new("bae-ui-motion.styles-lacking");
        let shown = dialog::window(ctx, id, tr("Layer Styles Are Missing"), |ui| {
            ui.set_max_width(420.0);
            let text = tr(if self.layers == 1 { ONE } else { MORE });
            ui.label(text.replace("{n}", &self.layers.to_string()));
            ui.weak(tr(DRAWN));
            ui.add_space(8.0);
            dialog::buttons_labeled(ui, true, tr("Render Anyway"), tr("Cancel"))
        });
        let outcome = match shown {
            Some(outcome) => outcome,
            None if dialog::closed_by_title_bar(ctx, id) => Outcome::Cancel,
            None => Outcome::None,
        };
        if outcome == Outcome::Ok {
            crate::render_queue::render_over(cx);
        }
        outcome == Outcome::None
    }
}

pub(crate) const ZH: &[(&str, &str)] = &[
    ("Layer Styles Are Missing", "图层样式会缺"),
    ("Render Anyway", "仍然渲染"),
    (
        ONE,
        "这台电脑没有显卡，有 1 个图层的部分样式画不出来，导出的文件里会没有。仍然渲染吗？",
    ),
    (
        DRAWN,
        "投影（不带杂色）、颜色叠加、单色描边照画，其余的不画。",
    ),
    (
        MORE,
        "这台电脑没有显卡，有 {n} 个图层的部分样式画不出来，导出的文件里会没有。仍然渲染吗？",
    ),
];
