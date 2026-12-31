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
//! the same kind; its sans serif. A bold face goes before one that has to be made bold: who has only
//! the regular Arial gets the bold Liberation Sans, not a thickened Arial. A font without outlines, of
//! bitmaps for terminals, draws nothing here and stands in for none.

use std::cmp::Ordering::Equal;
use std::sync::atomic::Ordering;

use fontique::GenericFamily;
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, GlyphId, MetadataProvider};

use super::{FontFace, FontMatch, FontSystem, SCRIPT_COUNT, SCRIPTS, StandIn, emoji, squash};
use known::Kind;
use names::{BOLD, Style, Wanted, words};

pub(super) mod fontconfig;
mod known;
mod names;

/// Whether a font of that name has pictures instead of letters.
pub(super) fn is_for_emoji(name: &str) -> bool {
    Wanted::new(name).kind == Some(Kind::Emoji)
}

/// Whether a font of that name is known to have no emoji, and no Chinese, Japanese and Korean.
pub(super) fn known_to_lack(name: &str) -> [bool; 2] {
    let known = Wanted::new(name).known;
    let letters = known.filter(|known| known.kind != Kind::Emoji);
    [letters, letters.filter(|known| !known.is_east_asian())].map(|known| known.is_some())
}

/// The characters whose average width says how wide a font is.
const SAMPLE: &str = "Hamburgefonstiv HAMBURGEFONSTIV 0123456789";

/// Why a family may do.
#[derive(Clone, Copy, PartialEq)]
enum Fit {
    /// It is the font's own.
    Own,
    /// The user's fontconfig calls it as good.
    Ruled,
    /// It is said to be as wide, letter for letter.
    Same,
    /// It looks like it, or is of the same kind.
    Alike,
}

/// The face that comes nearest: in its width; bold or not, which is worse to imitate than a slant; in
/// its slant; in its weight.
fn nearest(faces: &[FontFace], weight: f32, italic: bool, width: f32) -> Option<&FontFace> {
    let far = |face: &FontFace| {
        let is = Style::of(face);
        let own = is.weight.unwrap_or(400.);
        // Of two as near, medium letters are drawn lighter and semibold ones bolder.
        let wrong_side = if weight < BOLD {
            own - weight
        } else {
            weight - own
        };
        (
            (is.width.unwrap_or(1.).max(0.1) / width).ln().abs(),
            (own >= BOLD) != (weight >= BOLD),
            is.italic != italic,
            (own - weight).abs(),
            wrong_side,
        )
    };
    let order = |a: &&FontFace, b: &&FontFace| far(a).partial_cmp(&far(b)).unwrap_or(Equal);
    faces.iter().min_by(order)
}

/// Whether `font` has an outline for `glyph`: something is drawn.
fn has_outline(font: &FontRef<'_>, glyph: GlyphId) -> bool {
    let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
    let bounds = metrics.bounds(glyph);
    bounds.is_some_and(|b| b.y_max > b.y_min)
}

/// Whether anything is drawn with `font`: it has outlines or pictures. One of black and white bitmaps, for
/// terminals, has neither.
pub(super) fn is_drawn(font: &FontRef<'_>) -> bool {
    emoji::has_pictures(font) || has_outlines(font)
}

fn has_outlines(font: &FontRef<'_>) -> bool {
    let mut glyphs = font.charmap().mappings();
    glyphs.any(|(_, glyph)| has_outline(font, glyph))
}

/// Whether `font` draws `ch`.
pub(super) fn draws(font: &FontRef<'_>, ch: char) -> bool {
    let glyph = font.charmap().map(ch);
    glyph.is_some_and(|glyph| glyph.to_u32() != 0 && has_outline(font, glyph))
}

/// How wide the letters are that a font calls so narrow, beside its normal ones.
fn drawn_width(ratio: f32) -> f64 {
    0.2 + 0.8 * f64::from(ratio)
}

