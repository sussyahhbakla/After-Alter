//! Edit ▸ Quick Apply… : effects and animation presets are found by typing some of their names and
//! put on the selected layers with Enter, without the mouse. Ctrl+Space opens a small console beside
//! the pointer, laid out and used as FX Console, which After Effects users know: with a favorite of
//! one's own first, nine of them on the number keys, some left out, and the frame kept as a picture.
//! Cmd/Ctrl+Return, the keys of After Effects 26.2's own Quick Apply, opens the same with what that
//! has more: the menus' commands, and a new layer for the effect when none is selected.
//!
//! It has no list of its own: the effects are those of Effects & Presets ([`browser::listed`]), and
//! those of plug-ins that are still being read ([`unread`]), the presets its index of files, the commands the registered menu items, with the menus' own
//! check of what can be clicked. What finds a name is [`bae_ui::find`]: in Chinese and in English,
//! by any part, by pinyin and with a typing error or two.
//!
//! An effect or a preset goes on all selected layers as one undo step; Cmd/Ctrl+Enter makes a new
//! layer for it, with Alt an adjustment layer. `e:`, `p:` and `m:` look among one kind only.
//!
//! [`browser::listed`]: crate::effects::browser::listed

pub(crate) mod look;
mod settings;
mod unread;
mod window;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bae_aex::stay::{ConsoleItem, ConsoleSettings, Keys};
use bae_app::Resources;
use bae_model::{ColdSort as _, PrimPath};
use bae_ui::files::{OpenRequest, SaveRequest, SharedFilePicker};
use bae_ui::find::{BY_GROUP, LOOSE, Names, Query};
use bae_ui::i18n::{self, Lang};
use bae_ui::{ActionHandler, ActionInfo, Chord, DialogHost, Invocation, PanelContext, tr};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::presets::{PresetIndex, PresetSource, builtins};
use crate::script_services::Menus;
use crate::{common, effects, presets};

/// Opens it.
pub const OPEN: &str = bae_catalog::QUICK_APPLY;
/// Opens the console: the key FX Console comes with. (Where macOS changes the input method with
/// it, the shell looks for it itself.)
const BESIDE: &str = "Ctrl+Space";

/// AE's category of the effects it keeps although there are newer ones.
const OBSOLETE: &str = "Obsolete";
/// The number keys.
const NUMBERS: usize = 9;

/// What is kept from one time to the next.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    settings: Settings,
    /// What the user had set in FX Console was taken over, and the keys that open it.
    taken_over: bool,
    keys_taken_over: bool,
}

/// What the settings window changes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    light: bool,
    /// Where pictures of frames go, and what they are called.
    frames: crate::frames::Naming,
    /// What the number keys apply while nothing is typed.
    shortcuts: [Option<Shortcut>; NUMBERS],
    favorites: Vec<Favorite>,
    /// Not listed.
    blacklist: Vec<Item>,
}

impl Settings {
    /// Adds what is set in FX Console and not here, as far as it is among `entries`.
    fn add(&mut self, theirs: &ConsoleSettings, entries: &[Entry]) {
        let item = |of: &ConsoleItem| {
            let is_it = |e: &&Entry| match (&e.what, &of.match_name) {
                (What::Effect(m), Some(name)) => !of.preset && m == name,
                (What::Preset(_), _) => of.preset && e.title == of.name,
                _ => false,
            };
            entries.iter().find(is_it).map(Entry::item)
        };
        self.light |= theirs.light;
        for (here, there) in self.shortcuts.iter_mut().zip(&theirs.shortcuts) {
            if here.is_none() {
                let label = there.label.clone();
                *here = item(&there.item).map(|item| Shortcut { item, label });
            }
        }
        for there in &theirs.favorites {
            let Some(own) = item(&there.item) else {
                continue;
            };
            if !self.favorites.iter().any(|f| f.item.key == own.key) {
                self.favorites.push(Favorite {
                    item: own,
                    alias: there.alias.clone().unwrap_or_default(),
                    instead: there.instead.as_ref().and_then(item),
                });
            }
        }
        for own in theirs.blacklist.iter().filter_map(item) {
            if !self.blacklist.iter().any(|b| b.key == own.key) {
                self.blacklist.push(own);
            }
        }
    }
}

