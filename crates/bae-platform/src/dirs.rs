//! Per-user application directories and plugin search paths.
//!
//! | Purpose | macOS | Windows | Linux |
//! |---|---|---|---|
//! | config (settings) | `~/Library/Application Support/BAE` | `%APPDATA%\BAE` | `$XDG_CONFIG_HOME/bae` |
//! | data | `~/Library/Application Support/BAE` | `%LOCALAPPDATA%\BAE` | `$XDG_DATA_HOME/bae` |
//! | state (window layout, recent files) | `…/Application Support/BAE/State` | `%LOCALAPPDATA%\BAE\State` | `$XDG_STATE_HOME/bae` |
//! | cache | `~/Library/Caches/BAE` | `%LOCALAPPDATA%\BAE\Cache` | `$XDG_CACHE_HOME/bae` |
//! | logs | `~/Library/Logs/BAE` | `%LOCALAPPDATA%\BAE\Logs` | `$XDG_STATE_HOME/bae/logs` |
//! | crash reports | `<logs>/Crashes` | `<logs>\Crashes` | `<logs>/crashes` |
//! | user plugins | `<data>/Plug-ins` | `%LOCALAPPDATA%\BAE\Plug-ins` | `<data>/Plug-ins` |
//! | system plugins | `/Library/Application Support/BAE/Plug-ins` | `%CommonProgramFiles%\BAE\Plug-ins` | `/usr/lib/bae/Plug-ins` |
//! | bundled plugins | `BAE.app/Contents/PlugIns` | `<exe dir>\Plug-ins` | `<exe dir>/Plug-ins` |
//!
//! On Linux a folder `plugins` beside each of these three is read, too: it was called so at first.
//!
//! Setting `BAE_HOME=<dir>` puts everything under `<dir>` (portable installs, tests,
//! CI). Project-local plugins (`<project>/plugins`) are resolved by the plugin host.

use std::io;
use std::path::{Path, PathBuf};

/// The user's videos folder: the Videos known folder on Windows
/// (`FOLDERID_Videos`, wherever the user moved it), `~/Movies` on macOS,
/// `$XDG_VIDEOS_DIR` on Linux. `None` when the system has none.
pub fn videos_dir() -> Option<PathBuf> {
    user_dir(|dirs| dirs.video_dir(), "Videos")
}

/// A folder of the user's. Desktops of Linux list them, under names in the user's language, in
/// `user-dirs.dirs`; without that list the folder with the `usual` name, if there is one.
fn user_dir(
    listed: impl Fn(&directories::UserDirs) -> Option<&Path>,
    usual: &str,
) -> Option<PathBuf> {
    let dirs = directories::UserDirs::new()?;
    let listed = listed(&dirs).map(Path::to_path_buf);
    let usual = || Some(dirs.home_dir().join(usual)).filter(|dir| dir.is_dir());
    listed.or_else(|| cfg!(target_os = "linux").then(usual)?)
}

/// The user's folder that Windows or macOS calls `name` (`Videos`, `Movies`), whatever it is
/// called here.
pub fn user_folder(name: &str) -> Option<PathBuf> {
    match &*name.to_lowercase() {
        "desktop" => desktop_dir(),
        "documents" => documents_dir(),
        "downloads" => user_dir(|dirs| dirs.download_dir(), "Downloads"),
        "music" => user_dir(|dirs| dirs.audio_dir(), "Music"),
        "pictures" => user_dir(|dirs| dirs.picture_dir(), "Pictures"),
        "videos" | "movies" => videos_dir(),
        _ => None,
    }
}

/// The user's home folder.
pub fn home_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf())
}

/// The user's desktop folder (`~/Desktop`, the Desktop known folder on Windows).
pub fn desktop_dir() -> Option<PathBuf> {
    user_dir(|dirs| dirs.desktop_dir(), "Desktop")
}

/// The user's documents folder (`~/Documents`, the Documents known folder on Windows).
pub fn documents_dir() -> Option<PathBuf> {
    user_dir(|dirs| dirs.document_dir(), "Documents")
}

/// Where applications keep the user's settings: `~/Library/Application
/// Support` on macOS, `%APPDATA%` on Windows, `$XDG_CONFIG_HOME` on Linux.
pub fn user_config_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.config_dir().to_path_buf())
}

/// Where applications keep the user's data: `~/Library/Application Support`, `%APPDATA%`,
/// `$XDG_DATA_HOME` or `~/.local/share`.
pub fn user_data_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.data_dir().to_path_buf())
}

