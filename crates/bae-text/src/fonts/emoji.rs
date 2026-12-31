//! Which characters are emoji, on Linux, and the font that draws them.
//!
//! On the Mac and on Windows one font has them, and no other that a text falls back to. Here many of
//! these have black and white signs for some (DejaVu Sans has the smileys), those that stand in for
//! missing fonts among them: in a row of emoji some were in colours and others were not.

use std::collections::HashMap;
use std::ops::Range;

use bae_model::TextDocument;
use fontique::GenericFamily;
use icu_properties::{CodePointMapData, CodePointSetData, props};
use icu_segmenter::GraphemeClusterSegmenter;
use skrifa::{FontRef, MetadataProvider, Tag};

use super::{FontMatch, FontSystem, stand_in};

/// After a character: it is a picture in colours; it is a sign as others are.
const COLORS: char = '\u{fe0f}';
const PLAIN: char = '\u{fe0e}';

/// How an emoji is shown (UTS #51).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
    /// As a picture in colours.
    Picture,
    /// As a sign like others, but in a font of emoji: a heart that nothing asks colours for.
    Sign,
    /// As a sign: colours are not wanted.
    Plain,
}

/// How `cluster`, one character to the reader, is shown; `None`: it is no emoji.
fn shown(cluster: &str) -> Option<Shown> {
    const KEYCAP: char = '\u{20e3}';
    const JOINER: char = '\u{200d}';
    let mut chars = cluster.chars();
    let first = chars.next()?;
    let second = chars.next();
    if !CodePointSetData::new::<props::Emoji>().contains(first) {
        return None;
    }
    let is_skin = |c| CodePointSetData::new::<props::EmojiModifier>().contains(c);
    let asked = second.is_some_and(|c| c == COLORS || c == KEYCAP || is_skin(c));
    match second {
        Some(PLAIN) => Some(Shown::Plain),
        _ if asked || by_default(first) => Some(Shown::Picture),
        // (Digits are among the characters that emoji begin with.)
        _ if first.is_ascii() => None,
        _ if cluster.contains(JOINER) => Some(Shown::Picture),
        _ => Some(Shown::Sign),
    }
}

/// Whether `cluster`, one character to the reader, is to be a picture in colours.
pub fn is_picture(cluster: &str) -> bool {
    shown(cluster) == Some(Shown::Picture)
}

/// Whether `ch` is a picture where nothing says otherwise.
pub(super) fn by_default(ch: char) -> bool {
    CodePointSetData::new::<props::EmojiPresentation>().contains(ch)
}

/// Whether `ch` is one of those that only fonts for Chinese, Japanese and Korean have, or for emoji.
fn is_wide(ch: char) -> bool {
    use props::EastAsianWidth as Width;
    let width = CodePointMapData::<Width>::new().get(ch);
    !crate::named::draws_nothing(ch) && (width == Width::Wide || width == Width::Fullwidth)
}

/// Whether `font` has pictures in colours of a kind that is drawn here (those in `SVG ` are not).
pub(super) fn has_pictures(font: &FontRef<'_>) -> bool {
    let has = |table: &[u8; 4]| font.table_data(Tag::new(table)).is_some();
    has(b"CBDT") || has(b"COLR") || has(b"sbix")
}

impl FontSystem {
    /// The emoji in `doc` that are drawn with another font than its own, and the family of that: those
    /// that its fonts do not have, as far as they are installed, or have without the colours asked for.
    pub(crate) fn emoji_of(&mut self, doc: &TextDocument) -> Vec<(Range<usize>, String)> {
        let mut found: Vec<(Range<usize>, String)> = Vec::new();
        if doc.text.is_ascii() {
            return found;
        }
        let (mut byte, mut index) = (0, 0);
        for end in GraphemeClusterSegmenter::new()
            .segment_str(&doc.text)
            .skip(1)
        {
            let cluster = &doc.text[byte..end];
            let at = index..index + cluster.chars().count();
            (byte, index) = (end, at.end);
            let Some(shown) = shown(cluster) else {
                continue;
            };
            let chars: Vec<char> = cluster.chars().collect();
            let font = &doc.style_at(at.start).font;
            let family = match shown {
                Shown::Sign if !stand_in::is_for_emoji(font) => continue,
                Shown::Plain => self.sign_font(font, chars[0]),
                _ => self.emoji_font(),
            };
            let Some(family) = family.filter(|f| self.without_glyph(f, &chars[..1]).is_empty())
            else {
                continue;
            };
            let own = self.resolve(font) != FontMatch::Missing
                && self.without_glyph(font, &chars).is_empty()
                && (!chars.contains(&COLORS) || self.font(font).is_some_and(|f| has_pictures(&f)));
            if own {
                continue;
            }
            match found.last_mut() {
                Some((last, by)) if last.end == at.start && *by == family => last.end = at.end,
                _ => found.push((at, family)),
            }
        }
        found
    }

