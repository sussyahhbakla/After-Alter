//! The window "Import from After Effects": at the left what there is of the After Effects
//! chosen at the top, at the right what is in the one selected, OK and Cancel at the top
//! right as in Preferences. After the import it says what was done and what was not.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use bae_host::ae_prefs::{self, AfterEffects};
use bae_prefs::ae::{Doubt, Offer};
use bae_prefs::{Kind as Is, Pref, Preferences, PrefsStore, keys, schema};
use bae_ui::a11y::Accessible as _;
use bae_ui::dialog::{self, Choice};
use bae_ui::icons::{self, Icon};
use bae_ui::theme::{self, color};
use bae_ui::widgets;
use bae_ui::workbench::Workbench;
use bae_ui_motion::catalog::shortcuts as ae_shortcuts;
use egui::{Align2, Rect, RichText, Sense, Ui, UiBuilder, Vec2, pos2, vec2};

use super::workspaces::{AeWorkspace, Whose};
use super::{Contents, Done, Kind, contents, counted, filled};
use crate::i18n::tr;
use bae_ui::settings::text;

/// The window's request to the shell: a folder is to be chosen.
pub const CHOOSE_FOLDER: &str = "ae_import.choose_folder";

/// The window's content: as wide as Preferences.
const SIZE: Vec2 = vec2(892.0, 560.0);
const LIST_W: f32 = 262.0;
const ROW: f32 = 44.0;
/// Below the line with the After Effects and the one that says it is open.
const TOP: f32 = 64.0;
/// The line about the last import.
const FOOT: f32 = 34.0;

/// What is asked for in the window.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    Import,
    ChooseFolder,
    PutBack,
    Close,
}

/// Something that can be imported, and whether it is to be.
struct Pick<T> {
    of: T,
    on: bool,
}

/// A command, its shortcuts now and then; instead of the latter why it is left out.
type Command = (String, String, Result<String, &'static str>);

/// What the After Effects chosen has.
struct Found {
    contents: Contents,
    workspaces: Vec<Pick<usize>>,
    panels: bool,
    templates: bool,
    recent: bool,
    /// How AE's preferences differ from BAE's, once compared; and the names of the same.
    preferences: Option<(Vec<Pick<Offer>>, Vec<String>)>,
    shortcuts: bool,
    /// The keyboard shortcuts as the page shows them, once it has.
    commands: Option<Vec<Command>>,
}

/// What a thread finds out comes here.
pub(super) type Aside<T> = Arc<Mutex<Option<T>>>;

/// `what`, on a thread of its own; `ctx` is drawn again then.
pub(super) fn aside<T: Send + 'static>(
    ctx: &egui::Context,
    what: impl FnOnce() -> T + Send + 'static,
) -> Option<Aside<T>> {
    let told = Arc::new(Mutex::new(None));
    let tell = told.clone();
    let ctx = ctx.clone();
    let thread = std::thread::Builder::new().name("bae-ae-import".into());
    let started = thread.spawn(move || {
        let found = what();
        *tell.lock().unwrap_or_else(PoisonError::into_inner) = Some(found);
        ctx.request_repaint();
    });
    match started {
        Ok(_) => Some(told),
        Err(error) => {
            tracing::warn!("After Effects' settings are not read: {error}");
            None
        }
    }
}

/// What came, once it is there.
fn come<T>(told: &Option<Aside<T>>) -> Option<T> {
    let told = told.as_ref()?;
    told.lock().unwrap_or_else(PoisonError::into_inner).take()
}

pub struct Window {
    all: Vec<AfterEffects>,
    at: usize,
    found: Option<Found>,
    /// What is being read comes here.
    reading: Option<Aside<Contents>>,
    /// More After Effects, from places that take their time.
    looking: Option<Aside<Vec<AfterEffects>>>,
    shown: Kind,
    done: Option<Done>,
    /// What the last import was from, if it can be put back.
    last: Option<String>,
    repaint: egui::Context,
}

impl Window {
    /// Opens on what `kind` has, for the newest of `all`. `last`: what the last import was
    /// from.
    pub fn new(
        all: Vec<AfterEffects>,
        kind: Kind,
        last: Option<String>,
        ctx: &egui::Context,
    ) -> Self {
        let mut window = Window {
            all,
            at: 0,
            found: None,
            reading: None,
            looking: None,
            shown: kind,
            done: None,
            last,
            repaint: ctx.clone(),
        };
        window.read();
        window
    }

    /// Reads what the one chosen has, on a thread of its own.
    fn read(&mut self) {
        self.found = None;
        self.reading = None;
        let Some(ae) = self.all.get(self.at).cloned() else {
            return;
        };
        self.reading = aside(&self.repaint, move || contents(&ae));
    }

    /// Those that `find` finds come into the list, after the ones that are there.
    #[cfg(target_os = "linux")]
    pub fn look(&mut self, find: impl FnOnce() -> Vec<AfterEffects> + Send + 'static) {
        self.looking = aside(&self.repaint, find);
    }

