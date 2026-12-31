//! Which of a Linux' fonts the interface is written in.
//!
//! The Mac and Windows have one font for interfaces, one for each script and one with signs. Here
//! fontconfig answers with a list of all there are, whatever is asked: with few fonts installed the
//! interface was in one for programs' text, and arrows were question marks.

use std::path::{Path, PathBuf};

use fontique::{Collection, FamilyId, GenericFamily, SourceCache};

/// Where the desktop names no font: those that desktops are written in.
const LATIN: &[&str] = &[
    "Noto Sans",
    "Inter",
    "Inter Variable",
    "Cantarell",
    "Adwaita Sans",
    "DejaVu Sans",
    // (With few fonts, fontconfig gives one of any kind for sans serif: Liberation Mono.)
    "Open Sans",
    "Liberation Sans",
];
/// Chinese as it is written in China. (Asked for `zh`, fontconfig may give Japanese forms.)
const CHINESE: &[&str] = &[
    "Noto Sans CJK SC",
    "Source Han Sans CN",
    "Source Han Sans SC",
    "Noto Sans SC",
];
/// Fonts with signs. The first has all of [`NEEDED`].
const SIGNS: &[&str] = &[
    "DejaVu Sans",
    "Noto Sans Math",
    "Noto Sans Symbols",
    "Noto Sans Symbols 2",
    "Noto Sans Symbols2",
    "Symbola",
    "FreeSans",
];
/// The signs in the interface's text that fonts for letters lack, and the box for what no font has.
const NEEDED: &str = "←↑→↓↔↕↳⇧⌃⌘⌥≠≡⋯△▸◂◻";

fn named(collection: &mut Collection, names: &[&str]) -> Option<FamilyId> {
    let mut names = names.iter();
    names.find_map(|name| Some(collection.family_by_name(name)?.id()))
}

/// The font for the interface: the desktop's own, else one of [`LATIN`], else any sans serif.
pub(super) fn latin(collection: &mut Collection) -> Option<FamilyId> {
    let desktop = desktop_font().and_then(|name| named(collection, &[&name]));
    let known = desktop.or_else(|| named(collection, LATIN));
    known.or_else(|| {
        let mut any = collection.generic_families(GenericFamily::SansSerif);
        any.next()
    })
}

pub(super) fn chinese(collection: &mut Collection) -> Option<FamilyId> {
    named(collection, CHINESE)
}

/// Those of `letters` that a font lacks: all when it cannot be read.
fn lacking(
    collection: &mut Collection,
    cache: &mut SourceCache,
    id: FamilyId,
    letters: &[char],
) -> Vec<char> {
    let family = collection.family(id);
    let font = family.as_ref().and_then(|family| family.default_font());
    let file = font.and_then(|font| Some((font.load(Some(cache))?, font.charmap_index())));
    let map = file
        .as_ref()
        .and_then(|(data, map)| map.charmap(data.as_ref()));
    let has = |letter| {
        let glyph = map.as_ref().and_then(|map| map.map(letter));
        glyph.is_some_and(|glyph| glyph != 0)
    };
    letters.iter().copied().filter(|c| !has(*c)).collect()
}

/// Whether the font for Chinese writes Japanese and Korean as well, as Noto Sans CJK does: then
/// there is none to look for.
pub(super) fn writes_all_three(
    collection: &mut Collection,
    cache: &mut SourceCache,
    chinese: Option<FamilyId>,
) -> bool {
    chinese.is_some_and(|id| lacking(collection, cache, id, &['か', 'カ', '・', '한']).is_empty())
}

/// As many of the fonts in [`SIGNS`] as it takes to have all of [`NEEDED`], and the one with emoji.
pub(super) fn signs(
    collection: &mut Collection,
    cache: &mut SourceCache,
) -> Vec<(&'static str, Option<FamilyId>)> {
    let mut slots = ["ui-symbols", "ui-symbols-2", "ui-symbols-3"].into_iter();
    let mut needed: Vec<char> = NEEDED.chars().collect();
    let mut found = Vec::new();
    for name in SIGNS {
        let Some(id) = named(collection, &[name]) else {
            continue;
        };
        let left = lacking(collection, cache, id, &needed);
        if left.len() < needed.len()
            && let Some(slot) = slots.next()
        {
            found.push((slot, Some(id)));
        }
        needed = left;
    }
    // (Without any the log says so.)
    if found.is_empty() {
        found.extend(slots.next().map(|slot| (slot, None)));
    }
    let families: Vec<_> = collection.generic_families(GenericFamily::Emoji).collect();
    let emoji = families.into_iter().find(|id| {
        let name = collection.family_name(*id).unwrap_or("").to_lowercase();
        name.contains("moji") || name.contains("joypixels")
    });
    found.push((super::EMOJI, emoji));
    found
}

