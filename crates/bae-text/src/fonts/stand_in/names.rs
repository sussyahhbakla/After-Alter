//! What the name of a font says of it: `MyriadPro-BoldCondIt` is Myriad, bold, condensed and slanted.

use super::super::{FontFace, squash};
use super::known::{self, Kind, Known};

/// From what weight on a face is a bold one.
pub(super) const BOLD: f32 = 550.;

/// What a name says of a face, or a face is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Style {
    /// CSS weight.
    pub weight: Option<f32>,
    pub italic: bool,
    /// Width ratio, as fonts say it (0.75 condensed).
    pub width: Option<f32>,
}

const WEIGHTS: &[(&str, f32)] = &[
    ("thin|hairline|th", 100.),
    ("extralight|ultralight|ultlight|ultlt|xlight|xlt", 200.),
    ("light|lt", 300.),
    ("semilight|demilight", 350.),
    ("regular|normal|roman|book|plain|reg|rg", 400.),
    ("medium|med|md", 500.),
    (
        "semibold|semibd|sembd|smbold|smbd|demibold|semi|demi|sb",
        600.,
    ),
    ("bold|bd", 700.),
    (
        "extrabold|extrabld|extrabd|ultrabold|xbold|xbd|heavy|hv",
        800.,
    ),
    ("black|blk|ultra|fat", 900.),
];
const WIDTHS: &[(&str, f32)] = &[
    ("ultracondensed|ultracompressed", 0.5),
    (
        "extracondensed|extracond|xcondensed|xcond|compressed",
        0.625,
    ),
    ("condensed|cond|cnd|cn", 0.75),
    ("narrow", 0.775),
    ("semicondensed|semicond|semicn", 0.875),
    ("semiextended|semiexpanded|semiext", 1.125),
    ("extended|expanded|ext|ex|wide", 1.25),
];
const SLANTED: &str = "italic|ital|it|oblique|obl|slanted";

impl Style {
    /// What `words` say; those that are no style say nothing.
    pub fn said_by(words: &[&str]) -> Self {
        let mut style = Self::default();
        let mut words = words.iter().peekable();
        while let Some(word) = words.next() {
            let begins = ["extra", "ultra", "ult", "semi", "demi", "sm", "x"];
            let begins = begins.contains(&word.to_lowercase().as_str());
            let both = words.peek().filter(|_| begins);
            // "Extra Light" is not light.
            let both = both.and_then(|next| Self::of_word(&format!("{word}{next}")));
            if both.is_some() {
                words.next();
            }
            if let Some(said) = both.or_else(|| Self::of_word(word)) {
                style.weight = said.weight.or(style.weight);
                style.width = said.width.or(style.width);
                style.italic |= said.italic;
            }
        }
        style
    }

    /// The styles one word says (`BoldIt`); `None`: it is no style.
    fn of_word(word: &str) -> Option<Self> {
        // Linotype, not light.
        if word.is_empty() || word == "LT" {
            return None;
        }
        let word = word.to_lowercase();
        let mut style = Self::default();
        if let Some(n) = word.strip_prefix('w').and_then(|n| n.parse::<u8>().ok()) {
            style.weight = Some(f32::from(n) * 100.);
            return (1..=9).contains(&n).then_some(style);
        }
        let mut left = word.as_str();
        while !left.is_empty() {
            let begins = |words: &&str| {
                let words = words.split('|').filter(|w| left.starts_with(w));
                words.map(str::len).max()
            };
            let of = |list: &[(&str, f32)]| {
                let list = list
                    .iter()
                    .filter_map(|(words, n)| Some((begins(words)?, *n)));
                list.max_by_key(|(length, _)| *length)
            };
            let (weight, width, slanted) = (of(WEIGHTS), of(WIDTHS), begins(&SLANTED));
            let length = |said: Option<(usize, f32)>| said.map_or(0, |(length, _)| length);
            let longest = length(weight).max(length(width)).max(slanted.unwrap_or(0));
            match longest {
                0 => return None,
                n if n == length(weight) => style.weight = weight.map(|(_, w)| w),
                n if n == length(width) => style.width = width.map(|(_, w)| w),
                _ => style.italic = true,
            }
            left = &left[longest..];
        }
        Some(style)
    }

    /// What all faces of a family are: Arial Black, and Impact, which does not say it.
    pub fn of_family(family: &[&str]) -> Self {
        let mut style = Self::said_by(family);
        // (Times New Roman has bold faces, too.)
        style.weight = style.weight.filter(|weight| *weight != 400.);
        if known::is_heavy(&squash(&family.concat())) {
            style.weight = Some(900.);
        }
        style
    }