/// An effect or a preset, by its [`Entry::key`], with the name it had.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Item {
    key: String,
    name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Shortcut {
    item: Item,
    /// What its button says.
    label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Favorite {
    item: Item,
    /// Another name that finds it.
    alias: String,
    /// What is applied in its place.
    instead: Option<Item>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Effect,
    Preset,
    Command,
}

/// What Enter does with an entry.
enum What {
    /// An effect, by its match name.
    Effect(String),
    Preset(PresetSource),
    Command(Invocation),
}

struct Entry {
    what: What,
    title: String,
    names: Arc<Names>,
    /// What it is remembered by.
    key: String,
}

impl Entry {
    fn item(&self) -> Item {
        Item {
            key: self.key.clone(),
            name: self.title.clone(),
        }
    }

    fn kind(&self) -> Kind {
        match self.what {
            What::Effect(_) => Kind::Effect,
            What::Preset(_) => Kind::Preset,
            What::Command(_) => Kind::Command,
        }
    }
}

/// Where an effect or a preset goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum To {
    Selected,
    NewLayer,
    Adjustment,
}

/// Which of the two it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// The console: for the selected layers.
    Console,
    /// AE's Quick Apply: commands, too, and new layers.
    Quick,
}

/// It is open.
struct Open {
    way: Way,
    text: String,
    entries: Vec<Entry>,
    /// What `text` finds, as indices of `entries`: the effects, then the presets, then the
    /// commands, the likeliest of each first.
    hits: Vec<usize>,
    /// The chosen one of `hits`.
    chosen: usize,
    /// How far the list is scrolled, and whether the chosen one is to be seen.
    offset: f32,
    reveal: bool,
    /// The composition an effect would go in is open, and layers of it are selected.
    comp: bool,
    layers: bool,
    /// Something is on the number keys.
    numbers: bool,
    /// Nothing but this kind is looked for, whatever is typed.
    only: Option<Kind>,
    /// Enter, held since the key that opened this, does nothing until it is let go.
    held: bool,
    /// The keys of the console, which close it as well.
    by: Vec<Chord>,
    /// It is drawn for the first time.
    fresh: bool,
    /// Its upper left corner, once it is drawn.
    at: Option<egui::Pos2>,
    /// What `entries` were made of, and when.
    version: unread::Version,
    looked: std::time::Instant,
}

/// The dialogs and the action that opens them.
pub struct QuickApply {
    menus: Menus,
    file: Mutex<Option<PathBuf>>,
    kept: Mutex<Kept>,
    open: Mutex<Option<Open>>,
    settings: Mutex<Option<settings::Open>>,
    readings: unread::Readings,
}

/// Which kind of thing alone `text` asks for (`e:`, `p:`, `m:`, as in AE), and the rest.
fn only(text: &str) -> (Option<Kind>, &str) {
    let text = text.trim_start();
    let mut letters = text.chars();
    let kind = match letters.next().map(|c| c.to_ascii_lowercase()) {
        Some('e') => Kind::Effect,
        Some('p') => Kind::Preset,
        Some('m') => Kind::Command,
        _ => return (None, text),
    };
    match letters.next() {
        // (A Chinese input method types the wide one.)
        Some(':' | '：') => (Some(kind), letters.as_str()),
        _ => (None, text),
    }
}

/// The Chinese of `en`, else itself.
fn zh(en: &str) -> &str {
    i18n::translation(en).unwrap_or(en)
}

/// Everything there is to find: the effects in the order After Effects has them in, the presets
/// folder by folder, the commands by name. `front`: the kind of the panel in front.
fn entries(menus: &Menus, cx: &PanelContext<'_>, front: Option<&str>, way: Way) -> Vec<Entry> {
    let mut out = Vec::new();
    let registries = effects::registries(cx.resources);
    let waiting = unread::waiting(cx.resources);
    let waits: HashSet<&str> = waiting.iter().map(|e| e.match_name.as_str()).collect();
    let known =
        |m: &str| waits.contains(m) || registries.as_ref().is_some_and(|r| r.def(m).is_some());
    // Earlier versions of effects, there for old projects: AE does not list them.
    let of_ae: HashSet<&str> = effects::directory().iter().map(|e| e.match_name).collect();
    let old = |r: &effects::browser::Row| {
        r.category == OBSOLETE && !of_ae.contains(r.match_name.as_str())
    };
    let listed = effects::browser::listed(cx.resources);
    let not_read = effects::browser::not_read(cx.resources, &listed, &waiting);
    out.extend(
        listed
            .iter()
            .chain(&not_read)
            .filter(|r| known(&r.match_name) && !old(r))
            .map(|r| Entry {
                what: What::Effect(r.match_name.clone()),
                title: r.name.clone(),
                names: r.names.clone(),
                key: format!("e:{}", r.match_name),
            }),
    );
    out.cold_sort_by_cached_key(|e| {
        let match_name = e.key.trim_start_matches("e:");
        let (place, name) = bae_catalog::installed_order(match_name);
        (place, name.to_owned())
    });
    out.extend(preset_entries(cx.resources));
    if way == Way::Quick {
        let mut commands = commands(menus, cx, front);
        commands.cold_sort_by_cached_key(|e| effects::menu_sort_key(&e.title));
        out.extend(commands);
    }
    out
}

