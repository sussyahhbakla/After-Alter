//! # bae-aex — After Effects effect plug-ins in BAE
//!
//! The effects installed for AE (`.plugin` / `.bundle` on macOS, `.aex` on
//! Windows, and on Linux in Wine) are found in AE's plug-in folders, described once by
//! `bae-aex-runner` (their parameters), and registered in BAE's effect
//! registries like BAE's own effects: they appear in Effects & Presets and
//! the Effects menu, their parameters in Effect Controls. Each frame renders
//! in the runner process (docs/spec/aex-compat.md).

pub mod catalog;
pub mod effect;
pub mod gpu_frame;
mod input_reuse;
pub mod learned;
mod several;
mod sound;
pub mod stay;
mod tree;

pub use bae_aex_host::windows;

use std::path::PathBuf;
use std::sync::Arc;

/// Environment variable naming the runner executable (development, tests).
pub const RUNNER_ENV: &str = "BAE_AEX_RUNNER";
/// Environment variable with more folders to find AE plug-ins in (a path
/// list, searched after all others).
pub const PLUGIN_PATH_ENV: &str = "BAE_AEX_PLUGIN_PATH";
/// Set to 1: only in those (tests on a computer with many plug-ins).
pub const ONLY_PLUGIN_PATH_ENV: &str = "BAE_AEX_ONLY_PLUGIN_PATH";

/// The folders the user added in the preferences.
static ADDED: parking_lot::Mutex<Vec<PathBuf>> = parking_lot::Mutex::new(Vec::new());

/// Folders of the user's to look for plug-ins, scripts and presets in, from now on
/// ([`Again::search`] looks). Each is a folder of such, or an After Effects' own.
pub fn set_added_folders(folders: Vec<PathBuf>) {
    *ADDED.lock() = folders;
}

pub fn added_folders() -> Vec<PathBuf> {
    ADDED.lock().clone()
}

/// Whose a folder of plug-ins or scripts is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// BAE's own: beside the program, the user's, everybody's.
    Bae,
    /// After Effects': what is there is used where it is.
    AfterEffects,
    /// One the user added in the preferences.
    Added,
    /// Named in [`PLUGIN_PATH_ENV`].
    Environment,
}

/// How long the folders the user added may take to say that they are there. (A disk of a server
/// that sleeps takes some seconds; one that is away half a minute, each time it is asked.)
const ANSWERS: std::time::Duration = std::time::Duration::from_secs(10);

/// What of each folder in `added` to look in: `inside` it, where it is an After Effects' own,
/// else the folder itself. One that does not answer is left out this time.
fn inside(added: &[PathBuf], inside: &'static str) -> Vec<(Whose, PathBuf)> {
    let look = |folder: &PathBuf| {
        let folder = folder.clone();
        move || {
            let ae = bae_aex_host::scan::ae_in_folder(&folder);
            ae.map_or(folder, |ae| ae.join(inside))
        }
    };
    let answers = in_time(added.iter().map(look), ANSWERS);
    let folders = answers
        .into_iter()
        .zip(added)
        .filter_map(|(answer, folder)| {
            if answer.is_none() {
                tracing::warn!("{} does not answer: passed over", folder.display());
            }
            Some((Whose::Added, answer?))
        });
    folders.collect()
}

/// What each of `questions` says, asked at the same time; `None` where it takes longer than
/// `time`.
fn in_time<T: Send + 'static>(
    questions: impl Iterator<Item = impl FnOnce() -> T + Send + 'static>,
    time: std::time::Duration,
) -> Vec<Option<T>> {
    let asked = questions.map(|question| {
        let (tell, told) = std::sync::mpsc::channel();
        let thread = std::thread::Builder::new().name("bae-added-folder".into());
        let asked = thread.spawn(move || drop(tell.send(question())));
        asked.ok().map(|_| told)
    });
    let asked: Vec<_> = asked.collect();
    let end = std::time::Instant::now() + time;
    let left = || end.saturating_duration_since(std::time::Instant::now());
    let answer = |told: Option<std::sync::mpsc::Receiver<T>>| told?.recv_timeout(left()).ok();
    asked.into_iter().map(answer).collect()
}