    /// Waits for what is being read (tests).
    #[cfg(test)]
    pub fn wait(&mut self) {
        while self.reading.is_some() || self.looking.is_some() {
            self.take_read();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// Takes what was read, once it is there.
    fn take_read(&mut self) {
        if let Some(contents) = come(&self.reading) {
            self.reading = None;
            self.take(contents);
        }
        if let Some(more) = come(&self.looking) {
            self.looking = None;
            let first = self.all.is_empty();
            // (The user may have chosen the same folder meanwhile.)
            let new = more.into_iter().filter(|m| !self.all.contains(m));
            let new: Vec<_> = new.collect();
            self.all.extend(new);
            if first {
                self.read();
            }
        }
    }

    fn take(&mut self, contents: Contents) {
        let workspaces = contents.workspaces.iter().enumerate();
        let picks = workspaces.map(|(of, (_, whose))| Pick {
            of,
            on: *whose != Whose::AesOwn,
        });
        self.found = Some(Found {
            workspaces: picks.collect(),
            panels: !contents.panels.is_empty(),
            templates: !contents.templates.is_empty(),
            // (Not from the start: the list is of what is done in BAE.)
            recent: false,
            preferences: None,
            shortcuts: contents.shortcuts.is_some(),
            commands: None,
            contents,
        });
    }

    /// A folder the user chose, copied from another computer; `false`: there is nothing of
    /// After Effects in it.
    pub fn add_folder(&mut self, folder: &Path) -> bool {
        let mut found = ae_prefs::in_folder(folder);
        let same = |a: &AfterEffects, f: &AfterEffects| a.folder == f.folder && a.here == f.here;
        let first = found.first();
        let listed = first.and_then(|f| self.all.iter().position(|a| same(a, f)));
        found.retain(|f| self.all.iter().all(|a| !same(a, f)));
        if found.is_empty() {
            // (It is in the list already, so that one is meant.)
            if let Some(at) = listed.filter(|at| *at != self.at) {
                self.at = at;
                self.read();
            }
            return listed.is_some();
        }
        self.at = self.all.len();
        self.all.append(&mut found);
        self.read();
        true
    }

    pub fn after_effects(&self) -> Option<&AfterEffects> {
        self.all.get(self.at)
    }

    pub fn contents(&self) -> Option<&Contents> {
        self.found.as_ref().map(|f| &f.contents)
    }

    pub fn chosen_preferences(&self) -> Vec<(&'static str, serde_json::Value)> {
        let mut chosen = Vec::new();
        for pick in self.preferences() {
            if pick.on {
                chosen.push((pick.of.pref.key, pick.of.value.clone()));
            }
        }
        chosen
    }

    fn preferences(&self) -> &[Pick<Offer>] {
        let found = self.found.as_ref().and_then(|f| f.preferences.as_ref());
        found.map_or(&[], |(picks, _)| picks)
    }

    pub fn chosen_workspaces(&self) -> Vec<&(AeWorkspace, Whose)> {
        let mut chosen = Vec::new();
        if let Some(found) = &self.found {
            for pick in found.workspaces.iter().filter(|p| p.on) {
                chosen.push(&found.contents.workspaces[pick.of]);
            }
        }
        chosen
    }

    pub fn is_chosen(&self, kind: Kind) -> bool {
        match (&self.found, kind) {
            (_, Kind::Preferences) => self.preferences().iter().any(|p| p.on),
            (Some(f), Kind::Workspaces) => f.workspaces.iter().any(|p| p.on),
            (Some(f), Kind::ScriptPanels) => f.panels,
            (Some(f), Kind::Shortcuts) => f.shortcuts,
            (Some(f), Kind::Templates) => f.templates,
            (Some(f), Kind::Recent) => f.recent,
            _ => false,
        }
    }

    /// Says what the import did; `last`: what can be put back now.
    pub fn finish(&mut self, done: Done, last: Option<String>) {
        self.last = last;
        let first = done.moved.first().map(|(kind, _)| *kind);
        self.shown = first.unwrap_or(self.shown);
        self.done = Some(done);
    }

    /// Everything was put back; `last`: what can be put back now.
    pub fn was_put_back(&mut self, last: Option<String>) {
        self.done = None;
        if let Some(found) = &mut self.found {
            (found.preferences, found.commands) = (None, None);
        }
        self.last = last;
    }

    /// Draws the window.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        workbench: &Workbench,
        store: &PrefsStore,
    ) -> Option<Answer> {
        // (After a graphics card that was lost the window draws in another one.)
        self.repaint = ctx.clone();
        self.take_read();
        let mine = store.current();
        if let Some(found) = &mut self.found {
            found.compare(&mine);
        }
        let id = egui::Id::new("bae.ae-import");
        let title = tr("Import from After Effects");
        match dialog::window(ctx, id, title, |ui| self.draw(ui, workbench, &mine)) {
            Some(answer) => answer,
            None if dialog::closed_by_title_bar(ctx, id) => Some(Answer::Close),
            None => None,
        }
    }

    fn draw(&mut self, ui: &mut Ui, workbench: &Workbench, mine: &Preferences) -> Option<Answer> {
        let mut answer = None;
        let room = ui.ctx().content_rect().height() - dialog::TITLE_BAR_H - 2.0 * dialog::MARGIN;
        let size = vec2(SIZE.x, SIZE.y.min(room - 24.0).max(260.0));
        let (all, _) = ui.allocate_exact_size(size, Sense::hover());
        let can_import = [
            Kind::Preferences,
            Kind::Shortcuts,
            Kind::Workspaces,
            Kind::ScriptPanels,
            Kind::Templates,
            Kind::Recent,
        ];
        let can_import = can_import.iter().any(|kind| self.is_chosen(*kind));
        let (ok, cancel, ready) = match self.done {
            Some(_) => (tr("Done"), self.last.as_ref().map(|_| tr("Put Back")), true),
            None => (tr("Import"), Some(tr("Cancel")), can_import),
        };
        // OK and Cancel, one under the other; after the import Put Back is in Cancel's place.
        let bold = theme::bold(ui.ctx(), theme::metrics::FONT_SIZE);
        let font = bold.unwrap_or_else(theme::body);
        let width = [ok, cancel.unwrap_or_default()].map(|text| {
            let painter = ui.painter();
            let galley = painter.layout_no_wrap(text.to_owned(), font.clone(), color::TEXT);
            galley.size().x + 30.0
        });
        let width = width.into_iter().fold(76.0_f32, f32::max);
        let mut buttons = part(ui, pos2(all.right() - width, all.top()), all.max);
        buttons.spacing_mut().item_spacing.y = 8.0;
        let mut button = |text, default, enabled| {
            dialog::pill_width(&mut buttons, text, default, enabled, width).clicked()
        };
        let clicked_ok = button(ok, true, ready);
        let clicked_other = cancel.is_some_and(|text| button(text, false, true));
        let keys = dialog::keys(ui.ctx(), ready);
        if clicked_ok || keys == dialog::Outcome::Ok {
            answer = Some(match self.done {
                Some(_) => Answer::Close,
                None => Answer::Import,
            });
        } else if clicked_other && self.done.is_some() {
            answer = Some(Answer::PutBack);
        } else if clicked_other || keys == dialog::Outcome::Cancel {
            answer = Some(Answer::Close);
        }

        let right = all.right() - width - 12.0;
        let mut top = part(ui, all.min, pos2(right, all.top() + TOP));
        if self.top(&mut top) {
            answer = Some(Answer::ChooseFolder);
        }
        let last = self.last.clone().filter(|_| self.done.is_none());
        let foot = if last.is_some() { FOOT } else { 0.0 };
        let bottom = all.bottom() - foot;
        let list = Rect::from_min_max(
            pos2(all.left(), all.top() + TOP),
            pos2(all.left() + LIST_W, bottom),
        );
        let border = egui::Stroke::new(1.0, color::FIELD_BORDER);
        let inside = egui::StrokeKind::Inside;
        ui.painter().rect(list, 4.0, color::FIELD, border, inside);
        let mut rows = part(ui, list.min + Vec2::splat(1.0), list.max - Vec2::splat(1.0));
        let scroll = egui::ScrollArea::vertical().id_salt("ae import list");
        scroll.auto_shrink([false, false]).show(&mut rows, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(2.0);
            self.list(ui);
        });
        let mut page = part(
            ui,
            pos2(list.right() + 14.0, list.top()),
            pos2(right, bottom),
        );
        let scroll = egui::ScrollArea::vertical().id_salt(("ae import", self.shown as u8));
        scroll.auto_shrink([false, false]).show(&mut page, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            self.page(ui, workbench, mine);
        });
        if let Some(from) = last {
            let mut line = part(ui, pos2(all.left(), bottom + foot - 24.0), all.max);
            line.horizontal(|ui| {
                if dialog::button(ui, tr("Put Back"), 0.0).clicked() {
                    answer = Some(Answer::PutBack);
                }
                let last = "Goes back to how BAE was before the import from {name}.";
                let last = filled(last, &[("{name}", &from)]);
                ui.label(RichText::new(last).color(color::TEXT_DIM));
            });
        }
        answer
    }

    /// Which After Effects; whether a folder is to be chosen.
    fn top(&mut self, ui: &mut Ui) -> bool {
        let mut choose = false;
        if self.done.is_some() {
            let name = self.after_effects().map_or("", |ae| &ae.name);
            let said = filled("Imported from {name}", &[("{name}", name)]);
            ui.label(RichText::new(said).color(color::TEXT_STRONG));
            if self.last.is_some() {
                let more = tr("It can be put back later too: open this window again.");
                ui.label(RichText::new(more).color(color::TEXT_DIM));
            }
            return false;
        }
        let mut at = self.at;
        dialog::line(ui, 24.0, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(tr("Settings of:"));
            if !self.all.is_empty() {
                let names: Vec<_> = self.all.iter().map(|ae| Choice::Item(&ae.name)).collect();
                dialog::dropdown(ui, "ae", &mut at, &names, 300.0);
            }
            choose = dialog::button(ui, tr("Choose Folder..."), 0.0)
                .on_hover_text(tr(
                    "The folder of an After Effects' settings, copied from another computer",
                ))
                .clicked();
        });
        if at != self.at {
            self.at = at;
            self.read();
        }
        if self.found.as_ref().is_some_and(|f| f.contents.open) {
            let open = tr(
                "After Effects is open. What was changed in it just now is written when it quits; this is what it wrote last.",
            );
            ui.label(RichText::new(open).color(color::TEXT_DIM));
        }
        choose
    }

    /// What there is of each kind.
    fn list(&mut self, ui: &mut Ui) {
        if let Some(done) = &self.done {
            for (kind, said) in done.moved.clone() {
                self.row(ui, kind, &said, Mark::Done);
            }
            return;
        }
        let Some(found) = &self.found else {
            if self.reading.is_some() || self.looking.is_some() {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.spinner();
                    ui.label(tr("Reading..."));
                });
            }
            return;
        };
        let contents = &found.contents;
        let on = found.workspaces.iter().filter(|p| p.on).count();
        let workspaces = match contents.workspaces.len() {
            0 => tr("None were changed or made").to_owned(),
            n => {
                let chosen = || found.workspaces.iter().filter(|p| p.on);
                let all = &contents.workspaces;
                let used = chosen().find(|p| all[p.of].1 == Whose::InUse);
                let front = used.or_else(|| chosen().next()).map(|p| &all[p.of].0.name);
                let said = match front {
                    Some(_) => "{on} of {n}, then “{name}” in front",
                    None => "{on} of {n}",
                };
                let (on, n) = (on.to_string(), n.to_string());
                let front = front.map_or("", |f| f);
                filled(said, &[("{on}", &on), ("{n}", &n), ("{name}", front)])
            }
        };
        let panels: Vec<_> = contents
            .panels
            .iter()
            .map(|p| script_name(&p.script))
            .collect();
        let panels = match panels.len() {
            0 => tr("None were open").to_owned(),
            n => {
                let (n, panels) = (n.to_string(), panels.join(tr(", ")));
                let with = [("{n}", &*n), ("{panels}", &*panels)];
                filled("{n} open: {panels}", &with)
            }
        };
        let templates = match contents.templates.names().concat() {
            none if none.is_empty() => tr("Only After Effects' own").to_owned(),
            names => names.join(tr(", ")),
        };
        let recent = counted("{n} .aep", contents.recent.len());
        let here = self.after_effects().is_some_and(|ae| ae.here);
        let picks = found.preferences.as_ref();
        let picks = picks.map_or(&[][..], |(picks, _)| &picks[..]);
        let changed = picks.iter().filter(|p| p.of.doubt.is_none()).count();
        let preferences = match (changed, picks.len() - changed) {
            (0, 0) => tr("The same as BAE's").to_owned(),
            (0, _) => tr("You changed none").to_owned(),
            (n, 0) => counted("You changed {n}", n),
            (n, others) => {
                let (n, others) = (n.to_string(), others.to_string());
                let with = [("{n}", &*n), ("{others}", &*others)];
                filled("You changed {n}; {others} defaults are different", &with)
            }
        };
        let any = picks.iter().any(|p| p.on);
        let shortcuts = match &contents.shortcuts {
            None => tr("AE's own, none were changed").to_owned(),
            Some((name, changed)) => {
                let n = changed.len().to_string();
                let with = [("{name}", &**name), ("{n}", &*n)];
                filled("“{name}”, {n} commands changed", &with)
            }
        };
        let counts = [
            counted("{n}, from After Effects' folders", contents.plug_ins),
            counted("{n}, in File ▸ Scripts and Window", contents.scripts),
        ];
        let marks = [
            Mark::check(picks.is_empty(), any),
            Mark::check(contents.shortcuts.is_none(), found.shortcuts),
            Mark::check(found.workspaces.is_empty(), on > 0),
            Mark::check(contents.panels.is_empty(), found.panels),
            Mark::check(contents.templates.is_empty(), found.templates),
            Mark::check(contents.recent.is_empty(), found.recent),
        ];
        section(ui, tr("To Import"));
        self.row(ui, Kind::Preferences, &preferences, marks[0]);
        self.row(ui, Kind::Shortcuts, &shortcuts, marks[1]);
        self.row(ui, Kind::Workspaces, &workspaces, marks[2]);
        self.row(ui, Kind::ScriptPanels, &panels, marks[3]);
        self.row(ui, Kind::Templates, &templates, marks[4]);
        self.row(ui, Kind::Recent, &recent, marks[5]);
        if here {
            section(ui, tr("In Use Already"));
            self.row(ui, Kind::PlugIns, &counts[0], Mark::Done);
            self.row(ui, Kind::Scripts, &counts[1], Mark::Done);
        }
    }

    /// A row of the list: a click selects it, one on its box checks it.
    fn row(&mut self, ui: &mut Ui, kind: Kind, said: &str, mark: Mark) {
        let size = vec2(ui.available_width(), ROW);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let selected = self.shown == kind;
        let title = kind.title();
        let selectable = egui::WidgetType::SelectableLabel;
        let resp = resp.labeled_toggle(selectable, title, selected);
        if selected || resp.hovered() {
            let fill = if selected { color::HOVER } else { color::PANEL };
            ui.painter().rect_filled(rect, 0.0, fill);
        }
        let text = rect.left_top() + vec2(30.0, 14.0);
        let ink = if selected {
            color::TEXT_STRONG
        } else {
            color::TEXT
        };
        ui.painter()
            .text(text, Align2::LEFT_CENTER, title, theme::body(), ink);
        let mut job = egui::text::LayoutJob::simple_singleline(
            said.to_owned(),
            egui::FontId::proportional(11.0),
            color::TEXT_DIM,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 38.0);
        let galley = ui.painter().layout_job(job);
        let at = pos2(text.x, rect.top() + 24.0);
        let place = Rect::from_min_size(at, galley.size());
        ui.painter().galley(at, galley, color::TEXT_DIM);
        let read = ui.interact(place, resp.id.with("said"), Sense::hover());
        read.labeled(egui::WidgetType::Label, said);
        let square = Rect::from_center_size(pos2(rect.left() + 15.0, text.y), Vec2::splat(16.0));
        match mark {
            Mark::Done => icons::paint(ui.painter(), square, Icon::Checkmark, color::CACHE_GREEN),
            Mark::None => {}
            Mark::Check(mut on) => {
                let mut check =
                    ui.new_child(UiBuilder::new().max_rect(square.translate(vec2(2.0, 0.0))));
                let name = filled("Import: {name}", &[("{name}", title)]);
                let clicked = widgets::checkbox(&mut check, &mut on, "");
                let clicked = clicked.labeled_toggle(egui::WidgetType::Checkbox, &name, on);
                if clicked.changed() || clicked.clicked() {
                    self.check(kind, on);
                }
            }
        }
        if resp.clicked() {
            self.shown = kind;
        }
    }

    /// Chooses all of a kind, or nothing. Again all: those that were chosen from the start.
    fn check(&mut self, kind: Kind, on: bool) {
        self.shown = kind;
        let Some(found) = &mut self.found else {
            return;
        };
        match kind {
            Kind::Workspaces => {
                let all = &found.contents.workspaces;
                let users = |p: &Pick<usize>| all[p.of].1 != Whose::AesOwn;
                let any = found.workspaces.iter().any(users);
                for pick in &mut found.workspaces {
                    pick.on = on && (!any || users(pick));
                }
            }
            Kind::ScriptPanels => found.panels = on,
            Kind::Templates => found.templates = on,
            Kind::Recent => found.recent = on,
            Kind::Preferences => {
                let picks = found.preferences.iter_mut();
                let picks = picks.flat_map(|(picks, _)| picks.iter_mut());
                let picks: Vec<_> = picks.collect();
                let any = picks.iter().any(|p| p.of.doubt.is_none());
                for pick in picks {
                    pick.on = on && (!any || pick.of.doubt.is_none());
                }
            }
            Kind::Shortcuts => found.shortcuts = on,
            Kind::PlugIns | Kind::Scripts => {}
        }
    }

    /// What is in the kind selected.
    fn page(&mut self, ui: &mut Ui, workbench: &Workbench, mine: &Preferences) {
        if let Some(done) = &self.done {
            if done.left.is_empty() {
                ui.label(tr("Everything was imported."));
                return;
            }
            dialog::group(ui, tr("Not Imported"), |ui| {
                dialog::line(ui, 20.0, |ui| {
                    let half = ui.available_width() * 0.5;
                    cell(ui, tr("What"), half, color::TEXT_DIM);
                    cell(ui, tr("Why"), half, color::TEXT_DIM);
                });
                for (what, why) in &done.left {
                    let height = 20.0;
                    dialog::line(ui, height, |ui| {
                        let half = ui.available_width() * 0.5;
                        cell(ui, what, half, color::TEXT_STRONG);
                        cell(ui, why, half, color::TEXT);
                    });
                }
            });
            return;
        }
        if self.all.is_empty() && self.looking.is_none() {
            note(
                ui,
                tr(
                    "There are no settings of an After Effects on this computer. To take over those of another computer, copy this folder here and choose it:",
                ),
            );
            if cfg!(not(target_os = "macos")) {
                note(ui, r"C:\Users\…\AppData\Roaming\Adobe\After Effects");
            }
            if cfg!(not(windows)) {
                note(ui, "~/Library/Preferences/Adobe/After Effects");
            }
            return;
        }
        let Some(found) = &mut self.found else {
            return;
        };
        for (file, why) in &found.contents.unread {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            let with = [("{file}", &*name), ("{why}", why.as_str())];
            note(ui, &filled("{file} could not be read: {why}", &with));
        }
        match self.shown {
            Kind::Preferences => preferences_page(ui, found, mine),
            Kind::Shortcuts => shortcuts_page(ui, found, workbench),
            Kind::Workspaces => workspaces_page(ui, found, workbench),
            Kind::ScriptPanels => panels_page(ui, &found.contents, workbench),
            Kind::Templates => templates_page(ui, &found.contents),
            Kind::Recent => {
                note(
                    ui,
                    tr(
                        "These After Effects projects are added to the recent projects on the Home screen and in File ▸ Open Recent. The files stay where they are.",
                    ),
                );
                dialog::group(ui, tr("Recent Projects"), |ui| {
                    for (path, _) in &found.contents.recent {
                        dialog::line(ui, 20.0, |ui| {
                            let name = path.file_name().unwrap_or_default().to_string_lossy();
                            let folder = path.parent().unwrap_or(path).display().to_string();
                            let width = ui.available_width();
                            cell(ui, &name, width * 0.4, color::TEXT);
                            cell(ui, &folder, width * 0.58, color::TEXT_DIM);
                        });
                    }
                });
            }
            Kind::PlugIns | Kind::Scripts => {
                note(
                    ui,
                    tr(match self.shown {
                        Kind::PlugIns => {
                            "BAE uses the plug-ins that are in After Effects' folders where they are."
                        }
                        _ => {
                            "The scripts in After Effects' folders are in File ▸ Scripts, their panels in the Window menu."
                        }
                    }),
                );
                note(
                    ui,
                    tr(
                        "Preferences ▸ Plug-in & Script Folders shows the folders; others can be added there.",
                    ),
                );
            }
        }
    }
}

