//! Plug-ins that run in Wine, for tests on Linux.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

/// What such a test needs: BAE's runner for Windows, and BAE's own test plug-ins
/// (`crates/bae-aex-runner/examples`) beside it.
#[derive(Debug)]
pub struct InWine {
    /// The runner.
    pub runner: PathBuf,
}

/// Builds both.
const BUILDS: &str = "tools/linux/build_runner.sh --samples";

impl InWine {
    /// `None`, and a line that says why, where there is no Wine or they were not built. All
    /// runs in a prefix in the `target` folder, unless `BAE_WINEPREFIX` names one.
    pub fn find() -> Option<&'static InWine> {
        static FOUND: OnceLock<Option<InWine>> = OnceLock::new();
        let found = FOUND.get_or_init(|| match look() {
            Ok(found) => Some(found),
            Err(why) => {
                // (Not with a macro: the test program keeps what tests print to itself.)
                let line = format!("skipped, nothing runs in Wine here: {why}\n");
                let _ = std::io::stderr().write_all(line.as_bytes());
                None
            }
        });
        found.as_ref()
    }

    /// Puts the test plug-in `example` where `plugin` says.
    pub fn install(&self, example: &str, plugin: &Path) {
        let library = beside(&self.runner, example);
        std::fs::create_dir_all(plugin.parent().unwrap()).unwrap();
        std::fs::copy(&library, plugin)
            .unwrap_or_else(|e| panic!("{}: {e} ({BUILDS})", library.display()));
    }
}

fn beside(runner: &Path, example: &str) -> PathBuf {
    let examples = runner.with_file_name("examples");
    examples.join(example).with_extension("dll")
}

fn look() -> Result<InWine, String> {
    if !crate::wine::is_there() {
        return Err("there is none".into());
    }
    let test = std::env::current_exe().map_err(|e| e.to_string())?;
    let built = |target: &Path| {
        let profiles = ["debug", "release"].into_iter();
        let runners = profiles.map(|profile| {
            let folder = target.join("x86_64-pc-windows-gnu").join(profile);
            folder.join("bae-aex-runner.exe")
        });
        let whole = runners.filter(|runner| beside(runner, "takes_memory").is_file());
        whole.max_by_key(|runner| changed(runner))
    };
    let found = test
        .ancestors()
        .find_map(|target| Some((target, built(target)?)));
    let (target, runner) = found.ok_or_else(|| format!("run {BUILDS} first"))?;
    let sources = ["bae-aex-runner", "bae-aex-host", "bae-ipc"];
    let sources = sources.map(|name| Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name));
    let newest = sources
        .iter()
        .filter_map(|folder| newest_in(&folder.join("src")));
    if newest.max() > changed(&runner) {
        return Err(format!(
            "{} is older than its sources ({BUILDS})",
            runner.display()
        ));
    }
    bae_wine::keep_in(&target.join("in-wine"));
    Ok(InWine { runner })
}

fn changed(file: &Path) -> Option<SystemTime> {
    std::fs::metadata(file).and_then(|m| m.modified()).ok()
}

/// When the newest file in `folder` was changed.
fn newest_in(folder: &Path) -> Option<SystemTime> {
    let entries = std::fs::read_dir(folder).ok()?.flatten();
    let times = entries.map(|entry| match entry.path() {
        path if path.is_dir() => newest_in(&path),
        path => changed(&path),
    });
    times.max().flatten()
}