/// How many plug-in files are in `folder`.
pub fn count_plugins(folder: &std::path::Path) -> usize {
    bae_aex_host::scan::count(folder)
}

/// The folders AE plug-ins are found in: BAE's own (which it shares with BAE's plug-ins, each
/// passing over the other's), AE's, those `added` in the preferences, then
/// [`PLUGIN_PATH_ENV`]. An effect found twice in the same version is that of the earlier
/// folder.
pub fn plugin_folders(dirs: &bae_platform::AppDirs, added: &[PathBuf]) -> Vec<(Whose, PathBuf)> {
    let mut folders = Vec::new();
    if std::env::var_os(ONLY_PLUGIN_PATH_ENV).is_none_or(|v| v != "1") {
        let own = dirs.own_folders(bae_platform::OwnFolder::PlugIns);
        let ae = bae_aex_host::scan::ae_folders();
        folders.extend(own.into_iter().map(|f| (Whose::Bae, f)));
        folders.extend(ae.into_iter().map(|f| (Whose::AfterEffects, f)));
        folders.extend(inside(added, "Plug-ins"));
    }
    if let Some(extra) = std::env::var_os(PLUGIN_PATH_ENV) {
        let extra = std::env::split_paths(&extra).filter(|p| !p.as_os_str().is_empty());
        folders.extend(extra.map(|f| (Whose::Environment, f)));
    }
    folders
}

/// The folders scripts are found in, the first first: BAE's own, After Effects', those
/// `added` in the preferences.
pub fn script_folders(dirs: &bae_platform::AppDirs, added: &[PathBuf]) -> Vec<(Whose, PathBuf)> {
    let own = dirs.own_folders(bae_platform::OwnFolder::Scripts);
    let ae = bae_aex_host::scan::ae_script_folders();
    let own = own.into_iter().map(|f| (Whose::Bae, f));
    let ae = ae.into_iter().map(|f| (Whose::AfterEffects, f));
    own.chain(ae).chain(inside(added, "Scripts")).collect()
}

/// The paths of [`plugin_folders`] with the folders added as they are now.
fn searched(dirs: &bae_platform::AppDirs) -> Vec<PathBuf> {
    let folders = plugin_folders(dirs, &added_folders());
    folders.into_iter().map(|(_, folder)| folder).collect()
}

pub use bae_aex_host::scan::PresetFolder;

/// The folders with animation presets of After Effects (`.ffx`): those of every
/// After Effects of this machine, the newest first, then the folders `added` in
/// the preferences.
pub fn preset_folders(added: &[PathBuf]) -> Vec<(Whose, PresetFolder)> {
    let ae = bae_aex_host::scan::ae_preset_folders().into_iter();
    let added = inside(added, "Presets")
        .into_iter()
        .filter_map(|(whose, path)| {
            // (`…/After Effects/Support Files/Presets`: named after what was added.)
            let named = path.ancestors().find(|p| added.iter().any(|a| a == p))?;
            let app = named.file_name()?.to_string_lossy().into_owned();
            Some((
                whose,
                PresetFolder {
                    app,
                    path,
                    own: false,
                },
            ))
        });
    ae.map(|f| (Whose::AfterEffects, f)).chain(added).collect()
}

/// Register a reader, without scanning installations during startup.
pub fn register_camera_luts() {
    bae_effects::LumetriLut::register_camera_luts(|name| {
        let file = format!("{name}.cube");
        bae_aex_host::scan::camera_lut_folders(added_folders()).find_map(|dir| {
            let path = dir.join(&file);
            bae_color::lutfile::embed(&path).ok()
        })
    });
}

/// How many plug-ins are in the folders of the After Effects on this computer.
pub fn ae_plugin_count() -> usize {
    let folders = bae_aex_host::scan::ae_folders();
    folders.iter().map(|f| count_plugins(f)).sum()
}

/// Where the After Effects on this computer have their scripts, and the user's.
pub fn ae_script_folders() -> Vec<PathBuf> {
    bae_aex_host::scan::ae_script_folders()
}

/// Whether an After Effects is open. Asks for every program that runs: not on the UI thread.
pub fn ae_is_open() -> bool {
    bae_aex_host::scan::ae_is_open()
}

