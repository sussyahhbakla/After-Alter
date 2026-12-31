//! Animation presets (AE: Animation ▸ Save / Apply Animation Preset, the
//! Effects & Presets panel's * Animation Presets): a preset holds effects with
//! their parameter values and more, saved as AE's `.ffx` (`save`). BAE's older
//! `.baepreset` files (JSON) are read too. Of an `.ffx`, read are its effects
//! (pseudo effects with their definitions), keys, expressions and the layer
//! properties BAE has, its layer styles and contents (masks, shape items,
//! text animators). Applying one adds its effects and contents to the
//! selected layers and sets its properties and styles in one undo step
//! (`effect.apply_preset`).

use bae_model::ColdSort as _;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bae_model::{PrimPath, Time};
use bae_motion::effect::PresetEffect;
use bae_motion::preset::PresetContent;
use bae_motion::query;
use bae_ui::files::{OpenRequest, SharedFilePicker};
use bae_ui::{PanelContext, tr};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::session::SharedSession;
use crate::why;
pub(crate) mod builtins;
pub(crate) mod save;
pub use save::{WritePreset, register_preset_writer};

/// Extension of BAE's preset files.
pub const EXTENSION: &str = "baepreset";
/// Extension of AE's preset files.
pub const AE_EXTENSION: &str = "ffx";

/// A preset file of BAE's own, as it wrote them before it saved `.ffx`.
#[cfg(test)]
#[derive(Debug, Serialize, Deserialize)]
pub struct Preset {
    /// `bae-animation-preset`.
    pub format: String,
    pub version: u32,
    #[serde(flatten)]
    pub content: PresetContent,
}

#[cfg(test)]
impl From<PresetContent> for Preset {
    fn from(content: PresetContent) -> Self {
        Self {
            format: "bae-animation-preset".into(),
            version: 1,
            content,
        }
    }
}

/// What applying a preset adds to a layer.
#[derive(Clone, Debug, Default)]
pub(crate) struct Parts {
    pub content: Arc<PresetContent>,
    /// What to tell when it is applied: that the file is no preset, what of
    /// an AE preset BAE leaves out, what it keeps but does not use.
    pub notes: Arc<[String]>,
}

impl Parts {
    fn alert(&self, cx: &PanelContext<'_>) {
        if !self.notes.is_empty() {
            crate::dialogs::alert(cx, tr("Apply Animation Preset"), self.notes.join("\n\n"));
        }
    }

    /// Whether effects are all it has.
    pub(crate) fn only_effects(&self) -> bool {
        let c = &self.content;
        c.properties.is_empty() && c.styles.is_empty() && c.contents.is_empty()
    }

    /// `effect.apply_preset`'s parameters for it at comp time `time`.
    fn params(&self, layers: &[PrimPath], time: Time) -> serde_json::Value {
        let mut params = serde_json::to_value(&*self.content).unwrap_or_default();
        params["layers"] = json!(layers);
        params["time"] = json!(time);
        params
    }
}

impl From<Vec<PresetEffect>> for Parts {
    fn from(effects: Vec<PresetEffect>) -> Self {
        PresetContent {
            effects,
            ..Default::default()
        }
        .into()
    }
}

impl From<PresetContent> for Parts {
    fn from(content: PresetContent) -> Self {
        let note = |what: &str, names: &[String]| {
            (!names.is_empty()).then(|| format!("{} {}", tr(what), names.join(", ")))
        };
        let notes = [
            note(SKIPPED, &content.skipped),
            note(UNUSED, &content.unused),
            (content.without_names).then(|| tr(WITHOUT_NAMES).to_owned()),
        ];
        Self {
            notes: notes.into_iter().flatten().collect(),
            content: content.into(),
        }
    }
}

/// Whether `path` names a preset file (BAE's or AE's).
pub(crate) fn is_preset_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case(EXTENSION) || x.eq_ignore_ascii_case(AE_EXTENSION))
}

/// The user presets folder (AE: User Presets), created on first use.
pub(crate) fn folder(resources: &bae_app::Resources) -> Option<PathBuf> {
    let dirs = resources.get::<bae_platform::AppDirs>()?;
    Some(dirs.data.join("Presets"))
}

