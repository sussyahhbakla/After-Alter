//! The Effects & Presets panel: a search field and AE's effect categories as
//! a tree (sorted by their localized names like AE). A click selects an effect
//! or preset, the arrow keys move the selection (Left / Right close and open
//! its category). Double-click an effect to apply it to the selected layers,
//! or drag it onto a layer in the timeline or the composition viewer.
//! Effects BAE does not implement are greyed.

use crate::presets::{IndexedPreset, PresetIndex, PresetSource};
use bae_model::{ColdSort as _, EffectDef};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use bae_ui::Accessible as _;
use bae_ui::find::{Names, Query};
use bae_ui::icons::{self, Icon};
use bae_ui::theme::color;
use bae_ui::widgets;
use bae_ui::{Invocation, Panel, PanelContext, TabInfo, i18n, tr};
use egui::{Sense, Ui, vec2};

use super::EffectDrag;
use crate::actions;
use crate::common;

/// Only BAE's own glyphs. The cube marks GPU support next to the effect.
fn row_icon(ui: &mut Ui, icon: Icon, label: &str, tint: egui::Color32) {
    let (rect, response) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        icons::paint(ui.painter(), rect, icon, tint);
    }
    response
        .labeled(egui::WidgetType::Image, label)
        .on_hover_text(label);
}

fn preset_row(ui: &mut Ui, selected: bool, name: &str) -> egui::Response {
    ui.horizontal(|ui| {
        row_icon(ui, Icon::Keyframe, tr("Animation Preset"), color::TEXT);
        ui.selectable_label(selected, name).interact(Sense::drag())
    })
    .inner
}

/// The Effects & Presets panel.
#[derive(Default)]
pub struct EffectsPanel {
    search: String,
    /// Expanded categories when browsing without a search.
    open: HashSet<String>,
    /// Matches start expanded. A disclosure click applies to this query only.
    last_query: String,
    search_closed: HashSet<String>,
    options: Options,
    selection: Option<Selection>,
    /// Selectable rows as last drawn, in order, with the category each is in.
    rows: Vec<(Selection, Option<String>)>,
    /// Arrow keys since the last draw: rows to move by, and close (-) or
    /// open (+) the selection's category.
    step: i32,
    fold: i32,
    /// Scroll the selection into view.
    reveal: bool,
    /// The effects the search finds, as places in [`listed`]'s list.
    found: Option<Found>,
}

/// What `query` finds in `rows`.
struct Found {
    query: Query,
    rows: Arc<[Row]>,
    hits: Vec<usize>,
}

/// A row of the list.
type Rows = Vec<(Selection, Option<String>)>;

#[derive(Clone, PartialEq, Eq)]
enum Selection {
    Effect(String),
    Preset(Arc<std::path::Path>),
    Builtin(&'static str),
}

impl Selection {
    fn location<'a>(
        &'a self,
        installed: Option<&'a super::manager::Installed>,
    ) -> Option<&'a std::path::Path> {
        match self {
            Self::Builtin(_) => None,
            Self::Preset(path) => Some(path),
            Self::Effect(name) => installed?.location(name),
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Grouping {
    #[default]
    Categories,
    Folders,
    Alphabetical,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Options {
    show_effects: bool,
    show_presets: bool,
    all_depths: bool,
    gpu_only: bool,
    grouping: Grouping,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            show_effects: true,
            show_presets: true,
            all_depths: true,
            gpu_only: false,
            grouping: Grouping::Categories,
        }
    }
}

const FOLDERS: &str = if cfg!(target_os = "macos") {
    "Finder Folders"
} else if cfg!(windows) {
    "Explorer Folders"
} else {
    "Folders"
};
const REVEAL: &str = if cfg!(target_os = "macos") {
    "Reveal in Finder"
} else if cfg!(windows) {
    "Reveal in Explorer"
} else {
    "Show in Folder"
};

/// The Animation menu omits the ellipsis in Chinese. The panel menu includes it in both languages.
pub(super) fn save_preset_title() -> String {
    format!("{}...", tr("Save Animation Preset"))
}

impl Options {
    fn accepts(&self, capabilities: u8, depth: u8) -> bool {
        self.show_effects
            && (!self.gpu_only || capabilities & 8 != 0)
            && (depth == 1 || self.all_depths || capabilities & depth != 0)
    }
}

/// The project's color depth as an effect capability bit.
fn project_depth(stage: &bae_model::Stage) -> u8 {
    match bae_motion::project_settings::bit_depth(stage) {
        8 => 1,
        32 => 4,
        _ => 2,
    }
}

impl EffectsPanel {
    fn search_field(&mut self, ui: &mut Ui, id: egui::Id, scanning: bool) {
        ui.horizontal(|ui| {
            let label = scanning.then(|| {
                ui.painter().layout_no_wrap(
                    tr("Scanning…").to_owned(),
                    egui::TextStyle::Small.resolve(ui.style()),
                    color::ACCENT_HOVER,
                )
            });
            let width = ui.available_width();
            let gap = ui.spacing().item_spacing.x;
            // Keep enough room to type even in a narrow dock.
            let compact = label
                .as_ref()
                .is_some_and(|text| width < 90.0 + gap + text.size().x);
            let reserved = label
                .as_ref()
                .map_or(0.0, |text| gap + if compact { 10.0 } else { text.size().x });
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .id(id)
                    .hint_text(tr("Search"))
                    .desired_width((width - reserved).max(0.0)),
            );
            if let Some(text) = label {
                let status = if compact {
                    let (rect, response) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                    ui.painter()
                        .circle_filled(rect.center(), 3.0, color::ACCENT_HOVER);
                    response
                } else {
                    ui.label(text)
                };
                status.on_hover_text(tr("Scanning plug-ins. More effects may appear."));
            }
        });
    }

