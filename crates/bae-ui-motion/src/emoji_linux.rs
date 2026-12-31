//! Emoji in the interface's text: names of layers, compositions and files.
//!
//! The Mac and Windows have signs for some of them in the fonts the interface is written in. Here the
//! font of emoji has pictures only, which egui does not draw by itself.

use egui::Color32;
use egui::epaint::text::pictures::{Picture, Pictures, set};

/// From now on they are drawn as in text layers.
pub(crate) fn draw() {
    set(Pictures {
        wanted: bae_text::emoji::is_picture,
        has: bae_text::emoji::is_drawn,
        draw: |font, glyph, size| {
            let drawn = bae_text::emoji::drawn(font, glyph, size)?;
            let color = |[r, g, b, a]: [u8; 4]| Color32::from_rgba_premultiplied(r, g, b, a);
            Some(Picture {
                at: drawn.at,
                size: drawn.size,
                pixels: drawn.pixels.into_iter().map(color).collect(),
            })
        },
    });
}
