//! Linux tells nobody that fonts were installed: the folders they are in are watched.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use notify::{Event, RecursiveMode, Watcher};

/// So long nothing happens in the folders before the fonts are looked at: a package brings many of them,
/// and a large one is not there at once.
const QUIET: Duration = Duration::from_millis(1500);
/// As many of these at most, where it never gets quiet.
const MOST_QUIETS: u32 = 8;

/// On a thread of its own, as long as BAE runs.
pub(in crate::shell) fn watch() {
    let spawned = std::thread::Builder::new()
        .name("bae-font-changes".into())
        .spawn(|| {
            let folders = bae_text::font_folders();
            tracing::info!(?folders, "watching for fonts");
            let changed = || {
                tracing::info!("the installed fonts changed");
                bae_ui_motion::installed_fonts_changed();
            };
            if let Err(error) = follow(&folders, QUIET, changed) {
                tracing::warn!(%error, "fonts installed from now on are seen after a restart");
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "fonts installed from now on are seen after a restart");
    }
}

/// Calls `changed` whenever there are other fonts in `folders`; comes back only with an error.
fn follow(folders: &[PathBuf], quiet: Duration, changed: impl Fn()) -> notify::Result<()> {
    let (tell, told) = channel();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        // (Every program that writes a word opens fonts.)
        if event.is_ok_and(|event| !event.kind.is_access()) {
            let _ = tell.send(());
        }
    })?;
    watch_all(&mut watcher, folders);
    let mut known = fonts_in(folders);
    while told.recv().is_ok() {
        let first = Instant::now();
        while first.elapsed() < quiet * MOST_QUIETS && told.recv_timeout(quiet).is_ok() {}
        // Before they are looked at: whoever copies into a new folder may still be at it.
        watch_all(&mut watcher, folders);
        let now = fonts_in(folders);
        if std::mem::replace(&mut known, now) != now {
            changed();
        }
    }
    Ok(())
}

/// Watches each folder and all in it, or where it will be: the one for the user's fonts comes with the
/// first of them.
fn watch_all(watcher: &mut impl Watcher, folders: &[PathBuf]) {
    for folder in folders {
        let Some(there) = folder.ancestors().find(|folder| folder.is_dir()) else {
            continue;
        };
        let mode = if there == folder {
            RecursiveMode::Recursive
        } else {
            RecursiveMode::NonRecursive
        };
        if let Err(error) = watcher.watch(there, mode) {
            tracing::warn!(%error, "cannot watch {} for fonts", there.display());
        }
    }
}

/// A number that is another one when the fonts in `folders` are: by their places, sizes and dates.
fn fonts_in(folders: &[PathBuf]) -> u64 {
    fn add(folder: &Path, deeper: u32, sum: &mut u64) {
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
                    add(&path, deeper - 1, sum);
                }
            } else if is_font {
                let mut hasher = DefaultHasher::new();
                (&path, data.len(), data.modified().ok()).hash(&mut hasher);
                *sum = sum.wrapping_add(hasher.finish());
            }
        }
    }
    let mut sum = 0;
    for folder in folders {
        add(folder, 8, &mut sum);
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fonts that come, go or are others are told once, also those in a folder that was not there; what
    /// else happens in the folders is not.
    #[test]
    fn fonts_that_come_and_go_are_told_once() {
        let root = std::env::temp_dir().join(format!("bae-font-changes-{}", std::process::id()));
        let (all, own) = (root.join("all"), root.join("share/own/fonts"));
        std::fs::create_dir_all(all.join("TTF")).unwrap();
        std::fs::create_dir_all(root.join("share")).unwrap();
        std::fs::write(all.join("TTF/old.ttf"), "old").unwrap();
        let quiet = Duration::from_millis(100);
        let (tell, told) = channel();
        let folders = [all.clone(), own.clone()];
        // (It ends with the tests.)
        std::thread::spawn(move || follow(&folders, quiet, move || tell.send(()).unwrap()));
        std::thread::sleep(quiet * 2);
        let times = |what: &str, wanted: usize| {
            let mut times = 0;
            while told.recv_timeout(quiet * 6).is_ok() {
                times += 1;
            }
            assert_eq!(times, wanted, "{what}");
        };

        std::fs::read(all.join("TTF/old.ttf")).unwrap();
        std::fs::write(all.join("fonts.dir"), "0").unwrap();
        times("read, and another file", 0);
        for name in ["one.ttf", "two.OTF", "three.ttc"] {
            std::fs::write(all.join("TTF").join(name), name).unwrap();
        }
        times("three fonts", 1);
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("mine.ttf"), "mine").unwrap();
        times("a font in a new folder", 1);
        std::fs::create_dir_all(own.join("deeper")).unwrap();
        times("an empty folder", 0);
        std::fs::write(own.join("deeper/mine.ttf"), "mine").unwrap();
        times("a font in a folder in it", 1);
        std::fs::write(own.join("mine.ttf"), "mine, but newer").unwrap();
        times("another version", 1);
        std::fs::remove_dir_all(&own).unwrap();
        times("the folder is gone", 1);
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("mine.ttf"), "mine").unwrap();
        times("the folder is back", 1);
        std::fs::remove_dir_all(root).unwrap();
    }
}