    fn begin_query(&mut self, query: &str) {
        if query != self.last_query {
            self.search_closed.clear();
            query.clone_into(&mut self.last_query);
        }
    }

    fn expanded(&self, key: &str) -> bool {
        if self.last_query.is_empty() {
            self.open.contains(key)
        } else {
            !self.search_closed.contains(key)
        }
    }

    fn set_expanded(&mut self, key: &str, open: bool) {
        let (folders, add) = if self.last_query.is_empty() {
            (&mut self.open, open)
        } else {
            (&mut self.search_closed, !open)
        };
        if add {
            folders.insert(key.to_owned());
        } else {
            folders.remove(key);
        }
    }

    /// A folder's row, `label` as shown; whether what is in it is drawn.
    fn preset_folder(&mut self, ui: &mut Ui, key: &str, label: &str) -> bool {
        let mut open = self.expanded(key);
        ui.horizontal(|ui| {
            let toggle = widgets::disclosure(ui, &mut open).clicked();
            let label = ui.selectable_label(false, label).clicked();
            if label {
                open = !open;
            }
            if toggle || label {
                self.set_expanded(key, open);
            }
        });
        open
    }

    #[allow(clippy::too_many_arguments)]
    fn builtin_folders(
        &mut self,
        ui: &mut Ui,
        recipes: &'static [crate::presets::builtins::Recipe],
        prefix: &str,
        query: &str,
        apply: &mut Option<(PresetSource, crate::presets::Parts)>,
        rows: &mut Rows,
    ) {
        let segment = |r: &crate::presets::builtins::Recipe| {
            r.folder[prefix.len()..].split('/').next().unwrap_or("")
        };
        for group in recipes.chunk_by(|a, b| segment(a) == segment(b)) {
            let folder = segment(&group[0]);
            let path = format!("{prefix}{folder}");
            if !group.iter().any(|r| recipe_matches(r, query)) {
                continue;
            }
            if self.preset_folder(ui, &format!("presets/{path}"), tr(folder)) {
                ui.indent(&path, |ui| {
                    if group[0].folder != path {
                        self.builtin_folders(ui, group, &format!("{path}/"), query, apply, rows);
                    } else {
                        for r in group.iter().filter(|r| recipe_matches(r, query)) {
                            let selected = matches!(self.selection, Some(Selection::Builtin(n)) if n == r.name);
                            let resp = preset_row(ui, selected, tr(r.name));
                            self.reveal_if(selected, &resp);
                            rows.push((Selection::Builtin(r.name), None));
                            if resp.clicked() { self.selection = Some(Selection::Builtin(r.name)); }
                            crate::drag_feedback::source(
                                &resp,
                                || crate::drag_feedback::Ghost::of(&resp, 1),
                                || EffectDrag::Preset(PresetSource::Builtin(r.name.into()), vec![r.build()].into()),
                            );
                            if bae_ui::clicks::double_clicked(&resp) { *apply = Some((PresetSource::Builtin(r.name.into()), vec![r.build()].into())); }
                        }
                    }
                });
            }
        }
    }

