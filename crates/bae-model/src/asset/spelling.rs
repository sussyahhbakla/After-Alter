//! A path as the disk spells it.
//!
//! macOS and Windows find `Logo.png` also as `logo.PNG`, and macOS finds `é` whether it is one
//! character or an `e` with an accent: their disks compare names so. Linux' disks compare bytes. A
//! project that was made there names its files as somebody typed them once, and would miss footage
//! that is right beside it.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use crate::file_key;

/// The names of folders are kept as long as the folder does not change, and no longer than
/// this: not every network disk says so.
const KEPT: Duration = Duration::from_secs(60);
/// What is written this soon after another change may leave the folder's time as it was.
const SAME_TIME: Duration = Duration::from_secs(2);
/// More names than this in memory are forgotten.
const MOST: usize = 200_000;

/// `path` as it is on the disk: as it is given, if that is there. Else, on Linux, each part of
/// it is the only name in its folder that macOS and Windows take for it ([`file_key`]).
/// `None`: nothing is there, or several could be meant. Blocks on the disk.
pub fn on_disk(path: &Path) -> Option<PathBuf> {
    if path.exists() {
        return Some(path.to_owned());
    }
    spelled(path)
}

/// [`on_disk`] of a path that is not there as it is given.
pub(super) fn spelled(path: &Path) -> Option<PathBuf> {
    if !cfg!(target_os = "linux") || is_of_windows(path) {
        return None;
    }
    // The folder that is there, and what follows.
    let mut folder = path;
    let mut parts = Vec::new();
    loop {
        parts.push(match folder.components().next_back()? {
            Component::Normal(name) => name,
            Component::ParentDir => OsStr::new(".."),
            _ => return None,
        });
        folder = folder.parent()?;
        if folder.as_os_str().is_empty() || folder.is_dir() {
            break;
        }
    }
    let mut found = folder.to_owned();
    for (i, part) in parts.into_iter().rev().enumerate() {
        let exact = found.join(part);
        // (The first is known not to be there.)
        found = match i > 0 && exact.exists() {
            true => exact,
            false => found.join(names(&found)?.like(part)?),
        };
    }
    found.exists().then_some(found)
}

/// `D:\a`, `//server/share/a`: on no disk of Linux or a Mac.
pub fn is_of_windows(path: &Path) -> bool {
    match path.as_os_str().as_encoded_bytes() {
        [letter, b':', ..] => letter.is_ascii_alphabetic(),
        [b'/', b'/', ..] | [b'\\', b'\\', ..] => true,
        _ => false,
    }
}

/// The names in a folder, by what they are compared by; `None` where two are the same.
#[derive(Debug)]
pub struct Names(HashMap<String, Option<OsString>>);

impl Names {
    pub fn read(folder: &Path) -> std::io::Result<Self> {
        let mut names = HashMap::new();
        for entry in fs::read_dir(folder)? {
            let name = entry?.file_name();
            let key = file_key(&name.to_string_lossy());
            let first = names.entry(key).or_insert_with(|| Some(name.clone()));
            if first.as_ref() != Some(&name) {
                *first = None;
            }
        }
        Ok(Names(names))
    }

    /// The name that macOS and Windows take for `name`, if one alone would do.
    pub fn like(&self, name: &OsStr) -> Option<&OsStr> {
        self.0.get(&file_key(name.to_str()?))?.as_deref()
    }

    /// Whether any would do.
    pub fn has(&self, name: &str) -> bool {
        self.0.contains_key(&file_key(name))
    }
}

/// A folder that was read: when, and when it had changed last.
struct Read {
    at: Instant,
    changed: SystemTime,
    names: Arc<Names>,
}