/// A part of the window from `min` to `max`: nothing is drawn beside it.
#[inline(never)]
fn part(ui: &mut Ui, min: egui::Pos2, max: egui::Pos2) -> Ui {
    let rect = Rect::from_min_max(min, max);
    let mut part = ui.new_child(UiBuilder::new().max_rect(rect));
    part.set_clip_rect(rect.expand(1.0).intersect(ui.clip_rect()));
    part
}

impl Found {
    /// Compares AE's preferences with BAE's, `mine`, once.
    fn compare(&mut self, mine: &Preferences) {
        let contents = &self.contents;
        self.preferences.get_or_insert_with(|| {
            let found = contents.values.offers(mine, contents.place);
            let picks = found.offers.into_iter().map(|of| Pick {
                on: of.doubt.is_none(),
                of,
            });
            (
                picks.collect(),
                found.same.into_iter().map(name_of).collect(),
            )
        });
    }
}

/// What stands before a row.
#[derive(Clone, Copy)]
enum Mark {
    Check(bool),
    Done,
    None,
}

impl Mark {
    fn check(none: bool, on: bool) -> Self {
        if none { Mark::None } else { Mark::Check(on) }
    }
}

impl Kind {
    fn title(self) -> &'static str {
        tr(match self {
            Kind::Preferences => "Preferences",
            Kind::Shortcuts => "Keyboard Shortcuts",
            Kind::Workspaces => "Workspaces",
            Kind::ScriptPanels => "Where Script Panels Are",
            Kind::Templates => "Render Templates",
            Kind::Recent => "Recent Projects",
            Kind::PlugIns => "Plug-ins",
            Kind::Scripts => "Scripts",
        })
    }
}

