//! One plug-in: its pictures, what it does, what it may do, its versions.

use std::sync::Arc;

use bae_market::{Listing, Release, Review};
use bae_ui::icons::{self, Icon};
use bae_ui::theme::{self, color};
use bae_ui::{Accessible as _, dialog, tr, widgets};
use egui::{Align, Layout, Rect, RichText, Sense, Ui, UiBuilder, vec2};

use crate::cards::{Offer, TOO_SLOW, kind_title, offer, offer_button};
use crate::panel::{MarketPanel, PAD};
use crate::place;
use crate::service::{Service, has_code};
use crate::shelves;

const FACTS_W: f32 = 250.0;
const SHOT: egui::Vec2 = vec2(224.0, 126.0);

impl MarketPanel {
    pub(crate) fn details_ui(&mut self, ui: &mut Ui, service: &Arc<Service>, id: &str) {
        let catalog = service.state().catalog.clone();
        let listing = catalog.as_ref().and_then(|c| c.get(id));
        let area = ui.max_rect().shrink2(vec2(PAD, 0.0));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(area));
        let ui = &mut ui;
        ui.add_space(12.0);
        if back(ui).clicked() || listing.is_none() {
            self.page = self.before.clone();
            self.removing = None;
            return;
        }
        let Some((listing, release)) = listing.and_then(|l| Some((l, l.newest()?))) else {
            return;
        };
        ui.add_space(8.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt(("market details", id))
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 10.0);
                self.head_ui(ui, service, listing, release);
                ui.add_space(18.0);
                self.body_ui(ui, service, listing, release);
                ui.add_space(24.0);
            });
    }

    /// The name, who made it, and the buttons.
    fn head_ui(
        &mut self,
        ui: &mut Ui,
        service: &Arc<Service>,
        listing: &Listing,
        release: &Release,
    ) {
        let name = listing.name.get();
        let offer = offer(service, &listing.id);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 260.0).max(120.0));
                ui.spacing_mut().item_spacing.y = 5.0;
                let large = theme::bold(ui.ctx(), 20.0).unwrap_or_else(|| theme::font(20.0));
                ui.label(RichText::new(name).font(large).color(color::TEXT_STRONG));
                let by = format!("{} · {}", listing.author.name, kind_title(listing));
                ui.label(RichText::new(by).color(color::TEXT_DIM));
            });
            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if offer_button(ui, offer, name) {
                    Self::take(service, offer, &listing.id);
                }
                let there = service.state().installed(&listing.id).cloned();
                if let (Some(there), false) = (there, matches!(offer, Offer::Working(_))) {
                    self.manage_ui(ui, service, &there, name);
                }
            });
        });
        let failed = service.state().failed.get(&listing.id).cloned();
        if let Some(problem) = failed {
            ui.add_space(6.0);
            ui.label(RichText::new(problem).color(color::TRAFFIC_CLOSE));
        }
        let _ = release;
        ui.add_space(12.0);
        self.places_ui(ui, service, listing);
    }

    /// Where it is, and the button if there is one thing in it; where it will be before it is
    /// installed.
    fn places_ui(&mut self, ui: &mut Ui, service: &Arc<Service>, listing: &Listing) {
        let there = service.state().installed(&listing.id).cloned();
        let Some(there) = there else {
            let text = tr("Will be in {place}");
            let text = text.replace("{place}", &place::of_kind(listing.kind));
            ui.label(RichText::new(text).color(color::TEXT_DIM));
            return;
        };
        if !there.enabled {
            if there.too_slow {
                ui.label(RichText::new(tr(TOO_SLOW)).color(color::TRAFFIC_CLOSE));
            }
            return;
        }
        let places = place::places(&there);
        let Some((at, shows)) = place::together(&there, &places) else {
            return;
        };
        let mut row = place_row(ui, "place");
        if let [one] = &places[..] {
            self.place_button(&mut row, one);
        }
        self.place_link(&mut row, &at, shows);
    }

    /// Everything in it, each with its button.
    fn inside_ui(&mut self, ui: &mut Ui, service: &Arc<Service>, id: &str) {
        let there = service.state().installed(id).cloned();
        let places = there.filter(|there| there.enabled);
        let places = places.map_or_else(Vec::new, |there| place::places(&there));
        if places.len() < 2 {
            return;
        }
        ui.add_space(14.0);
        heading(ui, tr("What Is in It"));
        for place in &places {
            let mut row = place_row(ui, &place.name);
            self.place_button(&mut row, place);
            row.label(RichText::new(&place.name).color(color::TEXT_STRONG));
        }
    }

    /// Remove and Disable of an installed plug-in. (From right to left.)
    pub(crate) fn manage_ui(
        &mut self,
        ui: &mut Ui,
        service: &Arc<Service>,
        plugin: &bae_market::Installed,
        name: &str,
    ) {
        let (id, enabled) = (plugin.id(), plugin.enabled);
        if self.removing.as_deref() == Some(id) {
            // (One more click, in the same place: nothing is lost that cannot be had again.)
            let sure = dialog::pill(ui, tr("Remove"), true, true);
            let sure = sure.labeled(
                egui::WidgetType::Button,
                &format!("{} {name}?", tr("Remove")),
            );
            if sure.clicked() {
                self.removing = None;
                service.remove(id);
            }
            if dialog::pill(ui, tr("Keep"), false, true).clicked() {
                self.removing = None;
            }
            return;
        }
        // (What came with BAE is only switched off.)
        if !plugin.built_in {
            let remove = dialog::pill(ui, tr("Remove..."), false, true);
            let remove = remove.labeled(
                egui::WidgetType::Button,
                &format!("{} {name}", tr("Remove...")),
            );
            if remove.clicked() {
                self.removing = Some(id.to_owned());
            }
        }
        let text = if enabled { "Disable" } else { "Enable" };
        let toggle = dialog::pill(ui, tr(text), false, true);
        let toggle = toggle.labeled(egui::WidgetType::Button, &format!("{} {name}", tr(text)));
        if toggle.clicked() {
            service.enable(id, !enabled);
        }
    }

    /// The button of a plug-in with a template: a new project begins from it.
    pub(crate) fn begin_ui(&mut self, ui: &mut Ui, plugin: &bae_market::Installed) {
        if !plugin.enabled || plugin.manifest.templates.is_empty() {
            return;
        }
        let new = |place: &&place::Place| place.button.does.id == bae_ui::action::ids::NEW_PROJECT;
        if let Some(place) = place::places(plugin).iter().find(new) {
            self.place_button(ui, place);
        }
    }

    fn body_ui(
        &mut self,
        ui: &mut Ui,
        service: &Arc<Service>,
        listing: &Listing,
        release: &Release,
    ) {
        let width = ui.available_width();
        let wide = width > FACTS_W + 380.0;
        let category = {
            let state = service.state();
            let groups = state
                .catalog
                .as_ref()
                .map(|catalog| shelves::groups(catalog));
            let place = listing.places().into_iter().next();
            place.and_then(|place| shelves::title(&groups.unwrap_or_default(), &place))
        };
        let main = if wide { width - FACTS_W - 24.0 } else { width };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            ui.vertical(|ui| {
                ui.set_width(main);
                self.about_ui(ui, service, listing, release, main);
                if !wide {
                    ui.add_space(18.0);
                    facts_ui(ui, listing, release, category.as_deref());
                }
            });
            if wide {
                ui.vertical(|ui| {
                    ui.set_width(FACTS_W);
                    facts_ui(ui, listing, release, category.as_deref());
                });
            }
        });
    }

    fn about_ui(
        &mut self,
        ui: &mut Ui,
        service: &Arc<Service>,
        listing: &Listing,
        release: &Release,
        width: f32,
    ) {
        let size = vec2(width, (width * 9.0 / 16.0).min(360.0).round());
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        self.picture(ui, service, listing.cover.as_ref(), rect, 6.0);
        if !listing.screenshots.is_empty() {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for picture in &listing.screenshots {
                    let (rect, _) = ui.allocate_exact_size(SHOT, Sense::hover());
                    self.picture(ui, service, Some(picture), rect, 4.0);
                }
            });
        }
        ui.add_space(14.0);
        let about = match listing.about.is_empty() {
            true => listing.summary.get(),
            false => listing.about.get(),
        };
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.add(egui::Label::new(RichText::new(about).color(color::TEXT_STRONG)).wrap());
        self.inside_ui(ui, service, &listing.id);
        ui.add_space(14.0);
        heading(ui, tr("What It Can Do on This Computer"));
        may_ui(ui, release);
        ui.add_space(14.0);
        heading(ui, tr("Versions"));
        for release in &listing.versions {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new(release.version.to_string()).color(color::TEXT_STRONG));
                ui.label(RichText::new(&release.published).color(color::TEXT_DIM));
                if !release.fits() {
                    let needs = release.bae.as_ref().map(ToString::to_string);
                    let needs = needs.unwrap_or_else(|| release.platforms.join(", "));
                    let text = tr("Needs {what}").replace("{what}", &needs);
                    ui.label(RichText::new(text).color(color::TEXT_DIM));
                }
            });
            if !release.changes.is_empty() {
                ui.add(egui::Label::new(release.changes.get()).wrap());
            }
        }
    }
}

