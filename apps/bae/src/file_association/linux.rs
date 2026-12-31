//! Linux: which program opens a type of file is the desktop's to know, and `xdg-mime` asks and tells
//! every desktop. It writes into the user's settings, so only when they press the button.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use bae_platform::system::output_within;

use super::AepDefault;

/// BAE's entry in the menu of programs (`assets/linux`).
const ENTRY: &str = "io.github.felixdad.bae.desktop";
/// After Effects' projects (`assets/linux/io.github.felixdad.bae.xml`): `.aep` and `.aet`, `.aepx`.
const TYPES: [&str; 2] = [
    "application/x-after-effects-project",
    "application/x-after-effects-project+xml",
];
/// It asks other programs in its turn.
const PATIENCE: Duration = Duration::from_secs(20);

fn xdg_mime(arguments: &[&str]) -> Option<String> {
    let mut command = Command::new("xdg-mime");
    match output_within(command.args(arguments), PATIENCE) {
        Ok((ended, said)) if ended.success() => {
            Some(String::from_utf8_lossy(&said).trim().to_owned())
        }
        Ok((ended, _)) => {
            tracing::warn!("xdg-mime {}: {ended}", arguments.join(" "));
            None
        }
        Err(error) => {
            tracing::warn!("xdg-mime {}: {error}", arguments.join(" "));
            None
        }
    }
}

pub(super) fn query() -> AepDefault {
    match xdg_mime(&["query", "default", TYPES[0]]) {
        Some(entry) => described(&entry, &folders(|name| std::env::var_os(name))),
        // (Nothing can be asked, so nothing can be set.)
        None => AepDefault::default(),
    }
}

pub(super) fn set_default() {
    let [aep, aepx] = TYPES;
    if xdg_mime(&["default", ENTRY, aep, aepx]).is_some() {
        tracing::info!("After Effects projects open in BAE now");
    }
}

/// Where programs have their entries, the user's own first (the XDG base directories).
fn folders(variable: impl Fn(&str) -> Option<std::ffi::OsString>) -> Vec<PathBuf> {
    let set = |name| variable(name).filter(|value| !value.is_empty());
    let own = set("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(set("HOME")?).join(".local/share")));
    let shared = set("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let folders = own.into_iter().chain(std::env::split_paths(&shared));
    folders.map(|folder| folder.join("applications")).collect()
}

/// What Preferences say of the default program `entry` (empty: none).
fn described(entry: &str, folders: &[PathBuf]) -> AepDefault {
    let file = |entry: &str| {
        let mut files = folders.iter().map(|folder| folder.join(entry));
        files.find(|file| file.is_file())
    };
    let name = file(entry).and_then(|file| name_in(&file));
    let id = || entry.strip_suffix(".desktop").unwrap_or(entry).to_owned();
    AepDefault {
        app: name.unwrap_or_else(id),
        is_bae: entry == ENTRY,
        // (Not for a BAE that somebody runs from a folder: the desktop does not know it.)
        can_set_bae: file(ENTRY).is_some(),
        ..AepDefault::default()
    }
}

/// The name a program's entry gives it, in the user's language if it has one.
fn name_in(file: &Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let lines = text
        .lines()
        .skip_while(|line| line.trim() != "[Desktop Entry]");
    let lines: Vec<_> = lines
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .collect();
    let value = |key: &str| {
        let mut pairs = lines.iter().filter_map(|line| line.split_once('='));
        let (_, value) = pairs.find(|(name, _)| name.trim() == key)?;
        Some(value.trim().to_owned()).filter(|value| !value.is_empty())
    };
    let chinese = bae_ui::i18n::lang() == bae_ui::i18n::Lang::Zh;
    let own = chinese.then(|| value("Name[zh_CN]")).flatten();
    own.or_else(|| value("Name"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_program_is_named() {
        let folder = tempfile::tempdir().unwrap();
        let (own, shared) = (folder.path().join("own"), folder.path().join("shared"));
        let folders = [own.clone(), shared.clone()];
        let write = |folder: &Path, entry: &str, text: &str| {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join(entry), text).unwrap();
        };
        // Nothing is the default, and BAE is not in the menu.
        assert_eq!(described("", &folders), AepDefault::default());

        write(
            &shared,
            "org.kde.okular.desktop",
            "# a comment\n[Desktop Entry]\nExec=okular\nName=Okular\nName[de]=Okular!\n[Desktop Action a]\nName=Other\n",
        );
        let other = described("org.kde.okular.desktop", &folders);
        assert_eq!((other.app.as_str(), other.is_bae), ("Okular", false));
        assert_eq!(other.buttons(), (false, false));

        let entry = include_str!("../../../../assets/linux/io.github.felixdad.bae.desktop");
        write(&shared, ENTRY, entry);
        assert_eq!(
            described("org.kde.okular.desktop", &folders).buttons(),
            (true, false)
        );
        let ours = described(ENTRY, &folders);
        assert_eq!((ours.app.as_str(), ours.is_bae), ("BetterEffects", true));
        assert_eq!(ours.buttons(), (false, false));
        // The user's own entry counts before the system's.
        write(&own, ENTRY, "[Desktop Entry]\nName=Mine\n");
        assert_eq!(described(ENTRY, &folders).app, "Mine");
        // One that is gone is named by its file, and so is one without a name.
        assert_eq!(described("gone.desktop", &folders).app, "gone");
        write(&own, "mute.desktop", "[Desktop Entry]\nName=\n");
        assert_eq!(described("mute.desktop", &folders).app, "mute");
    }

    /// The types are those BAE's entry and its file types name.
    #[test]
    fn the_types_are_bae_s() {
        let entry = include_str!("../../../../assets/linux/io.github.felixdad.bae.desktop");
        let types = include_str!("../../../../assets/linux/io.github.felixdad.bae.xml");
        for kind in TYPES {
            assert!(entry.contains(&format!("{kind};")), "{kind}");
            assert!(types.contains(&format!("type=\"{kind}\"")), "{kind}");
        }
    }

    #[test]
    fn entries_are_where_the_desktop_has_them() {
        let of = |set: &'static [(&str, &str)]| {
            folders(move |name| {
                let found = set.iter().find(|(key, _)| *key == name);
                found.map(|(_, value)| value.into())
            })
        };
        let paths = |all: &[&str]| all.iter().map(PathBuf::from).collect::<Vec<_>>();
        let usual = [
            "/home/a/.local/share/applications",
            "/usr/local/share/applications",
            "/usr/share/applications",
        ];
        assert_eq!(
            of(&[("HOME", "/home/a"), ("XDG_DATA_DIRS", "")]),
            paths(&usual)
        );
        assert_eq!(
            of(&[("XDG_DATA_HOME", "/d"), ("XDG_DATA_DIRS", "/x:/y")]),
            paths(&["/d/applications", "/x/applications", "/y/applications"])
        );
    }
}