/// The menus' commands that can be clicked now.
fn commands(menus: &Menus, cx: &PanelContext<'_>, front: Option<&str>) -> Vec<Entry> {
    let commands: Option<Vec<Entry>> = menus.look(cx.stage, cx.resources, front, |items, mcx| {
        let clickable = |spec: &bae_ui::MenuItemSpec| {
            // (An effect is found as one; the application menu is macOS' alone.)
            spec.action != effects::APPLY
                && spec.action != OPEN
                && (cfg!(target_os = "macos") || spec.path.first().is_none_or(|m| m != "App"))
                && spec.is_enabled(mcx)
        };
        let items = items.iter().filter(|e| clickable(e.item()));
        items.map(|e| command(e.id(), e.item(), mcx)).collect()
    });
    commands.unwrap_or_default()
}

fn command(id: &str, spec: &bae_ui::MenuItemSpec, mcx: &bae_ui::MenuContext<'_>) -> Entry {
    let mut title = spec
        .label(mcx)
        .unwrap_or_else(|| spec.display_title().to_owned());
    // Keep the file and its invocation on the same row as the shortcut name.
    let (english, chinese) = if id.strip_suffix(".0") == Some(crate::scripts::REPEAT_SCRIPT) {
        let name = crate::scripts::REPEAT_TITLE;
        title = format!("{} — {title}", tr(name));
        (name, zh(name))
    } else {
        (
            spec.title.as_str(),
            spec.title_zh.as_deref().unwrap_or_else(|| zh(&spec.title)),
        )
    };
    let path = |tr: &dyn Fn(&str) -> String| {
        let names = spec.path.iter().map(|p| match p.as_str() {
            "App" => bae_platform::APP_NAME.to_owned(),
            p => tr(p),
        });
        names.collect::<Vec<_>>().join(" > ")
    };
    let group = path(&|p| tr(p).to_owned());
    let (en, cn) = (path(&str::to_owned), path(&|p| zh(p).to_owned()));
    let mut names = [
        (title.as_str(), group.as_str()),
        (chinese, cn.as_str()),
        (english, en.as_str()),
    ];
    if i18n::lang() == Lang::En {
        names.swap(1, 2);
    }
    Entry {
        what: What::Command(spec.invocation()),
        names: Arc::new(Names::new(names)),
        key: format!("m:{id}"),
        title,
    }
}

/// The preset files (After Effects' and the user's) and BAE's own presets.
fn preset_entries(resources: &Resources) -> Vec<Entry> {
    let own = builtins::LIBRARY.iter().map(|r| {
        let group = r.folder.replace('/', " > ");
        let source = PresetSource::Builtin(r.name.into());
        let title = tr(r.name).to_owned();
        Entry {
            names: Arc::new(Names::new([(title.as_str(), group.as_str()), (r.name, "")])),
            key: preset_key(&source),
            what: What::Preset(source),
            title,
        }
    });
    let Some(index) = resources.get::<Arc<PresetIndex>>() else {
        return own.collect();
    };
    index.refresh(false);
    let entry = |e: &presets::IndexedPreset, top: &str| {
        let folders = std::iter::once(top).chain(e.folder.split('/'));
        let folders: Vec<&str> = folders.filter(|f| !f.is_empty()).collect();
        let group = folders.join(" > ");
        let source = e.source();
        let also = e.also.as_deref().and_then(|a| a.split_once('\n'));
        let names = std::iter::once((e.name.as_str(), group.as_str())).chain(also);
        Entry {
            title: e.name.clone(),
            names: Arc::new(Names::new(names)),
            key: preset_key(&source),
            what: What::Preset(source),
        }
    };
    let user = tr("User Presets");
    let users = index.entries();
    let ae = index.ae();
    let ae = ae.iter().flat_map(|ae| ae.entries.iter());
    (ae.map(|e| entry(e, "")))
        .chain(users.iter().map(|e| entry(e, user)))
        .chain(own)
        .collect()
}

fn preset_key(source: &PresetSource) -> String {
    match source {
        PresetSource::File(path) => format!("p:{}", path.display()),
        PresetSource::Builtin(name) => format!("b:{name}"),
    }
}

impl Open {
    fn new(way: Way, entries: Vec<Entry>, comp: bool, layers: bool, kept: &Kept) -> Self {
        let mut open = Open {
            way,
            text: String::new(),
            entries,
            hits: Vec::new(),
            chosen: 0,
            offset: 0.0,
            reveal: false,
            comp,
            layers,
            numbers: kept.settings.shortcuts.iter().any(Option::is_some),
            only: None,
            // (The console has other keys.)
            held: way == Way::Quick,
            by: Vec::new(),
            fresh: true,
            at: None,
            version: unread::Version::default(),
            looked: std::time::Instant::now(),
        };
        open.leave_out(kept);
        open
    }