fn section(ui: &mut Ui, text: &str) {
    let size = vec2(ui.available_width(), 24.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let font = egui::FontId::proportional(11.0);
    let at = rect.left_bottom() + vec2(8.0, -5.0);
    let align = Align2::LEFT_BOTTOM;
    ui.painter().text(at, align, text, font, color::TEXT_DIM);
}

fn note(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).color(color::TEXT)).wrap());
}

/// Text in a column `width` wide, cut where that ends.
fn cell(ui: &mut Ui, text: &str, width: f32, ink: egui::Color32) {
    let size = vec2(width, ui.available_height());
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), theme::body(), ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width - 10.0);
    let galley = ui.painter().layout_job(job);
    let cut = galley.elided;
    let at = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, ink);
    let resp = resp.labeled(egui::WidgetType::Label, text);
    if cut {
        resp.on_hover_text(text);
    }
}

/// `Motion Tools 2` of `Motion Tools 2.jsxbin`.
fn script_name(file: &str) -> &str {
    let mut ends = [".jsxbin", ".jsx", ".js"].iter();
    ends.find_map(|end| file.strip_suffix(end)).unwrap_or(file)
}

fn workspaces_page(ui: &mut Ui, found: &mut Found, workbench: &Workbench) {
    let all = &found.contents.workspaces;
    if all.is_empty() {
        note(
            ui,
            tr("After Effects keeps the workspaces that were made or changed; there are none."),
        );
        return;
    }
    dialog::group(ui, tr("Workspaces"), |ui| {
        for pick in &mut found.workspaces {
            let (workspace, whose) = &all[pick.of];
            dialog::line(ui, 22.0, |ui| {
                let half = ui.available_width() * 0.5;
                ui.allocate_ui(vec2(half, 22.0), |ui| {
                    ui.set_min_width(half);
                    widgets::checkbox(ui, &mut pick.on, &workspace.name);
                });
                let whose = tr(match whose {
                    Whose::InUse => "In use when After Effects quit",
                    Whose::Users => "Made by you",
                    Whose::AesOwn => "After Effects' own, changed",
                });
                cell(ui, whose, half, color::TEXT_DIM);
            });
        }
    });
    ui.add_space(6.0);
    note(
        ui,
        tr("They come into Window ▸ Workspace beside BAE's own, which stay as they are."),
    );
    let mut missing: Vec<String> = Vec::new();
    for pick in found.workspaces.iter().filter(|p| p.on) {
        for panel in all[pick.of].0.left_out(&|id| workbench.has_panel(id)) {
            if !missing.contains(&panel) {
                missing.push(panel);
            }
        }
    }
    if !missing.is_empty() {
        let text = "BAE does not have these panels, their places go to the others: {panels}.";
        let names: Vec<_> = missing.iter().map(|p| script_name(p)).collect();
        note(ui, &filled(text, &[("{panels}", &names.join(tr(", ")))]));
    }
}

