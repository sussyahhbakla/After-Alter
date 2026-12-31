//! What the user has set in FX Console, for the window of BAE's that takes its place: the keys
//! it opens with, its shortcuts, favourites and blacklist. Its files are only read. They are in
//! `VideoCopilot` in the user's application data, else in everybody's (as version 1.0.7 writes
//! and reads them on macOS and Windows):
//!
//! - `effects_settings`: a mark of eight bytes, then entries, each its number, the length of
//!   its value and the value; numbers have 32 bits, the least byte first.
//! - `effects_search.txt`: a line for each. `-name` is on the blacklist. The others are
//!   favourites: `name`, `alias = name`, either with ` # name` of what is applied instead.
//! - `effects_shortcuts.txt`: a line for each of up to nine, `label = name`.
//!
//! A name is the effect's as After Effects showed it, in its language; with `$` before it, it
//! is that of a preset's file, without the ending.

use std::collections::HashMap;
use std::path::PathBuf;

use bae_aex_host::stay::{Keys, keys};

/// What the user has set in FX Console ([`super::console_settings`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConsoleSettings {
    /// Its shortcuts in order, at most nine: in its window 1 to 9 apply them.
    pub shortcuts: Vec<ConsoleShortcut>,
    /// The favourites, in order.
    pub favorites: Vec<ConsoleFavorite>,
    /// What its search leaves out.
    pub blacklist: Vec<ConsoleItem>,
    /// Its windows are in light colors.
    pub light: bool,
}

/// An effect or a preset in one of FX Console's lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsoleItem {
    /// The name as it is in FX Console's file: an effect's in the language After Effects had
    /// then, a preset's file without its ending.
    pub name: String,
    /// It is a preset.
    pub preset: bool,
    /// The effect's match name, if BAE knows an effect of that name.
    pub match_name: Option<String>,
}

/// One of FX Console's shortcuts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsoleShortcut {
    /// The letters on its button.
    pub label: String,
    /// What it applies.
    pub item: ConsoleItem,
}

/// One of FX Console's favourites.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsoleFavorite {
    /// The effect or preset.
    pub item: ConsoleItem,
    /// What the user calls it.
    pub alias: Option<String>,
    /// What is applied in its place.
    pub instead: Option<ConsoleItem>,
}

/// The settings; `effects`: the match name of the effect with a name, in small letters.
pub(super) fn settings(effects: &HashMap<String, String>) -> ConsoleSettings {
    let read = |name: &str| {
        let file = folders().into_iter().map(|folder| folder.join(name));
        let file = file.into_iter().find(|file| file.is_file())?;
        Some(String::from_utf8_lossy(&std::fs::read(file).ok()?).into_owned())
    };
    let (search, shortcuts) = (read("effects_search.txt"), read("effects_shortcuts.txt"));
    let lists = settings_in(
        &search.unwrap_or_default(),
        &shortcuts.unwrap_or_default(),
        effects,
    );
    ConsoleSettings {
        light: file().is_some_and(|file| value(&file, COLORS) == Some(1)),
        ..lists
    }
}

fn settings_in(
    search: &str,
    shortcuts: &str,
    effects: &HashMap<String, String>,
) -> ConsoleSettings {
    let item = |name: &str| {
        let name = name.trim();
        let (name, preset) = match name.strip_prefix('$') {
            Some(name) => (name.trim(), true),
            None => (name, false),
        };
        let known = || effects.get(&name.to_lowercase()).cloned();
        (!name.is_empty()).then(|| ConsoleItem {
            name: name.to_owned(),
            preset,
            match_name: if preset { None } else { known() },
        })
    };
    let mut out = ConsoleSettings::default();
    for line in search.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('-') {
            out.blacklist.extend(item(name));
            continue;
        }
        let (alias, rest) = match line.split_once('=') {
            Some((alias, rest)) => (Some(alias.trim()), rest),
            None => (None, line),
        };
        let (name, instead) = match rest.split_once('#') {
            Some((name, instead)) => (name, item(instead)),
            None => (rest, None),
        };
        out.favorites.extend(item(name).map(|item| ConsoleFavorite {
            item,
            alias: alias.filter(|a| !a.is_empty()).map(str::to_owned),
            instead,
        }));
    }
    let shortcut = |line: &str| {
        let (label, name) = line.split_once('=')?;
        let label = label.trim().to_owned();
        item(name).map(|item| ConsoleShortcut { label, item })
    };
    out.shortcuts = shortcuts.lines().filter_map(shortcut).take(9).collect();
    out
}