    /// Finds among `entries` from here on. What is chosen stays, and stays where it is seen.
    fn renew(&mut self, entries: Vec<Entry>, kept: &Kept) {
        let chosen = self.chosen().map(|e| e.key.clone());
        let (row, seen_at) = (
            self.chosen,
            window::row_top(self, self.chosen) - self.offset,
        );
        self.entries = entries;
        self.leave_out(kept);
        self.find(kept);
        let key = |i: &usize| Some(&self.entries[*i].key) == chosen.as_ref();
        let last = self.hits.len().saturating_sub(1);
        self.chosen = self.hits.iter().position(key).unwrap_or(row.min(last));
        self.offset = (window::row_top(self, self.chosen) - seen_at).max(0.0);
    }

    /// Those on the blacklist are not found.
    fn leave_out(&mut self, kept: &Kept) {
        let left_out: HashSet<&str> = (kept.settings.blacklist.iter())
            .map(|i| i.key.as_str())
            .collect();
        self.entries.retain(|e| !left_out.contains(e.key.as_str()));
    }

    /// Whether there is something to type for: a layer the effect could go on.
    fn searches(&self) -> bool {
        self.layers || self.way == Way::Quick
    }

    /// Looks for `text`. With nothing typed there is nothing. What FX Console finds comes first and
    /// in its order: favorites (one with an alias by that), what begins as typed, what has it
    /// somewhere in its name, each as they are in `entries`. After it comes what else is meant.
    fn find(&mut self, kept: &Kept) {
        (self.chosen, self.offset, self.reveal) = (0, 0.0, false);
        self.hits.clear();
        let (asked, text) = only(&self.text);
        let only = self.only.or(asked);
        let query = Query::new(text);
        if query.is_empty() {
            return;
        }
        const FAVORITE: u8 = 0;
        const BEGINS: u8 = 1;
        const HAS_IT: u8 = 2;
        const MORE: u8 = 3;
        let typed = text.trim().to_lowercase();
        let favorites: HashMap<&str, &Favorite> = (kept.settings.favorites.iter())
            .map(|f| (f.item.key.as_str(), f))
            .collect();
        let wanted = |e: &Entry| only.is_none_or(|kind| e.kind() == kind);
        // How each is found, and with `MORE` how well.
        let mut hits: Vec<(u8, u32, usize)> = Vec::new();
        for (i, e) in self.entries.iter().enumerate().filter(|(_, e)| wanted(e)) {
            let favorite = favorites.get(e.key.as_str());
            let alias = favorite.map_or("", |f| f.alias.as_str());
            let title = e.title.to_lowercase();
            let first = match alias.is_empty() {
                true => favorite.is_some() && title.contains(&typed),
                false => alias.to_lowercase().contains(&typed),
            };
            let how = match title.find(&typed) {
                _ if first => FAVORITE,
                Some(0) => BEGINS,
                Some(_) => HAS_IT,
                None => MORE,
            };
            let mut fits = 0;
            if how == MORE {
                let alias = Some(alias).filter(|a| !a.is_empty());
                let alias = alias.and_then(|a| query.score(&Names::new([(a, "")])));
                let Some(score) = query.score(&e.names).max(alias) else {
                    continue;
                };
                fits = score;
            }
            hits.push((how, fits, i));
        }
        // What only fits by its group, or by letters scattered over its name, counts when nothing
        // fits better.
        let least = match hits.iter().map(|(how, fits, _)| (*how, *fits)).min() {
            Some((how, _)) if how < MORE => BY_GROUP,
            _ if hits.iter().any(|(_, fits, _)| *fits >= LOOSE) => LOOSE,
            _ => 0,
        };
        hits.retain(|(how, fits, _)| *how < MORE || *fits >= least);
        let kind = |i: usize| self.entries[i].kind() as usize;
        hits.cold_sort_by_key(|(how, fits, i)| {
            let fits = std::cmp::Reverse(*fits);
            (kind(*i), *how, fits, *i)
        });
        self.hits = hits.into_iter().map(|(.., i)| i).collect();
    }

    fn chosen(&self) -> Option<&Entry> {
        self.hits.get(self.chosen).map(|i| &self.entries[*i])
    }

    /// Chooses the one `by` rows further on.
    fn step(&mut self, by: i32) {
        let last = self.hits.len() as i32 - 1;
        if last >= 0 {
            self.chosen = (self.chosen as i32 + by).clamp(0, last) as usize;
            self.reveal = true;
        }
    }