/// The preset files in `folder` and the folders in it: each one's folder
/// below `folder` ("Text/Animate In", "" for `folder` itself), name (file name
/// without the extension) and path, in the panel's order. As AE, a folder
/// named in parentheses is left out.
pub(crate) fn list(folder: &Path) -> Vec<(String, String, PathBuf)> {
    fn walk(dir: &Path, below: &str, depth: usize, out: &mut Vec<(String, String, PathBuf)>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_preset_file(&path) {
                if let Some(stem) = path.file_stem() {
                    let stem = stem.to_string_lossy().into_owned();
                    out.push((below.to_owned(), stem, path));
                }
            } else if depth < 8
                && !(name.starts_with('.') || name.starts_with('(') && name.ends_with(')'))
                && path.is_dir()
            {
                let below = match below {
                    "" => name,
                    below => format!("{below}/{name}"),
                };
                walk(&path, &below, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(folder, "", 0, &mut out);
    in_order(&mut out);
    out
}

/// By folder, name by name, so what is inside a folder stays together.
fn in_order(presets: &mut [(String, String, PathBuf)]) {
    presets.cold_sort_by_cached_key(|(folder, name, _)| {
        let folder: Vec<String> = folder.split('/').map(str::to_lowercase).collect();
        (folder, name.to_lowercase())
    });
}

/// The effect the preset at `path` is for: the one it has, and nothing else.
fn effect_of(path: &Path) -> Option<String> {
    if path.extension()?.eq_ignore_ascii_case(AE_EXTENSION) {
        // AE's say so at their start: thousands can be listed.
        let mut head = Vec::new();
        let file = std::fs::File::open(path).ok()?;
        std::io::Read::read_to_end(&mut std::io::Read::take(file, 4096), &mut head).ok()?;
        return bae_interop_ae::aep::ffx_effect(&head);
    }
    match read(path)?.effects.as_slice() {
        [only] => Some(only.match_name.clone()),
        _ => None,
    }
}

/// A preset file the panel lists. What it holds is read when it is used:
/// After Effects' own presets alone are hundreds of megabytes.
#[derive(Clone, Debug)]
pub(crate) struct IndexedPreset {
    /// The folder it is in, below the one listed.
    pub folder: String,
    pub name: String,
    pub path: Arc<Path>,
    /// The one effect it holds (a preset for that effect's own menu); not
    /// looked up for the presets that come with After Effects, nor for one
    /// that is only in the cloud, until it is here.
    pub effect: Option<String>,
    /// What a search finds it by, in small letters: its name and the folders it is in.
    pub find: String,
    /// One of a plug-in: its name in the other language and, on the next line, the plug-in's.
    pub also: Option<Arc<str>>,
    /// When it was changed, its size, and whether it is only in the cloud.
    stamp: Option<(std::time::SystemTime, u64, bool)>,
}

impl IndexedPreset {
    fn found_by(folder: &str, name: &str) -> String {
        let mut find = format!("{}\n{}", name.to_lowercase(), folder.to_lowercase());
        // A Chinese name by its pinyin, whole and by the initials.
        if let Some((whole, initials)) = bae_ui::find::said(name) {
            find.extend(["\n", &whole, "\n", &initials]);
        }
        find
    }

    pub(crate) fn source(&self) -> PresetSource {
        PresetSource::File(self.path.to_path_buf())
    }

    /// What applying it adds.
    pub(crate) fn parts(&self) -> Parts {
        self.source().parts()
    }
}

type PresetList = Arc<[IndexedPreset]>;

/// The presets that come with an After Effects, or those of a folder the user
/// added.
#[derive(Clone)]
pub(crate) struct AePresets {
    /// "After Effects 2026".
    pub app: String,
    pub entries: PresetList,
}

#[derive(Default)]
struct IndexState {
    /// The user's, then those of plug-ins.
    entries: PresetList,
    /// How many of them are the user's.
    users: usize,
    /// The newest first; of an older one, what the newer do not have.
    ae: Arc<[AePresets]>,
    /// The user's own folders in After Effects' documents, of every version.
    own: Vec<PathBuf>,
    /// After Effects was looked for.
    looked: bool,
    scanned: Option<Instant>,
    /// How long the last listing took.
    took: Duration,
    busy: bool,
    refresh_again: bool,
}

/// Finds the folders After Effects has presets in, the newest first.
pub type FindAe = Box<dyn Fn() -> Vec<bae_aex::PresetFolder> + Send + Sync>;

/// A preset of a plug-in that is loaded.
#[derive(Clone, Debug)]
pub struct PluggedPreset {
    /// The plug-in's name, as it is shown.
    pub plugin: String,
    /// The preset's.
    pub name: String,
    /// More it is found by: both names in the other language.
    pub also: String,
    pub path: PathBuf,
}

/// Finds them.
pub type FindPlugged = Box<dyn Fn() -> Vec<PluggedPreset> + Send + Sync>;

/// The startup worker and all panels share one directory snapshot.
pub(crate) struct PresetIndex {
    folder: PathBuf,
    find_ae: FindAe,
    plugged: FindPlugged,
    state: Mutex<IndexState>,
}

impl PresetIndex {
    #[cfg(test)]
    pub(crate) fn new(folder: PathBuf, find_ae: FindAe) -> Self {
        Self::with_plugged(folder, find_ae, Box::new(Vec::new))
    }

    pub(crate) fn with_plugged(folder: PathBuf, find_ae: FindAe, plugged: FindPlugged) -> Self {
        Self {
            folder,
            find_ae,
            plugged,
            state: Mutex::default(),
        }
    }

    /// The user's presets, those of BAE's folder and After Effects' User Presets, and after them
    /// the plug-ins'.
    pub(crate) fn entries(&self) -> PresetList {
        self.listed().0
    }

    /// The same, and how many of them are the user's.
    pub(crate) fn listed(&self) -> (PresetList, usize) {
        let state = self.state.lock().unwrap();
        (state.entries.clone(), state.users)
    }

    /// The user's own folders in After Effects' documents, the newest first.
    pub(crate) fn own_folders(&self) -> Vec<PathBuf> {
        self.state.lock().unwrap().own.clone()
    }

    /// Whether the user's presets in the folder of `path` are listed.
    pub(crate) fn lists(&self, path: &Path) -> bool {
        let own = self.own_folders();
        let own = own.iter().chain(std::iter::once(&self.folder));
        save::is_in(path, own)
    }

    /// The presets that come with every After Effects installed here.
    /// All folders were looked through.
    pub(crate) fn is_listed(&self) -> bool {
        self.state.lock().unwrap().scanned.is_some()
    }

    pub(crate) fn ae(&self) -> Arc<[AePresets]> {
        self.state.lock().unwrap().ae.clone()
    }

    fn begin(&self, force: bool) -> bool {
        let mut state = self.state.lock().unwrap();
        if force {
            // Refresh List looks for After Effects again too.
            state.looked = false;
        }
        if state.busy {
            state.refresh_again |= force;
            return false;
        }
        if !force
            && state
                .scanned
                .is_some_and(|t| t.elapsed() < Duration::from_secs(2).max(state.took * 20))
        {
            return false;
        }
        state.busy = true;
        true
    }

    /// Lists the folders again (on the caller's thread).
    pub(crate) fn scan(&self) {
        loop {
            let begun = Instant::now();
            self.scan_users();
            bae_gpu::warm_up::request_redraw();
            let looked = std::mem::replace(&mut self.state.lock().unwrap().looked, true);
            if !looked {
                // (A folder that was added may be on a server that is away.)
                let found = (self.find_ae)();
                let own = found.iter().filter(|f| f.own).map(|f| f.path.clone());
                self.state.lock().unwrap().own = own.collect();
                self.scan_users();
                bae_gpu::warm_up::request_redraw();
                // What comes with After Effects is only listed, never written
                // to, and once: it does not change while BAE runs.
                let mut seen = std::collections::HashSet::new();
                let mut ae = Vec::new();
                for folder in found.into_iter().filter(|f| !f.own) {
                    let mut presets = list(&folder.path);
                    presets.retain(|(folder, name, _)| seen.insert((folder.clone(), name.clone())));
                    let entries = presets
                        .into_iter()
                        .map(|(folder, name, path)| IndexedPreset {
                            find: IndexedPreset::found_by(&folder, &name),
                            folder,
                            name,
                            path: path.into(),
                            effect: None,
                            also: None,
                            stamp: None,
                        });
                    let entries: PresetList = entries.collect();
                    if !entries.is_empty() {
                        let app = folder.app;
                        ae.push(AePresets { app, entries });
                    }
                }
                self.state.lock().unwrap().ae = ae.into();
            }
            let mut state = self.state.lock().unwrap();
            state.took = begun.elapsed();
            state.scanned = Some(Instant::now());
            if !std::mem::take(&mut state.refresh_again) {
                state.busy = false;
                break;
            }
        }
        bae_gpu::warm_up::request_redraw();
    }

    /// Lists the user's own presets again: BAE's folder, then After Effects'
    /// of every version, then the plug-ins'. One that is in several (After
    /// Effects copies them to a newer version) is listed once.
    fn scan_users(&self) {
        let previous = self.entries();
        let own = self.state.lock().unwrap().own.clone();
        let mut presets = list(&self.folder);
        presets.extend(own.iter().flat_map(|folder| list(folder)));
        let plugged = (self.plugged)();
        let also: HashMap<PathBuf, String> = (plugged.iter())
            .map(|p| (p.path.clone(), p.also.clone()))
            .collect();
        let plugged = plugged.into_iter().map(|p| (p.plugin, p.name, p.path));
        let mut plugged: Vec<_> = plugged.collect();
        let mut seen = std::collections::HashSet::new();
        presets.retain(|(folder, name, path)| {
            let kind = path.extension().map(|x| x.to_ascii_lowercase());
            seen.insert((folder.clone(), name.clone(), kind))
        });
        in_order(&mut presets);
        in_order(&mut plugged);
        let users = presets.len();
        presets.extend(plugged);
        let known: HashMap<&Path, &IndexedPreset> =
            previous.iter().map(|e| (&*e.path, e)).collect();
        let entries = presets.into_iter().map(|(folder, name, path)| {
            let meta = std::fs::metadata(&path).ok();
            let away = meta.as_ref().is_some_and(bae_platform::disk::is_away);
            let stamp = meta.and_then(|m| Some((m.modified().ok()?, m.len(), away)));
            if stamp.is_some()
                && let Some(entry) = known.get(path.as_path()).filter(|e| e.stamp == stamp)
                // (Those of plug-ins are called otherwise in another language.)
                && (&entry.folder, &entry.name) == (&folder, &name)
            {
                return (*entry).clone();
            }
            let mut find = IndexedPreset::found_by(&folder, &name);
            let also = also.get(&path);
            if let Some(also) = also {
                find = format!("{find}\n{}", also.to_lowercase());
            }
            IndexedPreset {
                find,
                also: also.map(|a| a.as_str().into()),
                folder,
                name,
                effect: if away { None } else { effect_of(&path) },
                path: path.into(),
                stamp,
            }
        });
        let entries = entries.collect();
        let mut state = self.state.lock().unwrap();
        (state.entries, state.users) = (entries, users);
    }

    pub(crate) fn refresh(self: &Arc<Self>, force: bool) {
        if self.begin(force) {
            let index = self.clone();
            if std::thread::Builder::new()
                .name("bae-preset-index".into())
                .spawn(move || index.scan())
                .is_err()
            {
                self.state.lock().unwrap().busy = false;
            }
        }
    }
}

/// The first listing starts with the other start-up work, on a thread of its
/// own: nothing waits for it.
struct FirstListing(Arc<PresetIndex>);

impl bae_gpu::WarmUp for FirstListing {
    fn name(&self) -> &str {
        "animation preset directory"
    }
    fn run(&self, _: &Arc<bae_gpu::GpuContext>) -> Result<(), String> {
        self.0.refresh(false);
        Ok(())
    }
}

/// Registers the directory selected by the shell before the first GUI frame,
/// and how to find After Effects' presets and those of plug-ins.
pub fn register_preset_index(
    app: &mut bae_app::App,
    directory: PathBuf,
    find_ae: FindAe,
    plugged: FindPlugged,
) {
    let index = Arc::new(PresetIndex::with_plugged(directory, find_ae, plugged));
    app.registry::<dyn bae_gpu::WarmUp>()
        .register_arc(
            bae_app::Owner::module("bae-ui-motion"),
            "bae.motion/preset-index",
            Arc::new(FirstListing(index.clone())),
        )
        .expect("unique preset warm-up");
    app.insert_resource(index);
}

/// Lists the presets again: plug-ins that have some came or went.
pub fn presets_changed(
    resources: &bae_app::Resources,
) -> impl Fn() + Send + Sync + 'static + use<> {
    let index = resources.get::<Arc<PresetIndex>>().cloned();
    move || {
        if let Some(index) = &index {
            index.refresh(true);
        }
    }
}

/// Animation ▸ Save Animation Preset...: a file for what is selected.
pub(crate) fn save(cx: &PanelContext<'_>, session: &SharedSession) {
    let dropped = session.lock().preset_to_save.take();
    match dropped.or_else(|| save::to_save(cx.stage, session)) {
        Some(what) => save::save(cx, &what),
        None => why::say(cx, crate::actions::ids::SAVE_PRESET, why::NO_PROPERTIES),
    }
}

/// Browse Presets…: AE opens the presets in Bridge to browse and apply them;
/// here the Effects & Presets panel opens on * Animation Presets.
pub(crate) fn browse(cx: &mut PanelContext<'_>, session: &SharedSession) {
    session.lock().browse_presets = true;
    cx.open_panel("effects");
}

/// Reads a preset file (BAE's, or AE's `.ffx`).
pub(crate) fn read(path: &Path) -> Option<PresetContent> {
    let bytes = std::fs::read(path).ok()?;
    bae_motion::preset::read_preset(&bytes, &|m| crate::effects::definition(m)).ok()
}

/// Where an applied preset came from: its file, or BAE's built-in preset of
/// that name. Animation ▸ Recent Animation Presets applies it again (a file is
/// read again, as AE does).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetSource {
    File(PathBuf),
    Builtin(String),
}

impl PresetSource {
    /// Its menu name: the file's name without the extension (AE), a built-in
    /// preset's name in the UI language.
    pub fn name(&self) -> String {
        match self {
            Self::File(path) => path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            Self::Builtin(name) => tr(name).to_owned(),
        }
    }

    /// What applying it adds: nothing, and a note, for a file that is no
    /// preset.
    pub(crate) fn parts(&self) -> Parts {
        let parts = match self {
            Self::File(path) => read(path).map(Parts::from),
            Self::Builtin(name) => builtins::LIBRARY
                .iter()
                .find(|r| r.name == name)
                .map(|r| vec![r.build()].into()),
        };
        parts.unwrap_or_else(|| Parts {
            notes: Arc::new([tr("The file is not an animation preset.").to_owned()]),
            ..Parts::default()
        })
    }
}

/// How many presets Animation ▸ Recent Animation Presets lists (AE 26.2:
/// "Number of Favorite Menu Entries" = 20).
const RECENT_KEPT: usize = 20;

/// The presets applied last, newest first, kept across sessions as AE keeps
/// them in its preferences.
pub struct RecentPresets {
    file: PathBuf,
    list: Mutex<Vec<PresetSource>>,
    generation: AtomicU64,
}

impl RecentPresets {
    fn note(&self, source: &PresetSource) {
        let mut list = self.list.lock().unwrap();
        list.retain(|s| s != source);
        list.insert(0, source.clone());
        list.truncate(RECENT_KEPT);
        let written = self
            .file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&self.file, serde_json::to_vec(&*list)?));
        if let Err(error) = written {
            tracing::debug!("recent presets: {error}");
        }
        self.generation.fetch_add(1, Ordering::Relaxed);
    }

    fn get(&self, index: usize) -> Option<PresetSource> {
        self.list.lock().unwrap().get(index).cloned()
    }

    /// Bumped by every change (the menu bar refreshes the submenu then).
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    /// The submenu's items, newest first.
    pub fn names(&self) -> Vec<String> {
        self.list
            .lock()
            .unwrap()
            .iter()
            .map(PresetSource::name)
            .collect()
    }
}

