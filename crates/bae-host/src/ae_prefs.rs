//! The settings of the After Effects on this computer: where they are, and what
//! is taken over from them when BAE starts for the first time, the Application
//! Scripting preferences (Preferences ▸ Scripting & Expressions): scripts and CEP
//! panels that write files or reach the network in After Effects also do in BAE.
//! Nothing here writes a file of After Effects.

mod disks;

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bae_model::ColdSort as _;
use bae_prefs::ae::{MEDIA_CACHE, Place, Shortcut, Values, shortcuts};

#[cfg(target_os = "linux")]
pub use disks::on_other_disks;

const SCRIPTING: [&str; 4] = [
    "scripting_expressions.allow_scripts_to_write_files",
    "scripting_expressions.enable_javascript_debugger",
    "scripting_expressions.warn_user_when_executing_files",
    "scripting_expressions.show_scripts_progress_dialog",
];

/// Where Adobe's programs keep their preferences.
pub fn root() -> Option<PathBuf> {
    if cfg!(windows) {
        bae_platform::dirs::user_config_dir().map(|d| d.join("Adobe"))
    } else {
        bae_platform::dirs::home_dir().map(|h| h.join("Library/Preferences/Adobe"))
    }
}

/// An After Effects by its settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AfterEffects {
    /// `After Effects 2026 (26.2)`.
    pub name: String,
    pub version: String,
    /// Where its settings are: a folder of its version.
    pub folder: PathBuf,
    /// It is on this computer; its folder was not copied from another.
    pub here: bool,
    /// Its preferences files.
    files: Vec<PathBuf>,
}

/// The After Effects that have run on this computer, the newest first.
pub fn on_this_computer() -> Vec<AfterEffects> {
    let all = root().map(|adobe| all_in(&adobe, true));
    all.unwrap_or_default()
}

fn all_in(adobe: &Path, here: bool) -> Vec<AfterEffects> {
    let mut all = Vec::new();
    for program in folders(adobe) {
        // (`After Effects` and `After Effects (Beta)`.)
        let Some(more) = name(&program).strip_prefix("After Effects") else {
            continue;
        };
        for version in folders(&program) {
            // (Its folders are named for their versions, copies somebody made are not.)
            if numbers(name(&version)).is_some() {
                all.extend(settings(&version, more.contains("Beta"), here));
            }
        }
    }
    newest_first(&mut all);
    all
}

fn newest_first(all: &mut [AfterEffects]) {
    all.cold_sort_by(|a, b| numbers(&b.version).cmp(&numbers(&a.version)));
}

/// The settings in `chosen`, a folder copied from another computer: that of a version, one
/// with those of several, or one with nothing but files of workspaces. The disk of such a
/// computer, too, or the folder of a user on it.
pub fn in_folder(chosen: &Path) -> Vec<AfterEffects> {
    /// The user waits, and in a folder with something else there can be any number of folders.
    const LOOK_FOR: Duration = Duration::from_secs(3);
    let found = disks::on_disk(chosen);
    if !found.is_empty() {
        return found;
    }
    let until = Instant::now() + LOOK_FOR;
    let mut level = vec![chosen.to_owned()];
    for _ in 0..4 {
        let (mut found, mut below) = (Vec::new(), Vec::new());
        for folder in &level {
            if Instant::now() > until {
                tracing::warn!("{}: not looked through", chosen.display());
                break;
            }
            found.extend(settings(folder, false, false));
            below.extend(folders(folder));
        }
        if !found.is_empty() {
            newest_first(&mut found);
            return found;
        }
        level = below;
    }
    let mut there = folders(chosen);
    there.push(chosen.to_owned());
    for folder in there {
        if entries(&folder)
            .iter()
            .any(|f| name(f).starts_with("UserWorkspace"))
        {
            return vec![AfterEffects {
                name: name(chosen).to_owned(),
                version: String::new(),
                folder: chosen.to_owned(),
                here: false,
                files: Vec::new(),
            }];
        }
    }
    Vec::new()
}

/// What is in `folder`: nothing if it cannot be read.
pub fn entries(folder: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries {
            all.extend(entry.ok().map(|e| e.path()));
        }
    }
    all
}

/// The name of a file or folder; none if it is not Unicode.
pub fn name(path: &Path) -> &str {
    path.file_name().and_then(|n| n.to_str()).unwrap_or("")
}

fn folders(of: &Path) -> Vec<PathBuf> {
    let mut there = entries(of);
    there.retain(|p| p.is_dir());
    there.cold_sort();
    there
}

