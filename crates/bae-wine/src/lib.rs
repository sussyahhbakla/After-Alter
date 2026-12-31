//! Wine on Linux: which one there is, the folder a Windows lives in (Wine calls it a prefix),
//! and what a program of Windows is started with. After Effects' plug-ins run in it
//! (`bae-aex-host`), and so do their installers. How it all fits together:
//! `docs/linux/plugins-design.md`.
//!
//! BAE has a prefix of its own and changes none of the user's. A plug-in that was installed
//! into one of theirs runs there: its licence and its settings are there.
//!
//! Empty on other systems.
#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

mod prefix;

pub use prefix::{PREFIX_ENV, Prefix, keep_in};

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// Environment variable with the `wine` to use.
pub const WINE_ENV: &str = "BAE_WINE";

/// Where one is that is not in the PATH: CachyOS' own build beside the usual one
/// (`wine-cachyos-opt`; `wine-cachyos` is in the PATH).
const PLACES: [&str; 1] = ["/opt/wine-cachyos/bin/wine"];

/// A Wine that is installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wine {
    program: PathBuf,
}

impl Wine {
    /// The one BAE uses: [`WINE_ENV`], `wine` in the PATH, or where else there may be one.
    /// Looked for every time: one that was installed while BAE runs is found.
    pub fn find() -> Option<Wine> {
        let named = std::env::var_os(WINE_ENV).filter(|name| !name.is_empty());
        let path = std::env::var_os("PATH").unwrap_or_default();
        found(named, &path, &PLACES.map(Path::new)).map(|program| Wine { program })
    }

    /// The program `wine` itself.
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// What tells it from another one, and from itself before an update.
    pub(crate) fn mark(&self) -> String {
        use std::os::unix::fs::MetadataExt as _;
        let real = std::fs::canonicalize(&self.program).unwrap_or_else(|_| self.program.clone());
        let file = std::fs::metadata(&real);
        let (changed, size) = file.map_or((0, 0), |file| (file.mtime(), file.size()));
        format!("{} {changed} {size}\n", real.display())
    }

    /// `wineserver` of the same Wine: beside it, or in the PATH where `wine` is a link or a
    /// script of a distribution.
    pub(crate) fn server(&self) -> PathBuf {
        let beside = |program: &Path| Some(program.with_file_name("wineserver"));
        let real = std::fs::canonicalize(&self.program).ok();
        let places = [beside(&self.program), real.as_deref().and_then(beside)];
        let there = places.into_iter().flatten().find(|file| is_program(file));
        there.unwrap_or_else(|| "wineserver".into())
    }
}

/// `named`, if there is one, or the first `wine` in the folders of `path`, or of `places`.
fn found(named: Option<OsString>, path: &OsStr, places: &[&Path]) -> Option<PathBuf> {
    if let Some(named) = named {
        let named = PathBuf::from(named);
        if !is_program(&named) {
            tracing::warn!("{WINE_ENV}: {} is no program", named.display());
            return None;
        }
        return Some(named);
    }
    let in_path = std::env::split_paths(path).map(|folder| folder.join("wine"));
    let elsewhere = places.iter().map(|file| file.to_path_buf());
    in_path.chain(elsewhere).find(|file| is_program(file))
}

fn is_program(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn program(folder: &Path, name: &str) -> PathBuf {
        std::fs::create_dir_all(folder).unwrap();
        let file = folder.join(name);
        std::fs::write(&file, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&file, PermissionsExt::from_mode(0o755)).unwrap();
        file
    }

    /// The one the user names, then the first in the PATH, then CachyOS' own.
    #[test]
    fn the_wine_is_looked_for_where_it_may_be() {
        let there = tempfile::tempdir().unwrap();
        let folder = |name: &str| there.path().join(name);
        let own = program(&folder("opt"), "wine");
        let (first, second) = (folder("a"), folder("b"));
        std::fs::create_dir_all(&first).unwrap();
        let path = std::env::join_paths([&first, &second]).unwrap();
        let places = [own.as_path()];
        assert_eq!(found(None, &path, &[]), None);
        assert_eq!(found(None, &path, &places), Some(own.clone()));
        let usual = program(&second, "wine");
        assert_eq!(found(None, &path, &places), Some(usual));
        // (What is no program is passed over.)
        std::fs::write(first.join("wine"), "").unwrap();
        assert_ne!(found(None, &path, &places), Some(first.join("wine")));
        // The user's word counts, also when it is wrong: not some other one behind their back.
        let named = program(&folder("c"), "wine-tkg");
        let says = |file: &Path| Some(file.as_os_str().to_owned());
        assert_eq!(found(says(&named), &path, &places), Some(named));
        assert_eq!(found(says(&folder("c/none")), &path, &places), None);
    }

    /// The server is that of the same Wine, wherever a link to it is.
    #[test]
    fn the_server_is_beside_the_wine_or_what_it_links_to() {
        let there = tempfile::tempdir().unwrap();
        let wine = program(&there.path().join("opt/bin"), "wine");
        let link = there.path().join("wine");
        std::os::unix::fs::symlink(&wine, &link).unwrap();
        let of = |program: &Path| Wine {
            program: program.to_owned(),
        };
        assert_eq!(of(&wine).server(), Path::new("wineserver"));
        let server = program_beside(&wine);
        assert_eq!(of(&wine).server(), server);
        assert_eq!(of(&link).server(), std::fs::canonicalize(&server).unwrap());
    }

    fn program_beside(wine: &Path) -> PathBuf {
        program(wine.parent().unwrap(), "wineserver")
    }
}