impl RecentPresets {
    /// The list saved in `file` (leaving out files that are gone).
    pub(crate) fn load(file: PathBuf) -> Self {
        let list: Vec<PresetSource> = std::fs::read(&file)
            .ok()
            .and_then(|data| bae_model::read_json(&data).ok())
            .unwrap_or_default();
        let list = list
            .into_iter()
            .filter(|s| !matches!(s, PresetSource::File(path) if !path.exists()))
            .collect();
        Self {
            file,
            list: Mutex::new(list),
            generation: AtomicU64::new(0),
        }
    }
}

/// Loads the recent presets saved in `file` (shell start-up).
pub fn register_recent_presets(app: &mut bae_app::App, file: PathBuf) {
    app.insert_resource(Arc::new(RecentPresets::load(file)));
}

/// Animation ▸ Recent Animation Presets' item `index` (0, the newest, is
/// Cmd+Opt+Shift+F: Apply Recently Used Animation Preset) on `layers`.
pub(crate) fn apply_recent(cx: &mut PanelContext<'_>, layers: &[PrimPath], index: usize) {
    let Some(source) = cx
        .resources
        .get::<Arc<RecentPresets>>()
        .and_then(|r| r.get(index))
    else {
        return;
    };
    apply_to_selection(cx, layers, &source, &source.parts());
}

