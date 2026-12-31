//! What the files of a package may be and may be called, and its fingerprint.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use bae_model::ColdSort as _;
use bae_plugin::contents::{has_a_use, is_litter, is_plain};
use bae_update::signature::{measure, to_hex};
use sha2::{Digest as _, Sha256};

use crate::Problem;

/// All files of a package together.
pub const MOST_BYTES: u64 = 256 << 20;
pub const MOST_FILES: usize = 4096;
/// Everything in the folder `root` that is of the package, in order. Fails for what may not be
/// in one.
pub fn list(root: &Path) -> Result<Vec<(String, PathBuf)>, Problem> {
    let mut found = Vec::new();
    let mut folders = vec![(String::new(), root.to_owned())];
    while let Some((below, folder)) = folders.pop() {
        for entry in fs::read_dir(&folder)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                let name = entry.file_name().to_string_lossy().into_owned();
                return Err(Problem::Name(name));
            };
            if is_litter(&name) {
                continue;
            }
            let name = format!("{below}{name}");
            // (Of a link: not of what it leads to.)
            let kind = entry.file_type()?;
            if kind.is_dir() {
                folders.push((format!("{name}/"), entry.path()));
            } else if !kind.is_file() || !has_a_use(&name) {
                return Err(Problem::File(name));
            } else if !is_plain(&name) {
                return Err(Problem::Name(name));
            } else {
                found.push((name, entry.path()));
            }
            if found.len() > MOST_FILES {
                return Err(Problem::TooLarge);
            }
        }
    }
    found.cold_sort();
    let mut names = BTreeSet::new();
    for (name, _) in &found {
        if !names.insert(name.to_lowercase()) {
            return Err(Problem::Name(name.clone()));
        }
    }
    Ok(found)
}

/// Deletes what [`list`] passes over: nothing is installed that is not in the fingerprint. From the
/// `source` of a repository also what no plug-in has a use for: its author works on it with that.
pub fn sweep(folder: &Path, source: bool) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let (path, name) = (entry.path(), entry.file_name());
        let name = name.to_string_lossy();
        match entry.file_type()?.is_dir() {
            true if is_litter(&name) => fs::remove_dir_all(&path)?,
            true => {
                sweep(&path, source)?;
                // (Only an empty one goes.)
                let _ = fs::remove_dir(&path);
            }
            false if is_litter(&name) || (source && !has_a_use(&name)) => fs::remove_file(&path)?,
            false => {}
        }
    }
    Ok(())
}

/// The names in a zip, before anything of it is written: whether it is a package and in which
/// folder of it that is.
pub fn inside(zip: &Path) -> Result<Option<String>, Problem> {
    let unreadable = |e: &dyn std::fmt::Display| Problem::Unreadable(e.to_string());
    let archive = bae_model::project::open_zip(fs::File::open(zip)?).map_err(|e| unreadable(&e))?;
    if archive.len() > MOST_FILES {
        return Err(Problem::TooLarge);
    }
    let mut names = Vec::new();
    for name in archive.file_names() {
        names.push(name.map_err(|e| unreadable(&e))?.replace('\\', "/"));
    }
    let manifest = bae_plugin::manifest::MANIFEST_FILE;
    if names.iter().any(|n| n == manifest) {
        return Ok(None);
    }
    let mut folders = names.iter().filter_map(|name| {
        let (folder, file) = name.split_once('/')?;
        (file == manifest && !is_litter(folder)).then(|| folder.to_owned())
    });
    match (folders.next(), folders.next()) {
        (Some(folder), None) => Ok(Some(folder)),
        _ => Err(Problem::NotAPackage),
    }
}

/// What the files are, all of them together. Two packages with the same are the same, whether
/// they came as a folder or in whichever zip.
pub fn fingerprint(files: &[(String, PathBuf)]) -> io::Result<(String, u64)> {
    let (mut hasher, mut size) = (Sha256::new(), 0);
    for (name, path) in files {
        let (length, sha256) = measure(path)?;
        hasher.update(format!("{length} {sha256} {name}\n"));
        size += length;
    }
    Ok((to_hex(&hasher.finalize()), size))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_ones_every_system_has() {
        for good in [
            "a.wgsl",
            "locales/zh-CN.toml",
            "预设/柔和.baepreset",
            "comet.png",
        ] {
            assert!(is_plain(good), "{good}");
        }
        let long = format!("{}.png", "x".repeat(140));
        for bad in [
            "../a.png",
            "/a.png",
            "a\\b.png",
            "C:a.png",
            "nul.png",
            "x/COM1.txt",
            "a?.png",
            "a .",
            "a./b.png",
            "a\u{7}.png",
            &long,
        ] {
            assert!(!is_plain(bad), "{bad}");
        }
    }

    #[test]
    fn a_package_has_nothing_that_runs_by_itself() {
        for good in [
            "bae-plugin.toml",
            "LICENSE",
            "docs/README.md",
            "panel/index.html",
            "panel/style.css",
            "a/B.PNG",
            "x.baepreset",
        ] {
            assert!(has_a_use(good), "{good}");
        }
        for bad in [
            "a.exe",
            "a.dll",
            "liba.dylib",
            "a.so",
            "a.aex",
            "run.sh",
            "a.bat",
            "a.jsxbin",
            "a.png.exe",
            "program",
            "a.hta",
        ] {
            assert!(!has_a_use(bad), "{bad}");
        }
    }
}
