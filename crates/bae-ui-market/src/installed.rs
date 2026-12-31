//! What is installed: updating, switching off, removing.

use std::sync::Arc;

use bae_market::{Address, Installed, Origin};
use bae_ui::theme::{self, color};
use bae_ui::{Accessible as _, dialog, tr, widgets};
use egui::{Align, Layout, Rect, Sense, Ui, UiBuilder, pos2, vec2};

use crate::cards::{Offer, TOO_SLOW, empty, offer, offer_button, strip_with_button};
use crate::panel::{MarketPanel, PAD, name_of};
use crate::place;
use crate::service::Service;

const ROW_H: f32 = 62.0;

impl MarketPanel {
    pub(crate) fn installed_ui(&mut self, ui: &mut Ui, service: &Arc<Service>) {
        let (installed, updates, notice, looking) = {
            let state = service.state();
            (
                state.installed.clone(),
                state.updates.iter().filter(|u| !u.is_major()).count(),
                state.notice.clone(),
                state.looking,
            )
        };
        let area = ui.max_rect().shrink2(vec2(PAD, 0.0));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(area));
        let ui = &mut ui;
        ui.add_space(12.0);
        if let Some(notice) = notice {
            notice_ui(ui, service, &notice);
        }
        if installed.is_empty() {
            empty(
                ui,
                tr("Nothing is installed yet. A .baeplugin file can be dropped here, too."),
            );
            return;
        }
        ui.horizontal(|ui| {
            let count = tr("{n} plug-ins").replace("{n}", &installed.len().to_string());
            ui.label(egui::RichText::new(count).color(color::TEXT_DIM));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let text = if looking { "Checking..." } else { "Check Now" };
                if dialog::pill(ui, tr(text), false, !looking).clicked() {
                    service.check_now();
                }
                if updates > 0 {
                    let text = tr("Update All ({n})").replace("{n}", &updates.to_string());
                    if dialog::pill(ui, &text, true, true).clicked() {
                        service.update_all();
                    }
                }
            });
        });
        ui.add_space(8.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("market installed")
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 10.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                for plugin in installed.iter() {
                    self.installed_row(ui, service, plugin);
                }
            });
    }

    fn installed_row(&mut self, ui: &mut Ui, service: &Arc<Service>, plugin: &Installed) {
        let id = plugin.id();
        let name = name_of(plugin);
        let (rect, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
        let resp = resp.labeled(egui::WidgetType::Button, name);
        let hovered = ui.rect_contains_pointer(rect);
        ui.painter().rect_filled(
            rect,
            6.0,
            if hovered {
                color::ROW
            } else {
                color::TIMELINE_BG
            },
        );
        let (cover, listed) = {
            let state = service.state();
            let listing = state.catalog.as_ref().and_then(|c| c.get(id));
            (listing.and_then(|l| l.cover.clone()), listing.is_some())
        };
        let picture = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(82.0, ROW_H - 16.0));
        self.picture(ui, service, cover.as_ref(), picture, 4.0);
        // From the right: the switch, Remove, Update.
        let right = Rect::from_min_max(pos2(picture.right(), rect.top()), rect.max);
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(right.shrink2(vec2(14.0, 0.0)))
                .id_salt(id)
                .layout(Layout::right_to_left(Align::Center)),
        );
        row.spacing_mut().item_spacing.x = 10.0;
        let mut on = plugin.enabled;
        let switch = widgets::switch(&mut row, &mut on, tr("Enabled"));
        let label = format!("{} {name}", tr("Enabled"));
        let switch = switch.labeled_toggle(egui::WidgetType::Checkbox, &label, on);
        if switch.clicked() {
            service.enable(id, on);
        }
        // (What came with BAE is only switched off.)
        if !plugin.built_in {
            self.remove_ui(&mut row, service, id, name);
        }
        // (Whoever went back can have the newer one again: where it is offered as an update, by that.)
        let offered = service.state().update(id).map(|u| u.version.clone());
        let before = plugin.record.before.as_ref();
        if let Some(before) = before.filter(|b| offered.as_ref() != Some(&b.version)) {
            let text = match before.version < plugin.record.version {
                true => tr("Go Back to {version}"),
                false => tr("Change to {version}"),
            };
            let text = text.replace("{version}", &before.version.to_string());
            let button = dialog::pill(&mut row, &text, false, true);
            let button = button.labeled(egui::WidgetType::Button, &format!("{text} {name}"));
            if button.clicked() {
                service.go_back(id);
            }
        }
        self.begin_ui(&mut row, plugin);
        let offer = offer(service, id);
        let moved = service.state().moved.get(id).cloned();
        if matches!(offer, Offer::Update | Offer::Working(_)) && offer_button(&mut row, offer, name)
        {
            Self::take(service, offer, id);
        } else if let Some((to, _)) = &moved
            && dialog::pill(&mut row, tr("Update from There"), false, true).clicked()
        {
            service.install_from(&Address {
                repository: to.clone(),
                tag: None,
            });
        }
        let left = picture.right() + 12.0;
        let room = row.min_rect().left() - left - 10.0;
        let p = ui.painter();
        let ink = if plugin.enabled {
            color::TEXT_STRONG
        } else {
            color::TEXT_DIM
        };
        let bold = theme::bold(ui.ctx(), 12.5).unwrap_or_else(theme::body);
        let line = |y: f32| pos2(left, rect.center().y + y);
        widgets::clipped_text(p, line(-9.0), name, bold, ink, room);
        let failed = service.state().failed.get(id).cloned();
        let (about, ink) = match failed.or(moved.map(|(_, said)| said)) {
            Some(problem) => (problem, color::TRAFFIC_CLOSE),
            None if plugin.too_slow => (tr(TOO_SLOW).to_owned(), color::TRAFFIC_CLOSE),
            None => (about(service, plugin), color::TEXT_DIM),
        };
        widgets::clipped_text(p, line(9.0), &about, theme::body(), ink, room);
        if resp.clicked() && listed {
            self.open(id);
        }
    }

    fn remove_ui(&mut self, ui: &mut Ui, service: &Arc<Service>, id: &str, name: &str) {
        let asked = self.removing.as_deref() == Some(id);
        let text = if asked { "Remove" } else { "Remove..." };
        let button = dialog::pill(ui, tr(text), asked, true);
        let button = button.labeled(egui::WidgetType::Button, &format!("{} {name}", tr(text)));
        if asked && dialog::pill(ui, tr("Keep"), false, true).clicked() {
            self.removing = None;
        } else if button.clicked() {
            self.removing = match asked {
                true => {
                    service.remove(id);
                    None
                }
                false => Some(id.to_owned()),
            };
        }
    }
}