/// Applies the preset at `path` to the selected layers.
pub(crate) fn apply_file(cx: &mut PanelContext<'_>, session: &SharedSession, path: &Path) {
    let layers = session.lock().selected_layers.clone();
    let source = PresetSource::File(path.to_owned());
    apply_to_selection(cx, &layers, &source, &source.parts());
}

/// Applies a preset to the selected layers (AE: those that can take it), or to
/// a new layer when none is.
pub(crate) fn apply_to_selection(
    cx: &mut PanelContext<'_>,
    selected: &[PrimPath],
    source: &PresetSource,
    parts: &Parts,
) {
    if selected.is_empty() {
        return apply_to_new_layer(cx, source, parts, false);
    }
    let layers = put_on_selection(cx, selected, source, parts);
    if let Some(layer) = layers.first() {
        crate::effects::open_controls(cx, layer);
    }
}

/// [`apply_to_selection`] for layers there are, with the panels as they are; which it went on.
pub(crate) fn put_on_selection(
    cx: &mut PanelContext<'_>,
    selected: &[PrimPath],
    source: &PresetSource,
    parts: &Parts,
) -> Vec<PrimPath> {
    // Lights and cameras take no effects, but settings of their own.
    if !parts.only_effects() {
        return put_on_layers(cx, selected, source, parts);
    }
    let mut effects = parts.content.effects.iter();
    let audio = !parts.content.effects.is_empty()
        && effects.all(|e| crate::effects::is_audio(cx, &e.match_name));
    let (layers, refused) = crate::effects::applicable(cx, selected, audio);
    if layers.is_empty() && refused {
        crate::effects::refuse_lights_and_cameras(cx);
        return Vec::new();
    }
    put_on_layers(cx, &layers, source, parts)
}