/// The `bae-aex-runner` executable: [`RUNNER_ENV`], or the one next to BAE.
pub fn runner_exe() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os(RUNNER_ENV) {
        return Some(path.into());
    }
    let path = std::env::current_exe().ok()?.parent()?.join(RUNNER);
    path.is_file().then_some(path)
}

/// What the runner's file is called: on Linux it is Windows' and runs in Wine.
const RUNNER: &str = match cfg!(any(windows, target_os = "linux")) {
    true => "bae-aex-runner.exe",
    false => "bae-aex-runner",
};

/// The plug-ins that were found and are not used, with the search `again` that found them;
/// without, that none can be where the program that runs them is gone. Reads the folders with
/// those `added`.
pub fn unused(
    again: Option<&Again>,
    dirs: &bae_platform::AppDirs,
    added: &[PathBuf],
) -> Vec<catalog::Unused> {
    match again {
        Some(again) => again.known.unused(),
        None if runner_exe().is_none() => no_runner(dirs, added),
        None => Vec::new(),
    }
}

/// What is said where the program that runs plug-ins is not next to BAE.
#[cfg(not(target_os = "linux"))]
fn no_runner(_: &bae_platform::AppDirs, _: &[PathBuf]) -> Vec<catalog::Unused> {
    let path = std::env::current_exe().map(|bae| bae.with_file_name(RUNNER));
    vec![catalog::Unused {
        path: path.unwrap_or_else(|_| RUNNER.into()),
        why: format!("{}: it is not there", bae_aex_host::ipc::NO_RUNNER),
        effects: Vec::new(),
    }]
}

/// Who builds BAE for Linux by hand may have none: it takes a compiler for Windows. That is said
/// of each plug-in that is in the folders, and to nobody who has none.
#[cfg(target_os = "linux")]
fn no_runner(dirs: &bae_platform::AppDirs, added: &[PathBuf]) -> Vec<catalog::Unused> {
    let folders = plugin_folders(dirs, added).into_iter();
    let folders: Vec<_> = folders.map(|(_, folder)| folder).collect();
    let found = bae_aex_host::scan::of_others(&folders).into_iter();
    let unused = found.map(|path| catalog::Unused {
        why: format!("{}: {}", path.display(), catalog::RUNNER_GONE),
        path,
        effects: Vec::new(),
    });
    unused.collect()
}

/// Says of the plug-ins in the folders that they do not run. (On a thread of its own: a folder may
/// be on a server that is away.)
#[cfg(target_os = "linux")]
fn say_none_runs(dirs: bae_platform::AppDirs, notices: bae_plugin::Notices) {
    let look = move || {
        let found = no_runner(&dirs, &added_folders());
        for unused in new_ones(found, &dirs.state_file("aex-not-run.json")) {
            notices.post(unused.notice());
            bae_gpu::warm_up::request_redraw();
        }
    };
    let thread = std::thread::Builder::new().name("bae-aex-scan".into());
    if let Err(e) = thread.spawn(look) {
        tracing::warn!("nobody looks for AE plug-ins: {e}");
    }
}

/// Those of `found` that nobody was told of yet. Each is said when it is new, not at every
/// start; the file `told` keeps which are not.
#[cfg(target_os = "linux")]
fn new_ones(mut found: Vec<catalog::Unused>, told: &std::path::Path) -> Vec<catalog::Unused> {
    let known = std::fs::read(told).unwrap_or_default();
    let known: Vec<PathBuf> = serde_json::from_slice(&known).unwrap_or_default();
    let all = found.iter().map(|unused| unused.path.clone()).collect();
    let all = ToldOf {
        file: told.to_owned(),
        plug_ins: all,
    };
    found.retain(|unused| !known.contains(&unused.path));
    if !found.is_empty() {
        *UNTOLD.lock() = Some(all);
    } else if all.plug_ins != known {
        all.keep();
    }
    found
}

/// The plug-ins the user knows of, and the file that keeps them.
#[cfg(target_os = "linux")]
struct ToldOf {
    file: PathBuf,
    plug_ins: Vec<PathBuf>,
}

