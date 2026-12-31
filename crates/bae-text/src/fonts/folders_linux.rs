//! The folders fonts are installed in, and what is in them.

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use super::{FOLDERS, SYSTEM_SCANS, stand_in};

/// Where fonts are installed: fontconfig's folders, that for the user's own even where there is none yet,
/// and those of [`FOLDERS`].
pub fn font_folders() -> Vec<PathBuf> {
    let path = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let data = path("XDG_DATA_HOME").filter(|p| p.is_absolute());
    let data = data.or_else(|| Some(path("HOME")?.join(".local/share")));
    let mut folders = stand_in::fontconfig::folders();
    folders.extend(data.map(|data| data.join("fonts")));
    let more = std::env::var_os(FOLDERS).unwrap_or_default();
    folders.extend(std::env::split_paths(&more).filter(|f| !f.as_os_str().is_empty()));
    let mut seen = HashSet::new();
    folders.retain(|f| seen.insert(f.clone()));
    folders
}

/// A number for each font in `folders`, another one when it is another font: by its place, its size
/// and its date.
pub fn fonts_in(folders: &[PathBuf]) -> HashSet<u64> {
    fn add(folder: &Path, deeper: u32, fonts: &mut HashSet<u64>) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            let kind = path.extension().map(std::ffi::OsStr::to_ascii_lowercase);
            let is_font =
                kind.is_some_and(|k| ["ttf", "otf", "ttc", "otc"].iter().any(|f| k == *f));
            // (Of what a link leads to.)
            let Ok(data) = std::fs::metadata(&path) else {
                continue;
            };
            if data.is_dir() {
                if deeper > 0 {
                    add(&path, deeper - 1, fonts);
                }
            } else if is_font {
                let mut hasher = DefaultHasher::new();
                (&path, data.len(), data.modified().ok()).hash(&mut hasher);
                fonts.insert(hasher.finish());
            }
        }
    }
    let mut fonts = HashSet::new();
    for folder in folders {
        add(folder, 8, &mut fonts);
    }
    fonts
}

/// [`fonts_in`] all folders, as they were when the fonts in use were first asked for this: also the next
/// time BAE runs, a picture kept with another number may show a text in another font. Not on the window's
/// thread.
pub fn fonts_stamp() -> u64 {
    static KNOWN: parking_lot::Mutex<Option<(usize, u64)>> = parking_lot::Mutex::new(None);
    let mut known = KNOWN.lock();
    let scan = SYSTEM_SCANS.load(Ordering::Acquire);
    match *known {
        Some((of, stamp)) if of == scan => stamp,
        _ => {
            let fonts = fonts_in(&font_folders());
            let stamp = fonts.into_iter().fold(0, u64::wrapping_add);
            *known = Some((scan, stamp));
            stamp
        }
    }
}