/// The alert listing what an AE preset brings that BAE cannot apply yet.
const SKIPPED: &str = "BAE cannot apply these parts of the preset yet, so they were left out:";
/// The alert listing what an AE preset sets that BAE keeps but does not use.
const UNUSED: &str = "BAE keeps these settings of the preset but does not use them yet:";

/// The alert for a preset of BAE before 0.2.7 with expression controls.
const WITHOUT_NAMES: &str = "An earlier version of BAE saved this preset, without the names and the expressions of its effects.";

/// Puts it on exactly `layers`; the same, when there is something to put on them.
pub(crate) fn put_on_layers(
    cx: &mut PanelContext<'_>,
    layers: &[PrimPath],
    source: &PresetSource,
    parts: &Parts,
) -> Vec<PrimPath> {
    if layers.is_empty() {
        return Vec::new();
    }
    parts.alert(cx);
    if parts.content.is_empty() {
        return Vec::new();
    }
    if let Some(recent) = cx.resources.get::<Arc<RecentPresets>>() {
        recent.note(source);
    }
    // AE selects the layers it goes on (a drop's target too) and the effects it
    // brings: applied again, it takes their place.
    let params = {
        let session = crate::common::session(cx.resources);
        let mut s = session.lock();
        s.selected_layers = layers.to_vec();
        let mut params = parts.params(layers, s.active_time());
        params["selected"] = json!(s.selected_effects);
        let before = |l| bae_motion::effect::effects_of(cx.stage, l);
        if !parts.content.effects.is_empty() {
            s.expect(crate::session::Pending::NewEffects {
                layers: layers.to_vec(),
                before: layers.iter().flat_map(before).collect(),
            });
        }
        params
    };
    cx.invoke_with("effect.apply_preset", params);
    layers.to_vec()
}