#[cfg(target_os = "linux")]
impl ToldOf {
    fn keep(&self) {
        let (file, folder) = (&self.file, self.file.parent());
        let kept = serde_json::to_vec_pretty(&self.plug_ins).map_err(std::io::Error::from);
        if let Err(e) = kept.and_then(|all| {
            std::fs::create_dir_all(folder.unwrap_or(file))?;
            std::fs::write(file, all)
        }) {
            tracing::warn!("cannot keep {}: {e}", file.display());
        }
    }
}

/// What to keep once the user has seen that some do not run.
#[cfg(target_os = "linux")]
static UNTOLD: parking_lot::Mutex<Option<ToldOf>> = parking_lot::Mutex::new(None);

/// The line that says it is on the screen now. (It waits while Home covers it, and BAE may be
/// closed before anybody saw it.)
#[cfg(target_os = "linux")]
pub fn is_told() {
    if let Some(all) = UNTOLD.lock().take() {
        let thread = std::thread::Builder::new().name("bae-aex-told".into());
        if let Err(e) = thread.spawn(move || all.keep()) {
            tracing::warn!("nobody keeps which plug-ins do not run: {e}");
        }
    }
}

/// Looks for plug-ins again while the app runs (Preferences).
#[derive(Clone)]
pub struct Again {
    /// BAE's own plug-ins.
    packages: bae_plugin::PluginRuntime,
    registries: bae_plugin::AppEffectRegistries,
    notices: bae_plugin::Notices,
    runner: PathBuf,
    dirs: bae_platform::AppDirs,
    known: catalog::Known,
    /// The list of all effects.
    installed: Option<bae_app::InstalledEffects>,
    /// One search at a time; the first one is that of the start.
    turn: Arc<parking_lot::Mutex<()>>,
}

impl Again {
    /// Both the initial registration and searches from Preferences hold
    /// this lock. The panel must never wait for the scanner.
    pub fn scanning(&self) -> bool {
        self.turn.is_locked()
    }

    /// Says once more that the plug-in with the effect `match_name` could not be loaded, and why;
    /// whether that is known.
    pub fn say_why(&self, match_name: &str) -> bool {
        let unused = self.known.unused();
        let of_it = |u: &&catalog::Unused| u.effects.iter().any(|name| name == match_name);
        let Some(unused) = unused.iter().find(of_it) else {
            return false;
        };
        self.notices.post(unused.notice());
        true
    }

    fn while_scanning<T>(&self, scan: impl FnOnce() -> T) -> T {
        let turn = self.turn.lock();
        bae_gpu::warm_up::request_redraw();
        let result = scan();
        drop(turn);
        bae_gpu::warm_up::request_redraw();
        result
    }

    /// Registers what is new or another version and takes away what is gone; the rest is left as
    /// it is, the open project goes on with it. Reads new plug-ins: off the UI thread.
    pub fn search(&self) -> catalog::Changes {
        self.while_scanning(|| self.search_again())
    }

    fn search_again(&self) -> catalog::Changes {
        let (found, gone) = (self.packages).search_again(&bae_plugin::plugin_dirs(&self.dirs));
        let cache = catalog::CacheFile::new(self.dirs.cache.join("aex-plugins.json"));
        let folders = searched(&self.dirs);
        let changes = catalog::search_again(
            &self.registries,
            &self.notices,
            &self.runner,
            &cache,
            &folders,
            &self.known,
            self.installed.as_ref(),
        );
        catalog::Changes {
            found: found + changes.found,
            gone: gone + changes.gone,
        }
    }
}

/// When the installed AE plug-ins are read that are not known from an earlier start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// In the background, for the window: startup does not wait for them.
    InBackground,
    /// Before [`load_installed`] returns, for who wants to know of all. (Those that did not
    /// answer the last time go on after that.)
    First,
    /// Only when somebody asks for one ([`bae_app::PendingRegistrations::resolve`]): for a
    /// command that knows which ones it needs.
    AsAsked,
}

