//! "Import from After Effects": what of After Effects' settings is made BAE's, and how it
//! is put back. Each import is written down in `<state>/ae-import.json`.

mod window;
pub(crate) mod workspaces;

use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use bae_app::Resources;
use bae_host::ae_prefs::AfterEffects;
use bae_platform::{AppDirs, SettingsFile, VersionedSettings};
use bae_prefs::PrefsStore;
use bae_prefs::ae::{Place, Shortcut, Values};
use bae_ui::keymap::KeymapOverrides;
use bae_ui::presets::AE_KEYMAP;
use bae_ui::workbench::{ShortcutsInUse, Workbench};
use bae_ui_motion::catalog::shortcuts as ae_shortcuts;
use bae_ui_motion::render_queue::ae_templates::{self, AeTemplates};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::i18n::tr;
pub use window::{Answer, CHOOSE_FOLDER, Window};
use workspaces::{AeWorkspace, ScriptPanel, Whose};

/// What an After Effects has for BAE.
#[derive(Default)]
pub struct Contents {
    /// What its preferences files say, and what they do not say of it.
    pub values: Values,
    pub place: Place,
    pub workspaces: Vec<(AeWorkspace, Whose)>,
    /// The panels of scripts in the workspace in use.
    pub panels: Vec<ScriptPanel>,
    /// The name of its keyboard shortcuts and what the user changed in them; `None`: they
    /// are AE's own.
    pub shortcuts: Option<(String, Vec<Shortcut>)>,
    /// The user's Render Settings and Output Module templates.
    pub templates: AeTemplates,
    /// The projects opened last that are still there, and when that was.
    pub recent: Vec<(PathBuf, u64)>,
    /// Files that could not be read, and why.
    pub unread: Vec<(PathBuf, String)>,
    /// How many plug-ins and scripts BAE finds in After Effects' own folders.
    pub plug_ins: usize,
    pub scripts: usize,
    /// It is open: its files say what it last saved.
    pub open: bool,
}

/// The name of the newest After Effects whose settings are here. `None`: not known yet, `ctx`
/// is drawn again once it is.
#[cfg(target_os = "linux")]
pub fn newest(ctx: &egui::Context) -> Option<Option<String>> {
    use bae_host::ae_prefs::on_other_disks;
    static ASKED: std::sync::OnceLock<Option<window::Aside<Option<String>>>> =
        std::sync::OnceLock::new();
    let find = || on_other_disks().into_iter().next().map(|ae| ae.name);
    match ASKED.get_or_init(|| window::aside(ctx, find)) {
        Some(told) => (told.lock().unwrap_or_else(|e| e.into_inner())).clone(),
        None => Some(None),
    }
}
#[cfg(not(target_os = "linux"))]
pub fn newest(_: &egui::Context) -> Option<Option<String>> {
    let all = bae_host::ae_prefs::on_this_computer();
    Some(all.into_iter().next().map(|ae| ae.name))
}

/// Reads what `ae` has. Takes a while with many plug-ins: not on the UI thread.
pub fn contents(ae: &AfterEffects) -> Contents {
    let (values, unread) = ae.read();
    let in_use = AfterEffects::workspace_in_use(&values);
    let workspaces = workspaces::all_in(&ae.folder, in_use);
    let used = workspaces.iter().find(|(_, whose)| *whose == Whose::InUse);
    let panels = used.map(|(w, _)| w.script_panels()).unwrap_or_default();
    let place = ae.place(&values);
    let mut unread: Vec<_> = (unread.into_iter())
        .map(|(file, error)| (file, error.to_string()))
        .collect();
    let shortcuts = match ae.shortcuts(&values) {
        Ok(shortcuts) => shortcuts.filter(|(_, changed)| !changed.is_empty()),
        Err(error) => {
            unread.push((ae.folder.join("aeks"), error.to_string()));
            None
        }
    };
    let mut recent = Vec::new();
    for (path, at) in values.recent_projects() {
        recent.extend(ae.file(&path).map(|path| (path, at)));
    }
    let mut contents = Contents {
        place,
        panels,
        workspaces,
        shortcuts,
        unread,
        recent,
        templates: AeTemplates::read(&values),
        ..Contents::default()
    };
    contents.values = values;
    if ae.here {
        contents.open = bae_aex::ae_is_open();
        contents.plug_ins = bae_aex::ae_plugin_count();
        for folder in bae_aex::ae_script_folders() {
            contents.scripts += bae_ui_motion::scripts::count_scripts(&folder);
        }
    }
    contents
}

