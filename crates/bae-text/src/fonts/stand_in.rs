//! What is drawn for a font that is not installed, on Linux.
//!
//! Projects come from Windows and the Mac with fonts that no Linux has. After Effects draws one and
//! the same font for all that are missing; here there are free ones with the same widths for the most
//! usual, and others that look like them and are made as large. Lines then break where they did, and a
//! bold serif stays one. Only the drawing uses them: the font is missing for everybody who asks, and
//! the project keeps its name.
//!
//! In this order: another face of the same family; what the user's fontconfig calls as good; the
//! families of [`known`] that have the same widths, then those that look alike; the system's font of
//! the same kind; its sans serif.

use std::cmp::Ordering::Equal;

use fontique::GenericFamily;
use skrifa::{MetadataProvider, instance::Size};

use super::{FontFace, FontMatch, FontSystem, SCRIPTS, squash};
use known::{Kind, Known};

mod fontconfig;
mod known;

/// What is drawn for a font that is not installed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StandIn {
    /// The PostScript name of an installed font.
    pub(crate) font: String,
    /// Faux Bold and Faux Italic, where it is less bold and slanted.
    pub(crate) faux: [bool; 2],
    /// All Caps and Small Caps, where the missing font has no small letters.
    pub(crate) capitals: [bool; 2],
    /// How much wider and higher it has to be to be as large.
    pub(crate) size: [f64; 2],
}

/// The characters whose average width says how wide a font is.
const SAMPLE: &str = "Hamburgefonstiv HAMBURGEFONSTIV 0123456789";

/// From what weight on a face is a bold one.
const BOLD: f32 = 550.;

/// What a font's name says of the face, or a face is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Style {
    /// CSS weight.
    weight: Option<f32>,
    italic: bool,
    /// Width ratio, as fonts say it (0.75 condensed).
    width: Option<f32>,
}

impl Style {
    /// What `words` say; those that are no style say nothing.
    fn said_by(words: &[&str]) -> Self {
        let mut style = Self::default();
        let mut words = words.iter().peekable();
        while let Some(word) = words.next() {
            let next = words
                .peek()
                .and_then(|next| style_of(&format!("{word}{next}")));
            // "Extra Light" is not light.
            let said = match next.filter(|_| style_of(word).is_none() || begins_a_weight(word)) {
                Some(both) => {
                    words.next();
                    Some(both)
                }
                None => style_of(word),
            };
            let Some(said) = said else {
                continue;
            };
            style.weight = said.weight.or(style.weight);
            style.width = said.width.or(style.width);
            style.italic |= said.italic;
        }
        style
    }

