//! Which characters are emoji, on Linux, and the font that draws them.
//!
//! On the Mac and on Windows one font has them, and no other that a text falls back to. Here many of
//! these have black and white signs for some (DejaVu Sans has the smileys), those that stand in for
//! missing fonts among them: in a row of emoji some were in colours and others were not.

use std::ops::Range;

use bae_model::TextDocument;
use fontique::GenericFamily;
use icu_properties::{CodePointSetData, props};
use icu_segmenter::GraphemeClusterSegmenter;
use skrifa::{FontRef, MetadataProvider, Tag};

use super::{FontMatch, FontSystem, stand_in};

/// After a character: it is a picture in colours; it is a letter as others are.
const COLORS: char = '\u{fe0f}';
const LETTER: char = '\u{fe0e}';

/// Whether `cluster`, one character to the reader, is a picture in colours (UTS #51). `Some(false)`:
/// only in a font of emoji, as a heart that nothing asks colours for; `None`: it is none.
fn colors(cluster: &str) -> Option<bool> {
    const KEYCAP: char = '\u{20e3}';
    const JOINER: char = '\u{200d}';
    let mut chars = cluster.chars();
    let first = chars.next()?;
    let second = chars.next();
    if second == Some(LETTER) || !CodePointSetData::new::<props::Emoji>().contains(first) {
        return None;
    }
    let is_skin = |c| CodePointSetData::new::<props::EmojiModifier>().contains(c);
    let asked = second.is_some_and(|c| c == COLORS || c == KEYCAP || is_skin(c));
    if asked || by_default(first) || !first.is_ascii() && cluster.contains(JOINER) {
        return Some(true);
    }
    // (A digit is one of the characters that emoji begin with.)
    (!first.is_ascii()).then_some(false)
}

/// Whether `ch` is a picture where nothing says otherwise.
pub(super) fn by_default(ch: char) -> bool {
    CodePointSetData::new::<props::EmojiPresentation>().contains(ch)
}

/// Whether `font` has pictures in colours of a kind that is drawn here (those in `SVG ` are not).
fn has_pictures(font: &FontRef<'_>) -> bool {
    let has = |table: &[u8; 4]| font.table_data(Tag::new(table)).is_some();
    has(b"CBDT") || has(b"COLR") || has(b"sbix")
}

impl FontSystem {
    /// The characters of `doc` that the system's emoji are drawn for: the emoji that its own fonts do
    /// not have, as far as these are installed, or have without the colours asked for.
    pub(crate) fn emoji_of(&mut self, doc: &TextDocument) -> Vec<Range<usize>> {
        let mut found: Vec<Range<usize>> = Vec::new();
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
            let Some(always) = colors(cluster) else {
                continue;
            };
            let font = &doc.style_at(at.start).font;
            if !always && !stand_in::is_for_emoji(font) {
                continue;
            }
            let Some(emoji) = self.emoji_font() else {
                break;
            };
            let chars: Vec<char> = cluster.chars().collect();
            let own = self.resolve(font) != FontMatch::Missing
                && self.without_glyph(font, &chars).is_empty()
                && (!chars.contains(&COLORS) || self.font(font).is_some_and(|f| has_pictures(&f)));
            if own || !self.without_glyph(&emoji, &chars[..1]).is_empty() {
                continue;
            }
            match found.last_mut().filter(|last| last.end == at.start) {
                Some(last) => last.end = at.end,
                None => found.push(at),
            }
        }
        found
    }

    /// The family of the system's emoji; `None`: it has none in colours.
    pub(crate) fn emoji_font(&mut self) -> Option<String> {
        self.first_with(GenericFamily::Emoji, |font| {
            has_pictures(font) && font.charmap().map('\u{1f600}').is_some()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_an_emoji() {
        for (cluster, is) in [
            ("\u{1f600}", Some(true)),
            ("\u{1f600}\u{fe0e}", None),
            // The heart, which is a letter by itself.
            ("\u{2764}", Some(false)),
            ("\u{2764}\u{fe0e}", None),
            ("\u{2764}\u{fe0f}", Some(true)),
            ("\u{2764}\u{200d}\u{1f525}", Some(true)),
            ("\u{a9}", Some(false)),
            // A hand, which is one with a colour of its skin.
            ("\u{261d}", Some(false)),
            ("\u{261d}\u{1f3fd}", Some(true)),
            // Keycaps, and what they begin with.
            ("1", None),
            ("#", None),
            ("1\u{fe0f}\u{20e3}", Some(true)),
            ("1\u{20e3}", Some(true)),
            // Germany; England; a woman at a computer.
            ("\u{1f1e9}\u{1f1ea}", Some(true)),
            (
                "\u{1f3f4}\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
                Some(true),
            ),
            ("\u{1f469}\u{200d}\u{1f4bb}", Some(true)),
            ("a", None),
            ("中", None),
            ("", None),
        ] {
            assert_eq!(colors(cluster), is, "{cluster:?}");
        }
    }
}