/// What an import did, in the user's words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Done {
    /// What was made of each kind of thing.
    pub moved: Vec<(Kind, String)>,
    /// What was not, and why.
    pub left: Vec<(String, String)>,
}

impl Done {
    #[inline(never)]
    fn moved(&mut self, kind: Kind, said: String) {
        self.moved.push((kind, said));
    }

    /// `what` was not taken over, and `why`: texts of the interface.
    #[inline(never)]
    fn left(&mut self, what: String, why: &str) {
        self.left.push((what, why.to_owned()));
    }
}

/// `text` in the user's language, with the values `with` in place of the names in it.
#[inline(never)]
pub fn filled(text: &'static str, with: &[(&str, &str)]) -> String {
    let mut said = tr(text).to_owned();
    for (name, value) in with {
        said = said.replace(*name, value);
    }
    said
}

/// [`filled`] with a number for `{n}`.
pub fn counted(text: &'static str, n: usize) -> String {
    filled(text, &[("{n}", &n.to_string())])
}

/// The kinds of things an After Effects has for BAE.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Preferences,
    Shortcuts,
    Workspaces,
    ScriptPanels,
    Templates,
    Recent,
    PlugIns,
    Scripts,
}

/// Imports what is chosen in `window` from its After Effects.
pub fn run(
    window: &Window,
    workbench: &mut Workbench,
    store: &PrefsStore,
    resources: &Resources,
    records: Option<&Records>,
) -> Done {
    let mut done = Done::default();
    let (Some(ae), Some(contents)) = (window.after_effects(), window.contents()) else {
        return done;
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let mut import = Import {
        from: ae.name.clone(),
        at: now.map_or(0, |d| d.as_secs()),
        ..Import::default()
    };
    let preferences = window.chosen_preferences();
    if !preferences.is_empty() {
        let said = counted("{n} changed", preferences.len());
        match take_preferences(store, preferences, &mut import) {
            Ok(()) => {
                done.moved(Kind::Preferences, said);
                left_out(&contents.values, &mut done);
            }
            Err(error) => done.left(tr("Preferences").to_owned(), &error.to_string()),
        }
    }
    let chosen = window.chosen_workspaces();
    let uses = chosen.iter().any(|(_, whose)| *whose == Whose::InUse);
    if !chosen.is_empty() {
        take_workspaces(&chosen, &ae.name, workbench, &mut import, &mut done);
    }
    if window.is_chosen(Kind::ScriptPanels) {
        take_script_panels(&contents.panels, uses, workbench, &mut import, &mut done);
    }
    if let Some((name, changed)) = &contents.shortcuts
        && window.is_chosen(Kind::Shortcuts)
    {
        take_shortcuts(name, changed, workbench, &mut import, &mut done);
    }
    if window.is_chosen(Kind::Templates) {
        take_templates(&contents.templates, resources, &mut import, &mut done);
    }
    if window.is_chosen(Kind::Recent)
        && let Some(dirs) = resources.get::<AppDirs>()
    {
        match crate::recent::add(dirs, &contents.recent) {
            Ok(added) => {
                done.moved(Kind::Recent, counted("{n} added", added.len()));
                import.recent = added;
            }
            Err(error) => done.left(tr("Recent Projects").to_owned(), &error.to_string()),
        }
    }
    if import.changed_something()
        && let Some(Err(error)) = records.map(|r| r.add(&import))
    {
        tracing::warn!("the import is not written down: {error}");
        let what = tr("The way back to before the import").to_owned();
        done.left(what, &error.to_string());
    }
    workbench.save_soon();
    done
}

/// What of AE's preferences BAE does not take over.
fn left_out(values: &Values, done: &mut Done) {
    let fonts = values.text("General Section", "Font Panel Favorites");
    if fonts.is_some_and(|f| !f.is_empty()) {
        let why = tr("BAE's font menu has no favorites yet.");
        done.left(tr("Favorite fonts").to_owned(), why);
    }
    let what = tr("What scripts and plug-ins keep for themselves").to_owned();
    done.left(what, tr("Licenses can be in it, so it is not read."));
}

/// Makes `chosen` workspaces of the user's and goes to the one in use in AE, or the first.
fn take_workspaces(
    chosen: &[&(AeWorkspace, Whose)],
    from: &str,
    workbench: &mut Workbench,
    import: &mut Import,
    done: &mut Done,
) {
    let before = workbench.active_workspace().to_owned();
    let (mut made, mut left_out) = (Vec::new(), Vec::new());
    let mut front: Option<(String, String)> = None;
    let size = Some(workbench.panels_size()).filter(|s| s.min_elem() > 0.0);
    for (workspace, whose) in chosen {
        let known = |id: &str| workbench.has_panel(id);
        let layout = workspace.layout(&known, &mut left_out, size.map(Into::into));
        let taken = |title: &str| {
            let mut there = workbench.workspaces();
            there.any(|(_, w)| w.title == title || tr(&w.title) == title)
        };
        let mut title = workspace.name.clone();
        if taken(&title) {
            title = format!("{title} ({from})");
            let named = title.clone();
            let mut n = 2;
            while taken(&title) {
                title = format!("{named} {n}");
                n += 1;
            }
        }
        let id = workbench.add_workspace(&title, AE_KEYMAP.to_owned(), layout);
        if front.is_none() || *whose == Whose::InUse {
            front = Some((id.clone(), title));
        }
        made.push(id);
    }
    if let Some((id, title)) = front {
        workbench.switch_workspace(&id);
        let count = made.len().to_string();
        let said = filled(
            "{n}; “{name}” is in front",
            &[("{n}", &count), ("{name}", &title)],
        );
        done.moved(Kind::Workspaces, said);
    }
    for panel in left_out {
        let what = filled("Workspaces: the panel “{panel}”", &[("{panel}", &panel)]);
        let why = tr("BAE does not have this panel; its place went to the others.");
        done.left(what, why);
    }
    import.workspaces = Some(Workspaces { before, made });
}

/// Adds AE's templates to the user's.
fn take_templates(
    templates: &AeTemplates,
    resources: &Resources,
    import: &mut Import,
    done: &mut Done,
) {
    match templates.add(resources) {
        Ok(added) => {
            let names = [&added.render[..], &added.outputs[..]].concat();
            done.moved(Kind::Templates, names.join(", "));
            import.templates = added;
        }
        Err(error) => done.left(tr("Render Templates").to_owned(), &error),
    }
    for (name, why) in &templates.left {
        let what = filled("The render template “{name}”", &[("{name}", name)]);
        done.left(what, tr(why));
    }
}

/// AE's shortcuts `changed` as changes of BAE's, and what is left out.
pub fn shortcut_changes(
    changed: &[Shortcut],
    workbench: &Workbench,
) -> (KeymapOverrides, usize, Vec<ae_shortcuts::NotMoved>) {
    let keymap = workbench.extended_keymap(AE_KEYMAP);
    ae_shortcuts::changes(changed, &keymap, &|key| key.status.works())
}

/// Makes AE's shortcuts called `name` a preset, and uses it.
fn take_shortcuts(
    name: &str,
    changed: &[Shortcut],
    workbench: &mut Workbench,
    import: &mut Import,
    done: &mut Done,
) {
    let (changes, moved, left) = shortcut_changes(changed, workbench);
    for not_moved in left {
        let (command, why) = said(&not_moved, workbench);
        let what = filled("Shortcut: {command}", &[("{command}", &command)]);
        done.left(what, why);
    }
    if changes.is_empty() {
        return;
    }
    let before = workbench.shortcuts_in_use(AE_KEYMAP);
    // (AE calls the first one it makes "Custom", as BAE does.)
    let name = filled("{name} (After Effects)", &[("{name}", name)]);
    match workbench.add_shortcuts(AE_KEYMAP, &name, changes) {
        Ok(file) => {
            let after = workbench.shortcuts_in_use(AE_KEYMAP);
            import.shortcuts = Some(Shortcuts { before, after });
            let name = file.strip_suffix(".txt").unwrap_or(&file);
            let moved = moved.to_string();
            let with = [("{n}", &*moved), ("{name}", name)];
            let said = filled("{n} commands, as “{name}”", &with);
            done.moved(Kind::Shortcuts, said);
        }
        Err(error) => done.left(tr("Keyboard Shortcuts").to_owned(), &error.to_string()),
    }
}

/// A shortcut that is left out: its command and keys, and why.
pub fn said(left: &ae_shortcuts::NotMoved, workbench: &Workbench) -> (String, &'static str) {
    let (command, why) = match &left.action {
        Some((action, params)) => (
            workbench.command_title(action, params),
            tr("BAE cannot have this key as a shortcut."),
        ),
        // (AE's own name of it: BAE has none.)
        None => (left.command.clone(), tr("BAE does not have this command.")),
    };
    match left.keys.is_empty() {
        true => (command, why),
        false => (format!("{command}  {}", left.keys), why),
    }
}

/// Puts the shortcuts back, unless the user has changed them since: then they stay.
fn put_back_shortcuts(workbench: &mut Workbench, import: &Import) -> io::Result<bool> {
    let Some(shortcuts) = &import.shortcuts else {
        return Ok(true);
    };
    let now = workbench.shortcuts_in_use(AE_KEYMAP);
    if now != shortcuts.after {
        return Ok(now == shortcuts.before);
    }
    workbench.use_shortcuts(AE_KEYMAP, shortcuts.before.clone());
    if let Some(made) = &shortcuts.after.preset {
        workbench.delete_shortcuts(AE_KEYMAP, made)?;
    }
    Ok(true)
}

/// Opens the panels of scripts AE had open beside the same panels; `there`: the workspace
/// they are in is BAE's now, with them.
fn take_script_panels(
    panels: &[ScriptPanel],
    there: bool,
    workbench: &mut Workbench,
    import: &mut Import,
    done: &mut Done,
) {
    let mut placed = Vec::new();
    for panel in panels {
        if !workbench.has_panel(&panel.panel) {
            let what = filled("The script panel “{panel}”", &[("{panel}", &panel.script)]);
            // (The workspace has said so of a panel.)
            done.left.retain(|(said, _)| !said.contains(&panel.script));
            done.left(what, tr("BAE does not find this script."));
            continue;
        }
        let id = bae_ui::PanelId::new(&*panel.panel);
        let beside = panel.beside.iter().map(|b| bae_ui::PanelId::new(&**b));
        let beside: Vec<_> = beside.collect();
        if !there && workbench.open_panel_beside(id, &beside) {
            import.panels.push(panel.panel.clone());
            import.panels_in = workbench.active_workspace().to_owned();
        }
        placed.push(&*panel.script);
    }
    if !placed.is_empty() {
        let placed = placed.join(", ");
        let with = [("{panels}", &*placed)];
        done.moved(
            Kind::ScriptPanels,
            filled("{panels}: where they were", &with),
        );
    }
}

/// Puts everything back as it was before the last import. What stays, because the user has
/// changed it since.
pub fn put_back(
    workbench: &mut Workbench,
    store: &PrefsStore,
    resources: &Resources,
    records: &Records,
) -> io::Result<Vec<String>> {
    let mut stays = Vec::new();
    let Some(import) = records.last() else {
        return Ok(stays);
    };
    for key in put_back_preferences(store, &import)? {
        let name = bae_prefs::schema::find(&key).map(window::name_of);
        stays.extend(name);
    }
    if !put_back_shortcuts(workbench, &import)? {
        stays.push(tr("Keyboard Shortcuts").to_owned());
    }
    if !import.templates.is_empty() {
        ae_templates::take_away(&import.templates, resources).map_err(io::Error::other)?;
    }
    if !import.recent.is_empty()
        && let Some(dirs) = resources.get::<AppDirs>()
    {
        crate::recent::remove(dirs, &import.recent)?;
    }
    let now = workbench.active_workspace().to_owned();
    if !import.panels.is_empty() && workbench.switch_workspace(&import.panels_in) {
        for panel in &import.panels {
            workbench.take_out_panel(&bae_ui::PanelId::new(&**panel));
        }
        workbench.switch_workspace(&now);
    }
    put_back_workspaces(workbench, &import);
    records.remove_last()?;
    Ok(stays)
}

/// What one import changed. Written down as JSON by hand: derived, each of these types would
/// be compiled for reading and for writing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Import {
    /// `After Effects 2026 (26.2)`.
    pub from: String,
    /// Seconds since 1970.
    pub at: u64,
    pub preferences: Vec<Changed>,
    pub shortcuts: Option<Shortcuts>,
    pub workspaces: Option<Workspaces>,
    pub templates: ae_templates::Added,
    /// Projects added to the recent ones.
    pub recent: Vec<PathBuf>,
    /// Panels that were opened, and the workspace they were opened in.
    pub panels: Vec<String>,
    pub panels_in: String,
}