    /// The first row of every kind there is, with the kind.
    fn heads(&self) -> Vec<(usize, Kind)> {
        let kinds = self.hits.iter().map(|i| self.entries[*i].kind());
        let mut heads: Vec<(usize, Kind)> = Vec::new();
        for (row, kind) in kinds.enumerate() {
            if heads.last().is_none_or(|(_, last)| *last != kind) {
                heads.push((row, kind));
            }
        }
        // (Where only presets are looked for the effects have their head all the same.)
        if self.only == Some(Kind::Preset) && !heads.is_empty() {
            heads.insert(0, (0, Kind::Effect));
        }
        heads
    }

    /// Chooses the first one of the next kind (Tab: from the effects to the presets), from the
    /// last kind on the first again.
    fn next_kind(&mut self) {
        let heads = self.heads();
        let next = heads.iter().find(|(row, _)| *row > self.chosen);
        self.chosen = next.or(heads.first()).map_or(0, |(row, _)| *row);
        self.reveal = true;
    }
}

/// What an entry's `key` stands for; `None`: a command.
fn what(key: &str) -> Option<What> {
    let (kind, of) = key.split_once(':')?;
    Some(match kind {
        "e" => What::Effect(of.to_owned()),
        "p" => What::Preset(PresetSource::File(of.into())),
        "b" => What::Preset(PresetSource::Builtin(of.to_owned())),
        _ => return None,
    })
}

impl QuickApply {
    fn new(menus: Menus) -> Self {
        QuickApply {
            menus,
            file: Mutex::default(),
            kept: Mutex::default(),
            open: Mutex::default(),
            settings: Mutex::default(),
            readings: unread::Readings::default(),
        }
    }

    /// Opens it, with everything there is now.
    fn begin(&self, cx: &PanelContext<'_>, way: Way) {
        let start = std::time::Instant::now();
        let session = common::session(cx.resources);
        let comp = common::active_comp(cx.stage, &session).is_some();
        let layers = !effects::selected_layers(cx).is_empty();
        let version = unread::Version::now(cx.resources);
        let entries = entries(&self.menus, cx, Some(cx.panel.kind()), way);
        self.take_over(cx.resources, &entries);
        let mut open = Open::new(way, entries, comp, layers, &self.kept.lock().unwrap());
        open.version = version;
        let (count, took) = (open.entries.len(), start.elapsed());
        tracing::debug!("quick apply: {count} things to find, ready in {took:?}");
        *self.open.lock().unwrap() = Some(open);
    }

    /// Keeps `kept` for the next time.
    fn save(&self, kept: &Kept) {
        let Some(file) = self.file.lock().unwrap().clone() else {
            return;
        };
        let folder = file.parent().map_or(Ok(()), std::fs::create_dir_all);
        let written = folder.and_then(|()| std::fs::write(&file, serde_json::to_vec(kept)?));
        if let Err(error) = written {
            tracing::debug!("quick apply: {error}");
        }
    }

    /// Uses what `key` stands for, or what is chosen to be applied in its place.
    fn run(&self, cx: &mut PanelContext<'_>, key: &str, way: Way, to: To) {
        let instead = {
            let kept = self.kept.lock().unwrap();
            let favorite = kept.settings.favorites.iter().find(|f| f.item.key == key);
            favorite.and_then(|f| f.instead.clone())
        };
        let Some(what) = what(instead.as_ref().map_or(key, |i| &i.key)) else {
            return;
        };
        let selected = effects::selected_layers(cx);
        // (It goes on once its plug-in is read.)
        let waits = match &what {
            What::Effect(m) => self.readings.begin(cx, m, way, to, &selected),
            _ => false,
        };
        if !waits {
            self.put(cx, &what, way, to, &selected);
        }
    }

    /// Puts an effect or a preset on `selected`, or on a new layer.
    fn put(&self, cx: &mut PanelContext<'_>, what: &What, way: Way, to: To, selected: &[PrimPath]) {
        let new = to != To::Selected || selected.is_empty();
        let adjustment = to == To::Adjustment;
        match what {
            What::Effect(m) if new => effects::apply_to_new_layer(cx, m, adjustment),
            What::Preset(p) if new => presets::apply_to_new_layer(cx, p, &p.parts(), adjustment),
            // (The console leaves the panels as they are.)
            What::Effect(m) if way == Way::Console => {
                effects::put_on(cx, selected, m);
            }
            What::Preset(p) if way == Way::Console => {
                presets::put_on_selection(cx, selected, p, &p.parts());
            }
            What::Effect(m) => effects::apply(cx, selected, m),
            What::Preset(p) => presets::apply_to_selection(cx, selected, p, &p.parts()),
            What::Command(_) => {}
        }
        self.keep(|_| {});
    }