    /// The preset files in folder `below` ("" at the top) of `entries`, which
    /// are in folder order, its folders first. `key` names the list among the
    /// panel's open folders.
    #[allow(clippy::too_many_arguments)]
    fn preset_files(
        &mut self,
        ui: &mut Ui,
        key: &str,
        entries: &[IndexedPreset],
        below: &str,
        query: &str,
        apply: &mut Option<(PresetSource, crate::presets::Parts)>,
        rows: &mut Rows,
    ) {
        let here = entries.iter().take_while(|e| e.folder == below).count();
        let (files, deeper) = entries.split_at(here);
        let start = if below.is_empty() { 0 } else { below.len() + 1 };
        let folder = |e: &IndexedPreset| -> String {
            let rest = e.folder.get(start..).unwrap_or_default();
            rest.split('/').next().unwrap_or_default().to_owned()
        };
        for group in deeper.chunk_by(|a, b| folder(a) == folder(b)) {
            if !group.iter().any(|e| preset_matches(e, query)) {
                continue;
            }
            let name = folder(&group[0]);
            let path = format!("{}{name}", &group[0].folder[..start]);
            let id = format!("{key}/{path}");
            if self.preset_folder(ui, &id, &name) {
                ui.indent(&id, |ui| {
                    self.preset_files(ui, key, group, &path, query, apply, rows);
                });
            }
        }
        let files: Vec<_> = files.iter().filter(|e| preset_matches(e, query)).collect();
        // Rows out of sight only take their room: there can be thousands.
        let (height, gap) = (ui.spacing().interact_size.y, ui.spacing().item_spacing.y);
        let (top, seen) = (ui.cursor().top(), ui.clip_rect());
        let at = |y: f32| (((y - top) / (height + gap)).max(0.0) as usize).min(files.len());
        let shown = match self.reveal {
            true => 0..files.len(),
            false => at(seen.top())..(at(seen.bottom()) + 1).min(files.len()),
        };
        let room = |ui: &mut Ui, rows: usize| {
            if rows > 0 {
                ui.allocate_space(vec2(1.0, (height + gap) * rows as f32 - gap));
                // (The rows in sight are the same ones wherever the list is.)
                ui.skip_ahead_auto_ids(rows - 1);
            }
        };
        for (i, entry) in files.iter().enumerate() {
            if i == 0 {
                room(ui, shown.start);
            }
            if i == shown.end {
                room(ui, files.len() - shown.end);
            }
            if !shown.contains(&i) {
                rows.push((Selection::Preset(entry.path.clone()), None));
                continue;
            }
            let selected =
                matches!(&self.selection, Some(Selection::Preset(p)) if *p == entry.path);
            let resp = preset_row(ui, selected, &entry.name);
            self.reveal_if(selected, &resp);
            rows.push((Selection::Preset(entry.path.clone()), None));
            crate::drag_feedback::source(
                &resp,
                || crate::drag_feedback::Ghost::of(&resp, 1),
                || EffectDrag::Preset(entry.source(), entry.parts()),
            );
            if resp.clicked() {
                self.selection = Some(Selection::Preset(entry.path.clone()));
            }
            if bae_ui::clicks::double_clicked(&resp) {
                *apply = Some((entry.source(), entry.parts()));
            }
        }
    }

    /// The arrow keys pressed since the last draw.
    fn navigate(&mut self) {
        let at = self
            .selection
            .as_ref()
            .and_then(|s| self.rows.iter().position(|(r, _)| r == s));
        if self.step != 0 && !self.rows.is_empty() {
            let last = self.rows.len() as i32 - 1;
            let next = match at {
                Some(i) => (i as i32 + self.step).clamp(0, last),
                None if self.step > 0 => 0,
                None => last,
            };
            self.selection = Some(self.rows[next as usize].0.clone());
            self.reveal = true;
        }
        if self.fold != 0
            && let Some(category) = at.and_then(|i| self.rows[i].1.clone())
        {
            self.set_expanded(&category, self.fold > 0);
        }
        (self.step, self.fold) = (0, 0);
    }

    fn reveal_if(&mut self, selected: bool, row: &egui::Response) {
        if selected && self.reveal {
            row.scroll_to_me(None);
            self.reveal = false;
        }
    }

    pub(super) fn restore(state: Option<&serde_json::Value>) -> Self {
        Self {
            options: state
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default(),
            ..Self::default()
        }
    }
}

/// Whether a search finds `preset`: by its name or a folder it is in.
fn preset_matches(preset: &IndexedPreset, query: &str) -> bool {
    query.is_empty() || preset.find.contains(query)
}

/// The same of one that BAE has built in, in both languages.
fn recipe_matches(recipe: &crate::presets::builtins::Recipe, query: &str) -> bool {
    let matches =
        |name: &str| name.to_lowercase().contains(query) || tr(name).to_lowercase().contains(query);
    matches(recipe.name) || recipe.folder.split('/').any(matches)
}

/// Category key of the user presets (AE lists it first).
const PRESETS: &str = "* Animation Presets";

/// The rows of the registered effects the AE directory does not list:
/// plugins' (with or without a category) and BAE's own. Pseudo effects come
/// with the projects that use them (AE lists only its own and the user's
/// PresetEffects.xml), and AE's preset controls only with presets: no list
/// shows either, nor plug-in effects whose makers took them out of use.
fn registry_rows(defs: &bae_app::Registry<EffectDef>) -> Vec<Row> {
    let catalogued: HashSet<_> = super::directory().iter().map(|e| e.match_name).collect();
    defs.snapshot()
        .iter()
        .map(|entry| entry.item())
        .filter(|def| {
            !catalogued.contains(def.match_name.as_str())
                && is_listed(&def.match_name, &def.category)
        })
        .map(|def| {
            let folder = def.plugin.as_ref();
            let folder = folder.map_or_else(|| "Built-in Effects".into(), |p| p.id.clone());
            let capabilities = 7 | if def.gpu { 8 } else { 0 };
            row(
                &def.match_name,
                &def.name,
                &def.category,
                folder,
                capabilities,
            )
        })
        .collect()
}