/// Environment variable that relocates every directory under one root.
pub const HOME_ENV: &str = "BAE_HOME";

/// Where a plugin directory comes from. Search order is
/// project → user → system → bundled (project directories are added by the host).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginScope {
    /// Installed for the current user.
    User,
    /// Installed for all users (requires administrator rights to write).
    System,
    /// Shipped inside the application bundle / install directory.
    Bundled,
}

/// A plugin search directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDir {
    /// Directory path (may not exist).
    pub path: PathBuf,
    /// Scope of plugins found there.
    pub scope: PluginScope,
}

/// A folder BAE has for what the user adds ([`AppDirs::own_folders`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnFolder {
    /// Plug-ins, those made for BAE and those made for After Effects.
    PlugIns,
    /// Scripts, with `ScriptUI Panels` in it.
    Scripts,
}

/// Errors resolving directories.
#[derive(Debug, thiserror::Error)]
pub enum DirsError {
    /// The user's home directory could not be determined.
    #[error("cannot determine the user's home directory; set {HOME_ENV} to choose a location")]
    NoHome,
}

/// Resolved application directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppDirs {
    /// Settings files (roaming on Windows).
    pub config: PathBuf,
    /// Persistent application data.
    pub data: PathBuf,
    /// Machine-local UI state (window geometry, recent files, lock files).
    pub state: PathBuf,
    /// Disposable caches (shader cache, thumbnails, proxies).
    pub cache: PathBuf,
    /// Session log files.
    pub logs: PathBuf,
    /// Crash reports written by the panic hook.
    pub crash_reports: PathBuf,
    /// Per-user plugin directory.
    pub user_plugins: PathBuf,
    /// System-wide plugin directory, if the platform has one.
    pub system_plugins: Option<PathBuf>,
    /// Plugins shipped with the application, if the executable location is known.
    pub bundled_plugins: Option<PathBuf>,
    /// `true` when relocated through [`HOME_ENV`] or [`AppDirs::under_root`].
    pub portable: bool,
}

impl AppDirs {
    /// Resolves the platform directories, honoring [`HOME_ENV`].
    pub fn resolve() -> Result<Self, DirsError> {
        if let Some(root) = std::env::var_os(HOME_ENV).filter(|v| !v.is_empty()) {
            return Ok(Self::under_root(PathBuf::from(root)));
        }
        let base = directories::BaseDirs::new().ok_or(DirsError::NoHome)?;
        Ok(Self::from_base(&base))
    }

    /// Puts every directory under `root` (portable mode / tests).
    pub fn under_root(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let logs = root.join("logs");
        Self {
            config: root.join("config"),
            data: root.join("data"),
            state: root.join("state"),
            cache: root.join("cache"),
            crash_reports: logs.join("crashes"),
            logs,
            user_plugins: root.join("plugins"),
            system_plugins: None,
            bundled_plugins: bundled_plugins_dir(),
            portable: true,
        }
    }

    #[cfg(target_os = "macos")]
    fn from_base(base: &directories::BaseDirs) -> Self {
        let support = base.data_dir().join(crate::APP_NAME); // ~/Library/Application Support/BAE
        let logs = base.home_dir().join("Library/Logs").join(crate::APP_NAME);
        Self {
            config: support.clone(),
            data: support.clone(),
            state: support.join("State"),
            cache: base.cache_dir().join(crate::APP_NAME),
            crash_reports: logs.join("Crashes"),
            logs,
            user_plugins: support.join("Plug-ins"),
            system_plugins: Some(PathBuf::from("/Library/Application Support/BAE/Plug-ins")),
            bundled_plugins: bundled_plugins_dir(),
            portable: false,
        }
    }

    #[cfg(windows)]
    fn from_base(base: &directories::BaseDirs) -> Self {
        let roaming = base.config_dir().join(crate::APP_NAME); // %APPDATA%\BAE
        let local = base.data_local_dir().join(crate::APP_NAME); // %LOCALAPPDATA%\BAE
        let logs = local.join("Logs");
        let system_plugins = std::env::var_os("CommonProgramFiles")
            .filter(|v| !v.is_empty())
            .map(|dir| PathBuf::from(dir).join(crate::APP_NAME).join("Plug-ins"));
        Self {
            config: roaming,
            data: local.clone(),
            state: local.join("State"),
            cache: local.join("Cache"),
            crash_reports: logs.join("Crashes"),
            logs,
            user_plugins: local.join("Plug-ins"),
            system_plugins,
            bundled_plugins: bundled_plugins_dir(),
            portable: false,
        }
    }