/// A line for a button and what is beside it.
fn place_row(ui: &mut Ui, of: &str) -> Ui {
    let size = vec2(ui.available_width(), dialog::CONTROL_H);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut row = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .id_salt(("place", of))
            .layout(Layout::left_to_right(Align::Center)),
    );
    row.spacing_mut().item_spacing.x = 12.0;
    row
}

/// What a version may do, in words.
fn may_ui(ui: &mut Ui, release: &Release) {
    let line = |ui: &mut Ui, icon: Icon, ink, text: &str| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            icons::paint(ui.painter(), rect, icon, ink);
            ui.add(egui::Label::new(text).wrap());
        });
    };
    if !has_code(release.level) {
        line(
            ui,
            Icon::Checkmark,
            color::CACHE_GREEN,
            tr(
                "Nothing but draw: it carries no code. It cannot read files, connect to anything or change BAE.",
            ),
        );
        return;
    }
    for grant in bae_market::Grant::of_keys(&release.permissions) {
        let (icon, ink) = match grant.serious {
            true => (Icon::Alert, dialog_warning()),
            false => (Icon::Info, color::ICON),
        };
        line(ui, icon, ink, &grant.sentence());
    }
    let asked = tr("It carries a script. You are asked before it is installed.");
    ui.label(RichText::new(asked).color(color::TEXT_DIM));
}

