//! The loops of everything we list in the market ourselves have limits that are found: a rule that
//! is too strict for those is too strict for everybody. (Those of the built-in effects are looked
//! at in `bae-effects`.)

use std::fs;
use std::path::{Path, PathBuf};

use bae_plugin::{DirSource, Package};

fn packages(folder: &str) -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
    let entries = fs::read_dir(&folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
    let paths = entries.map(|e| e.unwrap().path());
    paths
        .filter(|p| p.join("bae-plugin.toml").is_file())
        .collect()
}

#[test]
fn ours_all_end() {
    let (mut effects, mut faults) = (0, String::new());
    for (folder, at_least) in [("../../plugins/market", 19), ("../../plugins/examples", 3)] {
        let packages = packages(folder);
        assert!(packages.len() >= at_least, "{folder}: {}", packages.len());
        for path in packages {
            let package = Package::load(&DirSource::new(&path)).unwrap();
            effects += package.effects.len();
            for fault in package.check_loops() {
                faults += &format!("{}: {fault}\n", package.id());
            }
        }
    }
    assert!(faults.is_empty(), "of {effects} effects:\n{faults}");
}