/// The name of a preference, where several of its page have the same with that of its box.
pub fn name_of(p: &Pref) -> String {
    for (of, name) in [
        ("labels.label_color_", "Label {n}: Color"),
        ("labels.label_name_", "Label {n}: Name"),
    ] {
        if let Some(n) = p.key.strip_prefix(of) {
            return filled(name, &[("{n}", n)]);
        }
    }
    let label = match p.label {
        "" => tr("Project Template"),
        label => text(label).trim_end_matches([':', '：']),
    };
    let place = schema::place_of(p.key);
    let same = |o: &&&Pref| {
        o.label == p.label && schema::place_of(o.key).map(|o| o.0) == place.map(|p| p.0)
    };
    match place {
        Some((_, group)) if !group.is_empty() && schema::all().iter().filter(same).count() > 1 => {
            format!("{}: {label}", text(group))
        }
        _ => label.to_owned(),
    }
}

/// A preference's value as the dialog shows it.
fn shown(p: &Pref, value: Option<&serde_json::Value>) -> String {
    let Some(value) = value else {
        return String::new();
    };
    let said = value.as_str().unwrap_or_default();
    match p.kind {
        Is::Bool => tr(if value == true { "On" } else { "Off" }).to_owned(),
        Is::Choice { options, .. } => {
            let choice = options.iter().find(|o| o.value == said);
            choice.map_or(said, |o| text(o.label)).to_owned()
        }
        Is::Label => {
            let at = value.as_u64().unwrap_or(0) as usize;
            let name = bae_prefs::LABEL_NAMES.get(at);
            text(name.copied().unwrap_or_default()).to_owned()
        }
        Is::Int { .. } | Is::Float { .. } | Is::Slider { .. } => {
            let number = value.as_f64().unwrap_or(0.0);
            format!("{number} {}", text(p.unit)).trim_end().to_owned()
        }
        Is::Text if text(said) != said && !said.is_empty() => text(said).to_owned(),
        _ => said.to_owned(),
    }
}