    /// The characters in `doc` that After Effects needs another font for, besides those that its
    /// installed fonts have nothing for: whole emoji in colours, and what a font that is missing here is
    /// known not to have. (There is no emoji and no Chinese in Arial, whether it is here or not.)
    pub(crate) fn lacked_elsewhere(&mut self, doc: &TextDocument) -> Vec<usize> {
        let emoji = self.emoji_of(doc).into_iter().flat_map(|(at, _)| at);
        let chars = doc.text.chars().enumerate();
        let wide = chars.filter_map(|(i, ch)| is_wide(ch).then_some((i, false)));
        // Of each font whether it has none of the emoji and none of the others.
        let mut fonts: HashMap<&str, [bool; 2]> = HashMap::new();
        let mut lacking = Vec::new();
        for (i, is_emoji) in emoji.map(|i| (i, true)).chain(wide) {
            let font = doc.style_at(i).font.as_str();
            let [no_emoji, no_others] = *fonts.entry(font).or_insert_with(|| {
                if self.resolve(font) == FontMatch::Missing {
                    stand_in::known_to_lack(font)
                } else {
                    [true, false]
                }
            });
            let lacks = if is_emoji { no_emoji } else { no_others };
            if lacks {
                lacking.push(i);
            }
        }
        lacking
    }

    /// Whether `font`, by its PostScript name, is where the system's emoji are drawn from.
    pub(crate) fn draws_emoji(&mut self, font: &str) -> bool {
        let family = self.emoji_font();
        let FontMatch::Found(face) = self.resolve(font) else {
            return false;
        };
        family.is_some_and(|family| family == face.family)
    }

    /// The family of the system's emoji; `None`: it has none in colours.
    pub(crate) fn emoji_font(&mut self) -> Option<String> {
        self.known_first(GenericFamily::Emoji, |fonts| {
            fonts.first_with(GenericFamily::Emoji, |font| {
                has_pictures(font) && font.charmap().map('\u{1f600}').is_some()
            })
        })
    }

