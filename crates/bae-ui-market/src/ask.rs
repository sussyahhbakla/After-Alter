//! The question before a plug-in with code is installed.

use std::sync::Arc;

use bae_ui::dialog::{self, Outcome};
use bae_ui::icons::{self, Icon};
use bae_ui::theme::color;
use bae_ui::tr;
use egui::{Color32, RichText, Sense, vec2};

use crate::service::Service;

const WIDTH: f32 = 440.0;
const WARNING: Color32 = Color32::from_rgb(0xf2, 0x8c, 0x1a);

pub(crate) fn ui(ctx: &egui::Context, service: &Arc<Service>) {
    let (name, id, version, grants, whose, draws) = {
        let state = service.state();
        let Some(asked) = state.asked.front() else {
            return;
        };
        let plugin = &asked.staged.manifest().plugin;
        let theirs = asked.staged.package.locale.get(&["plugin", "name"]);
        (
            theirs.unwrap_or(&plugin.name).to_owned(),
            plugin.id.clone(),
            plugin.version.to_string(),
            asked.ask.grants.clone(),
            asked.staged.repository().map(ToString::to_string),
            !asked.staged.manifest().effects.is_empty(),
        )
    };
    let window = egui::Id::new("market ask");
    let title = tr("Install Plug-in");
    let shown = dialog::window(ctx, window, title, |ui| {
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing.y = 8.0;
        let question = tr("{name} {version} carries a script. It could:");
        let question = question.replace("{name}", &name);
        let question = question.replace("{version}", &version);
        ui.label(RichText::new(question).color(color::TEXT_STRONG));
        ui.add_space(2.0);
        let line = |ui: &mut egui::Ui, serious: bool, text: &str| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                let (icon, ink) = match serious {
                    true => (Icon::Alert, WARNING),
                    false => (Icon::Info, color::ICON),
                };
                icons::paint(ui.painter(), rect, icon, ink);
                ui.add(egui::Label::new(text).wrap());
            });
        };
        for grant in &grants {
            line(ui, grant.serious, &grant.sentence());
        }
        if let Some(whose) = &whose {
            let text = tr("It is {repository}'s, from GitHub. Nobody at BAE has looked at it.");
            line(ui, true, &text.replace("{repository}", whose));
            if draws {
                line(ui, true, tr(bae_market::github::MAY_HANG));
            }
        }
        ui.add_space(2.0);
        let hint = tr("BAE lets it do nothing else. Another version that wants more asks again.");
        ui.add(egui::Label::new(RichText::new(hint).color(color::TEXT_DIM)).wrap());
        ui.label(RichText::new(&id).color(color::TEXT_DISABLED));
        ui.add_space(8.0);
        dialog::buttons_labeled(ui, true, tr("Allow and Install"), tr("Cancel"))
    });
    match shown {
        Some(Outcome::Ok) => service.answer(true),
        Some(Outcome::Cancel) => service.answer(false),
        _ if dialog::closed_by_title_bar(ctx, window) => service.answer(false),
        _ => {}
    }
}