fn preferences_page(ui: &mut Ui, found: &mut Found, mine: &Preferences) {
    let Some((picks, same)) = &mut found.preferences else {
        return;
    };
    let mut group =
        |title: &'static str, more: Option<&str>, of: &dyn Fn(Option<Doubt>) -> bool| {
            let count = picks.iter().filter(|p| of(p.of.doubt)).count();
            if count == 0 {
                return;
            }
            dialog::group(ui, &counted(title, count), |ui| {
                dialog::line(ui, 20.0, |ui| {
                    let width = ui.available_width();
                    ui.add_space(22.0);
                    let dim = color::TEXT_DIM;
                    cell(ui, tr("Setting"), width * 0.54 - 28.0, dim);
                    cell(ui, tr("In BAE Now"), width * 0.23 - 6.0, dim);
                    cell(ui, tr("After the Import"), width * 0.23 - 6.0, dim);
                });
                let mut page = "";
                for pick in picks.iter_mut().filter(|p| of(p.of.doubt)) {
                    let p = pick.of.pref;
                    let on = schema::place_of(p.key).map_or("Not in the Dialog", |(page, _)| page);
                    if on != page {
                        page = on;
                        let title = RichText::new(match schema::place_of(p.key) {
                            Some(_) => text(page),
                            None => tr(page),
                        });
                        ui.label(title.color(color::TEXT_DIM));
                    }
                    dialog::line(ui, 20.0, |ui| {
                        let width = ui.available_width();
                        let name = name_of(p);
                        let room = width * 0.54 - 6.0;
                        ui.allocate_ui(vec2(room, 20.0), |ui| {
                            ui.set_min_width(room);
                            ui.set_max_width(room);
                            let checked = widgets::checkbox(ui, &mut pick.on, &name);
                            checked.on_hover_text(&name);
                        });
                        let now = match p.key {
                            keys::DISK_LIMIT_GB if mine.explicit_disk_limit_gb().is_none() => {
                                tr("Automatic").to_owned()
                            }
                            _ => shown(p, mine.get(p.key)),
                        };
                        let room = width * 0.23 - 6.0;
                        value_cell(ui, p, &now, room, color::TEXT);
                        value_cell(
                            ui,
                            p,
                            &shown(p, Some(&pick.of.value)),
                            room,
                            color::TEXT_STRONG,
                        );
                    });
                }
                if let Some(more) = more {
                    ui.label(RichText::new(tr(more)).color(color::TEXT_DIM));
                }
            });
            ui.add_space(8.0);
        };
    group("Changed by You in After Effects ({n})", None, &|d| {
        d.is_none()
    });
    group(
        "After Effects' Defaults, Not Changed by You ({n})",
        Some("Not chosen from the start. Choose them to have BAE just as After Effects."),
        &|d| d == Some(Doubt::AeDefault),
    );
    group(
        "For the Computer They Are From ({n})",
        Some("Folders that are not there, and what fits another computer's disk."),
        &|d| matches!(d, Some(Doubt::OtherComputer | Doubt::NoFolder)),
    );
    if !same.is_empty() {
        let title = counted("The Same in Both ({n})", same.len());
        dialog::group(ui, &title, |ui| listed(ui, "same", &same.join(tr(", "))));
        ui.add_space(8.0);
    }
    let without = tr(
        "Mercury Transmit; buffer, sample rate and clock of the sound hardware; switching to the Advanced 3D renderer; what plug-ins and scripts keep for themselves, as licenses can be in it",
    );
    dialog::group(ui, tr("In After Effects, Not in BAE"), |ui| {
        listed(ui, "without", without);
    });
}

