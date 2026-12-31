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
use std::sync::atomic::Ordering;

use fontique::GenericFamily;
use skrifa::{MetadataProvider, instance::Size};

use super::{FontFace, FontMatch, FontSystem, SCRIPT_COUNT, SCRIPTS, StandIn, squash};
use known::Kind;
use names::{BOLD, Style, Wanted, words};

mod fontconfig;
mod known;
mod names;

/// The characters whose average width says how wide a font is.
const SAMPLE: &str = "Hamburgefonstiv HAMBURGEFONSTIV 0123456789";

/// Why a family may do.
#[derive(Clone, Copy, PartialEq)]
enum Fit {
    /// It is the font's own.
    Own,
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
        if let Some(family) = self.same_family(&wanted.family)
            && let Some((found, _)) = self.fitted(&wanted, &family, Fit::Own, italic)
        {
            return Some(found);
        }
        let mut families: Vec<(String, Fit)> = Vec::new();
        if self.system_scan.is_some() {
            let good = fontconfig::as_good_as(&wanted.family);
            families.extend(good.into_iter().map(|family| (family, Fit::Same)));
        }
        if let Some(known) = &wanted.known {
            families.extend(known::list(known.same).map(|f| (f.to_owned(), Fit::Same)));
            families.extend(known::list(known.like).map(|f| (f.to_owned(), Fit::Alike)));
        }
        // The first that has the weight; for want of one, the first.
        let mut first = None;
        for (family, fit) in families {
            if let Some((found, as_bold)) = self.fitted(&wanted, &family, fit, italic) {
                if as_bold {
                    return Some(found);
                }
                first.get_or_insert(found);
            }
        }
        // A bolder font for the Latin letters alone would leave the others as they are.
        if first.is_some() && wanted.known.is_some_and(|known| known.is_east_asian()) {
            return first;
        }

        let sans = self.first_of(GenericFamily::SansSerif);
        let kind = wanted.kind.or_else(|| self.kind_by_rules(&wanted.family));
        let mut others: Vec<(Option<String>, bool)> = Vec::new();
        match kind {
            Some(Kind::Serif) => others.push((self.first_of(GenericFamily::Serif), italic)),
            Some(Kind::Mono) => others.push((self.first_of(GenericFamily::Monospace), italic)),
            Some(Kind::Script) => {
                // Without a font for that the system names its sans serif. Slanted letters with
                // serifs come nearer.
                let cursive = self.first_of(GenericFamily::Cursive);
                others.push((cursive.filter(|f| Some(f) != sans.as_ref()), italic));
                others.push((self.first_of(GenericFamily::Serif), true));
            }
            _ => {}
        }
        others.push((sans, italic));
        for (family, italic) in others {
            if let Some(family) = family
                && let Some((found, as_bold)) = self.fitted(&wanted, &family, Fit::Alike, italic)
            {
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
        let collection = &mut self.fcx.collection;
        let families: Vec<_> = collection.generic_families(generic).collect();
        let first = families.into_iter().find_map(|id| {
            let family = collection.family(id)?;
            let font = family.default_font()?;
            let data = font.load(Some(&mut self.fcx.source_cache))?;
            let file = skrifa::FontRef::from_index(data.as_ref(), font.index()).ok()?;
            let map = file.charmap();
            let has = |c: char| map.map(c).is_some_and(|glyph| glyph.to_u32() != 0);
            "aA0".chars().all(has).then(|| family.name().to_owned())
        });
        self.generics.insert(generic, first.clone());
        first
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
    /// as light; `None`: the family is not installed.
    fn fitted(
        &mut self,
        wanted: &Wanted,
        family: &str,
        fit: Fit,
        italic: bool,
    ) -> Option<(StandIn, bool)> {
        let info = self.fcx.collection.family_by_name(family)?;
        let faces = self.faces_known(info.name());
        // "DejaVu Sans Condensed" is a name for some of the faces of DejaVu Sans.
        let named = Style::of_family(&words(family));
        let width = wanted.face.width.or(named.width).unwrap_or(1.);
        let face = nearest(&faces, wanted.weight(), italic, width)?.clone();
        let is = Style::of(&face);
        // (Archivo Black calls its only weight a regular one.)
        let weight = (is.weight.unwrap_or(400.)).max(named.weight.unwrap_or(0.));
        let thin = wanted.weight() >= BOLD && weight < BOLD;
        let said = wanted.face.weight.unwrap_or(400.);
        let as_bold = !(thin || said < 350. && weight >= 350. || said > 800. && weight <= 700.);
        let capitals = match fit {
            Fit::Own | Fit::Same => [false; 2],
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
            Fit::Same if near(beside(self, false)[0], 0.012) => [1.; 2],
            Fit::Same | Fit::Alike => beside(self, italic),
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
        let found = StandIn {
            font: face.postscript_name,
            faux: [thin, italic && !is.italic],
            capitals,
            size,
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
        let font = skrifa::FontRef::from_index(data.as_ref(), info.index()).ok()?;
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
            tracing::info!("the font {name} is not installed; {font} is drawn, {size:.3?} as large");
        }
        None => tracing::info!("the font {name} is not installed, and nothing stands in for it"),
    }
}