/// The names in `folder`, read again when it changed.
fn names(folder: &Path) -> Option<Arc<Names>> {
    static READ: Mutex<Option<HashMap<PathBuf, Read>>> = Mutex::new(None);
    let folder = match folder.as_os_str().is_empty() {
        true => Path::new("."),
        false => folder,
    };
    // Before it is read: what comes in meanwhile is a change.
    let changed = fs::metadata(folder).and_then(|m| m.modified()).ok()?;
    if let Some(read) = READ.lock().unwrap().get_or_insert_default().get(folder)
        && read.changed == changed
        && read.at.elapsed() < KEPT
    {
        return Some(read.names.clone());
    }
    let names = Arc::new(Names::read(folder).ok()?);
    // (A time that is still to come is no better.)
    if changed.elapsed().is_ok_and(|age| age > SAME_TIME) {
        let mut read = READ.lock().unwrap();
        let read = read.get_or_insert_default();
        let kept: usize = read.values().map(|r| r.names.0.len()).sum();
        if kept + names.0.len() > MOST {
            read.clear();
        }
        let now = Read {
            at: Instant::now(),
            changed,
            names: names.clone(),
        };
        read.insert(folder.to_owned(), now);
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes `names` under a new folder.
    fn folder(names: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for name in names {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        }
        dir
    }

    /// What is there as it is given is that, on every system.
    #[test]
    fn a_path_that_is_there_stays() {
        let dir = folder(&["Bilder/Logo.png"]);
        for name in ["Bilder/Logo.png", "Bilder"] {
            let path = dir.path().join(name);
            assert_eq!(on_disk(&path), Some(path));
        }
        for gone in ["Bilder/Other.png", "gone/Logo.png", "gone/deep/Logo.png"] {
            assert_eq!(on_disk(&dir.path().join(gone)), None, "{gone}");
        }
        for nothing in [
            "",
            "/",
            "..",
            "D:/a.png",
            "//server/share/a.png",
            "gone.png",
        ] {
            let there = Path::new(nothing).exists();
            assert_eq!(on_disk(Path::new(nothing)).is_some(), there, "{nothing}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn names_are_compared_as_on_other_systems() {
        // (An `é` as one character, and as `e` with an accent.)
        let dir = folder(&[
            "bilder/logo.PNG",
            "Cafe\u{301}/E\u{301}te\u{301}.mov",
            "Два/ЛОГО.mov",
        ]);
        let found = |name: &str| {
            let found = on_disk(&dir.path().join(name))?;
            let found = found.strip_prefix(dir.path()).unwrap();
            Some(found.to_str().unwrap().to_owned())
        };
        assert_eq!(found("Bilder/Logo.png").as_deref(), Some("bilder/logo.PNG"));
        assert_eq!(found("bilder/Logo.png").as_deref(), Some("bilder/logo.PNG"));
        assert_eq!(found("BILDER").as_deref(), Some("bilder"));
        let summer = Some("Cafe\u{301}/E\u{301}te\u{301}.mov");
        assert_eq!(found("Caf\u{e9}/\u{c9}t\u{e9}.mov").as_deref(), summer);
        assert_eq!(found("caf\u{e9}/\u{e9}t\u{e9}.MOV").as_deref(), summer);
        assert_eq!(found("ДВА/лого.mov").as_deref(), Some("Два/ЛОГО.mov"));
        // Through another folder, and one that is not there at all.
        for through in ["bilder/../Bilder/Logo.png", "BILDER/../Bilder/Logo.png"] {
            let through = found(through);
            assert_eq!(through.as_deref(), Some("bilder/../bilder/logo.PNG"));
        }
        assert_eq!(found("Bilder/Logo2.png"), None);
        assert_eq!(found("Other/Logo.png"), None);
        // A file has nothing in it.
        assert_eq!(found("Bilder/Logo.png/x"), None);
    }

    /// The one that is spelled as it is given wins; of others none does.
    #[cfg(target_os = "linux")]
    #[test]
    fn two_spellings_are_not_guessed() {
        let dir = folder(&["Logo.png", "logo.png", "A/x.png", "a/y.png"]);
        let found = |name: &str| on_disk(&dir.path().join(name));
        assert_eq!(found("logo.png"), Some(dir.path().join("logo.png")));
        assert_eq!(found("Logo.png"), Some(dir.path().join("Logo.png")));
        assert_eq!(found("LOGO.png"), None);
        assert_eq!(found("A/X.png"), Some(dir.path().join("A/x.png")));
        assert_eq!(found("a/x.png"), None);
    }

    /// What comes into a folder, or leaves it, after its names were read is seen.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_that_changed_is_read_again() {
        let dir = folder(&["old.png"]);
        let find = |name: &str| on_disk(&dir.path().join(name));
        let set = |ago: u64| {
            let folder = fs::File::open(dir.path()).unwrap();
            let then = SystemTime::now() - Duration::from_secs(ago);
            folder.set_modified(then).unwrap();
        };
        set(100);
        assert_eq!(find("New.png"), None);
        fs::write(dir.path().join("new.png"), "x").unwrap();
        assert_eq!(find("New.png"), Some(dir.path().join("new.png")));
        set(50);
        assert!(find("New.png").is_some());
        fs::rename(dir.path().join("new.png"), dir.path().join("NEW.png")).unwrap();
        assert_eq!(find("New.png"), Some(dir.path().join("NEW.png")));
        fs::remove_file(dir.path().join("NEW.png")).unwrap();
        assert_eq!(find("New.png"), None);
    }
}