    /// Changes what is kept, and writes it.
    fn keep(&self, change: impl FnOnce(&mut Kept)) {
        let kept = {
            let mut kept = self.kept.lock().unwrap();
            change(&mut kept);
            kept.clone()
        };
        self.save(&kept);
    }

    /// Does what the console was used for.
    fn done(&self, cx: &mut PanelContext<'_>, mut open: Open, done: window::Done) {
        use window::Done;
        let item = open.chosen().map(Entry::item);
        match done {
            Done::Closed => return,
            Done::Settings => {
                *self.settings.lock().unwrap() = Some(self.edit(cx));
                return;
            }
            Done::Ask(inv, stays) => {
                cx.invoke_with(&inv.id, inv.params);
                if !stays {
                    return;
                }
            }
            Done::Number(n) => {
                let kept = self.kept.lock().unwrap();
                let shortcut = kept.settings.shortcuts.get(n).cloned().flatten();
                drop(kept);
                if let Some(shortcut) = shortcut {
                    return self.run(cx, &shortcut.item.key, open.way, To::Selected);
                }
            }
            Done::Run(to) => {
                let Some(entry) = open.chosen() else {
                    // (Nothing was found, or no layer is selected.)
                    *self.open.lock().unwrap() = Some(open);
                    return;
                };
                if let What::Command(inv) = &entry.what {
                    return cx.invoke_with(&inv.id, inv.params.clone());
                }
                if open.comp {
                    return self.run(cx, &entry.key, open.way, to);
                }
                crate::why::say(cx, effects::APPLY, crate::why::NO_COMP);
            }
            Done::Favorite => self.keep(|kept| {
                let favorites = &mut kept.settings.favorites;
                let item = item.unwrap_or_default();
                let before = favorites.len();
                favorites.retain(|f| f.item.key != item.key);
                if favorites.len() == before {
                    favorites.push(Favorite {
                        item,
                        ..Default::default()
                    });
                }
            }),
            Done::Blacklist => {
                let item = item.unwrap_or_default();
                open.entries.retain(|e| e.key != item.key);
                self.keep(|kept| kept.settings.blacklist.push(item));
                open.find(&self.kept.lock().unwrap());
            }
            // (It closes: the number is on it the next time.)
            Done::Shortcut(n) => {
                return self.keep(|kept| {
                    let item = item.unwrap_or_default();
                    let label = short(&item.name);
                    kept.settings.shortcuts[n] = Some(Shortcut { item, label });
                });
            }
        }
        *self.open.lock().unwrap() = Some(open);
    }

    /// Once: the shortcuts, favorites and blacklist of an FX Console that is installed, beside what
    /// is set here. (Not before all is known that can be in them.)
    fn take_over(&self, resources: &Resources, entries: &[Entry]) {
        if self.kept.lock().unwrap().taken_over || !unread::all_known(resources) {
            return;
        }
        let Some(registries) = effects::registries(resources) else {
            return;
        };
        let waiting = unread::waiting(resources);
        let list =
            |chinese| bae_effects::installed::list(&registries.defs, waiting.clone(), chinese);
        let named = [false, true].into_iter().flat_map(list);
        if let Some(theirs) = bae_aex::stay::console_settings(named) {
            self.keep(|kept| {
                kept.settings.add(&theirs, entries);
                kept.taken_over = true;
            });
        }
    }

    /// Once: the keys the user chose in FX Console open the console here, too, unless others were
    /// chosen here.
    fn take_keys_over(&self, cx: &mut PanelContext<'_>) {
        if self.kept.lock().unwrap().keys_taken_over {
            return;
        }
        let (Some(keymap), Some(theirs)) = (cx.keymap, bae_aex::stay::console_keys()) else {
            return;
        };
        self.keep(|kept| kept.keys_taken_over = true);
        if let Some(bind) = bind_theirs(&theirs, keymap) {
            cx.invoke_with(&bind.id, bind.params);
        }
    }