    #[cfg(not(any(target_os = "macos", windows)))]
    fn from_base(base: &directories::BaseDirs) -> Self {
        let name = crate::BINARY_NAME;
        let data = base.data_dir().join(name);
        let state = base
            .state_dir()
            .map(|dir| dir.join(name))
            .unwrap_or_else(|| data.join("state"));
        let logs = state.join("logs");
        Self {
            config: base.config_dir().join(name),
            data: data.clone(),
            cache: base.cache_dir().join(name),
            crash_reports: logs.join("crashes"),
            logs,
            state,
            user_plugins: data.join("Plug-ins"),
            system_plugins: Some(PathBuf::from("/usr/lib/bae/Plug-ins")),
            bundled_plugins: bundled_plugins_dir(),
            portable: false,
        }
    }

    /// Creates the writable directories (config, data, state, cache, logs, crash
    /// reports, user plugins). System and bundled directories are never created.
    pub fn create_all(&self) -> io::Result<()> {
        for dir in [
            &self.config,
            &self.data,
            &self.state,
            &self.cache,
            &self.logs,
            &self.crash_reports,
            &self.user_plugins,
            &self.data.join("Scripts"),
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    /// Deletes what BAE 0.2.3 and older kept of projects in the cache folder to open them faster,
    /// on a thread of its own: reading the project is as fast now. An older version that runs
    /// meanwhile reads the project, too, when its copy is gone.
    pub fn delete_old_caches(&self) {
        let mirrors = self.cache.join("mirrors");
        // Without a thread they stay until the next start.
        _ = std::thread::Builder::new()
            .name("old caches".into())
            .spawn(move || delete_mirrors(&mirrors));
    }

    /// Plugin search directories in priority order (user → system → bundled).
    /// Project-local directories are prepended by the plugin host.
    pub fn plugin_dirs(&self) -> Vec<PluginDir> {
        let system = self.system_plugins.as_ref();
        // (The program of a Linux package is in the system's folder itself.)
        let bundled = self.bundled_plugins.as_ref();
        let bundled = bundled.filter(|p| Some(*p) != system);
        let all = [
            (Some(&self.user_plugins), PluginScope::User),
            (system, PluginScope::System),
            (bundled, PluginScope::Bundled),
        ];
        let all = all
            .into_iter()
            .filter_map(|(path, scope)| Some((path?, scope)));
        all.flat_map(|(path, scope)| both_names(path).map(move |path| PluginDir { path, scope }))
            .collect()
    }

    /// Where BAE looks for what the user adds, whether the folders are there or not: beside
    /// the program (not in a Mac application, which nothing may be put into), the user's own,
    /// and the one for everybody on this computer.
    pub fn own_folders(&self, what: OwnFolder) -> Vec<PathBuf> {
        let beside = self.bundled_plugins.as_ref();
        let beside = beside.filter(|p| !p.ends_with("Contents/PlugIns"));
        let system = self.system_plugins.as_ref();
        let system = system.filter(|p| Some(*p) != beside);
        let all = [beside, Some(&self.user_plugins), system];
        let all = all.into_iter().flatten();
        match what {
            OwnFolder::PlugIns => all.flat_map(|path| both_names(path)).collect(),
            OwnFolder::Scripts => all
                .map(|p| match *p == self.user_plugins {
                    true => self.data.join("Scripts"),
                    false => p.with_file_name("Scripts"),
                })
                .collect(),
        }
    }

    /// What came with BAE under `name`: in `Contents/Resources` of a Mac application, else beside
    /// the program. It need not be there.
    pub fn shipped(&self, name: &str) -> Option<PathBuf> {
        let plug_ins = self.bundled_plugins.as_ref()?;
        let folder = plug_ins.parent()?;
        Some(match plug_ins.ends_with("Contents/PlugIns") {
            true => folder.join("Resources").join(name),
            false => folder.join(name),
        })
    }

    /// Path of a settings file in [`Self::config`].
    pub fn config_file(&self, name: &str) -> PathBuf {
        self.config.join(name)
    }

    /// Path of a state file in [`Self::state`].
    pub fn state_file(&self, name: &str) -> PathBuf {
        self.state.join(name)
    }
}

/// A folder for plug-ins and, on Linux, the one beside it with the name it had at first.
fn both_names(path: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let first = path.with_file_name("plugins");
    let there = cfg!(target_os = "linux") && first != path && first.is_dir();
    std::iter::once(path.to_owned()).chain(there.then_some(first))
}

/// `BAE.app/Contents/PlugIns` when running from a macOS bundle, otherwise a
/// `Plug-ins` directory next to the executable.
fn bundled_plugins_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let exe_dir = exe.parent()?;
    Some(bundled_plugins_for(exe_dir))
}

fn bundled_plugins_for(exe_dir: &Path) -> PathBuf {
    if cfg!(target_os = "macos")
        && exe_dir.ends_with("Contents/MacOS")
        && let Some(contents) = exe_dir.parent()
    {
        return contents.join("PlugIns");
    }
    exe_dir.join("Plug-ins")
}

/// Deletes the files in `folder` with a name BAE gave them, and the folder if nothing is left.
/// Does not follow links. What cannot be deleted stays.
fn delete_mirrors(folder: &Path) {
    if !folder.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        // (A link's type is that of the link.)
        if name.to_str().is_some_and(is_mirror) && entry.file_type().is_ok_and(|t| t.is_file()) {
            _ = std::fs::remove_file(entry.path());
        }
    }
    // (It has to be empty.)
    _ = std::fs::remove_dir(folder);
}