/// Gives `effect` the values, keys and expressions of a preset for effects of
/// its kind (the menu above it in Effect Controls).
pub(crate) fn apply_onto(cx: &mut PanelContext<'_>, effect: &PrimPath, source: &PresetSource) {
    let parts = source.parts();
    parts.alert(cx);
    if parts.content.is_empty() {
        return;
    }
    let time = crate::common::session(cx.resources).lock().active_time();
    let mut params = parts.params(&[], time);
    params["onto"] = json!(effect);
    cx.invoke_with("effect.apply_preset", params);
}

/// A preset double-clicked with no layer selected (AE): a new layer in the
/// active comp (text for a preset with text properties, else a comp-size
/// solid), named after the preset, takes it in the same undo step and
/// becomes the selected layer.
/// (`adjustment`: an adjustment layer, whatever the preset has.)
pub(crate) fn apply_to_new_layer(
    cx: &mut PanelContext<'_>,
    source: &PresetSource,
    parts: &Parts,
    adjustment: bool,
) {
    let session = crate::common::session(cx.resources);
    if crate::common::active_comp(cx.stage, &session).is_none() {
        return;
    }
    parts.alert(cx);
    if parts.content.is_empty() {
        return;
    }
    let time = session.lock().active_time();
    let new_layer = new_layer(cx, &source.name(), adjustment);
    if let Some(recent) = cx.resources.get::<Arc<RecentPresets>>() {
        recent.note(source);
    }
    let mut params = parts.params(&[], time);
    params["new_layer"] = json!(new_layer);
    cx.invoke_with("effect.apply_preset", params);
    cx.invoke_with(
        bae_ui::action::ids::OPEN_PANEL,
        json!({"id": "effect_controls"}),
    );
}