fn is_listed(match_name: &str, category: &str) -> bool {
    category != bae_model::effect::UNLISTED
        && !bae_model::effect::is_pseudo(match_name)
        && !bae_effects::is_preset_control(match_name)
}

fn row(match_name: &str, name: &str, category: &str, folder: String, capabilities: u8) -> Row {
    let category = super::listed_category(category);
    let zh = i18n::translation(name).unwrap_or(name);
    Row {
        match_name: match_name.to_owned(),
        name: tr(name).to_owned(),
        category: category.to_owned(),
        folder,
        capabilities,
        names: names(name, zh, category, match_name),
    }
}

/// The rows of plug-ins' effects that are still to be read (`waiting`), beside those that are
/// `listed`; each is as it will be then.
pub(crate) fn not_read(
    resources: &bae_app::Resources,
    listed: &[Row],
    waiting: &[bae_app::InstalledEffect],
) -> Vec<Row> {
    if waiting.is_empty() {
        return Vec::new();
    }
    let manager = resources.get::<super::manager::Installed>();
    let listed: HashSet<&str> = listed.iter().map(|r| r.match_name.as_str()).collect();
    let new = waiting.iter().filter(|e| {
        !listed.contains(e.match_name.as_str())
            && !manager.is_some_and(|m| m.disabled(&e.match_name))
            && is_listed(&e.match_name, &e.category)
    });
    new.map(|e| row(&e.match_name, &e.name, &e.category, String::new(), 7))
        .collect()
}

/// One effect row: an AE effect or a registered effect AE does not have.
pub(crate) struct Row {
    pub match_name: String,
    /// Shown name.
    pub name: String,
    /// Category (English key).
    pub category: String,
    folder: String,
    capabilities: u8,
    /// What finds it: its names in both languages and its match name.
    pub names: Arc<Names>,
}

/// What an effect is found by.
fn names(en: &str, zh: &str, category: &str, match_name: &str) -> Arc<Names> {
    let categories = [category, i18n::translation(category).unwrap_or(category)];
    let mut names = [(en, categories[0]), (zh, categories[1])];
    if i18n::lang() == i18n::Lang::Zh {
        names.swap(0, 1);
    }
    // (What AE's Chinese has in English only now, by the name it had there before.)
    let before = match match_name {
        "ADBE Spill2" => Some(("高级溢出抑制器", "")),
        "ADBE KeyCleaner" => Some(("抠像清除器", "")),
        _ => None,
    };
    let names = names.into_iter().chain(before);
    Arc::new(Names::new(names).with_code(match_name))
}

/// The effects Effects & Presets and Quick Apply list: AE's, whether BAE has them or not, and the
/// registered ones AE does not have (plug-ins, BAE's own). Made again when effects are loaded or
/// unloaded, or the language is another.
pub(crate) fn listed(resources: &bae_app::Resources) -> Arc<[Row]> {
    struct Listed {
        /// (Held, so that no other registry takes its address.)
        defs: Option<Arc<bae_app::Registry<EffectDef>>>,
        generation: u64,
        lang: i18n::Lang,
        rows: Arc<[Row]>,
    }
    thread_local! {
        static LISTED: std::cell::RefCell<Option<Listed>> = const { std::cell::RefCell::new(None) };
    }
    let defs = super::registries(resources).map(|r| r.defs);
    let generation = defs.as_ref().map_or(0, |d| d.generation());
    let lang = i18n::lang();
    LISTED.with_borrow_mut(|listed| {
        let address = |d: &Option<Arc<_>>| d.as_ref().map(Arc::as_ptr);
        if let Some(l) = listed
            && address(&l.defs) == address(&defs)
            && (l.generation, l.lang) == (generation, lang)
        {
            return l.rows.clone();
        }
        let manager = resources.get::<super::manager::Installed>();
        let ae = super::directory()
            .iter()
            .filter(|e| !manager.is_some_and(|m| m.disabled(e.match_name)))
            .map(|e| Row {
                match_name: e.match_name.to_owned(),
                name: tr(e.name).to_owned(),
                category: e.category.to_owned(),
                folder: "Built-in Effects".into(),
                capabilities: e.capabilities,
                names: names(e.name, e.name_zh, e.category, e.match_name),
            });
        let own = defs.as_ref().map(|d| registry_rows(d)).unwrap_or_default();
        let rows: Arc<[Row]> = ae.chain(own).collect();
        *listed = Some(Listed {
            defs,
            generation,
            lang,
            rows: rows.clone(),
        });
        rows
    })
}

/// How far the lines about scripts keep from the edges of the panel.
const EDGE: f32 = 6.0;

/// The way to more effects and presets than there are here.
const MARKET: &str = "Find More in the Plug-in Market...";