fn numbers(version: &str) -> Option<Vec<u32>> {
    let mut numbers = Vec::new();
    for number in version.split('.') {
        numbers.push(number.parse().ok()?);
    }
    Some(numbers)
}

/// The preferences files in `folder`: the main one, `Adobe After Effects 26.2 Prefs.txt`,
/// and the others it is split into (`… Prefs-indep-general.txt`). AE writes the word
/// "Prefs" in its own language (`… 设置.txt` in Chinese). Of the sets of two languages
/// the one written last counts.
fn settings(folder: &Path, beta: bool, here: bool) -> Option<AfterEffects> {
    const BEGINS: &str = "Adobe After Effects ";
    let stem = |file: &Path| {
        let stem = name(file).strip_suffix(".txt");
        stem.filter(|s| s.starts_with(BEGINS)).map(str::to_owned)
    };
    let mut all: Vec<(String, PathBuf)> = Vec::new();
    for file in entries(folder) {
        all.extend(stem(&file).map(|stem| (stem, file)));
    }
    let is_part = |name: &str, of: &str| {
        let more = name.strip_prefix(of);
        more.is_some_and(|more| more.starts_with('-'))
    };
    let mut last = None;
    let mut main = None;
    for (name, path) in &all {
        if all.iter().any(|(of, _)| is_part(name, of)) {
            continue;
        }
        let written = path.metadata().and_then(|m| m.modified()).ok();
        if main.is_none() || written >= last {
            (main, last) = (Some(name.clone()), written);
        }
    }
    let main = main?;
    let version = main.strip_prefix(BEGINS)?.split(' ').next()?;
    let major = *numbers(version)?.first()?;
    let called = match (beta, major) {
        (true, _) => "(Beta)".to_owned(),
        (_, 22..) => (2000 + major).to_string(),
        (_, 17..=21) => (2003 + major).to_string(),
        _ => "CC".to_owned(),
    };
    let mut files = Vec::new();
    for (name, path) in &all {
        if *name == main || is_part(name, &main) {
            files.push(path.clone());
        }
    }
    Some(AfterEffects {
        name: format!("After Effects {called} ({version})"),
        version: version.to_owned(),
        folder: folder.to_owned(),
        here,
        files,
    })
}

impl AfterEffects {
    /// What its preferences say, and the files that could not be read.
    pub fn read(&self) -> (Values, Vec<(PathBuf, io::Error)>) {
        let mut values = Values::default();
        let mut unread = Vec::new();
        for file in &self.files {
            match std::fs::read(file) {
                Ok(text) => values.add(&text),
                Err(error) => unread.push((file.clone(), error)),
            }
        }
        // (One of older versions is not there.)
        let shared = format!("Adobe After Effects {} MC Prefs", self.version);
        if let Ok(xml) = std::fs::read_to_string(self.folder.join(shared)) {
            values.add_shared(&xml);
        }
        if self.here
            && let Some(major) = self.version.split('.').next()
        {
            let of = format!("Common {major}.0");
            for key in ["DatabasePath", "FolderPath"] {
                if let Some(path) = bae_platform::registry::adobe_setting(&of, MEDIA_CACHE, key) {
                    values.set(MEDIA_CACHE, key, path);
                }
            }
        }
        (values, unread)
    }

    /// What its preferences do not say of it.
    pub fn place(&self, values: &Values) -> Place {
        let folder = values.disk_cache_folder().filter(|_| self.here);
        Place {
            here: self.here,
            cache_disk: folder.and_then(|f| bae_platform::disk::total_bytes(Path::new(f))),
        }
    }

    /// The name of the workspace that was in use when it wrote its preferences.
    pub fn workspace_in_use(values: &Values) -> Option<&str> {
        values.text("Workspace Preference Section 4", "Current Workspace3")
    }

    /// The name of the keyboard shortcuts in use and what is different in them from AE's
    /// own; `None`: it is AE's own.
    pub fn shortcuts(&self, values: &Values) -> io::Result<Option<(String, Vec<Shortcut>)>> {
        let folder = self.folder.join("aeks");
        let name = values.text("General Section", "Shortcut File Location");
        let Some(name) = name.filter(|n| !n.is_empty()) else {
            return Ok(None);
        };
        // AE's own: "After Effects Default.txt", the second word in AE's language.
        let own = |name: &str| name.starts_with("After Effects ") && name.ends_with(".txt");
        if own(name) {
            return Ok(None);
        }
        _ = std::fs::read_dir(&folder)?;
        let files = entries(&folder);
        let default = files.iter().find(|f| own(self::name(f)));
        let default = default.ok_or(io::ErrorKind::NotFound)?;
        let changed = shortcuts(&std::fs::read(folder.join(name))?, &std::fs::read(default)?);
        let name = name.strip_suffix(".txt").unwrap_or(name);
        Ok(Some((name.to_owned(), changed)))
    }
}