/// Registers the installed AE effects, reading the plug-ins as `reading` says. Needs the
/// plugin runtime and the app's folders in the resources.
pub fn load_installed(app: &mut bae_app::App, reading: Reading) {
    // The frame passes compile at startup, not on the first plug-in frame.
    let owner = bae_app::Owner::plugin(catalog::OWNER);
    let _ = app.registry::<dyn bae_gpu::warm_up::WarmUp>().register_arc(
        owner,
        "aex.frame",
        Arc::new(FrameWarmUp),
    );
    let (Some(runtime), Some(dirs)) = (
        app.resource::<bae_plugin::PluginRuntime>(),
        app.resource::<bae_platform::AppDirs>(),
    ) else {
        return;
    };
    let registries = runtime.registries().clone();
    effect::scene::knows(&registries);
    effect::hear();
    let notices = runtime.with_host(|h| h.notices().clone());
    let Some(runner) = runner_exe() else {
        #[cfg(target_os = "linux")]
        if reading == Reading::InBackground {
            say_none_runs(dirs.clone(), notices);
        }
        // (An antivirus program may have taken it away.)
        #[cfg(not(target_os = "linux"))]
        for unused in no_runner(dirs, &[]) {
            notices.post(unused.notice());
        }
        return;
    };
    bae_aex_host::ipc::keep_preferences_in(&dirs.data.join("AE plug-ins/preferences.json"));
    #[cfg(target_os = "linux")]
    bae_aex_host::wine::keep_in(&dirs.data);
    let to = notices.clone();
    bae_aex_host::ipc::on_message(move |plugin, message| {
        let name = plugin.file_stem().unwrap_or_default().to_string_lossy();
        to.post(bae_plugin::Notice {
            kind: bae_plugin::NoticeKind::Says,
            plugin: name.into_owned(),
            detail: message.to_owned(),
        });
    });
    let cache = Arc::new(catalog::CacheFile::new(dirs.cache.join("aex-plugins.json")));
    let stays = dirs.cache.join("aex-stays.json");
    let dirs = dirs.clone();
    let again = Again {
        packages: runtime.clone(),
        registries: registries.clone(),
        notices: notices.clone(),
        runner: runner.clone(),
        dirs: dirs.clone(),
        known: catalog::Known::default(),
        installed: app.resource::<bae_app::InstalledEffects>().cloned(),
        turn: Arc::default(),
    };
    let installed = again.installed.clone();
    app.insert_resource(again.clone());
    app.insert_resource(catalog::SaveOnExit(cache.clone()));
    let in_window = reading == Reading::InBackground;
    let (pending, mut registering) = bae_app::PendingRegistrations::start();
    if reading == Reading::AsAsked {
        registering = registering.as_asked();
    }
    let register = move || {
        #[cfg(target_os = "linux")]
        if in_window {
            make_own_folder(&dirs);
        }
        let done = again.while_scanning(|| {
            let folders = searched(&dirs);
            catalog::register_first(
                &registries,
                &notices,
                &runner,
                &cache,
                &folders,
                registering,
                in_window,
                &again.known,
            )
        });
        for p in &done.problems {
            tracing::info!("AE plug-in not loaded: {p}");
        }
        tracing::info!("AE plug-ins: {} effects", done.effects);
        if !done.from_ae.is_empty() {
            tracing::info!(
                "effects that come with AE and BAE does not have yet, run from AE's plug-in: {}",
                done.from_ae.join(", ")
            );
        }
        if in_window {
            stay::start(done.general, &runner, &stays, &notices);
        }
    };
    if in_window {
        bae_aex_host::windows::watch(bae_gpu::warm_up::request_redraw);
    }
    pending.publish();
    if let Some(installed) = installed {
        installed.read_by(pending.clone());
    }
    app.insert_resource(pending.clone());
    if let Err(e) = std::thread::Builder::new()
        .name("bae-aex-scan".into())
        .spawn(register)
    {
        tracing::warn!("AE plug-ins are not loaded: {e}");
    }
    if reading == Reading::First {
        pending.settled();
    }
}

/// There is a folder to drop plug-ins into: on Linux nothing else makes one, no After Effects
/// and no installer.
#[cfg(target_os = "linux")]
fn make_own_folder(dirs: &bae_platform::AppDirs) {
    if let Err(e) = std::fs::create_dir_all(&dirs.user_plugins) {
        tracing::warn!("{}: {e}", dirs.user_plugins.display());
    }
}