    /// Of an installed face.
    pub fn of(face: &FontFace) -> Self {
        let on = |tag: &[u8; 4]| {
            let axes = &face.instance.as_ref()?.variation;
            axes.iter().find(|(t, _)| t == tag).map(|(_, at)| *at)
        };
        // (Skia's weights are from 1 on.)
        let weight = on(b"wght").filter(|w| *w > 20.);
        let slanted = on(b"ital").is_some_and(|i| i >= 0.5) || on(b"slnt").is_some_and(|s| s != 0.);
        Self {
            weight: Some(weight.unwrap_or(face.weight)),
            italic: face.italic || slanted,
            width: Some(on(b"wdth").map_or(face.width, |w| w / 100.)),
        }
    }
}

/// The words of a font's name: "Times New Roman PS Bold MT" of `TimesNewRomanPS-BoldMT`.
pub(super) fn words(name: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut start: Option<usize> = None;
    let mut before = ' ';
    let mut chars = name.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let next = chars.peek().map(|(_, c)| *c);
        let begins = match start {
            _ if !c.is_alphanumeric() => {
                words.extend(start.take().map(|from| &name[from..at]));
                false
            }
            None => true,
            // (`W3` is a weight.)
            Some(from) if c.is_ascii_digit() => {
                !before.is_ascii_digit() && !name[from..at].eq_ignore_ascii_case("w")
            }
            Some(_) if before.is_ascii_digit() => true,
            // `PSMT` is one word, `MTBlack` two.
            Some(_) => {
                c.is_uppercase() && (!before.is_uppercase() || next.is_some_and(char::is_lowercase))
            }
        };
        if begins {
            words.extend(start.map(|from| &name[from..at]));
            start = Some(at);
        }
        before = c;
    }
    words.extend(start.map(|from| &name[from..]));
    words
}

/// What kind of font words of its name say it is; the first of these where they say more than one
/// thing (Noto Sans Mono; a "Sans Serif" has none).
fn kind_of(words: &[&str]) -> Option<Kind> {
    const KINDS: &[(&str, Kind)] = &[
        ("emoji", Kind::Emoji),
        (
            "mono|monospace|monospaced|code|typewriter|console|terminal|fixed",
            Kind::Mono,
        ),
        (
            "script|hand|handwriting|handwritten|brush|calligraphy",
            Kind::Script,
        ),
        ("sans|grotesk|grotesque", Kind::Sans),
        (
            "serif|slab|antiqua|garamond|caslon|bodoni|didot|baskerville|oldstyle|clarendon\
             |mincho|ming|song|sung|myeongjo|myungjo|batang",
            Kind::Serif,
        ),
        ("gothic|neue", Kind::Sans),
    ];
    let words: Vec<_> = words.iter().map(|word| word.to_lowercase()).collect();
    let mut kinds = KINDS.iter();
    let said = kinds.find(|(names, _)| names.split('|').any(|n| words.iter().any(|w| w == n)))?;
    Some(said.1)
}

/// A missing font, as far as its name tells.
pub(super) struct Wanted {
    /// Its family, without blanks and in small letters.
    pub family: String,
    pub known: Option<Known>,
    pub kind: Option<Kind>,
    /// What its name says of the face.
    pub face: Style,
    /// What its name says of all the family's faces.
    pub family_style: Style,
}

impl Wanted {
    pub fn new(name: &str) -> Self {
        let all = words(name);
        for n in (1..=all.len()).rev() {
            let (words, face) = all.split_at(n);
            let mut family = squash(&words.concat());
            if n == 1 && known::find(&family).is_none() {
                // (Who writes a name by hand does not mind capitals: `arialmt`.)
                for end in ["psmt", "mt", "ps"] {
                    family = family.strip_suffix(end).unwrap_or(&family).to_owned();
                }
            }
            let Some(known) = known::find(&family) else {
                continue;
            };
            // Roboto Mono is another font than Roboto.
            if kind_of(face).is_some_and(|kind| kind != known.kind) {
                break;
            }
            return Self {
                family,
                known: Some(known),
                kind: Some(known.kind),
                face: Style::said_by(face),
                family_style: Style::of_family(words),
            };
        }
        let head = name.trim_start_matches('.').split(['-', '_', ',']).next();
        let mut n = words(head.unwrap_or(name)).len().min(all.len());
        // ("Extra Bold" is a style, "Extra" is none.)
        let is_style = |n: usize| {
            let both = all.get(n).map(|next| format!("{}{next}", all[n - 1]));
            Style::of_word(all[n - 1]).or(both.and_then(|both| Style::of_word(&both)))
        };
        while n > 1 && is_style(n).is_some() {
            n -= 1;
        }
        Self {
            family: squash(&all[..n].concat()),
            known: None,
            kind: kind_of(&all),
            face: Style::said_by(&all[n..]),
            family_style: Style::default(),
        }
    }

