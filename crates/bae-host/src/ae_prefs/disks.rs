//! After Effects' settings where an After Effects of another system left them: on a disk of
//! Windows or of a Mac that is in this computer, and in the folders Wine takes for a disk.
//! Everything here only reads.

use std::path::{Path, PathBuf};

use bae_model::asset::{Shares, elsewhere};

use super::{AfterEffects, all_in, folders, name, newest_first};

/// The settings of all of Adobe's programs in a user's folder, on Windows and on a Mac.
const ADOBE: [&str; 2] = ["AppData/Roaming/Adobe", "Library/Preferences/Adobe"];

/// The settings in `chosen`: a disk of Windows or of a Mac, its `Users`, the folder of one of
/// them, or a Wine's. Goes straight there, without a look at the rest of the disk.
pub(super) fn on_disk(chosen: &Path) -> Vec<AfterEffects> {
    let mut homes = folders(chosen);
    homes.push(chosen.to_owned());
    for disk in ["", "drive_c", "pfx/drive_c"] {
        let mut users = folders(&chosen.join(disk));
        users.retain(|f| name(f).eq_ignore_ascii_case("users"));
        homes.extend(users.iter().flat_map(|users| folders(users)));
    }
    let of_homes = homes
        .iter()
        .flat_map(|home| ADOBE.map(|adobe| home.join(adobe)));
    // (Of a user's folder only a part was copied.)
    let parts = ["Roaming/Adobe", "Adobe"].map(|part| chosen.join(part));
    let mut all = Vec::new();
    for adobe in of_homes.chain(parts) {
        all.extend(all_in(&adobe, false));
    }
    told_apart(&mut all);
    newest_first(&mut all);
    all
}

/// Where several have the same name, each says whose it is.
fn told_apart(all: &mut [AfterEffects]) {
    let names: Vec<String> = all.iter().map(|ae| ae.name.clone()).collect();
    for ae in all {
        let several = names.iter().filter(|name| **name == ae.name).count() > 1;
        let mut above = ae.folder.ancestors();
        let part = above.find(|f| matches!(name(f), "AppData" | "Library"));
        if let Some(user) = part.and_then(Path::parent).filter(|_| several) {
            ae.name = format!("{}, {}", ae.name, name(user));
        }
    }
}

/// Folders in the user's in which every folder is a Wine of its own, and who puts them there.
#[cfg(target_os = "linux")]
const WINES: [(&str, &str); 7] = [
    ("Wine", ".local/share/wineprefixes"),
    ("Lutris", "Games"),
    ("Bottles", ".local/share/bottles/bottles"),
    (
        "Bottles",
        ".var/app/com.usebottles.bottles/data/bottles/bottles",
    ),
    ("Proton", ".local/share/Steam/steamapps/compatdata"),
    (
        "Proton",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/compatdata",
    ),
    ("CrossOver", ".cxoffice"),
];

/// The After Effects that have left their settings on the disks of this computer, the newest
/// first; the name says where each is. Takes as long as the disks do: not on the UI thread.
#[cfg(target_os = "linux")]
pub fn on_other_disks() -> Vec<AfterEffects> {
    let mounts = bae_platform::mounts::mounted();
    let disks = mounts.iter().filter(|m| !m.remote);
    let mut places: Vec<(String, PathBuf)> = disks.map(|m| (m.name(), m.path.clone())).collect();
    let own = std::env::var_os("WINEPREFIX").filter(|own| !own.is_empty());
    places.extend(own.map(|own| ("Wine".to_owned(), own.into())));
    if let Some(home) = bae_platform::dirs::home_dir() {
        places.extend(wines(&home));
    }
    in_places(&places)
}

/// The Wines in the folder `home` of a user.
#[cfg(target_os = "linux")]
fn wines(home: &Path) -> Vec<(String, PathBuf)> {
    let mut found = vec![("Wine".to_owned(), home.join(".wine"))];
    for (program, at) in WINES {
        let each = folders(&home.join(at)).into_iter();
        found.extend(each.map(|wine| (format!("{program}: {}", name(&wine)), wine)));
    }
    found
}

#[cfg(target_os = "linux")]
fn in_places(places: &[(String, PathBuf)]) -> Vec<AfterEffects> {
    // (Links lead to the same one by several ways.)
    let mut seen = std::collections::HashSet::new();
    let mut all = Vec::new();
    for (place, path) in places {
        for mut ae in on_disk(path) {
            if seen.insert(std::fs::canonicalize(&ae.folder).unwrap_or(ae.folder.clone())) {
                ae.name = format!("{}, {place}", ae.name);
                all.push(ae);
            }
        }
    }
    newest_first(&mut all);
    all
}

