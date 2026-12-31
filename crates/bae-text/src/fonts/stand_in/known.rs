//! The fonts that projects bring from Windows, the Mac, Office and Adobe, and what is drawn here where
//! they are missing.

/// What the letters of a font are like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Sans,
    Serif,
    Mono,
    /// Joined, as written by hand.
    Script,
    /// Pictures in colour: no letters anybody could stand in for.
    Emoji,
}
use Kind::{Emoji, Mono, Sans, Script, Serif};

#[derive(Clone, Copy)]
pub(super) struct Known {
    pub kind: Kind,
    /// Families with the same widths, letter for letter.
    pub same: &'static str,
    /// Families that look like it.
    pub like: &'static str,
    /// How wide the characters of [`super::SAMPLE`] are in its regular and in its bold face, on
    /// average, and how high its capitals are, in 1/1000 em; 0: not known.
    pub size: [u16; 3],
}

impl Known {
    /// Whether it is one for Chinese, Japanese or Korean.
    pub fn is_east_asian(&self) -> bool {
        [self.same, self.like]
            .iter()
            .any(|families| families.contains(" CJK "))
    }
}

/// Names without blanks and in small letters, separated by `|`; what says how bold, slanted or wide a
/// face is comes after them. Then a [`Known`]; the families are the first that is installed.
type Row = (&'static str, Kind, &'static str, &'static str, [u16; 3]);

/// The widths: of Arial, Times, Courier, Helvetica, Palatino, Bookman, Century, Avant Garde and Zapf
/// Chancery those of the free fonts made with the same ones; of the others as published for them.
#[rustfmt::skip]
const FONTS: &[Row] = &[
    // Windows, the Mac, Office.
    ("arial|liberationsans|arimo|albany", Sans, "Liberation Sans, Arimo, Albany, Albany AMT", "Nimbus Sans, TeX Gyre Heros, FreeSans", [566, 585, 716]),
    ("arialblack|arialblk", Sans, "", "Archivo Black", [669, 0, 716]),
    // (This one has Chinese, Japanese and Korean, too.)
    ("arialunicode|arialunicodems", Sans, "", "Liberation Sans, Arimo, Nimbus Sans, TeX Gyre Heros, Noto Sans CJK SC", [566, 0, 716]),
    ("arialnarrow|liberationsansnarrow", Sans, "Liberation Sans Narrow, Nimbus Sans Narrow, TeX Gyre Heros Cn", "Liberation Sans, Arimo, Nimbus Sans, TeX Gyre Heros", [464, 480, 716]),
    ("arialrounded", Sans, "", "Varela Round, Nunito, Fredoka, Quicksand", [0, 0, 0]),
    ("helvetica|nimbussans|texgyreheros", Sans, "Nimbus Sans, TeX Gyre Heros, Nimbus Sans L, Liberation Sans, Arimo", "FreeSans", [566, 585, 718]),
    ("helveticanarrow|nimbussansnarrow", Sans, "Nimbus Sans Narrow, TeX Gyre Heros Cn, Liberation Sans Narrow", "Nimbus Sans, TeX Gyre Heros, Liberation Sans, Arimo", [464, 480, 718]),
    ("helveticaneue|neuehelvetica|helveticanow|neuehaasgrotesk", Sans, "", "Nimbus Sans, TeX Gyre Heros, Liberation Sans, Arimo", [563, 584, 714]),
    ("univers|akzidenzgrotesk|swiss721|microsoftsansserif|mssansserif", Sans, "", "Liberation Sans, Arimo, Nimbus Sans, TeX Gyre Heros", [0, 0, 0]),
    ("verdana", Sans, "", "DejaVu Sans, Bitstream Vera Sans", [619, 689, 727]),
    ("tahoma", Sans, "", "DejaVu Sans Condensed, Open Sans", [543, 620, 727]),
    ("trebuchetms|trebuchet", Sans, "", "Fira Sans, PT Sans", [527, 562, 715]),
    ("segoeui|selawik", Sans, "Selawik", "Open Sans", [543, 582, 700]),
    ("calibri|carlito", Sans, "Carlito", "Lato", [502, 511, 634]),
    ("lucidagrande|lucidasans|lucidasansunicode", Sans, "", "Luxi Sans, DejaVu Sans", [595, 0, 723]),
    ("impact", Sans, "", "Anton, Oswald, Fjalla One, Roboto Condensed, Open Sans Condensed", [478, 478, 790]),
    ("haettenschweiler|agencyfb", Sans, "", "Oswald, Fjalla One, Roboto Condensed, Open Sans Condensed", [0, 0, 0]),
    ("comicsansms|comicsans|comicrelief", Sans, "Comic Relief", "Comic Neue", [595, 611, 739]),
    ("segoeprint|inkfree|bradleyhand|chalkboard|noteworthy|markerfelt|kristenitc|chalkduster", Sans, "", "Comic Neue, Comic Relief, Patrick Hand", [0, 0, 0]),
    ("centurygothic", Sans, "URW Gothic, TeX Gyre Adventor, URW Gothic L", "Questrial, Didact Gothic", [569, 568, 717]),
    ("avantgarde|itcavantgarde|urwgothic|texgyreadventor", Sans, "URW Gothic, TeX Gyre Adventor, URW Gothic L", "Questrial, Didact Gothic", [569, 568, 739]),
    ("futura", Sans, "", "Jost, Jost*, Renner*, URW Gothic, TeX Gyre Adventor", [0, 0, 0]),
    ("gillsans", Sans, "", "Gillius ADF, Cabin", [0, 0, 682]),
    ("franklingothic|itcfranklingothic|newsgothic|tradegothic", Sans, "", "Libre Franklin, Public Sans", [0, 0, 0]),
    ("avenir", Sans, "", "Nunito Sans, Mulish", [562, 587, 708]),
    ("avenirnext", Sans, "", "Nunito Sans, Mulish, Montserrat", [572, 614, 708]),
    ("sanfrancisco|sfpro|sfcompact|sfns|sfui|applesystemuifont", Sans, "", "Inter, Inter Variable, Adwaita Sans", [0, 0, 705]),
    ("din|bahnschrift", Sans, "", "D-DIN, Barlow", [0, 0, 712]),
    ("gotham|proximanova", Sans, "", "Montserrat, Metropolis, Figtree", [0, 0, 0]),
    ("myriad", Sans, "", "PT Sans, Source Sans 3, Source Sans Pro, Open Sans", [510, 549, 674]),
    ("adobeclean|sourcesans", Sans, "Source Sans 3, Source Sans Pro", "PT Sans", [504, 532, 656]),
    ("timesnewroman|liberationserif|tinos|thorndale", Serif, "Liberation Serif, Tinos, Thorndale, Thorndale AMT, Nimbus Roman, TeX Gyre Termes", "FreeSerif", [534, 558, 662]),
    ("times|nimbusroman|texgyretermes", Serif, "Nimbus Roman, TeX Gyre Termes, Nimbus Roman No9 L, Liberation Serif, Tinos", "FreeSerif", [534, 558, 662]),
    ("georgia|gelasio", Serif, "Gelasio", "Charis SIL, Noto Serif", [571, 649, 693]),
    ("cambria|caladea", Serif, "Caladea", "Noto Serif", [504, 542, 667]),
    ("palatino|palatinolinotype|bookantiqua|p052|texgyrepagella", Serif, "P052, TeX Gyre Pagella, URW Palladio L", "", [565, 583, 692]),
    ("bookman|itcbookman|bookmanoldstyle|urwbookman|texgyrebonum", Serif, "URW Bookman, TeX Gyre Bonum, URW Bookman L", "", [616, 645, 681]),
    ("century|centuryschoolbook|newcenturyschoolbook|newcenturyschlbk|c059|texgyreschola", Serif, "C059, TeX Gyre Schola, Century Schoolbook L", "", [598, 643, 722]),
    ("garamond|adobegaramond|agaramond|stempelgaramond|itcgaramond", Serif, "", "EB Garamond, Cormorant Garamond", [522, 0, 655]),
    ("minion", Serif, "", "Crimson Text, EB Garamond, Source Serif 4", [0, 0, 651]),
    ("baskerville|newbaskerville|itcnewbaskerville", Serif, "", "Libre Baskerville", [0, 0, 665]),
    ("caslon|adobecaslon|acaslon|bigcaslon|bembo|sabon|jenson|adobejenson|hoeflertext|cochin", Serif, "", "Libre Caslon Text, EB Garamond", [0, 0, 0]),
    ("didot|bodoni|bauerbodoni", Serif, "", "Bodoni Moda, Libre Bodoni, Playfair Display, GFS Didot", [0, 0, 0]),
    ("rockwell|serifa|memphis", Serif, "", "Rokkitt, Roboto Slab, Zilla Slab", [0, 0, 0]),
    ("constantia|perpetua|bell|hightower|goudy|calisto|lucidabright|lucidafax|sitka|sylfaen|americantypewriter|cooperblack|charter|iowan|athelas|newyork", Serif, "", "", [0, 0, 0]),
    ("trajan|copperplate|copperplategothic|engravers", Serif, "", "Cinzel", [0, 0, 0]),
    ("couriernew|liberationmono|cousine|cumberland", Mono, "Liberation Mono, Cousine, Cumberland, Cumberland AMT, Nimbus Mono PS, TeX Gyre Cursor", "Courier Prime, FreeMono", [600, 600, 571]),
    ("courier|nimbusmono|texgyrecursor", Mono, "Nimbus Mono PS, TeX Gyre Cursor, Nimbus Mono L, Liberation Mono, Cousine", "Courier Prime, FreeMono", [600, 600, 562]),
    ("consolas", Mono, "", "Inconsolata, DejaVu Sans Mono, Noto Sans Mono", [550, 550, 638]),
    ("lucidaconsole|lucidasanstypewriter", Mono, "", "DejaVu Sans Mono, Noto Sans Mono", [603, 603, 0]),
    ("menlo", Mono, "DejaVu Sans Mono, Bitstream Vera Sans Mono", "Noto Sans Mono", [602, 602, 729]),
    ("monaco|andalemono|sfmono|lettergothic|ocra|ocrb|prestigeelite|orator", Mono, "", "DejaVu Sans Mono, Noto Sans Mono", [600, 600, 0]),
    ("cascadiacode|cascadiamono", Mono, "", "JetBrains Mono, DejaVu Sans Mono, Noto Sans Mono", [586, 586, 693]),
    ("zapfchancery|itczapfchancery|monotypecorsiva|z003|texgyrechorus", Script, "Z003, TeX Gyre Chorus, URW Chancery L", "", [480, 0, 678]),
    ("brushscript|segoescript|lucidahandwriting|lucidacalligraphy|snellroundhand|edwardianscript|kunstlerscript|palacescript|frenchscript|freestylescript|vivaldi|zapfino|applechancery|mistral", Script, "", "Great Vibes, Dancing Script, Pacifico", [0, 0, 0]),
    ("symbol", Sans, "Standard Symbols PS, Symbol Neu, Standard Symbols L", "", [0, 0, 0]),
    ("zapfdingbats|itczapfdingbats", Sans, "D050000L, Dingbats", "", [0, 0, 0]),
    ("applecoloremoji|segoeuiemoji|emojione|emojionecolor|notocoloremoji|notoemoji|twemoji|twittercoloremoji|joypixels|openmoji|blobmoji", Emoji, "", "", [0, 0, 0]),
    // Free fonts: their users have them, not everybody who opens the project.
    ("roboto|heebo", Sans, "Roboto, Heebo", "", [554, 562, 711]),
    ("robotocondensed", Sans, "Roboto Condensed", "", [486, 495, 711]),
    ("opensans|droidsans", Sans, "Open Sans", "Noto Sans, Droid Sans", [569, 595, 714]),
    ("notosans", Sans, "Noto Sans", "Open Sans, Droid Sans", [575, 597, 714]),
    ("inter", Sans, "Inter, Inter Variable", "Adwaita Sans", [589, 608, 728]),
    ("lato", Sans, "Lato", "Carlito", [568, 574, 716]),
    ("montserrat", Sans, "Montserrat", "Metropolis, Figtree", [616, 637, 700]),
    ("poppins", Sans, "", "", [583, 607, 697]),
    ("raleway", Sans, "", "", [572, 585, 710]),
    ("nunito", Sans, "", "Nunito Sans", [578, 591, 712]),
    ("nunitosans", Sans, "", "Nunito", [578, 591, 705]),
    ("mulish|muli", Sans, "Mulish, Muli", "Nunito Sans", [586, 598, 705]),
    ("worksans", Sans, "", "", [589, 600, 660]),
    ("rubik", Sans, "", "", [572, 612, 700]),
    ("barlow", Sans, "", "D-DIN", [522, 533, 700]),
    ("barlowcondensed", Sans, "", "Roboto Condensed, Open Sans Condensed", [397, 423, 700]),
    ("ubuntu", Sans, "", "", [560, 584, 693]),
    ("ptsans", Sans, "", "", [528, 532, 700]),
    ("firasans", Sans, "", "", [530, 540, 689]),
    ("ibmplexsans", Sans, "", "", [566, 584, 698]),
    ("titillium|titilliumweb", Sans, "", "", [531, 539, 692]),
    ("exo", Sans, "Exo 2, Exo", "", [550, 571, 690]),
    ("rajdhani", Sans, "", "", [473, 488, 643]),
    ("kanit", Sans, "", "", [542, 561, 644]),
    ("teko", Sans, "", "Oswald, Fjalla One", [343, 459, 626]),
    ("oswald", Sans, "", "Fjalla One, Roboto Condensed, Open Sans Condensed", [444, 489, 810]),
    ("anton", Sans, "", "Oswald, Fjalla One, Roboto Condensed, Open Sans Condensed", [454, 0, 859]),
    ("bebasneue|bebas", Sans, "Bebas Neue", "Oswald, Anton, Fjalla One, Roboto Condensed, Open Sans Condensed", [379, 0, 700]),
    ("leaguegothic", Sans, "", "Oswald, Anton, Fjalla One, Roboto Condensed, Open Sans Condensed", [320, 0, 735]),
    ("leaguespartan", Sans, "", "Jost, URW Gothic", [509, 538, 660]),
    ("jost", Sans, "Jost, Jost*", "Renner*, URW Gothic, TeX Gyre Adventor", [537, 601, 700]),
    ("josefinsans", Sans, "", "Jost, URW Gothic, TeX Gyre Adventor", [569, 591, 723]),
    ("quicksand", Sans, "", "Nunito, Varela Round", [560, 578, 700]),
    ("dmsans", Sans, "", "Poppins", [564, 591, 700]),
    ("manrope", Sans, "", "", [556, 583, 720]),
    ("spacegrotesk", Sans, "", "", [573, 575, 700]),
    ("archivo", Sans, "", "", [570, 598, 686]),
    ("archivoblack", Sans, "", "", [669, 0, 688]),
    ("outfit", Sans, "", "Jost", [557, 576, 694]),
    ("urbanist", Sans, "", "", [535, 560, 700]),
    ("orbitron", Sans, "", "", [706, 710, 720]),
    ("russoone", Sans, "", "", [614, 0, 700]),
    ("bangers", Sans, "", "", [414, 0, 740]),
    ("playfairdisplay", Serif, "", "Libre Bodoni, Bodoni Moda", [542, 570, 708]),
    ("merriweather", Serif, "", "", [601, 616, 743]),
    ("lora", Serif, "", "", [570, 588, 700]),
    ("ptserif", Serif, "", "", [553, 589, 700]),
    ("robotoslab", Serif, "", "Rokkitt, Zilla Slab", [582, 589, 711]),
    ("librebaskerville", Serif, "", "", [656, 678, 770]),
    ("cormorant|cormorantgaramond", Serif, "", "EB Garamond", [505, 512, 625]),
    ("ebgaramond", Serif, "", "Cormorant Garamond", [524, 557, 653]),
    ("cinzel", Serif, "", "", [611, 645, 700]),
    ("abrilfatface", Serif, "", "Bodoni Moda, Playfair Display", [577, 0, 700]),
    // Chinese, Japanese and Korean ones: every character is as wide as it is high in all of them.
    ("microsoftyahei|simhei|dengxian|pingfang|pingfangsc|hiraginosansgb|stheiti|stheitisc|heiti|heitisc|stxihei|lantinghei|adobeheiti|sourcehansans|sourcehansanscn|sourcehansanssc|notosanscjk|notosanscjksc|notosanssc", Sans, "Noto Sans CJK SC, Source Han Sans SC, Source Han Sans CN, Noto Sans SC", "WenQuanYi Micro Hei, WenQuanYi Zen Hei", [0, 0, 0]),
    ("simsun|nsimsun|songti|songtisc|stsong|stsongti|stzhongsong|fangsong|stfangsong|adobesong|adobefangsong|sourcehanserif|sourcehanserifcn|sourcehanserifsc|notoserifcjk|notoserifcjksc|notoserifsc", Serif, "Noto Serif CJK SC, Source Han Serif SC, Source Han Serif CN, Noto Serif SC", "AR PL UMing CN, Noto Sans CJK SC, Source Han Sans SC, Source Han Sans CN", [0, 0, 0]),
    ("kaiti|kaitisc|stkaiti|adobekaiti", Serif, "", "LXGW WenKai, AR PL UKai CN, Noto Serif CJK SC, Source Han Serif SC, Source Han Serif CN, Noto Sans CJK SC, Source Han Sans SC, Source Han Sans CN", [0, 0, 0]),
    ("microsoftjhenghei|pingfangtc|pingfanghk|stheititc|heititc|lihei|adobefanheiti|sourcehansanstc|sourcehansanstw|sourcehansanshk|notosanscjktc|notosanscjkhk|notosanstc|notosanshk", Sans, "Noto Sans CJK TC, Source Han Sans TC, Source Han Sans TW, Noto Sans TC, Noto Sans CJK HK, Source Han Sans HK", "", [0, 0, 0]),
    ("mingliu|pmingliu|dfkai|songtitc|stsongtitc|lisong|adobeming|sourcehanseriftc|sourcehanseriftw|notoserifcjktc|notoseriftc", Serif, "Noto Serif CJK TC, Source Han Serif TC, Source Han Serif TW, Noto Serif TC", "AR PL UMing TW, Noto Sans CJK TC, Source Han Sans TC, Source Han Sans TW", [0, 0, 0]),
    ("msgothic|mspgothic|msuigothic|meiryo|yugothic|yugo|hiraginosans|hirakaku|hiraginokaku|hiramaru|hiraginomaru|kozgo|kozukagothic|osaka|sourcehansansjp|notosanscjkjp|notosansjp", Sans, "Noto Sans CJK JP, Source Han Sans JP, Noto Sans JP", "IPAexGothic, IPAPGothic, IPAGothic, VL PGothic", [0, 0, 0]),
    ("msmincho|mspmincho|yumincho|yumin|hiramin|hiraginomincho|kozmin|kozukamincho|sourcehanserifjp|notoserifcjkjp|notoserifjp", Serif, "Noto Serif CJK JP, Source Han Serif JP, Noto Serif JP", "IPAexMincho, IPAPMincho, IPAMincho, Noto Sans CJK JP, Source Han Sans JP", [0, 0, 0]),
    ("malgungothic|gulim|dotum|applegothic|applesdgothic|adobegothic|nanumgothic|sourcehansanskr|sourcehansansk|notosanscjkkr|notosanskr", Sans, "Noto Sans CJK KR, Source Han Sans KR, Source Han Sans K, Noto Sans KR", "NanumGothic, Baekmuk Dotum", [0, 0, 0]),
    ("batang|gungsuh|applemyungjo|adobemyungjo|nanummyeongjo|sourcehanserifkr|sourcehanserifk|notoserifcjkkr|notoserifkr", Serif, "Noto Serif CJK KR, Source Han Serif KR, Source Han Serif K, Noto Serif KR", "NanumMyeongjo, Baekmuk Batang, Noto Sans CJK KR, Source Han Sans KR", [0, 0, 0]),
];

/// Sans serifs of which every Linux has one, the first that is taken where the system names none.
pub(super) const USUAL: &str = "Noto Sans, Liberation Sans, DejaVu Sans, Open Sans, Inter, Inter Variable, Adwaita Sans, Cantarell, Roboto, Ubuntu, Arimo, FreeSans";

/// Fonts in one weight that is not a regular one, where no word of their names says so. (Also free
/// ones that stand in for them.)
const HEAVY: &[&str] = &[
    "impact",
    "haettenschweiler",
    "anton",
    "fjallaone",
    "bebasneue",
    "bebas",
    "leaguegothic",
    "russoone",
    "bangers",
    "abrilfatface",
];

/// Fonts with capitals for small letters, and those with small capitals.
const CAPITALS: &[&str] = &["bebasneue", "bebas", "bangers"];
const SMALL_CAPITALS: &[&str] = &[
    "trajan",
    "copperplate",
    "copperplategothic",
    "engravers",
    "cinzel",
];

/// The font of a name without blanks, in small letters.
pub(super) fn find(name: &str) -> Option<Known> {
    let (_, kind, same, like, size) = FONTS
        .iter()
        .find(|(names, ..)| names.split('|').any(|n| n == name))?;
    Some(Known {
        kind: *kind,
        same,
        like,
        size: *size,
    })
}

/// The one After Effects' files say is for a script ([`bae_model::font_kinds`]: 1 Japanese, 2
/// traditional and 3 simplified Chinese, 4 Korean).
pub(super) fn for_script(script: u8, serif: bool) -> Option<Known> {
    find(match (script, serif) {
        (1, false) => "yugothic",
        (1, true) => "yumincho",
        (2, false) => "microsoftjhenghei",
        (2, true) => "mingliu",
        (3, false) => "microsoftyahei",
        (3, true) => "simsun",
        (4, false) => "malgungothic",
        (4, true) => "batang",
        _ => return None,
    })
}

pub(super) fn is_heavy(name: &str) -> bool {
    HEAVY.contains(&name)
}

/// Whether the small letters of the font are capitals, and whether they are small ones.
pub(super) fn capitals(name: &str) -> [bool; 2] {
    [CAPITALS.contains(&name), SMALL_CAPITALS.contains(&name)]
}

/// The families in a list of [`Known`].
pub(super) fn list(families: &'static str) -> impl Iterator<Item = &'static str> {
    families.split(", ").filter(|f| !f.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No name is there twice, all are as [`find`] asks for them, and no list has a slip.
    #[test]
    fn the_table_is_well_formed() {
        let names: Vec<&str> = FONTS.iter().flat_map(|row| row.0.split('|')).collect();
        for (i, name) in names.iter().enumerate() {
            assert!(!names[..i].contains(name), "{name} twice");
            let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
            assert!(!name.is_empty() && name.chars().all(plain), "{name}");
        }
        for (names, _, same, like, size) in FONTS {
            for family in list(same).chain(list(like)) {
                assert_eq!(family.trim(), family, "{names}");
                assert!(!family.contains(',') && !family.is_empty(), "{names}");
            }
            let [regular, bold, capitals] = *size;
            assert!(bold == 0 || regular > 0, "{names}");
            assert!(capitals == 0 || (500..900).contains(&capitals), "{names}");
        }
        assert!(list(USUAL).all(|family| family.trim() == family && !family.is_empty()));
        for name in CAPITALS.iter().chain(SMALL_CAPITALS) {
            assert!(names.contains(name), "{name}");
        }
        for script in 1..=4 {
            for serif in [false, true] {
                let known = for_script(script, serif).unwrap();
                assert_eq!(known.kind == Serif, serif, "{script}");
                assert!(known.is_east_asian(), "{script}");
            }
        }
    }
}