/// A long list: a line of it, and all of it once it is opened.
fn listed(ui: &mut Ui, id: &str, text: &str) {
    let id = ui.id().with(id);
    let mut open = ui.data(|d| d.get_temp(id).unwrap_or(false));
    ui.horizontal_top(|ui| {
        widgets::disclosure(ui, &mut open);
        let label = egui::Label::new(RichText::new(text).color(color::TEXT_DIM));
        ui.add(if open { label.wrap() } else { label.truncate() });
    });
    ui.data_mut(|d| d.insert_temp(id, open));
}

/// A preference's value in a column; a color with a swatch before it.
fn value_cell(ui: &mut Ui, p: &Pref, said: &str, width: f32, ink: egui::Color32) {
    let color = match p.kind {
        Is::Color => bae_prefs::parse_color(said),
        _ => None,
    };
    let Some([r, g, b]) = color else {
        cell(ui, said, width, ink);
        return;
    };
    let (swatch, _) = ui.allocate_exact_size(vec2(18.0, 12.0), Sense::hover());
    let fill = egui::Color32::from_rgb(r, g, b);
    let border = egui::Stroke::new(1.0, color::FIELD_BORDER);
    let inside = egui::StrokeKind::Inside;
    ui.painter().rect(swatch, 2.0, fill, border, inside);
    ui.add_space(6.0);
    cell(ui, said, width - 24.0 - ui.spacing().item_spacing.x, ink);
}