/// Whether its windows are dark (0) or light.
const COLORS: u32 = 1;
/// Which of its keys the user chose in its settings.
const CHOSEN: u32 = 2;
/// The user's own: the key by the system's number, or one of [`SPACE`] and [`TAB`], and
/// whether each modifier belongs to it.
const KEY: u32 = 8;
const CTRL: u32 = 9;
const ALT: u32 = 10;
const SHIFT: u32 = 11;
const COMMAND: u32 = 12;

const SPACE: i32 = -0x58;
const TAB: i32 = -0x57;

/// The keys it has; those it comes with where nothing else is to be found.
pub(super) fn window_keys() -> Keys {
    let keys = file().map_or_else(|| Some(own()), |bytes| keys_in(&bytes));
    keys.unwrap_or_else(|| {
        tracing::info!("FX Console: its key is none BAE has a name for");
        own()
    })
}

/// Its `effects_settings`.
fn file() -> Option<Vec<u8>> {
    let files = folders().into_iter().map(|at| at.join("effects_settings"));
    std::fs::read(files.into_iter().find(|file| file.is_file())?).ok()
}

fn own() -> Keys {
    Keys {
        ctrl: true,
        key: "Space".into(),
        ..Keys::default()
    }
}

/// Where it keeps its files, the first that has one.
fn folders() -> Vec<PathBuf> {
    #[cfg(windows)]
    let folders =
        ["LOCALAPPDATA", "PROGRAMDATA"].map(|name| Some(PathBuf::from(std::env::var_os(name)?)));
    #[cfg(not(windows))]
    let folders = {
        const SUPPORT: &str = "Library/Application Support";
        let home = std::env::var_os("HOME").map(|home| PathBuf::from(home).join(SUPPORT));
        [home, Some(PathBuf::from("/").join(SUPPORT))]
    };
    let its = |folder: PathBuf| folder.join("VideoCopilot");
    folders.into_iter().flatten().map(its).collect()
}

/// The value of entry `number`, if it is a number. (Of a file that is cut off or another
/// one, what can be read.)
fn value(file: &[u8], number: u32) -> Option<i32> {
    let word = |at: usize| Some(u32::from_le_bytes(*file.get(at..)?.first_chunk()?));
    let mut at = 8;
    loop {
        let (entry, length) = (word(at)?, word(at + 4)? as usize);
        if entry == number {
            return (length == 4)
                .then(|| word(at + 8))
                .flatten()
                .map(|v| v as i32);
        }
        at = at.checked_add(8)?.checked_add(length)?;
    }
}

