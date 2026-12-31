//! Which of a Linux' fonts the interface is written in.
//!
//! The Mac and Windows have one font for interfaces, one for each script and one with signs. Here
//! fontconfig answers with a list of all there are, whatever is asked: with few fonts installed the
//! interface was in one for programs' text, and arrows were question marks. Some of them, for
//! terminals, are bitmaps, which are not drawn here: not a letter could be read.

use std::path::{Path, PathBuf};

use fontique::{Collection, FallbackKey, FamilyId, GenericFamily, Language, Script, SourceCache};
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider, Tag};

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
/// Scripts of names (of layers, files, folders) that the fonts for Latin letters and Chinese may lack:
/// where the interface's font for each goes, ending with a language that is written in it; and a letter.
const SCRIPTS: &[(&str, &[u8; 4], char)] = &[
    ("ui-el", b"Grek", 'α'),
    ("ui-ru", b"Cyrl", 'я'),
    ("ui-ar", b"Arab", 'ب'),
    ("ui-he", b"Hebr", 'א'),
    ("ui-th", b"Thai", 'ก'),
    ("ui-hi", b"Deva", 'क'),
    ("ui-bn", b"Beng", 'ক'),
    ("ui-pa", b"Guru", 'ਕ'),
    ("ui-gu", b"Gujr", 'ક'),
    ("ui-or", b"Orya", 'କ'),
    ("ui-ta", b"Taml", 'க'),
    ("ui-te", b"Telu", 'క'),
    ("ui-kn", b"Knda", 'ಕ'),
    ("ui-ml", b"Mlym", 'ക'),
    ("ui-si", b"Sinh", 'ක'),
    ("ui-lo", b"Laoo", 'ກ'),
    ("ui-km", b"Khmr", 'ក'),
    ("ui-my", b"Mymr", 'က'),
    ("ui-bo", b"Tibt", 'ཀ'),
    ("ui-ka", b"Geor", 'ა'),
    ("ui-hy", b"Armn", 'ա'),
    ("ui-am", b"Ethi", 'አ'),
];

/// A rule of the user's can put one font before all others, as some do for emoji. Then every font is
/// listed, and only that one is found by its name: the others are read from their folders.
pub(super) fn find_hidden(collection: &mut Collection) {
    let listed = LATIN.iter().find(|n| collection.family_id(n).is_some());
    if listed.is_some_and(|name| collection.family_by_name(name).is_none()) {
        collection.load_fonts_from_paths(folders());
    }
}

/// Where fonts are installed.
fn folders() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    let data = data.filter(|p| p.is_absolute());
    let data = data.or_else(|| Some(home.as_ref()?.join(".local/share")));
    let all = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let all = match all.is_empty() {
        true => "/usr/local/share:/usr/share",
        false => &all,
    };
    let all = data.into_iter().chain(all.split(':').map(PathBuf::from));
    let folders = all.map(|folder| folder.join("fonts"));
    folders.chain(home.map(|h| h.join(".fonts"))).collect()
}

fn named(collection: &mut Collection, names: &[&str]) -> Option<FamilyId> {
    let mut names = names.iter();
    names.find_map(|name| Some(collection.family_by_name(name)?.id()))
}

/// The families of a list of the system's, by their names: see [`find_hidden`].
fn found(collection: &mut Collection, listed: Vec<FamilyId>) -> impl Iterator<Item = FamilyId> {
    listed.into_iter().filter_map(|id| {
        let name = collection.family_name(id)?.to_owned();
        named(collection, &[&name])
    })
}

