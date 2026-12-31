//! BAE: characters that are pictures in their font (emoji), see BAE-PATCH.md.
//!
//! epaint draws glyphs by their outlines, and the emoji of a Linux have none. It knows no image formats
//! either: who does draws them, and says so with [`set`].

use std::sync::OnceLock;

use ecolor::Color32;

#[derive(Clone, Copy)]
pub struct Pictures {
    /// Whether these characters, one to the reader, are to be a picture.
    pub wanted: fn(&str) -> bool,
    /// Whether a glyph is a picture.
    pub has: fn(&skrifa::FontRef<'_>, skrifa::GlyphId) -> bool,
    /// It, where an em is so many pixels; `None`: it is none.
    pub draw: fn(&skrifa::FontRef<'_>, skrifa::GlyphId, f32) -> Option<Picture>,
}

pub struct Picture {
    /// Its upper left corner from the origin of the glyph, in pixels, y down.
    pub at: [i32; 2],
    /// Its width and its height in pixels.
    pub size: [usize; 2],
    /// Row by row.
    pub pixels: Vec<Color32>,
}

static PICTURES: OnceLock<Pictures> = OnceLock::new();

/// Emoji are drawn with `pictures` from now on.
pub fn set(pictures: Pictures) {
    let _ = PICTURES.set(pictures);
}

pub fn known() -> Option<&'static Pictures> {
    PICTURES.get()
}

/// What a picture is tinted with. A white of its own: a color set for the whole of a text later on is
/// for its letters.
pub const WHITE: Color32 = Color32::from_rgb(255, 255, 254);

/// The tint of a picture in a text of that color: as opaque as the text is.
pub(super) fn tint(text: Color32) -> Color32 {
    if text == Color32::PLACEHOLDER || text.is_opaque() {
        WHITE
    } else {
        WHITE.gamma_multiply_u8(text.a())
    }
}
