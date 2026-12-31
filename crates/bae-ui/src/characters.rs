//! Text fields in which an emoji is one character.

use std::ops::Range;

use egui::TextBuffer;
use egui::epaint::text::characters::{after, typed_before};
use egui::text::{CCursor, CharIndex};

/// The text of a field for names and the like. egui's own Backspace takes a code point: of a flag one
/// half was left, and of a red heart a black one.
pub struct Characters<'a>(pub &'a mut String);

impl TextBuffer for Characters<'_> {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        self.0
    }

    fn insert_text(&mut self, text: &str, at: CharIndex) -> usize {
        self.0.insert_text(text, at)
    }

    fn delete_char_range(&mut self, range: Range<CharIndex>) {
        self.0.delete_char_range(range);
    }

    fn replace_with(&mut self, text: &str) {
        self.0.replace_with(text);
    }

    fn delete_previous_char(&mut self, at: CCursor) -> CCursor {
        let from = CCursor::new(typed_before(self.0, at.index));
        self.delete_selected_ccursor_range([from, at])
    }

    fn delete_next_char(&mut self, at: CCursor) -> CCursor {
        let to = CCursor::new(after(self.0, at.index));
        self.delete_selected_ccursor_range([at, to])
    }

    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<Characters<'static>>()
    }
}

#[cfg(test)]
mod tests {
    use egui::{Event, Key, Modifiers, TextEdit, vec2};

    use super::*;

    /// A field with `text`, its caret behind it, and what the keys make of it: `|` is the caret.
    fn after_keys(text: &str, keys: &[Key]) -> String {
        let ctx = crate::testing::ctx_with_fonts();
        let (mut text, id) = (text.to_owned(), egui::Id::new("name"));
        let mut show = |events: Vec<Event>, start: bool| {
            let raw = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                let field = ui.add(TextEdit::singleline(&mut Characters(&mut text)).id(id));
                field.request_focus();
            });
            out.textures_delta.clear();
            let mut state = TextEdit::load_state(&ctx, id).unwrap();
            if start {
                let end = CCursor::new(text.chars().count());
                let end = egui::text::CCursorRange::one(end);
                state.cursor.set_char_range(Some(end));
                state.clone().store(&ctx, id);
            }
            let at = state.cursor.char_range().unwrap().primary.index;
            let mut shown = text.clone();
            shown.insert(
                egui::TextBuffer::byte_index_from_char_index(&text, at).into(),
                '|',
            );
            shown
        };
        show(Vec::new(), true);
        let mut shown = show(Vec::new(), true);
        for key in keys {
            let press = Event::Key {
                key: *key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            shown = show(vec![press], false);
        }
        shown
    }

    /// An emoji of several code points is one character to the caret and to the keys that delete; of a
    /// letter with marks Backspace takes the last mark, as it was typed.
    #[test]
    fn an_emoji_is_one_character() {
        use Key::{ArrowLeft as Left, ArrowRight as Right, Backspace, Delete};
        let (heart, flag) = ("\u{2764}\u{fe0f}", "\u{1f1e9}\u{1f1ea}");
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        for emoji in [
            heart,
            flag,
            family,
            "1\u{fe0f}\u{20e3}",
            "\u{1f44d}\u{1f3fd}",
        ] {
            let text = format!("a{emoji}b");
            let keys = |keys: &[Key]| after_keys(&text, keys);
            assert_eq!(keys(&[Left, Left]), format!("a|{emoji}b"));
            assert_eq!(keys(&[Left, Left, Right]), format!("a{emoji}|b"));
            assert_eq!(keys(&[Left, Backspace]), "a|b");
            assert_eq!(keys(&[Left, Left, Delete]), "a|b");
        }
        let accent = "e\u{301}";
        assert_eq!(after_keys(accent, &[Left]), format!("|{accent}"));
        assert_eq!(after_keys(accent, &[Backspace]), "e|");
        assert_eq!(after_keys("a", &[Backspace, Backspace, Delete]), "|");
    }

    /// A click on the right half of one puts the caret behind it, not into it.
    #[test]
    fn a_click_does_not_go_into_an_emoji() {
        let ctx = crate::testing::ctx_with_fonts();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = egui::FontId::proportional(20.0);
            let text = "a\u{1f1e9}\u{1f1ea}b".to_owned();
            let white = egui::Color32::WHITE;
            let galley = ui.painter().layout_no_wrap(text, font, white);
            let glyphs = &galley.rows[0].glyphs;
            for step in 0..200 {
                let x = galley.size().x * step as f32 / 200.0;
                let at = galley.cursor_from_pos(vec2(x, 5.0)).index.0;
                // (Without a font for flags it is two letters, each with a width.)
                let inside = at == 2 && glyphs[2].advance_width == 0.0;
                assert!(!inside, "{x}");
            }
        });
        out.textures_delta.clear();
    }
}