/// A preference before and after.
#[derive(Clone, Debug, PartialEq)]
pub struct Changed {
    pub key: String,
    /// `null`: BAE chose it itself.
    pub before: Value,
    pub after: Value,
}

/// The keyboard shortcuts before and after.
#[derive(Clone, Debug, PartialEq)]
pub struct Shortcuts {
    pub before: ShortcutsInUse,
    pub after: ShortcutsInUse,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Workspaces {
    /// The one that was in front.
    pub before: String,
    /// Those made.
    pub made: Vec<String>,
}

fn list(texts: &[String]) -> Value {
    let mut list = Vec::new();
    for text in texts {
        list.push(Value::String(text.clone()));
    }
    Value::Array(list)
}

fn texts(list: &Value) -> Vec<String> {
    let mut texts = Vec::new();
    for text in list.as_array().into_iter().flatten() {
        texts.extend(text.as_str().map(str::to_owned));
    }
    texts
}

impl Import {
    fn changed_something(&self) -> bool {
        !(self.preferences.is_empty()
            && self.shortcuts.is_none()
            && self.workspaces.is_none()
            && self.templates.is_empty()
            && self.recent.is_empty()
            && self.panels.is_empty())
    }

    fn to_json(&self) -> Value {
        let mut preferences = Vec::new();
        for Changed { key, before, after } in &self.preferences {
            let key = Value::String(key.clone());
            preferences.push(Value::Array(vec![key, before.clone(), after.clone()]));
        }
        let shortcuts = self.shortcuts.as_ref();
        let shortcuts = shortcuts.map(|s| vec![s.before.to_json(), s.after.to_json()]);
        let workspaces = self.workspaces.as_ref();
        let workspaces = workspaces.map(|w| vec![Value::String(w.before.clone()), list(&w.made)]);
        let mut recent = Vec::new();
        for path in &self.recent {
            recent.push(path.to_string_lossy().into_owned());
        }
        let mut json = Map::new();
        for (key, value) in [
            ("from", Value::String(self.from.clone())),
            ("at", self.at.into()),
            ("preferences", Value::Array(preferences)),
            ("shortcuts", shortcuts.map_or(Value::Null, Value::Array)),
            ("workspaces", workspaces.map_or(Value::Null, Value::Array)),
            ("render_templates", list(&self.templates.render)),
            ("output_templates", list(&self.templates.outputs)),
            ("recent", list(&recent)),
            ("panels", list(&self.panels)),
            ("panels_in", Value::String(self.panels_in.clone())),
        ] {
            json.insert(key.to_owned(), value);
        }
        Value::Object(json)
    }