/// The market, with what was looked for here.
fn open_market(cx: &mut PanelContext<'_>, search: &str) {
    let bae_ui::Invocation { id, mut params } = bae_ui::Invocation::plugin_market();
    if !search.trim().is_empty() {
        params["search"] = search.trim().into();
    }
    cx.invoke_with(&id, params);
}

/// A script or a project template of a plug-in. They are not in this list, and are looked for here
/// all the same: a line says where they are.
#[derive(Clone, Debug)]
pub struct PluggedTool {
    /// As it is shown.
    pub name: String,
    /// All it is found by.
    pub find: String,
    /// `Script: Animation > Script Tools`.
    pub place: String,
    /// What the button beside it is called, and does.
    pub button: String,
    pub does: Invocation,
}

/// Finds them in the plug-ins that are loaded (an app resource).
pub struct PluggedTools(pub Box<dyn Fn() -> Vec<PluggedTool> + Send + Sync>);

impl Panel for EffectsPanel {
    fn tab(&self, _cx: &PanelContext<'_>) -> TabInfo {
        TabInfo::new(tr("Effects & Presets"))
    }

    fn search(&mut self, text: &str) {
        self.search = text.to_owned();
        // (Whatever was hidden before, it is to be seen.)
        self.options = Options {
            grouping: self.options.grouping,
            ..Options::default()
        };
    }

    fn on_action(&mut self, action: &Invocation, cx: &mut PanelContext<'_>) -> bool {
        // The arrow keys move the selection here, not the selected layers (AE).
        if action.id == crate::tools::ids::NUDGE {
            let step = |k: &str| {
                action
                    .params
                    .get(k)
                    .and_then(|v| v.as_f64())
                    .map_or(0, |v| v.signum() as i32)
            };
            self.step += step("dy");
            self.fold += step("dx");
            return true;
        }
        let session = common::session(cx.resources);
        actions::handle(action, cx, &session)
    }

    fn save_state(&self) -> Option<serde_json::Value> {
        Some(serde_json::to_value(&self.options).unwrap())
    }

