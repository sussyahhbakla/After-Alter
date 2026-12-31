//! Linux tells nobody that fonts were installed: the folders they are in are watched.

use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use bae_text::fonts_in;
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
            let waits = bae_ui_motion::render_queue::keeps_fonts;
            if let Err(error) = follow(&folders, QUIET, waits, changed) {
                tracing::warn!(%error, "fonts installed from now on are seen after a restart");
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "fonts installed from now on are seen after a restart");
    }
}

/// Calls `changed` whenever there are other fonts in `folders`, but not while `waits` says so, which is
/// told whether some are gone or others than before; comes back only with an error.
fn follow(
    folders: &[PathBuf],
    quiet: Duration,
    waits: impl Fn(bool) -> bool,
    changed: impl Fn(),
) -> notify::Result<()> {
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
        let before = std::mem::replace(&mut known, fonts_in(folders));
        if before != known {
            let gone = !before.is_subset(&known);
            while waits(gone) {
                std::thread::sleep(quiet);
            }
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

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
        let exports = Arc::new(AtomicBool::new(false));
        let waits = {
            let exports = exports.clone();
            move |gone| gone && exports.load(Ordering::Relaxed)
        };
        // (It ends with the tests.)
        std::thread::spawn(move || {
            let _ = follow(&folders, quiet, waits, move || tell.send(()).unwrap());
        });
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
        exports.store(true, Ordering::Relaxed);
        std::fs::write(own.join("new.ttf"), "new").unwrap();
        times("one more while a movie is made", 1);
        std::fs::remove_file(own.join("mine.ttf")).unwrap();
        times("one less while a movie is made", 0);
        exports.store(false, Ordering::Relaxed);
        times("then", 1);
        std::fs::remove_dir_all(root).unwrap();
    }
}