impl AfterEffects {
    /// Where the file is that its settings have at `path`: on the disk they are on themselves,
    /// if that has it, or where the footage of another computer would be. Blocks on the disks.
    pub fn file(&self, path: &str) -> Option<PathBuf> {
        let plain = PathBuf::from(path);
        if plain.is_file() || !cfg!(target_os = "linux") {
            return Some(plain).filter(|p| p.is_file());
        }
        // `C:\Users\Joe\film.aep`, `/Users/joe/film.aep`: their disk is where `Users` is.
        let users = |f: &&Path| name(f).eq_ignore_ascii_case("users");
        let disk = self.folder.ancestors().find(users).and_then(Path::parent);
        let rest = match path.as_bytes() {
            [b'C' | b'c', b':', b'\\' | b'/', ..] => path.get(3..),
            _ => path.strip_prefix('/').filter(|p| p.starts_with("Users/")),
        };
        let own = disk.zip(rest).and_then(|(disk, rest)| {
            let path = disk.join(rest.replace('\\', "/"));
            bae_model::asset::on_disk(&path).filter(|p| p.is_file())
        });
        own.or_else(|| elsewhere(path, 0, None, Shares::InTime))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings of the After Effects `version` in the folder `at`.
    fn put(at: PathBuf, version: &str) {
        let folder = at.join("After Effects").join(version);
        std::fs::create_dir_all(&folder).unwrap();
        let file = format!("Adobe After Effects {version} Prefs.txt");
        std::fs::write(folder.join(file), "# Text File Version 1.1\r").unwrap();
    }

    fn names(all: &[AfterEffects]) -> Vec<&str> {
        assert!(all.iter().all(|ae| !ae.here));
        all.iter().map(|ae| &*ae.name).collect()
    }

    /// A whole disk, and what of it somebody may choose: straight to where the settings are.
    #[test]
    fn the_settings_on_a_disk_of_another_system_are_found() {
        let root = tempfile::tempdir().unwrap();
        let disk = root.path().join("disk");
        put(disk.join("Users/Joe/AppData/Roaming/Adobe"), "26.2");
        std::fs::create_dir_all(disk.join("Users/Public/Documents")).unwrap();
        for chosen in [
            "",
            "Users",
            "Users/Joe",
            "Users/Joe/AppData",
            "Users/Joe/AppData/Roaming",
        ] {
            let found = on_disk(&disk.join(chosen));
            assert_eq!(names(&found), ["After Effects 2026 (26.2)"], "{chosen}");
        }
        assert!(on_disk(&disk.join("Users/Public")).is_empty());
        assert!(on_disk(&disk.join("none")).is_empty());
        // Two users of a Mac: each says whose it is.
        let mac = root.path().join("Macintosh HD");
        put(mac.join("Users/anna/Library/Preferences/Adobe"), "26.2");
        put(mac.join("Users/joe/Library/Preferences/Adobe"), "26.2");
        put(mac.join("Users/joe/Library/Preferences/Adobe"), "18.4");
        assert_eq!(
            names(&on_disk(&mac)),
            [
                "After Effects 2026 (26.2), anna",
                "After Effects 2026 (26.2), joe",
                "After Effects 2021 (18.4)",
            ]
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_settings_in_a_wine_say_where_they_are() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let users = "drive_c/users/me/AppData/Roaming/Adobe";
        put(home.join(".wine").join(users), "18.4");
        put(home.join("Games/after-effects").join(users), "24.0");
        let bottles = home.join(".local/share/bottles/bottles");
        put(bottles.join("Adobe").join(users), "26.2");
        let proton = home.join(".local/share/Steam/steamapps/compatdata/42/pfx");
        put(proton.join(users), "25.6");
        // By another way the same one.
        std::os::unix::fs::symlink(bottles.join("Adobe"), bottles.join("again")).unwrap();
        std::fs::create_dir_all(home.join("Games/chess")).unwrap();
        let found = in_places(&wines(home));
        assert_eq!(
            names(&found),
            [
                "After Effects 2026 (26.2), Bottles: Adobe",
                "After Effects 2025 (25.6), Proton: 42",
                "After Effects 2024 (24.0), Lutris: after-effects",
                "After Effects 2021 (18.4), Wine",
            ]
        );
        // What Wine calls `C:` is the disk its settings are on.
        let film = bottles.join("Adobe/drive_c/users/me/Desktop/Film.aep");
        std::fs::create_dir_all(film.parent().unwrap()).unwrap();
        std::fs::write(&film, "").unwrap();
        let file = |path: &str| found[0].file(path);
        assert_eq!(file(r"C:\users\me\Desktop\Film.aep").as_ref(), Some(&film));
        assert_eq!(file(r"c:\Users\me\desktop\film.AEP").as_ref(), Some(&film));
        assert_eq!(file(film.to_str().unwrap()).as_ref(), Some(&film));
        assert_eq!(file(r"C:\users\me\Desktop\Other.aep"), None);
        assert_eq!(file(r"E:\users\me\Desktop\Film.aep"), None);
    }
}