/// `<32 hex digits>.json`, and `<32 hex digits>.<process>.tmp` until it was written.
fn is_mirror(name: &str) -> bool {
    let Some((project, kind)) = name.split_once('.') else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    project.len() == 32
        && project
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        && (kind == "json" || kind.strip_suffix(".tmp").is_some_and(digits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_copies_of_projects_are_deleted_and_nothing_else() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("mirrors");
        let hash = "0123456789abcdef0123456789abcdef";
        // Not there: nothing happens.
        delete_mirrors(&folder);

        let ours = [format!("{hash}.json"), format!("{hash}.4711.tmp")];
        let others = [
            "notes.json".to_owned(),
            format!("{hash}.json.bak"),
            format!("{hash}.tmp"),
            format!("{hash}.x.tmp"),
            format!("{}.json", &hash[1..]),
            // (Not the same name in capitals: on many disks that is the same file.)
            format!("A{}.json", hash[1..].to_uppercase()),
        ];
        std::fs::create_dir(&folder).unwrap();
        for name in ours.iter().chain(&others) {
            std::fs::write(folder.join(name), "{}").unwrap();
        }
        // A folder with such a name, and one of ours in it.
        let inner = folder.join(format!("f{}.json", &hash[1..]));
        std::fs::create_dir(&inner).unwrap();
        std::fs::write(inner.join(&ours[0]), "{}").unwrap();
        delete_mirrors(&folder);
        assert!(ours.iter().all(|name| !folder.join(name).exists()));
        assert!(others.iter().all(|name| folder.join(name).exists()));
        assert!(inner.join(&ours[0]).exists());

        // The folder goes when nothing is left in it.
        std::fs::remove_dir_all(&folder).unwrap();
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join(&ours[0]), "{}").unwrap();
        delete_mirrors(&folder);
        assert!(!folder.exists());
    }

    /// Neither a file with our name that is a link, nor the folder when it is one.
    #[cfg(unix)]
    #[test]
    fn deleting_old_copies_follows_no_links() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let name = "0123456789abcdef0123456789abcdef.json";
        let elsewhere = root.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        std::fs::write(elsewhere.join(name), "{}").unwrap();

        let folder = root.path().join("mirrors");
        symlink(&elsewhere, &folder).unwrap();
        delete_mirrors(&folder);
        assert!(folder.is_symlink() && elsewhere.join(name).exists());

        std::fs::remove_file(&folder).unwrap();
        std::fs::create_dir(&folder).unwrap();
        symlink(elsewhere.join(name), folder.join(name)).unwrap();
        delete_mirrors(&folder);
        assert!(folder.join(name).is_symlink() && elsewhere.join(name).exists());
    }

    /// Beside the program, the user's, everybody's; a Mac application has none in it.
    #[test]
    fn what_the_user_adds_has_folders_of_its_own() {
        let mut dirs = AppDirs::under_root("/root");
        dirs.system_plugins = Some("/all/BAE/Plug-ins".into());
        let folders = |dirs: &AppDirs, what| {
            let folders = dirs.own_folders(what);
            folders
                .iter()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .collect::<Vec<_>>()
        };
        dirs.bundled_plugins = Some(Path::new("/app/Plug-ins").to_owned());
        assert_eq!(
            folders(&dirs, OwnFolder::PlugIns),
            ["/app/Plug-ins", "/root/plugins", "/all/BAE/Plug-ins"]
        );
        assert_eq!(
            folders(&dirs, OwnFolder::Scripts),
            ["/app/Scripts", "/root/data/Scripts", "/all/BAE/Scripts"]
        );
        dirs.bundled_plugins = Some(Path::new("/BAE.app/Contents/PlugIns").to_owned());
        assert_eq!(folders(&dirs, OwnFolder::Scripts).len(), 2);
        assert_eq!(folders(&dirs, OwnFolder::PlugIns)[0], "/root/plugins");
    }

    /// What the installer makes is read, and what an earlier version read.
    #[cfg(target_os = "linux")]
    #[test]
    fn plug_ins_are_found_under_both_names() {
        let root = tempfile::tempdir().unwrap();
        let mut dirs = AppDirs::under_root("/root");
        dirs.system_plugins = None;
        dirs.bundled_plugins = Some(bundled_plugins_for(root.path()));
        let (now, first) = (root.path().join("Plug-ins"), root.path().join("plugins"));
        let read = |dirs: &AppDirs| -> Vec<PathBuf> {
            let read = dirs.plugin_dirs().into_iter();
            read.filter(|d| d.scope == PluginScope::Bundled)
                .map(|d| d.path)
                .collect()
        };
        assert_eq!(read(&dirs), [&*now]);
        std::fs::create_dir(&first).unwrap();
        assert_eq!(read(&dirs), [&*now, &*first]);
        assert_eq!(dirs.own_folders(OwnFolder::PlugIns)[..2], [&*now, &*first]);
        assert_eq!(dirs.own_folders(OwnFolder::Scripts).len(), 2);
        // Nothing in it is there twice where the program is in the system's folder.
        dirs.system_plugins = dirs.bundled_plugins.clone();
        let scopes: Vec<_> = dirs.plugin_dirs().into_iter().map(|d| d.scope).collect();
        let system = PluginScope::System;
        assert_eq!(scopes, [PluginScope::User, system, system]);
        assert_eq!(dirs.own_folders(OwnFolder::PlugIns).len(), 3);
        assert_eq!(dirs.own_folders(OwnFolder::Scripts).len(), 2);
    }

    #[test]
    fn under_root_is_self_contained() {
        let root = tempfile::tempdir().unwrap();
        let dirs = AppDirs::under_root(root.path());
        assert!(dirs.portable);
        for dir in [
            &dirs.config,
            &dirs.data,
            &dirs.state,
            &dirs.cache,
            &dirs.logs,
        ] {
            assert!(dir.starts_with(root.path()), "{dir:?}");
        }
        dirs.create_all().unwrap();
        assert!(dirs.crash_reports.is_dir());
        assert!(dirs.user_plugins.is_dir());
        assert!(
            dirs.own_folders(OwnFolder::Scripts)
                .iter()
                .any(|f| f.is_dir())
        );
        assert_eq!(dirs.plugin_dirs()[0].scope, PluginScope::User);
        assert_eq!(
            dirs.config_file("settings.json"),
            dirs.config.join("settings.json")
        );
    }

    #[test]
    fn platform_dirs_resolve_without_env() {
        // Only meaningful when BAE_HOME is unset in the test environment.
        if std::env::var_os(HOME_ENV).is_some() {
            return;
        }
        let dirs = AppDirs::resolve().unwrap();
        assert!(!dirs.portable);
        assert!(dirs.logs.is_absolute());
        assert!(dirs.system_plugins.is_some());
        let scopes: Vec<_> = dirs.plugin_dirs().iter().map(|d| d.scope).collect();
        assert_eq!(&scopes[..2], &[PluginScope::User, PluginScope::System]);
    }

    #[test]
    fn bundle_layout_on_macos() {
        let dir = bundled_plugins_for(Path::new("/Applications/BAE.app/Contents/MacOS"));
        if cfg!(target_os = "macos") {
            assert_eq!(dir, Path::new("/Applications/BAE.app/Contents/PlugIns"));
        }
        let app = AppDirs {
            bundled_plugins: Some("/Applications/BAE.app/Contents/PlugIns".into()),
            ..AppDirs::under_root("/tmp/x")
        };
        let resources = "/Applications/BAE.app/Contents/Resources/market";
        assert_eq!(app.shipped("market"), Some(PathBuf::from(resources)));
        let folder = AppDirs {
            bundled_plugins: Some("/apps/BAE/Plug-ins".into()),
            ..app
        };
        assert_eq!(folder.shipped("market"), Some("/apps/BAE/market".into()));
        let plain = bundled_plugins_for(Path::new("/opt/bae/bin"));
        assert!(plain.starts_with("/opt/bae/bin"));
    }
}