    /// What the settings window's buttons do that ask for a file or a folder.
    fn settings_file(&self, resources: &Resources, what: &str) {
        let Some(mut settings) =
            (self.settings.lock().unwrap().as_ref()).map(|o| o.settings.clone())
        else {
            return;
        };
        let kind = || vec![(tr("Settings").to_owned(), vec!["json".to_owned()])];
        let title = |what| tr(what).to_owned();
        match what {
            "clear" => return crate::frames::clear_small(resources),
            "choose" => {
                let picker = resources.get::<SharedFilePicker>().cloned();
                let folder = picker.and_then(|p| p.0.pick_folder(tr("Save Pictures In")));
                let Some(folder) = folder else {
                    return;
                };
                settings.frames.folder = Some(folder);
            }
            "export" => {
                let request = SaveRequest {
                    title: title("Export"),
                    filters: kind(),
                    directory: None,
                    file_name: "Quick Apply.json".into(),
                };
                let written = SharedFilePicker::save(resources, &request)
                    .map(|to| std::fs::write(to, serde_json::to_vec_pretty(&settings)?));
                if let Some(Err(error)) = written {
                    tracing::warn!("quick apply's settings are not written: {error}");
                }
                return;
            }
            "import" => {
                let request = OpenRequest {
                    title: title("Import"),
                    filters: kind(),
                    ..Default::default()
                };
                let file = SharedFilePicker::open(resources, &request);
                let data = file.first().and_then(|f| std::fs::read(f).ok());
                let Some(read) = data.and_then(|d| bae_model::read_json(&d).ok()) else {
                    return;
                };
                settings = read;
            }
            _ => return,
        }
        if let Some(open) = &mut *self.settings.lock().unwrap() {
            open.settings = settings;
        }
    }

    /// The settings window over what is set now.
    fn edit(&self, cx: &PanelContext<'_>) -> settings::Open {
        let kept = self.kept.lock().unwrap().settings.clone();
        settings::Open::new(kept, entries(&self.menus, cx, None, Way::Console))
    }
}

/// What the button of a number says at first: the beginning of `name`, as much as it has room for
/// (three letters, two characters).
fn short(name: &str) -> String {
    let wide = name.chars().take(3).any(|c| !c.is_ascii());
    name.chars().take(if wide { 2 } else { 3 }).collect()
}

impl ActionHandler for QuickApply {
    fn actions(&self) -> Vec<String> {
        vec![OPEN.to_owned()]
    }

    fn workspace(&self) -> Option<&str> {
        Some(crate::menus::WORKSPACE)
    }

    fn handle(&self, inv: &Invocation, cx: &mut PanelContext<'_>) -> bool {
        if let Some(what) = inv.params["settings"].as_str() {
            self.settings_file(cx.resources, what);
            return true;
        }
        let way = match inv.params["console"] == true {
            true => Way::Console,
            false => Way::Quick,
        };
        self.begin(cx, way);
        // (It can be opened with something typed already.)
        if let (Some(open), Some(text)) =
            (&mut *self.open.lock().unwrap(), inv.params["text"].as_str())
        {
            open.text = text.to_owned();
            open.find(&self.kept.lock().unwrap());
        }
        true
    }
}

impl DialogHost for QuickApply {
    fn is_open(&self, _: &Resources) -> bool {
        self.open.lock().unwrap().is_some() || self.settings.lock().unwrap().is_some()
    }

    fn ui(&self, ctx: &egui::Context, cx: &mut PanelContext<'_>) {
        self.take_keys_over(cx);
        self.put_what_was_read(ctx, cx);
        // (Not in the `if let`: the lock would be held as long as the window is drawn.)
        let open = self.open.lock().unwrap().take();
        if let Some(mut open) = open {
            self.follow(ctx, cx, &mut open);
            // (Whoever opened it need not know the keys.)
            if let (Way::Console, Some(keymap)) = (open.way, cx.keymap) {
                open.by = keys_of_the_console(keymap).collect();
            }
            let kept = self.kept.lock().unwrap().clone();
            match window::show(ctx, &mut open, &kept) {
                Some(done) => self.done(cx, open, done),
                None => *self.open.lock().unwrap() = Some(open),
            }
        }
        let Some(mut open) = self.settings.lock().unwrap().take() else {
            return;
        };
        match settings::show(ctx, cx, &mut open) {
            None => *self.settings.lock().unwrap() = Some(open),
            Some(settings::Done::Cancel) => {}
            Some(settings::Done::Ok) => {
                let settings = open.settings;
                crate::frames::set_naming(cx.resources, settings.frames.clone());
                self.keep(|kept| kept.settings = settings);
            }
        }
    }
}

/// The console alone, which has keys of its own.
pub fn console() -> Invocation {
    Invocation::with_params(OPEN, json!({"console": true}))
}

fn keys_of_the_console(keymap: &bae_ui::Keymap) -> impl Iterator<Item = Chord> {
    let bindings = keymap.bindings.iter();
    let its = bindings.filter(|b| b.invocation() == console());
    its.map(|b| b.chord)
}