fn shortcuts_page(ui: &mut Ui, found: &mut Found, workbench: &Workbench) {
    let Some((_, changed)) = &found.contents.shortcuts else {
        note(
            ui,
            tr("After Effects uses its own keyboard shortcuts, which are BAE's too."),
        );
        return;
    };
    let commands = found
        .commands
        .get_or_insert_with(|| commands(changed, workbench));
    let part = |ui: &Ui| ui.available_width() / 10.0;
    for left_out in [false, true] {
        let mut rows = commands
            .iter()
            .filter(|c| c.2.is_err() == left_out)
            .peekable();
        if rows.peek().is_none() {
            continue;
        }
        let title = if left_out {
            "Not Imported"
        } else {
            "Changed in After Effects"
        };
        dialog::group(ui, tr(title), |ui| {
            if !left_out {
                dialog::line(ui, 20.0, |ui| {
                    let part = part(ui);
                    cell(ui, tr("Command"), part * 5.0, color::TEXT_DIM);
                    cell(ui, tr("In BAE Now"), part * 2.5, color::TEXT_DIM);
                    cell(ui, tr("After the Import"), part * 2.5, color::TEXT_DIM);
                });
            }
            for (command, now, then) in rows {
                dialog::line(ui, 20.0, |ui| {
                    let part = part(ui);
                    cell(ui, command, part * 5.0, color::TEXT);
                    match then {
                        Ok(then) => {
                            cell(ui, now, part * 2.5, color::TEXT);
                            cell(ui, then, part * 2.5, color::TEXT_STRONG);
                        }
                        Err(why) => cell(ui, why, part * 5.0, color::TEXT_DIM),
                    }
                });
            }
        });
        ui.add_space(8.0);
    }
    note(
        ui,
        tr(
            "They become a preset of their own in Edit ▸ Keyboard Shortcuts, where BAE's are still there.",
        ),
    );
}

/// The rows of [`shortcuts_page`].
fn commands(changed: &[bae_prefs::ae::Shortcut], workbench: &Workbench) -> Vec<Command> {
    let none = |chords: String| match chords.is_empty() {
        true => tr("None").to_owned(),
        false => chords,
    };
    let keymap = workbench.keymap();
    let mut rows = Vec::new();
    for change in changed {
        let Some(key) = ae_shortcuts::key_of(change).filter(|k| k.status.works()) else {
            continue;
        };
        let params = ae_shortcuts::params(key);
        let command = workbench.command_title(key.action, &params);
        let runs = bae_ui::Invocation::with_params(key.action, params);
        let now = keymap.bindings.iter().filter(|b| b.invocation() == runs);
        let mut now: Vec<_> = now.map(|b| b.chord.display()).collect();
        now.dedup();
        let then = none(ae_shortcuts::shown(change).join(tr(", ")));
        rows.push((command, none(now.join(tr(", "))), Ok(then)));
    }
    let (_, _, left) = super::shortcut_changes(changed, workbench);
    for not_moved in &left {
        let (command, why) = super::said(not_moved, workbench);
        rows.push((command, String::new(), Err(why)));
    }
    rows
}

fn panels_page(ui: &mut Ui, contents: &Contents, workbench: &Workbench) {
    if contents.panels.is_empty() {
        note(
            ui,
            tr("No script panel was open in the workspace After Effects used last."),
        );
        return;
    }
    dialog::group(ui, tr("Open When After Effects Quit"), |ui| {
        for panel in &contents.panels {
            dialog::line(ui, 20.0, |ui| {
                let half = ui.available_width() * 0.5;
                cell(ui, script_name(&panel.script), half, color::TEXT);
                if !workbench.has_panel(&panel.panel) {
                    cell(
                        ui,
                        tr("BAE does not find this script."),
                        half,
                        color::TEXT_DIM,
                    );
                }
            });
        }
    });
    ui.add_space(6.0);
    note(
        ui,
        tr("They open beside the same panels as in After Effects."),
    );
}

fn templates_page(ui: &mut Ui, contents: &Contents) {
    let templates = &contents.templates;
    if templates.is_empty() && templates.left.is_empty() {
        note(
            ui,
            tr("You have made no Render Settings or Output Module templates in After Effects."),
        );
        return;
    }
    let titles = ["Render Settings", "Output Module"];
    for (title, names) in titles.into_iter().zip(templates.names()) {
        if !names.is_empty() {
            dialog::group(ui, tr(title), |ui| {
                for name in names {
                    ui.label(name);
                }
            });
            ui.add_space(8.0);
        }
    }
    if !templates.left.is_empty() {
        dialog::group(ui, tr("Not Imported"), |ui| {
            for (name, why) in &templates.left {
                dialog::line(ui, 20.0, |ui| {
                    let half = ui.available_width() * 0.5;
                    cell(ui, name, half, color::TEXT);
                    cell(ui, tr(why), half, color::TEXT_DIM);
                });
            }
        });
    }
}