/// Called when BAE starts without a preferences file of its own.
pub fn import_scripting(store: &bae_prefs::PrefsStore) {
    let Some(ae) = on_this_computer().into_iter().next() else {
        return;
    };
    let (values, unread) = ae.read();
    for (file, error) in unread {
        tracing::warn!("cannot read {}: {error}", file.display());
    }
    let mut prefs = (*store.current()).clone();
    if take_over_scripting(&mut prefs, &values) {
        tracing::info!("scripting preferences taken over from {}", ae.name);
        if let Err(error) = store.set(prefs) {
            tracing::warn!("cannot save preferences: {error}");
        }
    }
}

/// Whether something changed.
fn take_over_scripting(prefs: &mut bae_prefs::Preferences, values: &Values) -> bool {
    let set = |key| {
        let value = values.preference(key);
        value.is_some_and(|value| prefs.set(key, value))
    };
    SCRIPTING.map(set).contains(&true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AE_26_2: &str = "# Text File Version 1.1\r# After Effects Preferences\r\r[\"Extendscript\"]\r\t\"Pref_SCRIPTING_FILE_NETWORK_SECURITY\" = \"0\"\r\r[\"Main Pref Section v2\"]\r\t\"Disable ScriptUI\" = \"0\"\r\t\"Pref_DISABLE_SCRIPTS_PROGRESS_DIALOG\" = 01\r\t\"Pref_SCRIPTING_FILE_NETWORK_SECURITY\" = \"1\"\r\r[\"Misc Section\"]\r";
    const GENERAL: &str = "# Text File Version 1.1\r# After Effects Preferences\r\r[\"Main Pref Section v2\"]\r\t\"Pref_JAVASCRIPT_DEBUGGER\" = \"1\"\r";

    /// Writes a preferences file; `age`: how many hours ago.
    fn put(root: &Path, version: &str, rest: &str, text: &str, age: u64) {
        let folder = root.join("After Effects").join(version);
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(format!("Adobe After Effects {version} {rest}"));
        std::fs::write(&file, text).unwrap();
        let file = std::fs::File::options().write(true).open(file).unwrap();
        let hours = std::time::Duration::from_secs(age * 3600);
        let then = std::time::SystemTime::now() - hours;
        file.set_modified(then).unwrap();
    }

    fn found(root: &Path) -> Vec<String> {
        let all = all_in(root, true);
        let files = all.first().map(|ae| &*ae.files).unwrap_or_default();
        let names = files.iter().map(|f| f.file_name().unwrap().to_str());
        let mut names: Vec<_> = names.map(|n| n.unwrap().to_owned()).collect();
        names.sort_unstable();
        names
    }

    #[test]
    fn the_preferences_of_the_newest_after_effects_in_any_language() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        assert!(found(root).is_empty());
        // (Folders that are none of a version's, or have no preferences yet.)
        for folder in ["After Effects/Scripts", "After Effects/26.10", "Color/9.0"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        put(root, "25.6", "Prefs.txt", AE_26_2, 1);
        assert_eq!(found(root), ["Adobe After Effects 25.6 Prefs.txt"]);
        put(root, "26.2", "Prefs.txt", AE_26_2, 9);
        put(root, "26.2", "Prefs-indep-general.txt", GENERAL, 9);
        put(root, "26.2", "MC Prefs", "<xml/>", 0);
        let english = [
            "Adobe After Effects 26.2 Prefs-indep-general.txt",
            "Adobe After Effects 26.2 Prefs.txt",
        ];
        assert_eq!(found(root), english);
        // Since then it runs in Chinese.
        put(root, "26.2", "设置.txt", AE_26_2, 2);
        put(root, "26.2", "设置-indep-general.txt", GENERAL, 2);
        let chinese = [
            "Adobe After Effects 26.2 设置-indep-general.txt",
            "Adobe After Effects 26.2 设置.txt",
        ];
        assert_eq!(found(root), chinese);
    }

    #[test]
    fn every_after_effects_is_listed_and_copies_are_found() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        for version in ["26.2", "18.4", "16.1"] {
            put(root, version, "Prefs.txt", AE_26_2, 1);
        }
        let beta = root.join("After Effects (Beta)/26.4");
        std::fs::create_dir_all(&beta).unwrap();
        std::fs::write(beta.join("Adobe After Effects 26.4 Prefs.txt"), AE_26_2).unwrap();
        // One somebody put aside is a copy.
        let aside = root.join("After Effects/26.2.backup");
        std::fs::create_dir(&aside).unwrap();
        std::fs::write(aside.join("Adobe After Effects 26.2 Prefs.txt"), AE_26_2).unwrap();
        let names = |all: &[AfterEffects]| -> Vec<_> {
            all.iter().map(|ae| (ae.name.clone(), ae.here)).collect()
        };
        let is = |name: &str, here| (name.to_owned(), here);
        assert_eq!(
            names(&all_in(root, true)),
            [
                is("After Effects (Beta) (26.4)", true),
                is("After Effects 2026 (26.2)", true),
                is("After Effects 2021 (18.4)", true),
                is("After Effects CC (16.1)", true),
            ]
        );
        let one = [is("After Effects 2026 (26.2)", false)];
        assert_eq!(names(&in_folder(&aside)), one);
        assert_eq!(names(&in_folder(&root.join("After Effects/26.2"))), one);
        assert_eq!(names(&in_folder(&root.join("After Effects"))).len(), 4);
        assert!(in_folder(&root.join("After Effects/26.2/none")).is_empty());
        // Only workspaces.
        let some = root.join("copied");
        std::fs::create_dir_all(some.join("ModifiedWorkspaces")).unwrap();
        assert!(in_folder(&some).is_empty());
        std::fs::write(some.join("ModifiedWorkspaces/UserWorkspace_1.xml"), "").unwrap();
        assert_eq!(names(&in_folder(&some)), [is("copied", false)]);
    }

    #[test]
    fn the_shortcuts_in_use_are_read() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let used =
            |name: &str| format!("[\"General Section\"]\r\t\"Shortcut File Location\" = {name}\r");
        put(
            root,
            "26.2",
            "设置.txt",
            &used("\"After Effects \"E9BB98E8AEA4E580BC\".txt\""),
            1,
        );
        let keys = root.join("After Effects/26.2/aeks");
        std::fs::create_dir(&keys).unwrap();
        let table = |key: &str| format!("[\"CSwitchboard\"]\r\t\"CompSettings\" = \"({key})\"\r");
        std::fs::write(keys.join("After Effects 默认值.txt"), table("Cmd+K")).unwrap();
        let read = || {
            let ae = all_in(root, true).remove(0);
            let (values, unread) = ae.read();
            assert!(unread.is_empty());
            ae.shortcuts(&values)
        };
        assert_eq!(read().unwrap(), None);
        put(
            root,
            "26.2",
            "设置.txt",
            &used("E887AAE5AE9AE4B989\".txt\""),
            1,
        );
        assert_eq!(read().unwrap_err().kind(), io::ErrorKind::NotFound);
        std::fs::write(keys.join("自定义.txt"), table("F5")).unwrap();
        let changed = Shortcut {
            context: "CSwitchboard".into(),
            command: "CompSettings".into(),
            keys: vec!["F5".into()],
        };
        assert_eq!(read().unwrap(), Some(("自定义".into(), vec![changed])));
    }

    #[test]
    fn the_scripting_preferences_are_taken_over() {
        let mut prefs = bae_prefs::Preferences::default();
        let mut values = Values::default();
        values.add(AE_26_2.as_bytes());
        assert!(take_over_scripting(&mut prefs, &values));
        assert!(prefs.bool("scripting_expressions.allow_scripts_to_write_files"));
        assert!(!prefs.bool("scripting_expressions.show_scripts_progress_dialog"));
        // Keys After Effects has not written keep BAE's defaults.
        assert!(prefs.bool("scripting_expressions.warn_user_when_executing_files"));
        assert!(!prefs.bool("scripting_expressions.enable_javascript_debugger"));
        assert!(
            !take_over_scripting(&mut prefs, &values),
            "nothing left to change"
        );
        // The debugger's is in another of the files, in a section of the same name.
        values.add(GENERAL.as_bytes());
        assert!(take_over_scripting(&mut prefs, &values));
        assert!(prefs.bool("scripting_expressions.enable_javascript_debugger"));
    }
}
