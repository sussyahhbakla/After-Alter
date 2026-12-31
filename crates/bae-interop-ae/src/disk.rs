//! Asking the disk for the footage of a project. A project can have hundreds
//! of files on a share where every question takes tens of milliseconds, and
//! often on one that is not there at all. So each folder is asked for once
//! (nothing below a missing one is), each file once, and many at a time.

use bae_model::ColdSort as _;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use bae_model::asset::{AssetFile, Names, in_reach, is_of_windows};

/// Questions under way at the same time.
const AT_ONCE: usize = 16;

/// Files not found in a folder before its names are read instead of asking for
/// one more: a folder with thousands of frames is not read for a few files.
const MISSES: usize = 4;

/// `f` of every item, [`AT_ONCE`] at a time, in order.
pub(crate) fn at_once<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(i) else {
                return done;
            };
            done.push((i, f(item)));
        }
    };
    let mut all: Vec<(usize, R)> = if items.len() < 2 {
        work()
    } else {
        std::thread::scope(|s| {
            let threads = AT_ONCE.min(items.len());
            let threads: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
            let joined = threads.into_iter().map(|t| t.join());
            joined
                .flat_map(|r| r.unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
                .collect()
        })
    };
    all.cold_sort_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, r)| r).collect()
}

/// What was asked so far.
#[derive(Default)]
pub(crate) struct Disk {
    folders: Mutex<HashMap<PathBuf, Arc<OnceLock<Folder>>>>,
}

struct Folder {
    /// Its real path; `None` when it is not there.
    real: Option<PathBuf>,
    misses: AtomicUsize,
    /// The names in it, once [`MISSES`] files were not found.
    names: OnceLock<Option<Names>>,
}

impl Folder {
    fn at(real: Option<PathBuf>) -> Self {
        Folder {
            real,
            misses: AtomicUsize::new(0),
            names: OnceLock::new(),
        }
    }

    fn names(&self) -> Option<&Names> {
        let read = || Names::read(self.real.as_deref()?).ok();
        self.names.get_or_init(read).as_ref()
    }

    /// Whether `name` may be in it.
    fn may_have(&self, name: &OsStr) -> bool {
        if self.misses.load(Ordering::Relaxed) < MISSES {
            return true;
        }
        let name = name.to_string_lossy();
        // Which names other than equal ones are the same file is up to the disk.
        (self.names()).is_none_or(|names| !name.is_ascii() || names.has(&name))
    }
}

impl Disk {
    fn cell(&self, dir: &Path) -> Arc<OnceLock<Folder>> {
        let mut folders = self.folders.lock().unwrap();
        folders.entry(dir.to_owned()).or_default().clone()
    }

    /// Whether `dir` is known not to be there, from the folders above it.
    fn known_missing(&self, dir: &Path) -> bool {
        let folders = self.folders.lock().unwrap();
        dir.ancestors()
            .skip(1)
            .find_map(|a| folders.get(a)?.get())
            .is_some_and(|f| f.real.is_none())
    }

    /// The real path of the folder `dir`, if it is there.
    pub(crate) fn folder(&self, dir: &Path) -> Option<PathBuf> {
        self.look(dir).get()?.real.clone()
    }

    fn look(&self, dir: &Path) -> Arc<OnceLock<Folder>> {
        let cell = self.cell(dir);
        cell.get_or_init(|| {
            // (Nor is what is on a share that does not answer: it would hold up all the rest.)
            if self.known_missing(dir) || !in_reach(dir) {
                return Folder::at(None);
            }
            // (That of a file given by its name alone.)
            let here = dir.as_os_str().is_empty();
            let real = std::fs::canonicalize(if here { Path::new(".") } else { dir }).ok();
            // Not there: is what it is in? The next one may be in it too.
            if real.is_none()
                && let Some(above) = dir.parent().filter(|a| !a.as_os_str().is_empty())
            {
                self.look(above);
            }
            Folder::at(real)
        });
        cell
    }

    /// [`Disk::file`] for one that is not there as `path` is written: as macOS and Windows find
    /// it, whose disks compare names without case and accents ([`bae_model::asset::on_disk`]).
    pub(crate) fn like(&self, path: &Path, base: Option<&Path>) -> Option<AssetFile> {
        if !cfg!(target_os = "linux") || is_of_windows(path) || !in_reach(path) {
            return None;
        }
        let (dir, name) = (self.folder_like(path.parent()?)?, path.file_name()?);
        self.file(&dir.join(name), base)
            .or_else(|| self.file(&self.only(&dir, name)?, base))
    }

    fn folder_like(&self, dir: &Path) -> Option<PathBuf> {
        // From the top: a path can have any number of parts.
        let mut found: Option<PathBuf> = None;
        for part in dir.ancestors().collect::<Vec<_>>().into_iter().rev() {
            let written = match (&found, part.components().next_back()) {
                (Some(above), Some(name)) => above.join(name),
                _ => part.to_owned(),
            };
            found = Some(match self.folder(&written) {
                Some(real) => real,
                None => self.folder(&self.only(found.as_deref()?, part.file_name()?)?)?,
            });
        }
        found
    }

    /// The only thing in the folder `dir` that `name` can mean.
    fn only(&self, dir: &Path, name: &OsStr) -> Option<PathBuf> {
        let cell = self.look(dir);
        Some(dir.join(cell.get()?.names()?.like(name)?))
    }