    pub fn weight(&self) -> f32 {
        let said = self.face.weight.or(self.family_style.weight);
        said.unwrap_or(400.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_split_into_words() {
        for (name, there) in [
            ("ArialMT", "Arial MT"),
            (
                "TimesNewRomanPS-BoldItalicMT",
                "Times New Roman PS Bold Italic MT",
            ),
            ("HelveticaNeueLTStd-BdCn", "Helvetica Neue LT Std Bd Cn"),
            ("BodoniMTBlack", "Bodoni MT Black"),
            ("HiraKakuProN-W6", "Hira Kaku Pro N W6"),
            ("Futura 2 Bold", "Futura 2 Bold"),
            ("Exo2-Bold", "Exo 2 Bold"),
            (".SFNSDisplay-Bold", "SFNS Display Bold"),
            ("Comic Sans MS", "Comic Sans MS"),
            ("微软雅黑", "微软雅黑"),
            ("", ""),
            ("--_", ""),
        ] {
            assert_eq!(words(name).join(" "), there, "{name}");
        }
    }

    /// As Windows, the Mac, Office, Adobe, Linotype and Google name them.
    #[test]
    fn names_say_the_family_and_the_face() {
        for (name, family, weight, italic, width) in [
            ("ArialMT", "arial", 400., false, 1.),
            ("Arial-BoldItalicMT", "arial", 700., true, 1.),
            ("arialmt", "arial", 400., false, 1.),
            ("Arial-Black", "arialblack", 900., false, 1.),
            ("ArialNarrow-Bold", "arialnarrow", 700., false, 1.),
            ("TimesNewRomanPSMT", "timesnewroman", 400., false, 1.),
            ("Trebuchet-BoldItalic", "trebuchet", 700., true, 1.),
            ("SegoeUI-Semibold", "segoeui", 600., false, 1.),
            ("SegoeUI-SemilightItalic", "segoeui", 350., true, 1.),
            ("Impact", "impact", 900., false, 1.),
            ("BodoniMTBlack", "bodoni", 900., false, 1.),
            ("GillSans-UltraBold", "gillsans", 800., false, 1.),
            ("Helvetica-LightOblique", "helvetica", 300., true, 1.),
            ("HelveticaNeue-UltraLight", "helveticaneue", 200., false, 1.),
            (
                "HelveticaNeue-CondensedBold",
                "helveticaneue",
                700.,
                false,
                0.75,
            ),
            ("HelveticaNeueLTStd-Lt", "helveticaneue", 300., false, 1.),
            (
                "HelveticaNeueLTStd-BdCn",
                "helveticaneue",
                700.,
                false,
                0.75,
            ),
            ("HelveticaLTStd-BoldObl", "helvetica", 700., true, 1.),
            ("AvenirNext-DemiBoldItalic", "avenirnext", 600., true, 1.),
            ("Futura-CondensedExtraBold", "futura", 800., false, 0.75),
            ("MyriadPro-BoldCondIt", "myriad", 700., true, 0.75),
            ("MyriadPro-BlackSemiExt", "myriad", 900., false, 1.125),
            ("ProximaNova-ExtrabldIt", "proximanova", 800., true, 1.),
            ("HiraKakuProN-W6", "hirakaku", 600., false, 1.),
            ("Montserrat-ExtraLightItalic", "montserrat", 200., true, 1.),
            ("RobotoCondensed-Bold", "robotocondensed", 700., false, 1.),
            ("Some Font Extra Bold Italic", "somefont", 800., true, 1.),
            ("Unheard-Of", "unheard", 400., false, 1.),
            ("Light", "light", 400., false, 1.),
        ] {
            let wanted = Wanted::new(name);
            assert_eq!(wanted.family, family, "{name}");
            assert_eq!(wanted.weight(), weight, "{name}");
            assert_eq!(wanted.face.italic, italic, "{name}");
            assert_eq!(wanted.face.width.unwrap_or(1.), width, "{name}");
        }
    }

    #[test]
    fn names_say_the_kind() {
        for (name, kind) in [
            ("Georgia-Bold", Some(Kind::Serif)),
            ("RobotoMono-Regular", Some(Kind::Mono)),
            ("NotoSansMono-Bold", Some(Kind::Mono)),
            ("RobotoSlab-Bold", Some(Kind::Serif)),
            ("MS Sans Serif", Some(Kind::Sans)),
            ("UnheardSansSerif-Bold", Some(Kind::Sans)),
            ("UnheardSerif-Bold", Some(Kind::Serif)),
            ("UnheardBrush", Some(Kind::Script)),
            ("SegoeUIEmoji", Some(Kind::Emoji)),
            ("SamsungColorEmoji", Some(Kind::Emoji)),
            ("Unheard-Bold", None),
        ] {
            assert_eq!(Wanted::new(name).kind, kind, "{name}");
        }
    }
}