fn dialog_warning() -> egui::Color32 {
    egui::Color32::from_rgb(0xf2, 0x8c, 0x1a)
}

fn heading(ui: &mut Ui, text: &str) {
    let bold = theme::bold(ui.ctx(), 12.5).unwrap_or_else(theme::body);
    ui.label(RichText::new(text).font(bold).color(color::TEXT_STRONG));
}

/// The version, its size, the licence, where it comes from.
fn facts_ui(ui: &mut Ui, listing: &Listing, release: &Release, category: Option<&str>) {
    egui::Frame::new()
        .fill(color::TIMELINE_BG)
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 9.0;
            let mut fact = |name: &str, value: &str| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr(name)).color(color::TEXT_DIM));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let value = RichText::new(value).color(color::TEXT_STRONG);
                        ui.add(egui::Label::new(value).truncate());
                    });
                });
            };
            fact("Version", &release.version.to_string());
            fact("Updated", &release.published);
            fact("Size", &size_text(release.package.size));
            if let Some(category) = category {
                fact("Category", category);
            }
            fact("License", &listing.license);
            if let Some(needs) = &release.bae {
                fact("Needs BAE", &needs.to_string());
            }
            match release.review {
                Some(Review::Person) => fact("Checked", tr("by a person")),
                Some(Review::Machine) => fact("Checked", tr("by machine")),
                Some(Review::Other) | None => {}
            }
            if let Some(source) = &listing.repository
                && widgets::link(ui, tr("Source Code")).clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(source));
            }
            if bae_platform::links::TAKES_REPORTS
                && widgets::link(ui, tr("Report a Problem")).clicked()
            {
                ui.ctx()
                    .open_url(egui::OpenUrl::new_tab(report(&listing.id)));
            }
        });
}

/// Where a plug-in is reported: the page of a new issue with its id. Nothing of the user or
/// the computer is in it.
fn report(id: &str) -> String {
    let project = bae_platform::links::REPOSITORY;
    format!("{project}/issues/new?labels=market&title=Plug-in%20market%3A%20{id}")
}

pub(crate) fn size_text(bytes: u64) -> String {
    match bytes {
        0..1_000_000 => format!("{} KB", bytes.div_ceil(1000)),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}

/// The way back to where the plug-in was found.
fn back(ui: &mut Ui) -> egui::Response {
    let text = tr("Back");
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), theme::body(), color::ACCENT);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(14.0, 4.0), Sense::click());
    let resp = resp.labeled(egui::WidgetType::Button, text);
    let ink = if resp.hovered() {
        color::ACCENT_HOVER
    } else {
        color::ACCENT
    };
    let p = ui.painter();
    let mark = Rect::from_center_size(rect.left_center() + vec2(4.0, 0.0), vec2(9.0, 9.0));
    icons::paint(p, mark, Icon::ChevronLeft, ink);
    p.galley_with_override_text_color(rect.min + vec2(13.0, 2.0), galley, ink);
    resp
}