    /// Of an installed face.
    fn of(face: &FontFace) -> Self {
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

fn begins_a_weight(word: &str) -> bool {
    ["extra", "ultra", "ult", "semi", "demi", "sm", "x"].contains(&word.to_lowercase().as_str())
}

/// The styles one word of a name says (`BoldIt`); `None`: it is no style.
fn style_of(word: &str) -> Option<Style> {
    const WEIGHTS: &[(&str, f32)] = &[
        ("thin", 100.),
        ("hairline", 100.),
        ("th", 100.),
        ("extralight", 200.),
        ("ultralight", 200.),
        ("ultlight", 200.),
        ("ultlt", 200.),
        ("xlight", 200.),
        ("xlt", 200.),
        ("light", 300.),
        ("lt", 300.),
        ("semilight", 350.),
        ("demilight", 350.),
        ("regular", 400.),
        ("normal", 400.),
        ("roman", 400.),
        ("book", 400.),
        ("plain", 400.),
        ("reg", 400.),
        ("rg", 400.),
        ("medium", 500.),
        ("med", 500.),
        ("md", 500.),
        ("semibold", 600.),
        ("demibold", 600.),
        ("smbold", 600.),
        ("smbd", 600.),
        ("sembd", 600.),
        ("semi", 600.),
        ("demi", 600.),
        ("sb", 600.),
        ("bold", 700.),
        ("bd", 700.),
        ("extrabold", 800.),
        ("ultrabold", 800.),
        ("xbold", 800.),
        ("xbd", 800.),
        ("heavy", 800.),
        ("hv", 800.),
        ("black", 900.),
        ("blk", 900.),
        ("ultra", 900.),
        ("fat", 900.),
    ];
    const WIDTHS: &[(&str, f32)] = &[
        ("ultracondensed", 0.5),
        ("extracondensed", 0.625),
        ("xcondensed", 0.625),
        ("compressed", 0.625),
        ("condensed", 0.75),
        ("cond", 0.75),
        ("cnd", 0.75),
        ("cn", 0.75),
        ("narrow", 0.775),
        ("semicondensed", 0.875),
        ("semiexpanded", 1.125),
        ("extended", 1.25),
        ("expanded", 1.25),
        ("ext", 1.25),
        ("ex", 1.25),
        ("wide", 1.25),
    ];
    const SLANTED: &[&str] = &["italic", "ital", "it", "oblique", "obl", "slanted"];

    // Linotype, not light.
    if word == "LT" {
        return None;
    }
    let lower = word.to_lowercase();
    if let Some(n) = lower.strip_prefix('w').and_then(|n| n.parse::<u8>().ok())
        && (1..=9).contains(&n)
    {
        return Some(Style {
            weight: Some(f32::from(n) * 100.),
            ..Style::default()
        });
    }
    let mut style = Style::default();
    let mut left = lower.as_str();
    while !left.is_empty() {
        let weights = WEIGHTS.iter().map(|(word, w)| (*word, Some(*w), None));
        let widths = WIDTHS.iter().map(|(word, w)| (*word, None, Some(*w)));
        let slanted = SLANTED.iter().map(|word| (*word, None, None));
        let (word, weight, width) = weights
            .chain(widths)
            .chain(slanted)
            .filter(|(word, ..)| left.starts_with(word))
            .max_by_key(|(word, ..)| word.len())?;
        style.weight = weight.or(style.weight);
        style.width = width.or(style.width);
        style.italic |= weight.is_none() && width.is_none();
        left = &left[word.len()..];
    }
    (!word.is_empty()).then_some(style)
}

/// The words of a font's name: "Times New Roman PS Bold MT" of `TimesNewRomanPS-BoldMT`.
fn words(name: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut start = None;
    let mut chars = name.char_indices().peekable();
    let mut before = ' ';
    while let Some((at, c)) = chars.next() {
        let next = chars.peek().map(|(_, c)| *c);
        let begins = match start {
            _ if !c.is_alphanumeric() => {
                words.extend(start.take().map(|from: usize| &name[from..at]));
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
                c.is_uppercase()
                    && (!before.is_uppercase() || next.is_some_and(char::is_lowercase))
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

/// What kind of font words of its name say it is.
fn kind_of(words: &[&str]) -> Option<Kind> {
    const MONO: &[&str] = &["mono", "monospace", "monospaced", "code", "typewriter"];
    const CONSOLE: &[&str] = &["console", "terminal", "fixed"];
    const SERIF: &[&str] = &[
        "serif",
        "slab",
        "antiqua",
        "garamond",
        "caslon",
        "bodoni",
        "didot",
        "baskerville",
        "oldstyle",
        "clarendon",
        "mincho",
        "ming",
        "song",
        "sung",
        "myeongjo",
        "myungjo",
        "batang",
    ];
    const SCRIPT: &[&str] = &["script", "hand", "handwriting", "brush", "calligraphy"];
    const SANS: &[&str] = &["sans", "gothic", "grotesk", "grotesque", "neue"];
    words.iter().find_map(|word| {
        let word = word.to_lowercase();
        let among = |list: &[&str]| list.contains(&word.as_str());
        Some(match () {
            () if among(MONO) || among(CONSOLE) => Kind::Mono,
            () if among(SERIF) => Kind::Serif,
            () if among(SCRIPT) => Kind::Script,
            // (Before a "serif" that it says it has not.)
            () if among(SANS) => Kind::Sans,
            () => return None,
        })
    })
}

/// A missing font, as far as its name tells.
struct Wanted {
    /// Its family, in words.
    family: String,
    /// The same as [`known`] has it.
    key: String,
    known: Option<Known>,
    kind: Option<Kind>,
    /// What its name says of the face.
    face: Style,
    /// What it says of all the family's faces (`Arial Black`): those of a family that is there for it
    /// are as bold.
    family_style: Style,
}

impl Wanted {
    fn of(name: &str) -> Self {
        let all = words(name);
        for n in (1..=all.len()).rev() {
            let (family, face) = all.split_at(n);
            let key = squash(&family.concat());
            let Some(known) = known::find(&key) else {
                continue;
            };
            // Roboto Mono is another font than Roboto.
            if kind_of(face).is_some_and(|kind| kind != known.kind) {
                break;
            }
            let mut family_style = Style::said_by(family);
            if known::is_heavy(&key) {
                family_style.weight = Some(900.);
            }
            return Self {
                family: family.join(" "),
                kind: Some(known.kind),
                known: Some(known),
                key,
                face: Style::said_by(face),
                family_style,
            };
        }
        let head = name.trim_start_matches('.').split(['-', '_', ',']).next();
        let mut family = words(head.unwrap_or(name));
        while family.len() > 1 && family.last().is_some_and(|w| style_of(w).is_some()) {
            family.pop();
        }
        Self {
            family: family.join(" "),
            key: squash(&family.concat()),
            known: None,
            kind: kind_of(&all),
            face: Style::said_by(&all[family.len().min(all.len())..]),
            family_style: Style::default(),
        }
    }

    fn weight(&self) -> f32 {
        let said = self.face.weight.or(self.family_style.weight);
        said.unwrap_or(400.)
    }
}

/// How near a family comes.
#[derive(Clone, Copy, PartialEq)]
enum Fit {
    /// It is said to be as wide, letter for letter.
    Same,
    /// It looks like it.
    Alike,
    /// It is of the same kind, or what there is.
    Other,
}

/// The face that comes nearest: in its width; bold or not, which is worse to imitate than a slant; in
/// its slant; in its weight.
fn nearest(faces: &[FontFace], weight: f32, italic: bool, width: f32) -> Option<&FontFace> {
    let far = |face: &FontFace| {
        let is = Style::of(face);
        let heavier = is.weight.unwrap_or(400.) - weight;
        // Of two as near, medium letters are drawn lighter and semibold ones bolder.
        let wrong_side = if weight < BOLD { heavier } else { -heavier };
        (
            (is.width.unwrap_or(1.).max(0.1) / width).ln().abs(),
            (is.weight.unwrap_or(400.) >= BOLD) != (weight >= BOLD),
            is.italic != italic,
            heavier.abs(),
            wrong_side,
        )
    };
    let order = |a: &&FontFace, b: &&FontFace| far(a).partial_cmp(&far(b)).unwrap_or(Equal);
    faces.iter().min_by(order)
}

/// How wide letters are that a font calls so narrow, beside its normal ones.
fn drawn_width(ratio: f32) -> f64 {
    0.2 + 0.8 * f64::from(ratio)
}

impl FontSystem {
    /// What is drawn for `name`; `None`: it is installed, or there is nothing for it.
    pub(crate) fn stand_in(&mut self, name: &str) -> Option<StandIn> {
        if name.trim().is_empty() || self.resolve(name) != FontMatch::Missing {
            return None;
        }
        // (What projects say of their fonts may come after a font was drawn.)
        let said = super::SCRIPT_COUNT.load(std::sync::atomic::Ordering::Acquire);
        if self.stand_ins.0 != said {
            self.stand_ins = (said, Default::default());
        }
        if let Some(known) = self.stand_ins.1.get(name) {
            return known.clone();
        }
        let found = self.find_stand_in(name);
        log(name, found.as_ref());
        self.stand_ins.1.insert(name.to_owned(), found.clone());
        found
    }

    fn find_stand_in(&mut self, name: &str) -> Option<StandIn> {
        let mut wanted = Wanted::of(name);
        if wanted.known.is_none() {
            let script = SCRIPTS.lock().get(name).copied();
            let serif = wanted.kind == Some(Kind::Serif);
            wanted.known = script.and_then(|s| known::for_script(s, serif));
        }
        if wanted.kind == Some(Kind::Emoji) {
            return None;
        }
        let mut families: Vec<(String, Fit)> = Vec::new();
        families.extend(self.same_family(&wanted.key).map(|f| (f, Fit::Same)));
        if self.system_scan.is_some() {
            let good = fontconfig::as_good_as(&wanted.family);
            families.extend(good.into_iter().map(|family| (family, Fit::Same)));
        }
        if let Some(known) = &wanted.known {
            families.extend(known::list(known.same).map(|f| (f.to_owned(), Fit::Same)));
            families.extend(known::list(known.like).map(|f| (f.to_owned(), Fit::Alike)));
        }
        let kind = wanted.kind.or_else(|| self.kind_by_rules(&wanted.family));
        let sans = self.first_of(GenericFamily::SansSerif);
        let of_its_kind = match kind {
            Some(Kind::Serif) => self.first_of(GenericFamily::Serif),
            Some(Kind::Mono) => self.first_of(GenericFamily::Monospace),
            // Without a font for that the system names its sans serif. Slanted letters with serifs
            // come nearer.
            Some(Kind::Script) => self
                .first_of(GenericFamily::Cursive)
                .filter(|family| Some(family) != sans.as_ref())
                .or_else(|| {
                    wanted.face.italic = true;
                    self.first_of(GenericFamily::Serif)
                }),
            _ => None,
        };
        let others = of_its_kind.into_iter().chain(sans);
        families.extend(others.map(|family| (family, Fit::Other)));

        // The first that has the weight; for want of one, the first.
        let mut first = None;
        for (family, fit) in families {
            if let Some((found, as_bold)) = self.fitted(&wanted, &family, fit) {
                if as_bold {
                    return Some(found);
                }
                first.get_or_insert(found);
            }
        }
        first
    }

    fn kind_by_rules(&self, family: &str) -> Option<Kind> {
        self.system_scan?;
        match fontconfig::generic(family)? {
            "serif" => Some(Kind::Serif),
            "monospace" => Some(Kind::Mono),
            "cursive" => Some(Kind::Script),
            _ => None,
        }
    }

    /// The first family with Latin letters that the system has for a kind of font.
    pub(crate) fn first_of(&mut self, generic: GenericFamily) -> Option<String> {
        if let Some(known) = self.generics.get(&generic) {
            return known.clone();
        }
        let families: Vec<_> = self.fcx.collection.generic_families(generic).collect();
        let first = families.into_iter().find_map(|id| {
            let family = self.fcx.collection.family(id)?;
            let data = family
                .default_font()?
                .load(Some(&mut self.fcx.source_cache))?;
            let index = family.default_font()?.index();
            let map = skrifa::FontRef::from_index(data.as_ref(), index).ok()?;
            let has = |c: char| map.charmap().map(c).is_some_and(|g| g.to_u32() != 0);
            "aA0".chars().all(has).then(|| family.name().to_owned())
        });
        self.generics.insert(generic, first.clone());
        first
    }

    /// The installed family whose name is `key` but for its blanks and capitals: the font is only
    /// missing in this weight, or under this name.
    fn same_family(&mut self, key: &str) -> Option<String> {
        let mut names = self.fcx.collection.family_names();
        let is = |name: &&str| {
            let name = squash(name);
            name.strip_suffix("variable").unwrap_or(&name) == key
        };
        names.find(is).map(str::to_owned)
    }

    /// The face of `family` that is most like the font, made as large, and whether it is as bold, or
    /// as light; `None`: the family is not installed.
    fn fitted(&mut self, wanted: &Wanted, family: &str, fit: Fit) -> Option<(StandIn, bool)> {
        let info = self.fcx.collection.family_by_name(family)?;
        let faces = self.faces_known(info.name());
        // "DejaVu Sans Condensed" is a name for some of the faces of DejaVu Sans.
        let named = Style::said_by(&words(family)).width;
        let width = wanted.face.width.or(named).unwrap_or(1.);
        let italic = wanted.face.italic;
        let face = nearest(&faces, wanted.weight(), italic, width)?.clone();
        let is = Style::of(&face);
        let weight = is.weight.unwrap_or(400.);
        // What looks like Impact is as bold as that, whatever it calls it.
        let asked = match fit {
            Fit::Other => wanted.weight(),
            Fit::Same | Fit::Alike => wanted.face.weight.unwrap_or(400.),
        };
        let thin = asked >= BOLD && weight < BOLD;
        let as_bold = match fit {
            _ if thin => false,
            Fit::Same => true,
            _ => !(asked < 350. && weight >= 350. || asked > 800. && weight <= 700.),
        };
        let capitals = match fit {
            Fit::Same => [false; 2],
            Fit::Alike | Fit::Other => known::capitals(&wanted.key),
        };
        let slants = [false, italic];
        let sizes = slants.map(|i| self.size_beside(wanted, &faces, &face, (width, i), capitals));
        let near = |a: f64, by: f64| (a - 1.).abs() < by;
        let size = match (fit, sizes) {
            // Where the widths are the same as they should be, how high the letters are is left as
            // it is: Liberation Sans has lower ones than Arial, and is known like that.
            (Fit::Same, [upright, _]) if near(upright[0], 0.012) => [1.; 2],
            (_, [_, [wide, high]]) if near(wide, 0.01) && near(high, 0.03) => [1.; 2],
            (_, [_, size]) => size,
        };
        // (Its name could be that of another font, too, or not be read yet.)
        self.resolved.insert(
            face.postscript_name.to_lowercase(),
            FontMatch::Found(face.clone()),
        );
        let found = StandIn {
            font: face.postscript_name,
            faux: [thin, italic && !is.italic],
            capitals,
            size,
        };
        Some((found, as_bold))
    }

    /// How much wider and higher `face` has to be to be as large as the font, of the faces so wide and
    /// slanted.
    fn size_beside(
        &mut self,
        wanted: &Wanted,
        faces: &[FontFace],
        face: &FontFace,
        (width, italic): (f32, bool),
        capitals: [bool; 2],
    ) -> [f64; 2] {
        let [regular, bold, height] = wanted.known.as_ref().map_or([0; 3], |k| k.size);
        let said = drawn_width(wanted.face.width.unwrap_or(1.));
        // Compared are the faces that the numbers are of.
        let (number, weight) = if wanted.weight() >= BOLD && bold > 0 {
            (bold, 700.)
        } else {
            (regular, 400.)
        };
        let alone = wanted.family_style.weight.is_some();
        let reference = nearest(faces, weight, italic, width);
        let reference = reference.filter(|_| !alone).unwrap_or(face).clone();
        let Some([wide, high]) = self.measured(&reference, capitals) else {
            return [1.; 2];
        };
        let high = match height {
            0 => 1.,
            height => f64::from(height) / 1000. / high,
        };
        let wide = match number {
            // Lower letters are narrower ones.
            0 if wanted.face.width.is_none() => high,
            0 => high * said / drawn_width(Style::of(face).width.unwrap_or(1.)),
            number => f64::from(number) / 1000. * said / wide,
        };
        [wide.clamp(0.5, 1.6), high.clamp(0.8, 1.25)]
    }

    /// The average width of the characters of [`SAMPLE`] and the height of capitals in `face`, in ems.
    fn measured(&mut self, face: &FontFace, [all, small]: [bool; 2]) -> Option<[f64; 2]> {
        const UNITS: f32 = 1000.;
        let (info, data) = self.file_of(face)?;
        let font = skrifa::FontRef::from_index(data.as_ref(), info.index()).ok()?;
        let axes = face.instance.iter().flat_map(|i| &i.variation);
        let axes = axes.map(|(tag, at)| (skrifa::Tag::new(tag), *at));
        let location = font.axes().location(axes);
        let metrics = font.glyph_metrics(Size::new(UNITS), &location);
        let map = font.charmap();
        let mut whole = 0.;
        for c in SAMPLE.chars() {
            let (c, size) = match c.to_ascii_uppercase() {
                upper if c.is_ascii_lowercase() && small => (upper, crate::layout::SMALL_CAPS_SIZE),
                upper if all => (upper, 1.),
                _ => (c, 1.),
            };
            whole += f64::from(metrics.advance_width(map.map(c)?)?) * size;
        }
        let high = f64::from(metrics.bounds(map.map('H')?)?.y_max);
        let units = f64::from(UNITS);
        let wide = whole / SAMPLE.chars().count() as f64;
        (wide > 0. && high > 0.).then_some([wide / units, high / units])
    }
}

/// Says once in the log what is drawn for a font.
fn log(name: &str, found: Option<&StandIn>) {
    use std::collections::BTreeSet;
    static SAID: parking_lot::Mutex<BTreeSet<String>> = parking_lot::Mutex::new(BTreeSet::new());
    // (In the window, not all fonts are known at first.)
    if !super::fonts_are_known() || !SAID.lock().insert(name.to_owned()) {
        return;
    }
    match found {
        Some(StandIn { font, size, .. }) => {
            tracing::info!("the font {name} is not installed; {font} is drawn, {size:?} as large");
        }
        None => tracing::info!("the font {name} is not installed, and nothing stands in for it"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe() {
        let Ok(names) = std::env::var("BAE_PROBE") else { return };
        let mut fonts = FontSystem::new();
        let started = std::time::Instant::now();
        for name in names.split(',') {
            let missing = fonts.resolve(name) == FontMatch::Missing;
            let at = std::time::Instant::now();
            let s = fonts.stand_in(name);
            let took = at.elapsed().as_micros();
            println!("{name:34} {}", match s {
                None if missing => "nothing".to_owned(),
                None => "installed".to_owned(),
                Some(s) => format!("{:32} faux {:?} caps {:?} size {:.3} {:.3}  {took} us", s.font, s.faux, s.capitals, s.size[0], s.size[1]),
            });
        }
        println!("{} ms", started.elapsed().as_millis());
    }
}
