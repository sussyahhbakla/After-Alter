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

/// What a picture is tinted with in the triangles for the screen, as opaque as the text it is in. Until
/// then it has the color of the text, and all that happens to that: another one while the mouse is on
/// it or the text is selected, paler where nothing can be changed.
///
/// It is a white of its own, for those who give the colors of a finished picture of the interface
/// another look: see [`is_white`].
pub fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha.saturating_sub(1), alpha)
}

/// Whether a color is [`white`], and what is drawn with it therefore a picture, if it is of the text's
/// texture at all.
pub fn is_white(color: Color32) -> bool {
    color == white(color.a())
}
