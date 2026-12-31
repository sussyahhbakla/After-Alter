//! Preferences > Audio > Settings... on Linux: the desktop's own page for its sound.

use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type Page = (PathBuf, &'static [&'static str]);

/// KDE's page, GNOME's, or the mixer that people have elsewhere.
const PAGES: [(&str, &[&str]); 3] = [
    ("systemsettings", &["kcm_pulseaudio"]),
    ("gnome-control-center", &["sound"]),
    ("pavucontrol", &[]),
];

/// The first of them that is installed.
fn page(path: &OsStr) -> Option<Page> {
    let folders: Vec<PathBuf> = std::env::split_paths(path).collect();
    PAGES.iter().find_map(|(name, page)| {
        let mut programs = folders.iter().map(|folder| folder.join(name));
        Some((programs.find(|program| can_run(program))?, *page))
    })
}

fn can_run(program: &Path) -> bool {
    let is = program.metadata();
    is.is_ok_and(|is| is.is_file() && is.permissions().mode() & 0o111 != 0)
}

fn installed() -> Option<Page> {
    page(&std::env::var_os("PATH")?)
}

/// Whether there is something to open.
pub fn there() -> bool {
    installed().is_some()
}

pub fn open() {
    let Some(page) = installed() else {
        return;
    };
    let _ = std::thread::Builder::new()
        .name("bae-sound-page".into())
        .spawn(move || run(&page));
}

/// Until it is closed: it would stay in the list of processes.
fn run((program, page): &Page) {
    let mut command = Command::new(program);
    command.args(*page).stdin(Stdio::null());
    command.stdout(Stdio::null()).stderr(Stdio::null());
    if let Err(error) = command.status() {
        tracing::warn!(%error, "Could not open the sound settings: {}", program.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktops_sound_page_is_opened() {
        let dir = tempfile::tempdir().unwrap();
        let [first, second] = ["first", "second"].map(|name| dir.path().join(name));
        let path = std::env::join_paths([&first, &second]).unwrap();
        let put = |folder: &Path, name: &str, mode| {
            let program = folder.join(name);
            std::fs::create_dir_all(folder).unwrap();
            let said = program.with_extension("said");
            let script = format!("#!/bin/sh\necho \"$@\" > '{}'\n", said.display());
            std::fs::write(&program, script).unwrap();
            let mode = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(&program, mode).unwrap();
            (program, said)
        };
        assert_eq!(page(&path), None);
        assert_eq!(page(OsStr::new("")), None);
        // (Not a program.)
        put(&first, "pavucontrol", 0o644);
        assert_eq!(page(&path), None);
        let (mixer, _) = put(&second, "pavucontrol", 0o755);
        assert_eq!(page(&path), Some((mixer, &[][..])));
        let (settings, said) = put(&second, "systemsettings", 0o755);
        let kde = page(&path).unwrap();
        assert_eq!(kde.0, settings);
        run(&kde);
        assert_eq!(std::fs::read_to_string(said).unwrap(), "kcm_pulseaudio\n");
    }
}