/// What `ask` finds in the regular face of a family; `None`: it cannot be read.
fn ask<T>(
    collection: &mut Collection,
    cache: &mut SourceCache,
    id: FamilyId,
    ask: impl FnOnce(&FontRef<'_>) -> T,
) -> Option<T> {
    let family = collection.family(id)?;
    let font = family.default_font()?;
    let data = font.load(Some(cache))?;
    let file = FontRef::from_index(data.as_ref(), font.index()).ok()?;
    Some(ask(&file))
}

/// Those of `letters` that a font lacks, or has no outline for: all when it cannot be read.
fn lacking(
    collection: &mut Collection,
    cache: &mut SourceCache,
    id: FamilyId,
    letters: &[char],
) -> Vec<char> {
    let left = ask(collection, cache, id, |font| {
        let map = font.charmap();
        let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
        let draws = |letter: &char| {
            let glyph = map.map(*letter).filter(|glyph| glyph.to_u32() != 0);
            let bounds = glyph.and_then(|glyph| metrics.bounds(glyph));
            bounds.is_some_and(|b| b.y_max > b.y_min)
        };
        letters.iter().copied().filter(|c| !draws(c)).collect()
    });
    left.unwrap_or_else(|| letters.to_vec())
}

/// Whether a font has the letters to read the interface in; and whether it is made for reading, not for
/// programs' text, whose letters are all as wide: with such a one words run out of their fields.
fn is_for_reading(collection: &mut Collection, cache: &mut SourceCache, id: FamilyId) -> [bool; 2] {
    let letters = lacking(collection, cache, id, &['a', 'A', '0']).is_empty();
    let all_as_wide = ask(collection, cache, id, |font| {
        let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
        let width = |c| metrics.advance_width(font.charmap().map(c)?);
        width('i') == width('W')
    });
    [letters, letters && all_as_wide == Some(false)]
}

/// The font for the interface: the desktop's own, else one of [`LATIN`], else any sans serif.
pub(super) fn latin(collection: &mut Collection, cache: &mut SourceCache) -> Option<FamilyId> {
    latin_beside(collection, cache, desktop_font())
}

fn latin_beside(
    collection: &mut Collection,
    cache: &mut SourceCache,
    desktop: Option<String>,
) -> Option<FamilyId> {
    for name in desktop
        .iter()
        .map(String::as_str)
        .chain(LATIN.iter().copied())
    {
        if let Some(id) = named(collection, &[name])
            && is_for_reading(collection, cache, id)[1]
        {
            return Some(id);
        }
    }
    let any: Vec<_> = collection
        .generic_families(GenericFamily::SansSerif)
        .collect();
    let any: Vec<_> = found(collection, any).collect();
    // (One for programs' text is better than none.)
    let mut readable = None;
    for id in any {
        let [letters, good] = is_for_reading(collection, cache, id);
        if good {
            return Some(id);
        }
        readable = readable.or(letters.then_some(id));
    }
    readable
}

pub(super) fn chinese(collection: &mut Collection) -> Option<FamilyId> {
    named(collection, CHINESE)
}

/// The fonts for those of [`SCRIPTS`] that none of `chosen` has.
pub(super) fn others(
    collection: &mut Collection,
    cache: &mut SourceCache,
    chosen: &[FamilyId],
) -> Vec<(&'static str, Option<FamilyId>)> {
    let mut left: Vec<char> = SCRIPTS.iter().map(|(.., letter)| *letter).collect();
    for id in chosen {
        left = lacking(collection, cache, *id, &left);
    }
    let mut others = Vec::new();
    for (slot, script, letter) in SCRIPTS {
        if !left.contains(letter) {
            continue;
        }
        let language = slot.rsplit('-').next();
        let language = language.and_then(|language| Language::parse(language).ok());
        let key = FallbackKey::new(Script::from_bytes(**script), language.as_ref());
        let listed: Vec<_> = collection.fallback_families(key).collect();
        for id in found(collection, listed).collect::<Vec<_>>() {
            let lacks = lacking(collection, cache, id, &left);
            if !lacks.contains(letter) {
                others.push((*slot, Some(id)));
                left = lacks;
                break;
            }
        }
    }
    others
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
    let listed: Vec<_> = collection.generic_families(GenericFamily::Emoji).collect();
    let families: Vec<_> = self::found(collection, listed).collect();
    let emoji = families.into_iter().find(|id| {
        let name = collection.family_name(*id).unwrap_or("").to_lowercase();
        let is_one = name.contains("moji") || name.contains("joypixels");
        // (Those in `SVG ` are not drawn.)
        is_one
            && ask(collection, cache, *id, |font| {
                let mut tables = [b"CBDT", b"COLR", b"sbix"].into_iter();
                tables.any(|table| font.table_data(Tag::new(table)).is_some())
            }) == Some(true)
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
#[path = "../../../bae-text/tests/fonts/made.rs"]
mod made;

#[cfg(test)]
mod tests {
    use super::made::Made;
    use super::*;

    fn nothing() -> Collection {
        Collection::new(fontique::CollectionOptions {
            shared: false,
            system_fonts: false,
        })
    }

    /// One for terminals, or with a KDE that shows its texts in one for programs, is only taken where
    /// there is no other.
    #[test]
    fn the_interface_is_in_a_font_made_for_reading() {
        let made = |family, narrow, empty| Made {
            family,
            postscript_name: family,
            weight: 400,
            size: [600, 700],
            narrow,
            empty,
            ..Made::default()
        };
        let text = made("Text", "il", false);
        let programs = made("Programs", "", false);
        let bitmaps = made("Bitmaps", "il", true);
        let noto = made("Noto Sans", "il", false);
        for (desktop, installed, taken) in [
            ("Text", &[bitmaps, programs, text, noto][..], Some("Text")),
            (
                "Bitmaps",
                &[bitmaps, programs, text, noto],
                Some("Noto Sans"),
            ),
            (
                "Programs",
                &[bitmaps, programs, text, noto],
                Some("Noto Sans"),
            ),
            (
                "Not There",
                &[bitmaps, programs, text, noto],
                Some("Noto Sans"),
            ),
            ("Bitmaps", &[bitmaps, programs, text], Some("Text")),
            ("Bitmaps", &[bitmaps, programs], Some("Programs")),
            ("Bitmaps", &[bitmaps], None),
        ] {
            let mut fonts = nothing();
            let mut families = Vec::new();
            for font in installed {
                let added = fonts.register_fonts(font.file().into(), None);
                families.extend(added.into_iter().map(|(id, _)| id));
            }
            fonts.set_generic_families(GenericFamily::SansSerif, families.into_iter());
            let mut cache = SourceCache::default();
            let found = latin_beside(&mut fonts, &mut cache, Some(desktop.to_owned()));
            let found = found.and_then(|id| fonts.family_name(id));
            assert_eq!(found, taken, "{desktop} of {}", installed.len());
        }
    }

    /// Names in scripts that the first fonts do not have.
    #[test]
    fn other_scripts_have_a_font_that_draws_them() {
        let mut fonts = nothing();
        let mut add = |family, signs, empty| {
            let font = Made {
                family,
                postscript_name: family,
                weight: 400,
                size: [600, 700],
                signs,
                empty,
                ..Made::default()
            };
            fonts.register_fonts(font.file().into(), None)[0].0
        };
        let letters = add("Letters", "αя", false);
        let bitmaps = add("Bitmaps", "ก", true);
        let thai = add("Thai", "ก", false);
        let indian = add("Indian", "कক", false);
        for (script, language, families) in [
            (b"Thai", "th", vec![bitmaps, thai]),
            (b"Deva", "hi", vec![indian]),
            (b"Beng", "bn", vec![thai, indian]),
            (b"Grek", "el", vec![letters]),
        ] {
            let language = Language::parse(language).ok();
            let key = FallbackKey::new(Script::from_bytes(*script), language.as_ref());
            fonts.set_fallbacks(key, families.into_iter());
        }
        let others = others(&mut fonts, &mut SourceCache::default(), &[letters]);
        // (The one for Hindi has Bengali, too.)
        let wanted = [("ui-th", Some(thai)), ("ui-hi", Some(indian))];
        assert_eq!(others, wanted);
    }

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
        let mut fonts = nothing();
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