/// `1.0.0 → 1.1.0 · BAE · from a file`.
fn about(service: &Service, plugin: &Installed) -> String {
    let state = service.state();
    let mut parts = vec![match state.update(plugin.id()) {
        Some(update) => format!("{} → {}", plugin.record.version, update.version),
        None => plugin.record.version.to_string(),
    }];
    if state.update(plugin.id()).is_some_and(|u| u.is_major()) {
        parts.push(tr("pictures may look different with it").to_owned());
    } else if let (true, Some(before)) = (plugin.record.by_itself, &plugin.record.before) {
        let text = tr("updated by itself on {day}, it was {version}");
        let text = text.replace("{day}", &bae_platform::day_of(plugin.record.at));
        parts.push(text.replace("{version}", &before.version.to_string()));
    }
    let authors = &plugin.manifest.plugin.authors;
    if !authors.is_empty() {
        parts.push(authors.join(", "));
    }
    if plugin.built_in {
        parts.push(tr("Comes with BAE").to_owned());
    }
    match &plugin.record.origin {
        Origin::File => parts.push(tr("from a file").to_owned()),
        Origin::GitHub { repository, .. } => parts.push(format!("GitHub: {repository}")),
        Origin::Catalog(_) => {}
    }
    if !plugin.enabled {
        parts.push(tr("Disabled").to_owned());
    } else if let Some((at, _)) = place::together(plugin, &place::places(plugin)) {
        parts.push(at);
    }
    parts.join(" · ")
}

fn notice_ui(ui: &mut Ui, service: &Arc<Service>, notice: &str) {
    if strip_with_button(ui, notice, true, tr("OK")) {
        service.state().notice = None;
    }
}