/// Compiles the GPU passes that carry plug-in frames.
struct FrameWarmUp;

impl bae_gpu::warm_up::WarmUp for FrameWarmUp {
    fn name(&self) -> &str {
        "AE plug-in frames"
    }

    fn run(&self, gpu: &Arc<bae_gpu::GpuContext>) -> Result<(), String> {
        gpu_frame::FramePasses::get(gpu).warm_up(gpu);
        gpu_frame::direct_frames(gpu);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Without the program that runs them: who has no plug-ins hears nothing of it.
    #[cfg(target_os = "linux")]
    #[test]
    fn plug_ins_are_spoken_of_where_there_are_some() {
        let root = tempfile::tempdir().unwrap();
        let dirs = bae_platform::AppDirs::under_root(root.path().join("bae"));
        let added = root.path().join("added");
        std::fs::create_dir_all(&added).unwrap();
        let unused = || no_runner(&dirs, std::slice::from_ref(&added));
        assert_eq!(unused(), []);

        for folder in [&dirs.user_plugins, &added] {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join("Glow.aex"), "").unwrap();
        }
        let unused = unused();
        assert_eq!(unused.len(), 2, "{unused:?}");
        for (unused, folder) in unused.iter().zip([&dirs.user_plugins, &added]) {
            assert_eq!(unused.path, folder.join("Glow.aex"));
            let notice = unused.notice();
            assert_eq!(notice.plugin, "Glow.aex");
            let why = catalog::NotLoaded::of(&notice.detail);
            assert_eq!(why, Some(catalog::NotLoaded::RunnerGone));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_plug_in_that_does_not_run_is_said_when_it_is_new() {
        let root = tempfile::tempdir().unwrap();
        let told = root.path().join("state/aex-not-run.json");
        let new = |names: &[&str]| -> Vec<String> {
            let found = names.iter().map(|name| catalog::Unused {
                path: name.into(),
                why: String::new(),
                effects: Vec::new(),
            });
            let new = new_ones(found.collect(), &told).into_iter();
            new.map(|unused| unused.path.display().to_string())
                .collect()
        };
        let is_told = || UNTOLD.lock().take().unwrap().keep();
        assert_eq!(new(&["a", "b"]), ["a", "b"]);
        // BAE was closed while the line waited behind Home: nobody knows it yet.
        assert_eq!(new(&["a", "b"]), ["a", "b"]);
        is_told();
        assert!(new(&["a", "b"]).is_empty());
        assert_eq!(new(&["a", "b", "c"]), ["c"]);
        is_told();
        assert!(new(&["c"]).is_empty());
        // Taken away and put there again.
        assert_eq!(new(&["a", "c"]), ["a"]);
    }

    /// A folder on a server that is away holds the others up no longer than it may.
    #[test]
    fn a_folder_that_does_not_answer_is_passed_over() {
        let (answer, answered) = std::sync::mpsc::channel();
        let mut answered = Some(answered);
        let questions = (1..=3).map(|n| {
            let waits = answered.take_if(|_| n == 2);
            move || waits.map_or(n, |answer| answer.recv().unwrap_or(0))
        });
        let answers = in_time(questions, Duration::from_millis(300));
        assert_eq!(answers, [Some(1), None, Some(3)]);
        drop(answer);
    }

    /// The folder of Windows' After Effects, added in the preferences: what is in it is used.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_scripts_and_presets_of_a_windows_after_effects_are_found() {
        let root = tempfile::tempdir().unwrap();
        let ae = root.path().join("Adobe After Effects 2026");
        for file in ["AfterFX.exe", "Presets/a.ffx", "Scripts/b.jsx"] {
            let file = ae.join("Support Files").join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        }
        let added = [ae.clone()];
        let scripts = inside(&added, "Scripts");
        assert_eq!(scripts, [(Whose::Added, ae.join("Support Files/Scripts"))]);
        let presets = preset_folders(&added);
        let (whose, presets) = presets.last().unwrap();
        assert_eq!(*whose, Whose::Added);
        assert_eq!(presets.app, "Adobe After Effects 2026");
        assert_eq!(presets.path, ae.join("Support Files/Presets"));
    }
}