/// The keys in `file`; none where the key has no name.
fn keys_in(file: &[u8]) -> Option<Keys> {
    let is = |number| value(file, number).is_some_and(|v| v != 0);
    let with = |shift: bool, key: &str| Keys {
        ctrl: !shift,
        shift,
        key: key.into(),
        ..Keys::default()
    };
    Some(match value(file, CHOSEN) {
        Some(1) => with(true, "Space"),
        Some(2) => with(false, "Tab"),
        Some(3) => with(true, "Tab"),
        Some(4) => Keys {
            ctrl: is(CTRL),
            shift: is(SHIFT),
            alt: is(ALT),
            command: is(COMMAND),
            key: match value(file, KEY)? {
                SPACE => "Space".into(),
                TAB => "Tab".into(),
                key => keys::name(key)?,
            },
        },
        _ => own(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with these entries, as it writes one.
    fn file(entries: &[(u32, &[u8])]) -> Vec<u8> {
        let mut file = b"VCCHF\0\0\x01".to_vec();
        for (number, value) in entries {
            file.extend(number.to_le_bytes());
            file.extend((value.len() as u32).to_le_bytes());
            file.extend(*value);
        }
        file
    }

    fn chosen(which: i32, own: &[(u32, i32)]) -> Option<Keys> {
        let which = which.to_le_bytes();
        let own: Vec<_> = own.iter().map(|(n, v)| (*n, v.to_le_bytes())).collect();
        // (In between are others: a folder's path, one byte, eight, none.)
        let mut all = vec![(1, &[0; 4][..]), (CHOSEN, &which[..])];
        all.extend([(3, &b"/Pictures"[..]), (4, &[1][..]), (5, &[7; 8][..])]);
        all.push((7, &[][..]));
        all.extend(own.iter().map(|(n, v)| (*n, &v[..])));
        keys_in(&file(&all))
    }

    #[test]
    fn its_window_keys_are_read() {
        let keys = |keys: Option<Keys>| {
            let keys = keys?;
            let with = [keys.ctrl, keys.shift, keys.alt, keys.command];
            Some((with.map(u8::from), keys.key))
        };
        let is = |with, key: &str| Some((with, key.to_owned()));
        let none = [(KEY, -1), (CTRL, 0), (ALT, 0), (SHIFT, 0), (COMMAND, 0)];
        assert_eq!(keys(chosen(0, &none)), is([1, 0, 0, 0], "Space"));
        assert_eq!(keys(chosen(1, &none)), is([0, 1, 0, 0], "Space"));
        assert_eq!(keys(chosen(2, &none)), is([1, 0, 0, 0], "Tab"));
        assert_eq!(keys(chosen(3, &none)), is([0, 1, 0, 0], "Tab"));
        let g = keys::number("G").unwrap();
        let own = [(KEY, g), (CTRL, 1), (ALT, 1), (SHIFT, 0), (COMMAND, 0)];
        assert_eq!(keys(chosen(4, &own)), is([1, 0, 1, 0], "G"));
        let own = [(KEY, SPACE), (CTRL, 0), (SHIFT, 1), (COMMAND, 1)];
        assert_eq!(keys(chosen(4, &own)), is([0, 1, 0, 1], "Space"));
        // No key of its own yet, or one without a name.
        assert_eq!(keys(chosen(4, &none)), None);
    }

    #[test]
    fn its_lists_are_read() {
        let of = |(name, match_name): (&str, &str)| (name.to_owned(), match_name.to_owned());
        let effects = HashMap::from(
            [
                ("glow", "ADBE Glo2"),
                ("\u{53d1}\u{5149}", "ADBE Glo2"),
                ("tint", "ADBE Tint"),
            ]
            .map(of),
        );
        let effect = |name: &str, match_name: Option<&str>| ConsoleItem {
            name: name.into(),
            preset: false,
            match_name: match_name.map(str::to_owned),
        };
        let preset = |name: &str| ConsoleItem {
            name: name.into(),
            preset: true,
            match_name: None,
        };
        let search = "-Tint\r\n-$Wiggle - scale\n\u{53d1}\u{5149}\nmy glow = Glow # $Soft glow\n\
                      $Drift Over Time\nGone\n\n- \n = \n";
        let shortcuts: String = "GL = Glow\nWI = $Wiggle - scale\nnothing\n".to_owned()
            + &(0..9).map(|n| format!("{n} = Tint\n")).collect::<String>();
        let read = settings_in(search, &shortcuts, &effects);
        let blacklist = [effect("Tint", Some("ADBE Tint")), preset("Wiggle - scale")];
        assert_eq!(read.blacklist, blacklist);
        let favorite = |item, alias: Option<&str>, instead| ConsoleFavorite {
            item,
            alias: alias.map(str::to_owned),
            instead,
        };
        let glow = Some("ADBE Glo2");
        assert_eq!(
            read.favorites,
            [
                favorite(effect("\u{53d1}\u{5149}", glow), None, None),
                favorite(
                    effect("Glow", glow),
                    Some("my glow"),
                    Some(preset("Soft glow"))
                ),
                favorite(preset("Drift Over Time"), None, None),
                favorite(effect("Gone", None), None, None),
            ]
        );
        assert_eq!(read.shortcuts.len(), 9);
        assert_eq!(
            (read.shortcuts[0].label.as_str(), &read.shortcuts[0].item),
            ("GL", &effect("Glow", glow))
        );
        assert_eq!(read.shortcuts[1].item, preset("Wiggle - scale"));
        assert_eq!(settings_in("", "", &effects), ConsoleSettings::default());
    }

    #[test]
    fn another_file_gives_the_keys_it_comes_with() {
        let whole = file(&[(1, &[0; 4][..]), (CHOSEN, &1i32.to_le_bytes()[..])]);
        for end in 0..whole.len() {
            assert_eq!(keys_in(&whole[..end]), Some(own()), "{end}");
        }
        let endless = file(&[(1, &[0; 4][..])])
            .into_iter()
            .chain([3, 0, 0, 0, 255, 255, 255, 255]);
        assert_eq!(keys_in(&endless.collect::<Vec<_>>()), Some(own()));
    }
}