    /// The file at `path`, if it is one, as an asset refers to it; `base`: the
    /// folder the reference is also relative to.
    pub(crate) fn file(&self, path: &Path, base: Option<&Path>) -> Option<AssetFile> {
        let (dir, name) = (path.parent()?, path.file_name()?);
        let cell = self.look(dir);
        let folder = cell.get()?;
        let real = folder.real.as_deref()?;
        if !folder.may_have(name) {
            return None;
        }
        let path = real.join(name);
        let base = || base.and_then(|b| self.folder(b));
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() => {
                Some(AssetFile::from_metadata(&path, base().as_deref(), &meta))
            }
            // A link: what it points to.
            Ok(meta) if !meta.is_dir() => AssetFile::from_path(&path, base().as_deref(), false)
                .ok()
                .filter(|_| path.is_file()),
            Ok(_) => None,
            Err(_) => {
                folder.misses.fetch_add(1, Ordering::Relaxed);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_come_in_order() {
        let items: Vec<usize> = (0..100).collect();
        assert_eq!(at_once(&items, |i| i * 2)[99], 198);
        assert_eq!(at_once(&items, |i| *i), items);
        assert!(at_once(&[] as &[usize], |i| *i).is_empty());
    }

    /// The disk's answers are those of asking for each file on its own, also
    /// once a folder's names are read.
    #[test]
    fn files_are_found_as_the_disk_finds_them() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("project");
        let media = dir.path().join("media");
        std::fs::create_dir_all(media.join("folder.png")).unwrap();
        std::fs::create_dir(&base).unwrap();
        std::fs::write(media.join("Clip.mov"), "clip").unwrap();
        std::fs::write(media.join("片段.mov"), "clip").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(media.join("Clip.mov"), media.join("link.mov")).unwrap();
        let disk = Disk::default();
        for round in 0..3 {
            for name in [
                "Clip.mov",
                "CLIP.MOV",
                "片段.mov",
                "link.mov",
                "folder.png",
                "gone.mov",
                "没有.mov",
            ] {
                // Through another folder, as relative paths go.
                let path = base.join("../media").join(name);
                let there = |path: &PathBuf| path.is_file();
                let want = (bae_model::asset::on_disk(&path).filter(there))
                    .map(|path| AssetFile::from_path(&path, Some(&base), false).unwrap());
                let got = disk.file(&path, Some(&base));
                let got = got.or_else(|| disk.like(&path, Some(&base)));
                assert_eq!(got.is_some(), want.is_some(), "{name}, round {round}");
                if let (Some(got), Some(want)) = (got, want) {
                    assert_eq!((got.size, got.mtime_ms), (want.size, want.mtime_ms));
                    // The name's letters may be the project's.
                    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
                    assert!(same(&got.original, &want.original), "{got:?}, {want:?}");
                    let (a, b) = (got.relative.unwrap(), want.relative.unwrap());
                    assert!(same(&a, &b), "{a}, {b}");
                }
            }
        }
    }

    /// Folders and files with another case or other accents, where the disk tells them apart.
    #[cfg(target_os = "linux")]
    #[test]
    fn names_are_compared_as_on_other_systems() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("film/bilder/A");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir(folder.with_file_name("a")).unwrap();
        for name in ["Cafe\u{301}.png", "logo.PNG", "x.png", "X.png"] {
            std::fs::write(folder.join(name), name).unwrap();
        }
        let disk = Disk::default();
        let find = |path: &str| {
            let path = dir.path().join(path);
            let found = disk.file(&path, None).or_else(|| disk.like(&path, None))?;
            Some(found.file_name().to_owned())
        };
        for round in 0..2 {
            for folder in ["film/bilder/A", "Film/Bilder/A", "FILM/../film/bilder/A"] {
                let find = |name: &str| find(&format!("{folder}/{name}"));
                let logo = find("Logo.png");
                assert_eq!(logo.as_deref(), Some("logo.PNG"), "{folder}, {round}");
                let cafe = Some("Cafe\u{301}.png");
                assert_eq!(find("CAF\u{c9}.png").as_deref(), cafe, "{folder}");
                // One that is there as written wins; of two others none does.
                assert_eq!(find("x.png").as_deref(), Some("x.png"));
                assert_eq!(find("X.png").as_deref(), Some("X.png"));
                assert_eq!(find("X.PNG"), None);
                assert_eq!(find("y.png"), None);
            }
            // The folder that is there as written is the one, and has no such file.
            assert_eq!(find("Film/Bilder/a/Logo.png"), None);
            assert_eq!(find("gone/Bilder/A/Logo.png"), None);
        }
        assert_eq!(disk.like(Path::new(r"C:\film\Logo.png"), None), None);
    }

    /// Nothing is asked below a folder that is not there.
    #[test]
    fn a_missing_folder_is_asked_for_once() {
        let dir = tempfile::tempdir().unwrap();
        let disk = Disk::default();
        let gone = dir.path().join("share");
        assert_eq!(disk.file(&gone.join("job/shots/a.mov"), None), None);
        assert!(disk.known_missing(&gone.join("job/other/deep")));
        assert!(!disk.known_missing(&dir.path().join("footage")));
        // Even one made since: the questions are those of one import.
        std::fs::create_dir_all(gone.join("job/other")).unwrap();
        std::fs::write(gone.join("job/other/b.mov"), "b").unwrap();
        assert_eq!(disk.file(&gone.join("job/other/b.mov"), None), None);
    }
}