/// The new layer of the active composition that takes what is called `name` (`new_layer` of
/// `effect.apply` and `effect.apply_preset`), selected when it is there: at the top, an
/// adjustment layer right above the selected ones (AE 26.2). `None`: no composition is open.
pub(crate) fn new_layer(
    cx: &PanelContext<'_>,
    name: &str,
    adjustment: bool,
) -> Option<serde_json::Value> {
    let session = crate::common::session(cx.resources);
    let comp = crate::common::active_comp(cx.stage, &session)?.path;
    let before = query::comp_layers(cx.stage, &comp);
    let selected = crate::effects::selected_layers(cx);
    let index = before.iter().position(|l| selected.contains(l));
    session.lock().expect(crate::session::Pending::NewLayers {
        comp: comp.clone(),
        before,
    });
    Some(match adjustment {
        true => json!({
            "comp": comp,
            "name": tr("{name} Adjustment").replace("{name}", name),
            "adjustment": true,
            "index": index,
        }),
        false => json!({"comp": comp, "name": name}),
    })
}

/// Animation ▸ Apply Animation Preset...: the open panel, then the preset.
pub(crate) fn apply(cx: &mut PanelContext<'_>, session: &SharedSession) {
    let request = OpenRequest {
        title: tr("Apply Animation Preset").to_owned(),
        filters: vec![(
            tr("Animation Preset").to_owned(),
            vec![EXTENSION.to_owned(), AE_EXTENSION.to_owned()],
        )],
        multiple: false,
        folders: false,
    };
    if let Some(path) = SharedFilePicker::open(cx.resources, &request).first() {
        apply_file(cx, session, path);
    }
}

