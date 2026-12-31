//! BAE: what the reader takes for one character, see BAE-PATCH.md.
//!
//! A letter with its marks has several code points, and so have most emoji (a flag, a family, a heart in
//! color). Between them there is no place for a caret.

use unicode_segmentation::UnicodeSegmentation as _;

use super::CharIndex;

/// Each, with where it begins and ends.
fn all(text: &str) -> impl Iterator<Item = (CharIndex, CharIndex, &str)> {
    let mut end = CharIndex::ZERO;
    text.graphemes(true).map(move |one| {
        let start = end;
        end = start + one.chars().count();
        (start, end, one)
    })
}

/// The one before `at`, or in which `at` is: where it begins, and it.
fn last_before(text: &str, at: CharIndex) -> Option<(CharIndex, &str)> {
    let before = all(text).take_while(|(start, ..)| *start < at);
    before.last().map(|(start, _, one)| (start, one))
}

/// Where the one before `at` begins.
pub fn before(text: &str, at: CharIndex) -> CharIndex {
    last_before(text, at).map_or(CharIndex::ZERO, |(start, _)| start)
}

/// Where the one after `at` ends.
pub fn after(text: &str, at: CharIndex) -> CharIndex {
    let mut ends = all(text).map(|(_, end, _)| end);
    ends.find(|end| *end > at).unwrap_or(at)
}

/// From where to `at` Backspace takes: a whole emoji, but of a letter only the last of its marks. They
/// were typed one after the other, and in many scripts a mark is a letter to the reader.
pub fn typed_before(text: &str, at: CharIndex) -> CharIndex {
    let Some((start, one)) = last_before(text, at) else {
        return CharIndex::ZERO;
    };
    let chooses_a_look = |c: char| matches!(c, '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}');
    let is_letter = one.chars().next().is_some_and(char::is_alphabetic);
    if is_letter && !one.ends_with(chooses_a_look) {
        at - 1
    } else {
        start
    }
}