    /// `None`: it is not one, or not whole.
    fn of_json(json: &Value) -> Option<Self> {
        let mut import = Import {
            from: json["from"].as_str()?.to_owned(),
            at: json["at"].as_u64()?,
            templates: ae_templates::Added {
                render: texts(&json["render_templates"]),
                outputs: texts(&json["output_templates"]),
            },
            panels: texts(&json["panels"]),
            panels_in: json["panels_in"].as_str()?.to_owned(),
            ..Import::default()
        };
        for changed in json["preferences"].as_array()? {
            import.preferences.push(Changed {
                key: changed[0].as_str()?.to_owned(),
                before: changed[1].clone(),
                after: changed[2].clone(),
            });
        }
        if let Value::Array(both) = &json["shortcuts"] {
            import.shortcuts = Some(Shortcuts {
                before: ShortcutsInUse::of_json(both.first()?)?,
                after: ShortcutsInUse::of_json(both.get(1)?)?,
            });
        }
        if let Value::Array(both) = &json["workspaces"] {
            import.workspaces = Some(Workspaces {
                before: both.first()?.as_str()?.to_owned(),
                made: texts(both.get(1)?),
            });
        }
        for path in texts(&json["recent"]) {
            import.recent.push(path.into());
        }
        Some(import)
    }
}

/// Every import that has not been put back, the last one last.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
struct Imports(Value);

impl VersionedSettings for Imports {
    const KIND: &'static str = "bae-ae-import";
    const VERSION: u32 = 1;
}

/// Where the imports are written down.
#[derive(Clone, Debug)]
pub struct Records(SettingsFile<Imports>);

impl Records {
    pub fn new(dirs: &AppDirs) -> Self {
        Records(SettingsFile::new(dirs.state_file("ae-import.json")))
    }