    fn menu(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        let session = common::session(cx.resources);
        let can_save = crate::presets::save::can_save(cx.stage, &session);
        if ui
            .add_enabled(can_save, egui::Button::new(save_preset_title()))
            .clicked()
        {
            ui.close();
            cx.invoke(actions::ids::SAVE_PRESET);
        }
        if ui.button(tr("Browse Presets...")).clicked() {
            ui.close();
            crate::presets::browse(cx, &session);
        }
        ui.separator();
        for (value, label) in [
            (Grouping::Categories, "Categories"),
            (Grouping::Folders, FOLDERS),
            (Grouping::Alphabetical, "Alphabetical"),
        ] {
            if ui
                .radio_value(&mut self.options.grouping, value, tr(label))
                .clicked()
            {
                ui.close();
            }
        }
        ui.separator();
        let at_eight_bpc = project_depth(cx.stage) == 1;
        let mut all_depths = at_eight_bpc || self.options.all_depths;
        if ui
            .add_enabled(
                !at_eight_bpc,
                egui::Checkbox::new(&mut all_depths, tr("Show Effects for All Color Depths")),
            )
            .changed()
        {
            self.options.all_depths = all_depths;
        }
        ui.checkbox(
            &mut self.options.gpu_only,
            tr("Show GPU Capable Effects Only"),
        );
        ui.checkbox(&mut self.options.show_effects, tr("Show Effects"));
        ui.checkbox(&mut self.options.show_presets, tr("Show Animation Presets"));
        ui.separator();
        let path = self
            .selection
            .as_ref()
            .and_then(|s| s.location(cx.resources.get::<super::manager::Installed>()));
        if ui
            .add_enabled(path.is_some(), egui::Button::new(tr(REVEAL)))
            .clicked()
            && let Some(path) = path
        {
            bae_platform::reveal(path);
            ui.close();
        }
        if ui.button(tr("Refresh List")).clicked() {
            if let Some(index) = cx.resources.get::<Arc<PresetIndex>>() {
                index.refresh(true);
            }
            ui.close();
        }
        ui.separator();
        if ui.button(tr("Manage Effects...")).clicked() {
            super::manager::open(cx);
            ui.close();
        }
        if ui.button(tr(MARKET)).clicked() {
            open_market(cx, &self.search);
            ui.close();
        }
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        self.navigate();
        // Browse Presets…: the presets folder open, on top, unfiltered.
        let browse = std::mem::take(&mut common::session(cx.resources).lock().browse_presets);
        if browse {
            self.search.clear();
            self.options.show_presets = true;
            self.open.insert(PRESETS.to_owned());
        }
        let scanning = cx
            .resources
            .get::<bae_aex::Again>()
            .is_some_and(bae_aex::Again::scanning);
        // (The same field whatever becomes of the panel around it: one that begins to scroll gives
        // what is in it other ids, and who types would lose the keyboard.)
        let id = egui::Id::new(("effects & presets search", cx.panel.as_str()));
        self.search_field(ui, id, scanning);
        ui.add_space(4.0);
        let list_area = ui.available_rect_before_wrap();
        let registries = super::registries(cx.resources);
        let implemented = |m: &str| registries.as_ref().is_some_and(|r| r.def(m).is_some());
        // AE's effects, plus registered effects AE does not have (plugins)
        // under their own category; availability is read from the registry
        // every frame, so effects loaded or unloaded later show at once.
        let listed = listed(cx.resources);
        let query = self.search.trim().to_lowercase();
        self.begin_query(&query);
        let typed = Query::new(&query);
        let found = self.found.take();
        let found = found.filter(|f| f.query == typed && Arc::ptr_eq(&f.rows, &listed));
        let found = found.unwrap_or_else(|| Found {
            hits: (0..listed.len())
                .filter(|i| typed.names(&listed[*i].names))
                .collect(),
            query: typed,
            rows: listed.clone(),
        });
        let depth = project_depth(cx.stage);
        let rows = found.hits.iter().map(|i| &listed[*i]);
        let rows = rows.filter(|r| self.options.accepts(r.capabilities, depth));
        let rows: Vec<&Row> = rows.collect();
        self.found = Some(found);
        let ((presets, users), ae) = cx
            .resources
            .get::<Arc<PresetIndex>>()
            .map(|index| {
                if self.options.show_presets {
                    index.refresh(false);
                }
                (index.listed(), index.ae())
            })
            .unwrap_or_default();
        if let Some(Selection::Preset(selected)) = &self.selection
            && !presets
                .iter()
                .chain(ae.iter().flat_map(|ae| ae.entries.iter()))
                .any(|entry| entry.path == *selected)
        {
            self.selection = None;
        }
        // Categories sorted by their shown names (AE sorts by localized name).
        let mut by_category: BTreeMap<String, (String, Vec<&Row>)> = BTreeMap::new();
        for row in rows {
            let group = match self.options.grouping {
                Grouping::Categories => row.category.as_str(),
                Grouping::Folders => row.folder.as_str(),
                Grouping::Alphabetical => "",
            };
            by_category
                .entry(tr(group).to_owned())
                .or_insert_with(|| (group.to_owned(), Vec::new()))
                .1
                .push(row);
        }
        // (A search leaves no heading with nothing below it, as in AE.)
        let found = |entries: &[IndexedPreset]| entries.iter().any(|e| preset_matches(e, &query));
        let users_found = query.is_empty() || found(&presets[..users.min(presets.len())]);
        let presets_found = users_found
            || found(&presets)
            || ae.iter().any(|ae| found(&ae.entries))
            || (crate::presets::builtins::LIBRARY.iter()).any(|r| recipe_matches(r, &query));
        let mut apply: Option<String> = None;
        let mut apply_preset = None;
        let mut market = false;
        let tools = cx.resources.get::<PluggedTools>();
        let tools = tools.filter(|_| !query.is_empty()).map(|tools| (tools.0)());
        let mut tool = None;
        let mut list: Rows = Vec::new();
        let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]);
        if browse {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll
            .show(ui, |ui| {
                // * Animation Presets first, as in AE.
                if self.options.show_presets
                    && presets_found
                    && self.preset_folder(ui, PRESETS, tr(PRESETS))
                {
                    ui.indent(PRESETS, |ui| {
                        // The presets that come with the After Effects
                        // installed here, in its folders.
                        for ae in ae.iter() {
                            let key = format!("presets/ae/{}", ae.app);
                            if ae.entries.iter().any(|e| preset_matches(e, &query))
                                && self.preset_folder(ui, &key, &ae.app)
                            {
                                ui.indent(&key, |ui| {
                                    self.preset_files(ui, &key, &ae.entries, "", &query, &mut apply_preset, &mut list);
                                });
                            }
                        }
                        self.builtin_folders(ui, crate::presets::builtins::LIBRARY, "", &query, &mut apply_preset, &mut list);
                        // A folder for each plug-in, called as it is.
                        let (users, plugged) = presets.split_at(users.min(presets.len()));
                        self.preset_files(ui, "presets/plugged", plugged, "", &query, &mut apply_preset, &mut list);
                        if users_found && self.preset_folder(ui, "presets/user", tr("User Presets")) {
                            ui.indent("presets/user", |ui| {
                                self.preset_files(ui, "presets/user", users, "", &query, &mut apply_preset, &mut list);
                            });
                        }
                    });
                }
                for (shown, (category, mut effects)) in by_category {
                    if self.options.grouping != Grouping::Alphabetical {
                        let mut open = self.expanded(&category);
                        ui.horizontal(|ui| {
                            if widgets::disclosure(ui, &mut open).clicked() {
                                self.set_expanded(&category, open);
                            }
                            ui.label(&shown);
                        });
                        if !open {
                            continue;
                        }
                    }
                    effects.cold_sort_by(|a, b| a.name.cmp(&b.name));
                    for e in effects {
                        let can = implemented(&e.match_name);
                        ui.horizontal(|ui| {
                            if self.options.grouping != Grouping::Alphabetical {
                                ui.add_space(28.0);
                            }
                            let tint = if can { color::TEXT } else { color::TEXT_DISABLED };
                            row_icon(ui, Icon::Adjustment, tr("Effect"), tint);
                            if e.capabilities & 8 != 0 {
                                row_icon(ui, Icon::Cube, tr("GPU Accelerated"), if can { color::ACCENT_HOVER } else { tint });
                            } else {
                                ui.add_space(16.0 + ui.spacing().item_spacing.x);
                            }
                            let text = egui::RichText::new(&e.name).color(tint);
                            if !can {
                                ui.add(egui::Label::new(text).sense(Sense::hover()))
                                    .on_hover_text(tr("Not available in BAE yet"));
                                return;
                            }
                            let selected = matches!(&self.selection, Some(Selection::Effect(m)) if *m == e.match_name);
                            let resp = ui.add(
                                egui::Button::selectable(selected, text)
                                    .frame_when_inactive(false)
                                    .sense(Sense::click_and_drag()),
                            );
                            self.reveal_if(selected, &resp);
                            let folder = (self.options.grouping != Grouping::Alphabetical)
                                .then(|| category.clone());
                            list.push((Selection::Effect(e.match_name.clone()), folder));
                            if resp.clicked() {
                                self.selection = Some(Selection::Effect(e.match_name.clone()));
                            }
                            crate::drag_feedback::source(
                                &resp,
                                || crate::drag_feedback::Ghost::of(&resp, 1),
                                || EffectDrag::Effect(e.match_name.clone()),
                            );
                            if bae_ui::clicks::double_clicked(&resp) {
                                apply = Some(e.match_name.clone());
                            }
                        });
                    }
                }
                for found in tools.iter().flatten() {
                    if !found.find.to_lowercase().contains(&query) {
                        continue;
                    }
                    // Two lines, neither wider than the panel.
                    let line = vec2(ui.available_width(), ui.spacing().interact_size.y);
                    let from_right = egui::Layout::right_to_left(egui::Align::Center);
                    ui.allocate_ui_with_layout(line, from_right, |ui| {
                        ui.add_space(EDGE);
                        if widgets::link(ui, &found.button).clicked() {
                            tool = Some(found.does.clone());
                        }
                        let rest = egui::Layout::left_to_right(egui::Align::Center);
                        ui.with_layout(rest, |ui| {
                            ui.add_space(EDGE);
                            ui.add(egui::Label::new(&found.name).truncate());
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(EDGE);
                        let place = egui::RichText::new(&found.place).weak();
                        ui.add(egui::Label::new(place).truncate());
                    });
                }
                // Not here: perhaps there.
                if !query.is_empty() {
                    ui.add_space(8.0);
                    market = widgets::link(ui, tr(MARKET)).clicked();
                }
            });
        self.rows = list;
        if market {
            open_market(cx, &self.search);
        }
        if let Some(Invocation { id, params }) = tool {
            cx.invoke_with(&id, params);
        }
        // Properties, items and effects dragged onto the list are saved in a
        // preset (AE: not on the search field).
        if ui.rect_contains_pointer(list_area)
            && let Some(parts) = crate::presets::save::dragged(ui.ctx())
        {
            crate::drag_feedback::accept(ui.ctx());
            if crate::drag_feedback::released(ui.ctx()) {
                egui::DragAndDrop::clear_payload(ui.ctx());
                let session = common::session(cx.resources);
                let what = crate::presets::save::dropped(cx.stage, &session, &parts);
                session.lock().preset_to_save = what;
                cx.invoke(actions::ids::SAVE_PRESET);
            }
        }
        // Double-click: onto the active composition's selected layers (one
        // undo step); without one, nothing happens (AE).
        if let Some(m) = apply {
            let layers = super::selected_layers(cx);
            super::apply(cx, &layers, &m);
        }
        if let Some((source, parts)) = apply_preset {
            let selected = super::selected_layers(cx);
            crate::presets::apply_to_selection(cx, &selected, &source, &parts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Registered effects AE's directory does not have are listed, a
    /// plug-in's with no category too (under the plug-in's folder); AE's
    /// preset controls are not: they come with presets.
    #[test]
    fn uncategorized_plugin_effects_are_listed_but_not_preset_controls() {
        use bae_render::effect::registry_id;
        let mut app = bae_app::AppBuilder::new();
        app.add_module(bae_effects::EffectsModule);
        let defs = app.build().registry::<EffectDef>();
        let owner = bae_app::Owner::plugin("vendor");
        for (m, plugin, category) in [
            ("Vendor Glow", true, ""),
            ("Vendor Edge", false, ""),
            ("Vendor Old", true, bae_model::effect::UNLISTED),
        ] {
            let def = EffectDef {
                match_name: m.into(),
                name: m.into(),
                category: category.into(),
                plugin: plugin.then(|| bae_model::PluginRef {
                    id: "vendor".into(),
                    version: "1".into(),
                }),
                params: Vec::new(),
                thread_safe: true,
                gpu: false,
            };
            defs.register(owner.clone(), registry_id(m).into_owned(), def)
                .unwrap();
        }
        let rows = registry_rows(&defs);
        let listed = |m: &str| rows.iter().find(|r| r.match_name == m);
        assert_eq!(
            listed("Vendor Glow").map(|r| r.folder.as_str()),
            Some("vendor")
        );
        // The group they are in has a title.
        assert_eq!(
            listed("Vendor Glow").map(|r| r.category.as_str()),
            Some("Uncategorized")
        );
        assert!(listed("Vendor Edge").is_some());
        assert!(listed("Vendor Old").is_none());
        for m in [
            "ADBE CM Throw",
            "ADBE Sample Image",
            "ADBE Separate XYZ Position",
        ] {
            assert!(defs.contains(&registry_id(m)), "{m} is registered");
            assert!(listed(m).is_none(), "{m} is listed");
        }
    }

    /// Up / Down move through the rows as drawn (search results too), Left /
    /// Right close and open the selection's category.
    #[test]
    fn arrow_keys_move_the_selection() {
        let effect = |m: &str| {
            (
                Selection::Effect(m.into()),
                Some("Blur & Sharpen".to_owned()),
            )
        };
        let mut panel = EffectsPanel {
            rows: vec![
                (Selection::Builtin("Fade In"), None),
                effect("a"),
                effect("b"),
            ],
            ..Default::default()
        };
        panel.step = 1;
        panel.navigate();
        assert!(panel.selection == Some(Selection::Builtin("Fade In")) && panel.reveal);
        panel.step = 5;
        panel.navigate();
        assert!(panel.selection == Some(Selection::Effect("b".into())));
        panel.step = -1;
        panel.fold = 1;
        panel.navigate();
        assert!(panel.selection == Some(Selection::Effect("a".into())));
        assert!(panel.open.contains("Blur & Sharpen"));
        panel.fold = -1;
        panel.navigate();
        assert!(!panel.open.contains("Blur & Sharpen"));
    }
    #[test]
    fn scanning_hint_fits_the_dock_and_leaves_the_query_alone() {
        let ctx = egui::Context::default();
        let mut panel = EffectsPanel {
            search: "element".into(),
            ..Default::default()
        };
        for (width, scanning, visible) in [
            (240.0, false, false),
            (240.0, true, true),
            (80.0, true, false),
            (240.0, false, false),
        ] {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_width(width);
                panel.search_field(ui, egui::Id::new("search"), scanning);
                assert!(ui.min_rect().width() <= width + 1.0);
            });
            output.textures_delta.clear();
            let has_label = output.shapes.iter().any(
                |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == tr("Scanning…")),
            );
            assert_eq!(has_label, visible, "width {width}, scanning {scanning}");
            let has_dot = output.shapes.iter().any(
                |s| matches!(&s.shape, egui::Shape::Circle(c) if c.fill == color::ACCENT_HOVER),
            );
            assert_eq!(has_dot, scanning && !visible);
            assert_eq!(panel.search, "element");
        }
    }

    #[test]
    fn search_folds_last_for_the_query_and_leave_browsing_untouched() {
        let mut panel = EffectsPanel::default();
        panel.set_expanded(PRESETS, true);
        let folder = "presets/Shapes/Elements";
        panel.begin_query("element");
        assert!(panel.expanded(folder));
        panel.set_expanded(folder, false);
        panel.set_expanded(PRESETS, false);
        panel.begin_query("element");
        assert!(!panel.expanded(PRESETS));
        panel.set_expanded(PRESETS, true);
        assert!(!panel.expanded(folder));
        panel.begin_query("elements");
        assert!(panel.expanded(folder));
        panel.set_expanded(PRESETS, false);
        panel.begin_query("");
        assert!(panel.expanded(PRESETS));
        assert!(!panel.expanded(folder));
    }

    #[test]
    fn depth_and_gpu_filters_combine_and_persist() {
        let options = Options {
            gpu_only: true,
            all_depths: false,
            ..Default::default()
        };
        let flags = |name| {
            super::super::directory()
                .iter()
                .find(|e| e.match_name == name)
                .unwrap()
                .capabilities
        };
        assert!(options.accepts(flags("ADBE Gaussian Blur 2"), 4));
        assert!(!options.accepts(flags("ADBE Gaussian Blur"), 4));
        assert!(!options.accepts(8 | 1, 4));
        let state = serde_json::to_value(options).unwrap();
        let restored = EffectsPanel::restore(Some(&state));
        assert_eq!(restored.save_state(), Some(state));
    }
}