impl FontSystem {
    /// What is drawn for `name`; `None`: it is installed, or there is nothing for it.
    pub(crate) fn stand_in(&mut self, name: &str) -> Option<StandIn> {
        if name.trim().is_empty() || self.resolve(name) != FontMatch::Missing {
            return None;
        }
        // (What a project says of its fonts may come after one was drawn.)
        let said = SCRIPT_COUNT.load(Ordering::Acquire);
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

    /// The PostScript name of the font that is drawn for `name`, and whether it is as good: its letters
    /// are as wide, as those of Liberation Sans for Arial, or both have emoji. `None`: it is installed,
    /// or nothing stands in for it.
    pub fn drawn_for(&mut self, name: &str) -> Option<(String, bool)> {
        if is_for_emoji(name) {
            let missing = !name.trim().is_empty() && self.resolve(name) == FontMatch::Missing;
            let family = missing.then(|| self.emoji_font())??;
            let face = self.faces_known(&family).into_iter().next()?;
            return Some((face.postscript_name, true));
        }
        self.stand_in(name).map(|other| (other.font, other.as_wide))
    }

    fn find_stand_in(&mut self, name: &str) -> Option<StandIn> {
        let mut wanted = Wanted::new(name);
        if wanted.kind == Some(Kind::Emoji) {
            return None;
        }
        if wanted.known.is_none() {
            let script = SCRIPTS.lock().get(name).copied();
            let serif = wanted.kind == Some(Kind::Serif);
            wanted.known = script.and_then(|s| known::for_script(s, serif));
        }
        let italic = wanted.face.italic;
        let own = self.same_family(&wanted.family);
        let own = own.and_then(|family| self.fitted(&wanted, &family, Fit::Own, italic));
        if let Some((found, true)) = &own
            && found.faux == [false; 2]
        {
            return Some(found.clone());
        }
        let mut families: Vec<(String, Fit, bool)> = Vec::new();
        if self.system_scan.is_some() {
            let good = fontconfig::as_good_as(&wanted.family);
            families.extend(good.into_iter().map(|family| (family, Fit::Ruled, italic)));
        }
        if let Some(known) = &wanted.known {
            for (names, fit) in [(known.same, Fit::Same), (known.like, Fit::Alike)] {
                families.extend(known::list(names).map(|name| (name.to_owned(), fit, italic)));
            }
        }
        if let Some((own, _)) = own {
            // Of the others only one that is the same, letter for letter, and has the face itself.
            families.retain(|(_, fit, _)| *fit != Fit::Alike);
            let mut same = families.iter().filter_map(|(family, fit, italic)| {
                let (found, as_bold) = self.fitted(&wanted, family, *fit, *italic)?;
                (as_bold && found.as_wide).then_some(found)
            });
            return same.next().or(Some(own));
        }
        let mut first = None;
        let found = self.first_fitted(&wanted, &families, &mut first);
        // A bolder font for the Latin letters alone would leave the others as they are.
        let east_asian = wanted.known.is_some_and(|known| known.is_east_asian());
        if found.is_some() || first.is_some() && east_asian {
            return found.or(first);
        }

        let sans = self.first_of(GenericFamily::SansSerif);
        let kind = wanted.kind.or_else(|| self.kind_by_rules(&wanted.family));
        families.clear();
        let mut add = |family: Option<String>, italic| {
            families.extend(family.map(|family| (family, Fit::Alike, italic)));
        };
        match kind {
            Some(Kind::Serif) => add(self.first_of(GenericFamily::Serif), italic),
            Some(Kind::Mono) => add(self.first_of(GenericFamily::Monospace), italic),
            Some(Kind::Script) => {
                // Without a font for that the system names its sans serif. Slanted letters with
                // serifs come nearer.
                let cursive = self.first_of(GenericFamily::Cursive);
                add(
                    cursive.filter(|family| Some(family) != sans.as_ref()),
                    italic,
                );
                add(self.first_of(GenericFamily::Serif), true);
            }
            _ => add(sans.clone(), italic),
        }
        let found = self.first_fitted(&wanted, &families, &mut first);
        found.or(first).or_else(|| {
            let sans = [(sans?, Fit::Alike, italic)];
            let mut first = None;
            self.first_fitted(&wanted, &sans, &mut first).or(first)
        })
    }

    /// What the first of `families` gives that is as bold as it should be, or as light. `first`: the
    /// first of them all.
    fn first_fitted(
        &mut self,
        wanted: &Wanted,
        families: &[(String, Fit, bool)],
        first: &mut Option<StandIn>,
    ) -> Option<StandIn> {
        for (family, fit, italic) in families {
            if let Some((found, as_bold)) = self.fitted(wanted, family, *fit, *italic) {
                if as_bold {
                    return Some(found);
                }
                first.get_or_insert(found);
            }
        }
        None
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

    /// The first family with Latin letters that the system has for a kind of font. For sans serif
    /// there is one as long as any font has them: rules of the user's may list others alone, as those
    /// for emoji that are to go before all letters.
    pub(crate) fn first_of(&mut self, generic: GenericFamily) -> Option<String> {
        let has_letters = |font: &FontRef<'_>| "aA0".chars().all(|c| draws(font, c));
        self.known_first(generic, |fonts| {
            let listed = fonts.first_with(generic, has_letters);
            if listed.is_some() || generic != GenericFamily::SansSerif {
                return listed;
            }
            let mut usual = known::list(known::USUAL).map(str::to_owned);
            let usual = usual.find(|name| fonts.family_fits(name, has_letters));
            usual.or_else(|| {
                let mut all: Vec<_> = fonts
                    .fcx
                    .collection
                    .family_names()
                    .map(String::from)
                    .collect();
                // (The same one every time.)
                all.sort_unstable();
                all.into_iter()
                    .find(|name| fonts.family_fits(name, has_letters))
            })
        })
    }

    /// The font `find` finds for a kind of font, looked for once: it is always the same for one kind.
    pub(super) fn known_first(
        &mut self,
        generic: GenericFamily,
        find: impl FnOnce(&mut Self) -> Option<String>,
    ) -> Option<String> {
        // (Before the first font is resolved: what was known may be of fonts that are gone.)
        self.sync_fonts();
        if let Some(known) = self.generics.get(&generic) {
            return known.clone();
        }
        let first = find(self);
        self.generics.insert(generic, first.clone());
        first
    }

    /// The first family that the system has for a kind of font and that `fits`.
    pub(super) fn first_with(
        &mut self,
        generic: GenericFamily,
        fits: impl Fn(&FontRef<'_>) -> bool,
    ) -> Option<String> {
        let collection = &mut self.fcx.collection;
        let listed: Vec<_> = collection.generic_families(generic).collect();
        let listed = listed.into_iter().filter_map(|id| {
            let name = collection.family_name(id)?;
            Some(name.to_owned())
        });
        let listed: Vec<String> = listed.collect();
        let mut listed = listed.into_iter();
        let first = listed.next()?;
        if self.family_fits(&first, &fits) {
            return Some(first);
        }
        // Of the fonts after the first the list has only those with other characters. The rules name them
        // all.
        let named = match self.system_scan {
            Some(_) => fontconfig::named(generic),
            None => Vec::new(),
        };
        let mut others = named.into_iter().chain(listed);
        others.find(|name| self.family_fits(name, &fits))
    }

    /// Whether the family of that name is there and its regular face `fits`.
    fn family_fits(&mut self, name: &str, fits: impl Fn(&FontRef<'_>) -> bool) -> bool {
        let family = self.fcx.collection.family_by_name(name);
        let font = family.as_ref().and_then(|family| family.default_font());
        let file = font.and_then(|font| {
            let data = font.load(Some(&mut self.fcx.source_cache))?;
            Some((data, font.index()))
        });
        file.is_some_and(|(data, index)| {
            FontRef::from_index(data.as_ref(), index).is_ok_and(|file| fits(&file))
        })
    }

    /// Whether anything is drawn with `face`: one of bitmaps alone has no outlines.
    fn draws_anything(&mut self, face: &FontFace) -> bool {
        self.file_of(face).is_some_and(|(info, data)| {
            FontRef::from_index(data.as_ref(), info.index()).is_ok_and(|font| has_outlines(&font))
        })
    }

    /// The installed family of that name, blanks and capitals aside: the font is only missing in this
    /// weight, or under this name.
    fn same_family(&mut self, wanted: &str) -> Option<String> {
        let mut names = self.fcx.collection.family_names();
        let is = |name: &&str| {
            let name = squash(name);
            name.strip_suffix("variable").unwrap_or(&name) == wanted
        };
        names.find(is).map(str::to_owned)
    }

    /// The face of `family` that is most like the font, made as large, and whether it is as bold, or
    /// as light, and no slanted one for an upright one; `None`: the family is not installed.
    fn fitted(
        &mut self,
        wanted: &Wanted,
        family: &str,
        fit: Fit,
        italic: bool,
    ) -> Option<(StandIn, bool)> {
        let info = self.fcx.collection.family_by_name(family)?;
        let mut faces = self.faces_known(info.name());
        // "DejaVu Sans Condensed" is a name for some of the faces of DejaVu Sans.
        let named = Style::of_family(&words(family));
        let width = wanted.face.width.or(named.width).unwrap_or(1.);
        let face = loop {
            let face = nearest(&faces, wanted.weight(), italic, width)?.clone();
            if self.draws_anything(&face) {
                break face;
            }
            faces.retain(|other| *other != face);
        };
        let is = Style::of(&face);
        // (Archivo Black calls its only weight a regular one.)
        let weight = (is.weight.unwrap_or(400.)).max(named.weight.unwrap_or(0.));
        let thin = wanted.weight() >= BOLD && weight < BOLD;
        let said = wanted.face.weight.unwrap_or(400.);
        // (Every program makes a font bold that the rules name and that has no such face.)
        let as_bold = !(thin && fit != Fit::Ruled
            || said < 350. && weight >= 350.
            || said > 800. && weight <= 700.
            || is.italic && !italic);
        let capitals = match fit {
            Fit::Own | Fit::Ruled | Fit::Same => [false; 2],
            Fit::Alike => known::capitals(&wanted.family),
        };
        let beside = |fonts: &mut Self, italic: bool| {
            fonts.size_beside(wanted, &faces, &face, (width, italic), capitals)
        };
        let near = |a: f64, by: f64| (a - 1.).abs() < by;
        let size = match fit {
            Fit::Own => {
                let narrow = drawn_width(wanted.face.width.unwrap_or(1.));
                [narrow / drawn_width(is.width.unwrap_or(1.)), 1.]
            }
            // Where the widths are the same as they should be, how high the letters are is left as
            // it is: Liberation Sans has lower ones than Arial, and is known like that.
            Fit::Ruled | Fit::Same if near(beside(self, false)[0], 0.012) => [1.; 2],
            Fit::Ruled | Fit::Same | Fit::Alike => beside(self, italic),
        };
        let size = match size {
            [wide, high] if near(wide, 0.01) && near(high, 0.03) => [1.; 2],
            size => size,
        };
        // (Not all names may be read yet.)
        let name = &face.postscript_name;
        if self.resolve(name) == FontMatch::Missing {
            let face = FontMatch::Found(face.clone());
            self.resolved.insert(name.to_lowercase(), face);
        }
        let faux = [thin, italic && !is.italic];
        let found = StandIn {
            font: face.postscript_name,
            faux,
            capitals,
            size,
            as_wide: matches!(fit, Fit::Ruled | Fit::Same) && size == [1.; 2] && faux == [false; 2],
        };
        Some((found, as_bold))
    }

    /// How much wider and higher `face` has to be to be as large as the font, seen from the faces that
    /// are so wide and slanted.
    fn size_beside(
        &mut self,
        wanted: &Wanted,
        faces: &[FontFace],
        face: &FontFace,
        (width, italic): (f32, bool),
        capitals: [bool; 2],
    ) -> [f64; 2] {
        let [regular, bold, height] = wanted.known.map_or([0; 3], |known| known.size);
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
        let font = FontRef::from_index(data.as_ref(), info.index()).ok()?;
        let axes = face.instance.iter().flat_map(|i| &i.variation);
        let axes = axes.map(|(tag, at)| (skrifa::Tag::new(tag), *at));
        let location = font.axes().location(axes);
        let metrics = font.glyph_metrics(Size::new(UNITS), &location);
        let map = font.charmap();
        let mut wide = 0.;
        for c in SAMPLE.chars() {
            let (c, size) = match c.to_ascii_uppercase() {
                upper if small && c != upper => (upper, crate::layout::SMALL_CAPS_SIZE),
                upper if all => (upper, 1.),
                _ => (c, 1.),
            };
            wide += f64::from(metrics.advance_width(map.map(c)?)?) * size;
        }
        wide /= SAMPLE.chars().count() as f64;
        let high = f64::from(metrics.bounds(map.map('H')?)?.y_max);
        let units = f64::from(UNITS);
        (wide > 0. && high > 0.).then_some([wide / units, high / units])
    }
}

/// Says in the log what is drawn for a font: once, and again when another one is, after fonts were
/// installed or removed.
fn log(name: &str, found: Option<&StandIn>) {
    use std::collections::BTreeMap;
    type Said = BTreeMap<String, Option<String>>;
    static SAID: parking_lot::Mutex<Said> = parking_lot::Mutex::new(BTreeMap::new());
    // (In the window, not all fonts are known at first.)
    if !super::fonts_are_known() {
        return;
    }
    let drawn = found.map(|other| other.font.clone());
    if SAID.lock().insert(name.to_owned(), drawn.clone()) == Some(drawn) {
        return;
    }
    match found {
        Some(StandIn { font, size, .. }) => {
            tracing::info!(
                "the font {name} is not installed; {font} is drawn, {size:.3?} as large"
            );
        }
        None => tracing::info!("the font {name} is not installed, and nothing stands in for it"),
    }
}

#[cfg(test)]
mod tests {
    use bae_model::TextDocument;

    use super::*;
    use crate::made::Made;

    /// A family: its name, how high its letters are, its faces: their weight, slant and how wide the
    /// characters are.
    type Family<'a> = (&'a str, u16, &'a [(u16, bool, u16)]);

    /// These fonts and no others. Their faces are called `LiberationSans-700i`.
    fn fonts(families: &[Family<'_>]) -> FontSystem {
        let mut fonts = FontSystem::without_system_fonts();
        for (family, height, faces) in families {
            for &(weight, italic, advance) in *faces {
                let slant = if italic { "i" } else { "" };
                let font = Made {
                    family,
                    postscript_name: &format!("{}-{weight}{slant}", family.replace(' ', "")),
                    weight,
                    italic,
                    size: [advance, *height],
                    ..Made::default()
                };
                assert!(!fonts.register_font_data(font.file()).is_empty());
            }
        }
        fonts
    }

    const LIBERATION: Family<'_> = (
        "Liberation Sans",
        688,
        &[
            (400, false, 566),
            (700, false, 585),
            (400, true, 566),
            (700, true, 585),
        ],
    );
    /// (Its slanted letters are narrower.)
    const SERIF: Family<'_> = (
        "Liberation Serif",
        655,
        &[
            (400, false, 534),
            (700, false, 558),
            (400, true, 521),
            (700, true, 544),
        ],
    );
    const NIMBUS: Family<'_> = ("Nimbus Sans", 729, &[(400, false, 566), (700, false, 585)]);
    const NOTO: Family<'_> = (
        "Noto Sans",
        714,
        &[
            (300, false, 550),
            (400, false, 575),
            (700, false, 597),
            (900, false, 640),
        ],
    );

    impl FontSystem {
        /// As if `family` were the system's font of that kind.
        fn set(&mut self, kind: GenericFamily, family: &str) {
            self.generics.insert(kind, Some(family.to_owned()));
        }
    }

    /// The name of what stands in, and its faux styles.
    fn found(fonts: &mut FontSystem, name: &str) -> (String, [bool; 2]) {
        let found = fonts.stand_in(name);
        found.map_or_else(Default::default, |found| (found.font, found.faux))
    }

    /// The families with the same widths, in the order in which they come nearest; the face that the
    /// name asks for.
    #[test]
    fn a_font_with_the_same_widths_stands_in() {
        let mut fonts = fonts(&[NIMBUS, NOTO, LIBERATION, SERIF]);
        for (missing, there) in [
            ("ArialMT", "LiberationSans-400"),
            ("Arial-BoldMT", "LiberationSans-700"),
            ("Arial-ItalicMT", "LiberationSans-400i"),
            ("Arial-BoldItalicMT", "LiberationSans-700i"),
            ("Arial", "LiberationSans-400"),
            ("Helvetica", "NimbusSans-400"),
            ("Helvetica-Bold", "NimbusSans-700"),
            ("TimesNewRomanPSMT", "LiberationSerif-400"),
            ("TimesNewRomanPS-BoldMT", "LiberationSerif-700"),
            ("TimesNewRomanPS-ItalicMT", "LiberationSerif-400i"),
            ("TimesNewRomanPS-BoldItalicMT", "LiberationSerif-700i"),
            ("Times-Italic", "LiberationSerif-400i"),
        ] {
            let stand_in = fonts.stand_in(missing).unwrap();
            assert_eq!(stand_in.font, there, "{missing}");
            assert_eq!(stand_in.faux, [false; 2], "{missing}");
            assert_eq!(stand_in.size, [1.; 2], "{missing}");
            assert_eq!(fonts.resolve(missing), FontMatch::Missing, "{missing}");
            assert_eq!(fonts.drawn_for(missing), Some((there.to_owned(), true)));
        }
        // A slanted face for want of it.
        let oblique = found(&mut fonts, "Helvetica-BoldOblique");
        assert_eq!(oblique, ("NimbusSans-700".to_owned(), [false, true]));
        // Another weight, and one that only looks alike.
        for other in ["Helvetica-BoldOblique", "Helvetica-Light", "SegoeUI"] {
            fonts.set(GenericFamily::SansSerif, "Noto Sans");
            let drawn = fonts.drawn_for(other);
            assert!(
                drawn.as_ref().is_some_and(|(_, as_wide)| !as_wide),
                "{other}: {drawn:?}"
            );
        }
        assert_eq!(fonts.stand_in("LiberationSans-400"), None, "it is there");
        assert_eq!(fonts.stand_in(""), None);
    }

    #[test]
    fn what_no_face_has_is_imitated() {
        let mut fonts = fonts(&[
            ("Liberation Serif", 655, &[(400, false, 534)]),
            ("Montserrat", 700, &[(400, false, 616), (700, false, 637)]),
            ("Anton", 859, &[(400, false, 454)]),
            ("Noto Sans CJK SC", 733, &[(400, false, 560)]),
        ]);
        fonts.set(GenericFamily::SansSerif, "Montserrat");
        fonts.set(GenericFamily::Serif, "Liberation Serif");
        for (missing, there, faux) in [
            // A serif made bold comes nearer than a bold sans serif.
            ("Georgia-Bold", "LiberationSerif-400", [true, false]),
            ("Unheard-Bold", "Montserrat-700", [false, false]),
            (
                "TimesNewRomanPS-ItalicMT",
                "LiberationSerif-400",
                [false, true],
            ),
            // Another face of the family before all others.
            ("Montserrat-Black", "Montserrat-700", [false, false]),
            ("Montserrat-SemiBoldItalic", "Montserrat-700", [false, true]),
            ("Montserrat-Light", "Montserrat-400", [false, false]),
            // Anton calls its only weight a regular one, and is as bold as Impact.
            ("Impact", "Anton-400", [false, false]),
            // Latin letters of another font would be bold, and the Chinese ones not.
            ("MicrosoftYaHei-Bold", "NotoSansCJKSC-400", [true, false]),
        ] {
            let stand_in = found(&mut fonts, missing);
            assert_eq!(stand_in, (there.to_owned(), faux), "{missing}");
        }
    }

    /// Who has one face of a family gets the twin's for the others, and not that one made bold or
    /// slanted, or a slanted one for an upright one. Without a twin it is made so.
    #[test]
    fn a_twin_goes_before_an_imitated_face() {
        let mut fonts = fonts(&[
            LIBERATION,
            SERIF,
            ("Arial", 716, &[(400, false, 566)]),
            ("Times New Roman", 662, &[(400, true, 521)]),
            ("Calibri", 634, &[(400, false, 502)]),
        ]);
        for (missing, there, faux) in [
            ("ArialMT", "Arial-400", [false; 2]),
            ("Arial-BoldMT", "LiberationSans-700", [false; 2]),
            ("Arial-ItalicMT", "LiberationSans-400i", [false; 2]),
            ("Arial-BoldItalicMT", "LiberationSans-700i", [false; 2]),
            ("TimesNewRomanPSMT", "LiberationSerif-400", [false; 2]),
            ("TimesNewRomanPS-BoldMT", "LiberationSerif-700", [false; 2]),
            ("TimesNewRomanPS-ItalicMT", "TimesNewRoman-400i", [false; 2]),
            // (Liberation Sans has none so light.)
            ("Arial-Light", "Arial-400", [false; 2]),
            ("Calibri-BoldItalic", "Calibri-400", [true; 2]),
        ] {
            let stand_in = found(&mut fonts, missing);
            assert_eq!(stand_in, (there.to_owned(), faux), "{missing}");
        }
    }

    /// Fonts of bitmaps for terminals have a name for each letter and draw none.
    #[test]
    fn a_font_without_outlines_stands_in_for_none() {
        let mut fonts = fonts(&[NOTO]);
        for (family, weight, empty) in [
            ("Bitmaps", 400, true),
            ("Liberation Mono", 400, true),
            ("Nimbus Mono PS", 400, false),
            ("Nimbus Mono PS", 700, true),
        ] {
            let font = Made {
                family,
                postscript_name: &format!("{}-{weight}", family.replace(' ', "")),
                weight,
                size: [600, 571],
                empty,
                ..Made::default()
            };
            assert_eq!(
                fonts.register_font_data(font.file()).len(),
                1 + usize::from(weight > 400)
            );
        }
        let collection = &mut fonts.fcx.collection;
        for (kind, families) in [
            (GenericFamily::Monospace, ["Bitmaps", "Nimbus Mono PS"]),
            (GenericFamily::SansSerif, ["Bitmaps", "Noto Sans"]),
        ] {
            let ids = families.map(|family| collection.family_id(family).unwrap());
            collection.set_generic_families(kind, ids.into_iter());
        }
        for (missing, there, faux) in [
            ("CourierNewPSMT", "NimbusMonoPS-400", [false; 2]),
            // Its bold face has none.
            ("CourierNewPS-BoldMT", "NimbusMonoPS-400", [true, false]),
            ("UnheardMono", "NimbusMonoPS-400", [false; 2]),
            ("Unheard-Bold", "NotoSans-700", [false; 2]),
            ("Bitmaps-Bold", "NotoSans-700", [false; 2]),
        ] {
            let stand_in = found(&mut fonts, missing);
            assert_eq!(stand_in, (there.to_owned(), faux), "{missing}");
        }
    }

    /// A file in two folders gives its faces once.
    #[test]
    fn a_face_is_listed_once() {
        let mut fonts = fonts(&[LIBERATION, ("Liberation Sans", 688, &[(700, false, 585)])]);
        let faces = fonts.faces("Liberation Sans").into_iter();
        let mut names: Vec<_> = faces.map(|face| face.postscript_name).collect();
        names.sort();
        let four = ["400", "400i", "700", "700i"].map(|face| format!("LiberationSans-{face}"));
        assert_eq!(names, four);
    }

    /// Without a font that looks like it, the system's of the same kind; none for emoji.
    #[test]
    fn the_kind_and_the_weight_stay() {
        let mut fonts = fonts(&[
            NIMBUS,
            NOTO,
            ("Noto Serif", 714, &[(400, false, 586), (400, true, 579)]),
            (
                "Noto Sans Mono",
                714,
                &[(400, false, 600), (700, false, 600)],
            ),
        ]);
        fonts.set(GenericFamily::SansSerif, "Noto Sans");
        fonts.set(GenericFamily::Serif, "Noto Serif");
        fonts.set(GenericFamily::Monospace, "Noto Sans Mono");
        fonts.set(GenericFamily::Cursive, "Noto Sans");
        for (missing, there) in [
            ("Unheard", "NotoSans-400"),
            ("Unheard-Black", "NotoSans-900"),
            ("UnheardSlab", "NotoSerif-400"),
            ("Didot-Italic", "NotoSerif-400i"),
            ("UnheardMono-Bold", "NotoSansMono-700"),
            ("Consolas", "NotoSansMono-400"),
            ("Helvetica-Light", "NotoSans-300"),
            ("Helvetica-Regular", "NimbusSans-400"),
            ("BrushScriptMT", "NotoSerif-400i"),
        ] {
            let stand_in = found(&mut fonts, missing);
            assert_eq!(stand_in, (there.to_owned(), [false; 2]), "{missing}");
        }
        for emoji in ["AppleColorEmoji", "SegoeUIEmoji", crate::named::EMOJI] {
            assert_eq!(fonts.stand_in(emoji), None, "{emoji}");
        }
    }

    /// Fonts that come later are taken, and project files say what script a font is for.
    #[test]
    fn what_becomes_known_later_counts() {
        let mut fonts = fonts(&[NOTO]);
        // (The system names no sans serif; there is always one.)
        let bold = found(&mut fonts, "Arial-BoldMT");
        assert_eq!(bold, ("NotoSans-700".to_owned(), [false; 2]));
        for (weight, name) in [(400, "Liberation-Sans"), (700, "Liberation-SansBold")] {
            let font = Made {
                family: "Liberation Sans",
                postscript_name: name,
                weight,
                italic: false,
                size: [566, 688],
                ..Made::default()
            };
            fonts.register_font_data(font.file());
        }
        let bold = found(&mut fonts, "Arial-BoldMT");
        assert_eq!(bold, ("Liberation-SansBold".to_owned(), [false; 2]));

        let han = Made {
            family: "Noto Serif CJK JP",
            postscript_name: "NotoSerifCJKjp-Regular",
            weight: 400,
            italic: false,
            size: [560, 733],
            ..Made::default()
        };
        fonts.register_font_data(han.file());
        let name = "BAEUnheardOfMincho-Medium";
        assert_eq!(found(&mut fonts, name).0, "NotoSans-400");
        crate::know_fonts(&format!(r#"{{"{name}":[1,0]}}"#));
        let japanese = found(&mut fonts, name);
        assert_eq!(japanese, ("NotoSerifCJKjp-Regular".to_owned(), [false; 2]));
    }

    /// A text in a missing font is as large as if the font were there, with its lines and what was
    /// set by hand where they were; in columns, too, however its letters stand there.
    #[test]
    fn a_text_is_as_large_as_in_its_own_font() {
        use bae_model::{BaselineDirection, LineOrientation};
        let mut fonts = fonts(&[
            ("Open Sans", 800, &[(400, false, 500), (700, false, 650)]),
            // As the table has Segoe UI.
            ("Exact", 700, &[(400, false, 543), (700, false, 582)]),
        ]);
        let document = |font: &str, bold: &str| {
            let mut doc = TextDocument::new("Han HAN\nha", font, 100.);
            doc.edit_styles(2..7, |style| style.tracking = 50.);
            doc.edit_styles(8..9, |style| {
                style.kerning = 80.;
                style.leading = Some(90.);
            });
            doc.edit_styles(0..4, |style| {
                style.font = bold.to_owned();
                style.horizontal_scale = 120.;
                style.baseline_shift = 7.;
            });
            doc.first_kerning = 30.;
            doc
        };
        for (lines, letters) in [
            (LineOrientation::Horizontal, BaselineDirection::Default),
            (LineOrientation::Vertical, BaselineDirection::Default),
            (LineOrientation::Vertical, BaselineDirection::UprightRoman),
            (LineOrientation::Vertical, BaselineDirection::TateChuYoko),
        ] {
            let mut lay_out = |font, bold| {
                let mut doc = document(font, bold);
                doc.line_orientation = lines;
                doc.edit_styles(0..usize::MAX, |style| style.baseline_direction = letters);
                crate::layout_text(&mut fonts, &doc)
            };
            let drawn = lay_out("SegoeUI", "SegoeUI-Bold");
            let exact = lay_out("Exact-400", "Exact-700");
            let of = format!("{lines:?}, {letters:?}");
            assert_eq!(drawn.font, FontMatch::Missing);
            assert_eq!(drawn.chars.len(), exact.chars.len());
            for (i, (a, b)) in drawn.chars.iter().zip(&exact.chars).enumerate() {
                assert!(
                    (a.advance - b.advance).abs() < 0.01,
                    "{of} {i}: {a:?} {b:?}"
                );
                assert!(
                    (a.origin - b.origin).hypot() < 0.01,
                    "{of} {i}: {a:?} {b:?}"
                );
            }
            for (a, b) in drawn.lines.iter().zip(&exact.lines) {
                // (How high a line is, is the drawn font's to say. A column is as wide as an em.)
                let is_line = lines == LineOrientation::Horizontal;
                let as_wide = (a.ascent - b.ascent).abs() < 0.01;
                assert!(is_line || as_wide, "{of}: {a:?} {b:?}");
                assert!((a.width - b.width).abs() < 0.01, "{of}: {a:?} {b:?}");
            }
            let (a, b) = (drawn.bounds(true).unwrap(), exact.bounds(true).unwrap());
            let sides = [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1];
            assert!(sides.iter().all(|by| by.abs() < 0.01), "{of}: {a:?} {b:?}");
        }
    }

    /// Characters that come from yet another font are not resized with it.
    #[test]
    fn a_character_from_elsewhere_keeps_its_size() {
        let mut fonts = fonts(&[("Open Sans", 700, &[(400, false, 1086)])]);
        let han = include_bytes!("../../tests/fonts/mixed.ttc");
        fonts.register_font_data(han.to_vec());
        let doc = TextDocument::new("H中H", "SegoeUI", 100.);
        let layout = crate::layout_text(&mut fonts, &doc);
        let advances: Vec<_> = layout.chars.iter().map(|c| c.advance.round()).collect();
        assert_eq!(advances, [54., 70., 54.]);
    }
}