    fn all(&self) -> Vec<Value> {
        match self.0.load().value.0 {
            Value::Array(all) => all,
            _ => Vec::new(),
        }
    }

    /// The last import, which is the one to be put back.
    pub fn last(&self) -> Option<Import> {
        let last = self.all().pop()?;
        let import = Import::of_json(&last);
        if import.is_none() {
            tracing::warn!("the last import from After Effects is not whole in its record");
        }
        import
    }

    pub fn add(&self, import: &Import) -> io::Result<()> {
        let mut all = self.all();
        all.push(import.to_json());
        self.0.save(&Imports(Value::Array(all)))
    }

    /// Takes the last one away: it has been put back.
    pub fn remove_last(&self) -> io::Result<()> {
        let mut all = self.all();
        all.pop();
        self.0.save(&Imports(Value::Array(all)))
    }
}

/// Changes the preferences `values`, by key; what that changed is put into `import`.
pub fn take_preferences(
    store: &PrefsStore,
    values: Vec<(&'static str, Value)>,
    import: &mut Import,
) -> io::Result<()> {
    let before = store.current();
    let mut prefs = (*before).clone();
    for (key, value) in values {
        prefs.set(key, value);
    }
    // (One can change others: the grid's colors, an expression editor theme.)
    let (old, new) = (before.to_json(), prefs.to_json());
    for (key, after) in &new {
        if old.get(key) != Some(after) {
            let before = old.get(key).cloned().unwrap_or(Value::Null);
            let after = after.clone();
            let key = key.clone();
            import.preferences.push(Changed { key, before, after });
        }
    }
    store.set(prefs)
}

/// Puts the preferences back; the keys of those the user has changed since, which stay.
pub fn put_back_preferences(store: &PrefsStore, import: &Import) -> io::Result<Vec<String>> {
    let mut values = store.current().to_json();
    let mut kept = Vec::new();
    for changed in &import.preferences {
        let key = &changed.key;
        let now = values.get(key).unwrap_or(&Value::Null);
        if *now == changed.before {
            // (Putting it back did not come to its end before.)
        } else if *now != changed.after {
            kept.push(key.clone());
        } else if changed.before.is_null() {
            values.remove(key);
        } else {
            values.insert(key.clone(), changed.before.clone());
        }
    }
    store.set(store.current().with_values(&values))?;
    Ok(kept)
}

/// What is said before the last import is put back, if that takes away something the user has
/// made since: the workspaces imported and changed after it.
pub fn lost_by_put_back(workbench: &Workbench, records: &Records) -> Option<String> {
    let made = records.last()?.workspaces?.made;
    let (mut there, mut changed) = (0, Vec::new());
    for (id, workspace) in workbench.workspaces() {
        if made.iter().any(|m| m == id) {
            there += 1;
            if workbench.is_workspace_changed(id) {
                changed.push(&*workspace.title);
            }
        }
    }
    if changed.is_empty() {
        return None;
    }
    let (there, changed) = (there.to_string(), changed.join(tr(", ")));
    let with = [("{n}", &*there), ("{names}", &*changed)];
    Some(filled(
        "Put Back deletes the {n} workspaces that were imported, also what you changed in them since: {names}.",
        &with,
    ))
}

/// Takes the workspaces made away again and goes back to the one that was in front.
pub fn put_back_workspaces(workbench: &mut Workbench, import: &Import) {
    let Some(workspaces) = &import.workspaces else {
        return;
    };
    let made = |id: &str| workspaces.made.iter().any(|m| m == id);
    if made(workbench.active_workspace()) && !workbench.switch_workspace(&workspaces.before) {
        let all: Vec<_> = workbench
            .workspaces()
            .map(|(id, _)| id.to_owned())
            .collect();
        if let Some(other) = all.into_iter().find(|id| !made(id)) {
            workbench.switch_workspace(&other);
        }
    }
    for id in &workspaces.made {
        workbench.delete_workspace(id);
    }
    workbench.save_soon();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_are_taken_and_put_back() {
        let store = PrefsStore::default();
        let mut mine = (*store.current()).clone();
        mine.set("previews.idle_delay_before_caching", 3);
        store.set(mine.clone()).unwrap();
        let mut import = Import::default();
        let values = vec![
            ("project.auto_save_interval_minutes", Value::from(20)),
            ("previews.idle_delay_before_caching", 8.into()),
            // (Its two colors come with it.)
            (
                "grids_guides.transparency_grid_colors_preset",
                "dark".into(),
            ),
            // The computer's own until now.
            ("disk.max_disk_cache_size_gb", 22.into()),
            ("appearance.show_tool_tips", true.into()),
        ];
        take_preferences(&store, values, &mut import).unwrap();
        let now = store.current();
        assert_eq!(now.int("project.auto_save_interval_minutes"), 20);
        assert_eq!(now.str("grids_guides.transparency_grid_color_1"), "#333333");
        assert_eq!(now.explicit_disk_limit_gb(), Some(22));
        let mut changed = import.preferences.iter();
        assert!(changed.all(|c| c.key != "appearance.show_tool_tips"));
        assert_eq!(import.preferences.len(), 6);

        // It is the same after BAE was closed.
        let text = import.to_json().to_string();
        let import = Import::of_json(&serde_json::from_str(&text).unwrap()).unwrap();
        // What the user has changed since stays.
        let mut since = (*store.current()).clone();
        since.set("project.auto_save_interval_minutes", 10);
        store.set(since).unwrap();
        let kept = put_back_preferences(&store, &import).unwrap();
        assert_eq!(kept, ["project.auto_save_interval_minutes"]);
        mine.set("project.auto_save_interval_minutes", 10);
        assert_eq!(store.current().to_json(), mine.to_json());
        assert_eq!(store.current().explicit_disk_limit_gb(), None);
        // Once more, as after an error on the way: only that one is the user's.
        let kept = put_back_preferences(&store, &import).unwrap();
        assert_eq!(kept, ["project.auto_save_interval_minutes"]);
        assert_eq!(store.current().to_json(), mine.to_json());
    }

    #[test]
    fn imports_are_written_down_one_after_the_other() {
        let root = tempfile::tempdir().unwrap();
        let records = Records::new(&AppDirs::under_root(root.path().to_owned()));
        assert_eq!(records.last(), None);
        let in_use = |preset: Option<&str>, keys: &[&str]| {
            let mut changes = KeymapOverrides::default();
            for key in keys {
                changes.bind(bae_ui::Binding::new(key, "comp.new"));
            }
            ShortcutsInUse {
                preset: preset.map(str::to_owned),
                changes,
            }
        };
        // Everything there is in one of them.
        let import = |from: &str| Import {
            from: from.into(),
            at: 1_798_329_600,
            preferences: vec![Changed {
                key: "disk.max_disk_cache_size_gb".into(),
                before: Value::Null,
                after: 22.into(),
            }],
            shortcuts: Some(Shortcuts {
                before: in_use(None, &[]),
                after: in_use(Some("我的.txt"), &["F5", "Shift+F6"]),
            }),
            workspaces: Some(Workspaces {
                before: "motion".into(),
                made: vec!["user:1".into(), "user:2".into()],
            }),
            templates: ae_templates::Added {
                render: vec!["Review".into()],
                outputs: vec!["ProRes".into(), "PNG".into()],
            },
            recent: vec!["/镜头/a.aep".into()],
            panels: vec!["scriptui.a".into()],
            panels_in: "motion".into(),
        };
        records.add(&import("one")).unwrap();
        records.add(&import("two")).unwrap();
        assert_eq!(records.last(), Some(import("two")));
        records.remove_last().unwrap();
        assert_eq!(records.last(), Some(import("one")));
        records.remove_last().unwrap();
        assert_eq!(records.last(), None);

        // One that is not whole is none; a file that is none is put aside.
        let mut half = import("half").to_json();
        half["workspaces"] = Value::Array(vec!["motion".into()]);
        assert_eq!(Import::of_json(&half), None);
        let file = records.0.path().to_owned();
        std::fs::write(&file, "{ not json").unwrap();
        assert_eq!(records.last(), None);
        assert!(file.with_extension("json.corrupt").exists());
        records.add(&import("three")).unwrap();
        assert_eq!(records.last(), Some(import("three")));
    }
}