/// Gives the console the keys of FX Console, `theirs`; `None` where they are what it has, or where
/// the user has given it others here, or BAE knows no such keys (the Windows key).
fn bind_theirs(theirs: &Keys, keymap: &bae_ui::Keymap) -> Option<Invocation> {
    const MAC: bool = cfg!(target_os = "macos");
    if theirs.command && !MAC {
        return None;
    }
    let theirs = Chord {
        key: egui::Key::from_name(&theirs.key)?,
        command: if MAC { theirs.command } else { theirs.ctrl },
        mac_ctrl: MAC && theirs.ctrl,
        shift: theirs.shift,
        alt: theirs.alt,
    };
    let own = Chord::parse(BESIDE).ok()?;
    let mut its = keymap
        .bindings
        .iter()
        .filter(|b| b.invocation() == console());
    let as_it_came = its.next().is_some_and(|b| b.chord == own) && its.next().is_none();
    let bind = json!({"action": OPEN, "params": console().params, "key": theirs.to_string()});
    (as_it_came && theirs != own)
        .then(|| Invocation::with_params(bae_ui::action::ids::BIND_KEY, bind))
}

/// Whether its windows are in light colors.
pub(crate) fn light(resources: &Resources) -> bool {
    let quick = resources.get::<Arc<QuickApply>>();
    quick.is_some_and(|q| q.kept.lock().unwrap().settings.light)
}

/// Whether the console is open: the keys that open it close it then.
pub fn quick_apply_console_is_open(resources: &Resources) -> bool {
    let quick = resources.get::<Arc<QuickApply>>();
    quick.is_some_and(|q| {
        let open = q.open.lock().unwrap();
        open.as_ref().is_some_and(|open| open.way == Way::Console)
    })
}

/// Closes the console: its keys came where the window does not hear of them.
pub fn close_quick_apply_console(resources: &Resources) {
    if quick_apply_console_is_open(resources)
        && let Some(quick) = resources.get::<Arc<QuickApply>>()
    {
        *quick.open.lock().unwrap() = None;
    }
}

/// Whether its settings wait for a key: every key is for them, the menus' too.
pub fn quick_apply_asks_for_a_key(resources: &Resources) -> bool {
    let quick = resources.get::<Arc<QuickApply>>();
    quick.is_some_and(|q| {
        q.settings
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(settings::Open::asks)
    })
}

/// Keeps what is kept in `file` (the shell, at start-up).
pub fn register_quick_apply(app: &mut bae_app::App, file: PathBuf) {
    let Some(quick) = app.resource::<Arc<QuickApply>>() else {
        return;
    };
    let kept = std::fs::read(&file).ok();
    if let Some(kept) = kept.and_then(|data| bae_model::read_json::<Kept>(&data).ok()) {
        crate::frames::set_naming(app.resources(), kept.settings.frames.clone());
        *quick.kept.lock().unwrap() = kept;
    }
    *quick.file.lock().unwrap() = Some(file);
}

pub(crate) fn register(app: &mut bae_app::AppBuilder) {
    i18n::register(ZH);
    i18n::register(settings::ZH);
    i18n::register(unread::ZH);
    let quick = Arc::new(QuickApply::new(Menus::of(app)));
    app.insert_resource(quick.clone());
    let _ = app.register(OPEN, ActionInfo::new("Quick Apply..."));
    let console = json!({"console": true});
    let variant = bae_ui::action::CommandVariant::new(OPEN, console.clone(), CONSOLE);
    let _ = app.register("motion.edit.quick_apply.console", variant);
    let key = bae_ui::Binding::new(BESIDE, OPEN).params(console);
    let keys = bae_ui::KeymapBindings::new(bae_ui::presets::AE_KEYMAP, vec![key]);
    let _ = app.register(OPEN, keys.for_workspace(crate::menus::WORKSPACE));
    let _ = app.register_arc::<dyn ActionHandler>("bae-ui-motion.quick-apply", quick.clone());
    let _ = app.register_arc::<dyn DialogHost>("bae-ui-motion.quick-apply", quick);
}

/// What the shortcut editor calls it.
const CONSOLE: &str = "Quick Search";

pub(crate) const ZH: &[(&str, &str)] = &[
    (CONSOLE, "快速搜索"),
    ("Effects", "效果"),
    ("Presets", "预设"),
    ("Commands", "命令"),
    ("No layer is selected.", "没有选中图层。"),
    ("No Matches", "没有匹配项"),
    ("Save Picture...", "保存图片..."),
    ("Copy to Clipboard", "复制到剪贴板"),
    ("Save to PNG", "存为 PNG"),
    ("Save to JPG", "存为 JPG"),
    ("Add to Favorites", "加入收藏"),
    ("Remove from Favorites", "移出收藏"),
    ("Create Shortcut", "创建快捷键"),
    ("Replace Shortcut", "替换快捷键"),
    ("Blacklist", "加入黑名单"),
];

#[cfg(test)]
mod tests;