/// The family of the interface's font in KDE's settings.
fn desktop_font() -> Option<String> {
    let path = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let own = path("XDG_CONFIG_HOME").filter(|p| p.is_absolute());
    let own = own.or_else(|| Some(path("HOME")?.join(".config")));
    let all = std::env::var("XDG_CONFIG_DIRS").unwrap_or_default();
    let all = if all.is_empty() { "/etc/xdg" } else { &all };
    let folders = own.into_iter().chain(all.split(':').map(PathBuf::from));
    font_in_first(folders)
}

fn font_in_first(folders: impl Iterator<Item = impl AsRef<Path>>) -> Option<String> {
    let mut settings = folders.filter_map(|folder| {
        let file = std::fs::read(folder.as_ref().join("kdeglobals")).ok()?;
        font_of(&String::from_utf8_lossy(&file))
    });
    settings.next()
}

/// `font=Noto Sans,10,-1,5,400,0,0,0,0,0` in the part `[General]`.
fn font_of(settings: &str) -> Option<String> {
    let mut general = false;
    for line in settings.lines().map(str::trim) {
        if line.starts_with('[') {
            general = line == "[General]";
        } else if general
            && let Some((key, font)) = line.split_once('=')
            // (`font[$i]` cannot be changed by the user.)
            && key.split('[').next().map(str::trim) == Some("font")
        {
            let family = font.split(',').next().unwrap_or("").trim();
            return (!family.is_empty()).then(|| family.to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktops_font_is_read_from_its_settings() {
        for (settings, font) in [
            (
                "[General]\nfont=Noto Sans,10,-1,5,50,0,0,0,0,0\n",
                Some("Noto Sans"),
            ),
            (
                "[KDE]\nfont=No\n\n[General]\r\nfixed=Hack,9\r\nfont = Inter,11\r\n",
                Some("Inter"),
            ),
            (
                "[General]\nfont[$i]=IBM Plex Sans,10",
                Some("IBM Plex Sans"),
            ),
            (
                "[General]\nmenuFont=Hack,10\n[WM]\nactiveFont=Hack\nfont=Hack",
                None,
            ),
            ("[General]\nfont=\n", None),
            ("", None),
            ("\u{fffd}[General", None),
        ] {
            assert_eq!(font_of(settings).as_deref(), font, "{settings:?}");
        }
    }

    /// A font for Chinese alone leaves Japanese and Korean to others.
    #[test]
    fn a_font_says_what_it_lacks() {
        let file = include_bytes!("../../../bae-text/tests/fonts/lacking.ttc");
        let mut fonts = Collection::new(fontique::CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        fonts.register_fonts(file.to_vec().into(), None);
        let mut cache = SourceCache::default();
        let chinese = named(&mut fonts, &["BAEFixtureChinese"]).unwrap();
        let left = lacking(&mut fonts, &mut cache, chinese, &['山', '那', '边']);
        assert_eq!(left, ['那']);
        for font in [Some(chinese), None] {
            assert!(!writes_all_three(&mut fonts, &mut cache, font));
        }
    }

    /// The user's settings go before the system's; a file without the font does not count.
    #[test]
    fn the_first_settings_with_a_font_count() {
        let root = std::env::temp_dir().join(format!("bae-kde-fonts-{}", std::process::id()));
        let folders = ["none", "own", "all"].map(|name| root.join(name));
        for (folder, settings) in folders.iter().skip(1).zip([
            "[General]\nColorScheme=BreezeDark\n",
            "[General]\nfont=Noto Sans,10\n",
        ]) {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join("kdeglobals"), settings).unwrap();
        }
        assert_eq!(font_in_first(folders.iter()).as_deref(), Some("Noto Sans"));
        let own = folders[1].join("kdeglobals");
        std::fs::write(own, "[General]\nfont=Inter,10\n").unwrap();
        assert_eq!(font_in_first(folders.iter()).as_deref(), Some("Inter"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