    /// The family that has the emoji `ch` as a sign in place of `font`; `None`: what is drawn for that
    /// has it, or no family does.
    fn sign_font(&mut self, font: &str, ch: char) -> Option<String> {
        let drawn = self.stand_in(font).map(|other| other.font);
        if drawn.is_some_and(|font| self.without_glyph(&font, &[ch]).is_empty()) {
            return None;
        }
        self.first_with(GenericFamily::SansSerif, |font| {
            !has_pictures(font) && stand_in::draws(font, ch)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made::Made;
    use crate::named::EMOJI;

    /// Letters, and one font that has a smiley and a heart among them; and a font of emoji. The system
    /// lists them as one with Noto Sans, DejaVu Sans and Noto Color Emoji does.
    fn fonts() -> FontSystem {
        let mut fonts = FontSystem::without_system_fonts();
        let signs = "\u{1f600}\u{2764}\u{2192}";
        for (family, size, signs) in [
            ("Plain Sans", 600, ""),
            ("Liberation Sans", 566, ""),
            ("Signs", 700, signs),
            // (It stands in for Segoe UI, twice as wide.)
            ("Open Sans", 1086, signs),
        ] {
            let font = Made {
                family,
                postscript_name: &family.replace(' ', ""),
                weight: 400,
                size: [size, 700],
                signs,
                ..Made::default()
            };
            fonts.register_font_data(font.file());
        }
        let emoji = include_bytes!("../../tests/fonts/emoji.ttf");
        fonts.register_font_data(emoji.to_vec());
        let collection = &mut fonts.fcx.collection;
        for (kind, families) in [
            (
                GenericFamily::SansSerif,
                &["Plain Sans", "Signs", "BAEFixtureEmoji"][..],
            ),
            (
                GenericFamily::Emoji,
                &["Signs", "BAEFixtureEmoji", "Plain Sans"],
            ),
        ] {
            let ids: Vec<_> = (families.iter())
                .map(|family| collection.family_id(family).unwrap())
                .collect();
            collection.set_generic_families(kind, ids.into_iter());
        }
        fonts
    }

    /// The first letter of the font that each character of `text` is drawn with; `.`: none is.
    fn drawn(fonts: &mut FontSystem, text: &str, font: &str) -> String {
        let layout = crate::layout_text(fonts, &TextDocument::new(text, font, 100.));
        let mut drawn = vec!['.'; text.chars().count()];
        for run in &layout.runs {
            let name = super::super::postscript_name(run.font.data.as_ref(), run.font.index);
            for glyph in run.glyphs.iter().filter(|g| g.id != 0) {
                let at = layout.chars[glyph.char_index].source.clone();
                drawn[at].fill(name.as_ref().unwrap().chars().next().unwrap());
            }
        }
        drawn.into_iter().collect()
    }

    /// Emoji come from the font with pictures, whatever other fonts have of them, and what is a letter
    /// where nothing asks for a picture from one of the others.
    #[test]
    fn emoji_are_drawn_in_colours() {
        let mut fonts = fonts();
        // A smiley, with colours and without; a heart, without and with; a keycap; an arrow.
        let smiles = "a\u{1f600}b\u{1f600}\u{fe0e}";
        let hearts = "\u{2764}c\u{2764}\u{fe0f}";
        let others = "1\u{fe0f}\u{20e3}1\u{2192}";
        for (font, smile, heart, other) in [
            ("PlainSans", "PBPSS", "SPBB", "BBBPS"),
            // What the text's own font has is taken, but where colours are asked for.
            ("Signs", "SSSSS", "SSBB", "BBBSS"),
            // Its stand-in is not asked: it is missing.
            ("ArialMT", "LBLSS", "SLBB", "BBBLS"),
            ("SegoeUI", "OBOOO", "OOBB", "BBBOO"),
            // (Letters in a font of emoji.)
            ("AppleColorEmoji", "PBPSS", "BPBB", "BBBPS"),
        ] {
            for (text, expected) in [(smiles, smile), (hearts, heart), (others, other)] {
                assert_eq!(drawn(&mut fonts, text, font), expected, "{text} in {font}");
            }
        }
    }

    /// A font of emoji that is missing is as good as there: its emoji are drawn in colours. Without
    /// any other it is missed.
    #[test]
    fn emoji_are_drawn_for_a_missing_font_of_theirs() {
        let mut fonts = fonts();
        for font in [EMOJI, "SegoeUIEmoji", "AppleColorEmoji"] {
            let drawn = fonts.drawn_for(font);
            assert_eq!(drawn, Some(("BAEFixtureEmoji".to_owned(), true)), "{font}");
            let mut none = FontSystem::without_system_fonts();
            assert_eq!(none.drawn_for(font), None, "{font}");
        }
        assert_eq!(fonts.drawn_for("BAEFixtureEmoji"), None, "it is there");
    }

    /// Saved for After Effects, emoji are under the font it has for them, also where the letters around
    /// them are in one that is missing here, and Chinese is not under Arial. Of a font nobody knows
    /// anything of, nothing is said.
    #[test]
    fn a_text_is_saved_under_fonts_that_have_its_characters() {
        let mut fonts = fonts();
        let han = Made {
            family: "Han",
            postscript_name: "Han-Regular",
            weight: 400,
            size: [1000, 700],
            signs: "中，",
            ..Made::default()
        };
        fonts.register_font_data(han.file());
        // A smiley, a heart in colours, a keycap; Chinese with its comma and its blank.
        let text = "a\u{1f600}\u{2764}\u{fe0f}1\u{fe0f}\u{20e3}中，\u{3000}b";
        let named = ["Han-Regular"; 2];
        for (font, letters, emoji, chinese) in [
            ("PlainSans", "PlainSans", EMOJI, named),
            // It has a smiley and a heart, but not in colours.
            ("Signs", "Signs", EMOJI, named),
            ("ArialMT", "ArialMT", EMOJI, named),
            ("SimSun", "SimSun", EMOJI, ["SimSun"; 2]),
            ("Unheard-Of", "Unheard-Of", "Unheard-Of", ["Unheard-Of"; 2]),
            (
                "SegoeUIEmoji",
                "SegoeUIEmoji",
                "SegoeUIEmoji",
                ["SegoeUIEmoji"; 2],
            ),
        ] {
            let mut doc = TextDocument::new(text, font, 100.);
            crate::name_fonts(&mut fonts, &mut doc, |_| ());
            let is: Vec<_> = (0..text.chars().count())
                .map(|i| doc.style_at(i).font.as_str())
                .collect();
            let smiley = if font == "Signs" { "Signs" } else { emoji };
            let mut wants = vec![letters, smiley];
            wants.extend([emoji; 5]);
            wants.extend(chinese);
            wants.extend([letters; 2]);
            assert_eq!(is, wants, "{font}");
        }
        // The system's own by its name.
        let mut doc = TextDocument::new("\u{1f600}", "BAEFixtureEmoji", 100.);
        crate::name_fonts(&mut fonts, &mut doc, |name| panic!("{name}"));
        assert_eq!(doc.style.font, EMOJI);
    }

    /// A stand-in is made as large as its font, the emoji between its letters are not; and an emoji
    /// alone is as large as its picture.
    #[test]
    fn emoji_are_as_large_as_their_font_has_them() {
        let mut fonts = fonts();
        let doc = TextDocument::new("H\u{1f600}H", "SegoeUI", 100.);
        let layout = crate::layout_text(&mut fonts, &doc);
        let advances: Vec<_> = layout.chars.iter().map(|c| c.advance.round()).collect();
        assert_eq!(advances, [54., 125., 54.]);

        let doc = TextDocument::new("\u{1f600}", "ArialMT", 160.);
        let bounds = crate::layout_text(&mut fonts, &doc).bounds(true).unwrap();
        let sides = [bounds.x0, bounds.y0, bounds.x1, bounds.y1];
        assert_eq!(sides.map(f64::round), [10., -140., 210., 20.]);
    }

    #[test]
    fn how_emoji_are_shown() {
        use Shown::{Picture, Plain, Sign};
        for (cluster, is) in [
            ("\u{1f600}", Some(Picture)),
            ("\u{1f600}\u{fe0e}", Some(Plain)),
            // The heart, which is a sign by itself.
            ("\u{2764}", Some(Sign)),
            ("\u{2764}\u{fe0e}", Some(Plain)),
            ("\u{2764}\u{fe0f}", Some(Picture)),
            ("\u{2764}\u{200d}\u{1f525}", Some(Picture)),
            ("\u{a9}", Some(Sign)),
            // A hand, which is a picture with a colour of its skin.
            ("\u{261d}", Some(Sign)),
            ("\u{261d}\u{1f3fd}", Some(Picture)),
            // Keycaps, and what they begin with.
            ("1", None),
            ("#", None),
            ("1\u{fe0f}\u{20e3}", Some(Picture)),
            ("1\u{20e3}", Some(Picture)),
            // Germany; England; a woman at a computer.
            ("\u{1f1e9}\u{1f1ea}", Some(Picture)),
            (
                "\u{1f3f4}\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
                Some(Picture),
            ),
            ("\u{1f469}\u{200d}\u{1f4bb}", Some(Picture)),
            ("a", None),
            ("中", None),
            ("", None),
        ] {
            assert_eq!(shown(cluster), is, "{cluster:?}");
        }
    }
}