/// Registers the Chinese strings (`MotionUiModule::build`).
pub(crate) fn register(_app: &mut bae_app::AppBuilder) {
    bae_ui::i18n::register(ZH);
    bae_ui::i18n::register(save::ZH);
    bae_ui::i18n::register(builtins::ZH);
}

/// Chinese for presets (AE 26).
pub(crate) const ZH: &[(&str, &str)] = &[
    ("Save Animation Preset As:", "动画预设另存为:"),
    ("Animation Preset", "动画预设"),
    ("Save Animation Preset", "保存动画预设"),
    ("Apply Animation Preset", "应用动画预设"),
    ("The preset could not be saved.", "无法保存预设。"),
    (
        "The file is not an animation preset.",
        "该文件不是动画预设。",
    ),
    ("* Animation Presets", "* 动画预设"),
    (SKIPPED, "此预设中有以下部分 BAE 还不能应用，已略过："),
    (UNUSED, "此预设中的以下设置 BAE 已保留，但暂时还不会用到："),
    (
        WITHOUT_NAMES,
        "这份预设是旧版 BAE 存的，效果的名字和表达式没有存进去。",
    ),
    (
        "Save Selection as Animation Preset",
        "将所选效果另存为动画预设",
    ),
    ("Show Effects", "显示效果"),
    ("Show Animation Presets", "显示动画预设"),
    ("Refresh List", "刷新列表"),
    ("{name} Adjustment", "{name} 调整"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// A preset OneDrive has not fetched is listed without being read (which
    /// would fetch it), and read once it is here.
    #[cfg(windows)]
    #[test]
    fn a_file_only_in_the_cloud_is_listed_and_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Blur.ffx");
        let sample = "/../bae-interop-ae/tests/ffx/paint.ffx";
        std::fs::copy(format!("{}{sample}", env!("CARGO_MANIFEST_DIR")), &path).unwrap();
        let index = PresetIndex::new(dir.path().to_owned(), Box::new(Vec::new));
        let effect = |offline: &str| {
            let mut attrib = std::process::Command::new("attrib");
            assert!(attrib.arg(offline).arg(&path).status().unwrap().success());
            index.scan();
            index.entries()[0].effect.clone()
        };
        assert_eq!(effect("-O").as_deref(), Some("ADBE Paint"));
        assert_eq!(effect("+O"), None);
        assert_eq!(effect("-O").as_deref(), Some("ADBE Paint"));
    }

    #[test]
    fn presets_round_trip_through_files() {
        let preset: Preset = PresetContent {
            effects: vec![PresetEffect {
                match_name: "ADBE Gaussian Blur 2".into(),
                values: [("param:1".to_owned(), bae_model::Value::Float(25.0))]
                    .into_iter()
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }
        .into();
        let dir = std::env::temp_dir().join(format!("bae-presets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("Blur.{EXTENSION}"));
        std::fs::write(&path, serde_json::to_string(&preset).unwrap()).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let listed = list(&dir);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].1, "Blur");
        let back = read(&path).unwrap();
        assert_eq!(back.effects[0].match_name, "ADBE Gaussian Blur 2");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod recent_tests {
    use super::*;

    /// AE 26.2: newest first, a preset applied again moves to the top, 20 kept.
    #[test]
    fn recent_presets_are_newest_first_once_each_twenty_at_most() {
        let dir = tempfile::tempdir().unwrap();
        let recent = RecentPresets::load(dir.path().join("recent.json"));
        let builtin = |n: usize| PresetSource::Builtin(format!("Preset {n}"));
        for n in 0..25 {
            recent.note(&builtin(n));
        }
        recent.note(&builtin(10));
        let names = recent.names();
        assert_eq!(names.len(), RECENT_KEPT);
        assert_eq!(names[..3], ["Preset 10", "Preset 24", "Preset 23"]);
        assert_eq!(names.iter().filter(|n| *n == "Preset 10").count(), 1);
    }
}
