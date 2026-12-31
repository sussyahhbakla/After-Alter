//! Fonts that are damaged: whatever they say, a text is laid out and drawn without a panic, which would
//! end the program. (On Linux: the glyphs of emoji fonts are read by Vello and by BAE there.)

#![cfg(target_os = "linux")]

use bae_model::{LineOrientation, TextDocument};
use bae_text::{FontSystem, layout_text};
use bae_vector::render::VectorDraw as _;
use kurbo::{Affine, Rect};

/// The same numbers every time.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % end as u64) as usize
    }
}

/// Lays a text out with `file`, draws it with both renderers, and as the interface does.
fn draw(file: &[u8], text: &str) -> bool {
    let mut fonts = FontSystem::without_system_fonts();
    let faces = fonts.register_font_data(file.to_vec());
    let Some(face) = faces.first() else {
        return false;
    };
    for (size, line) in [
        (40., LineOrientation::Horizontal),
        (3., LineOrientation::Vertical),
        (900., LineOrientation::Horizontal),
    ] {
        let mut doc = TextDocument::new(text, &face.postscript_name, size);
        doc.line_orientation = line;
        let layout = layout_text(&mut fonts, &doc);
        let _ = (layout.bounds(true), layout.source_rect());
        let mut scene = vello::Scene::new();
        let all = Rect::new(-1e4, -1e4, 1e4, 1e4);
        layout.encode(&mut scene, Affine::rotate(0.3), all);
        // (Vello's own reading of all fonts, also of the bitmaps that BAE draws.)
        for run in &layout.runs {
            let glyphs = run.glyphs.iter().map(|g| vello::Glyph {
                id: g.id,
                x: g.x,
                y: g.y,
            });
            let own = scene.draw_glyphs(&run.font).font_size(run.font_size);
            own.draw(vello::peniko::Fill::NonZero, glyphs);
        }
        let mut ctx = vello_cpu::RenderContext::new(64, 64);
        layout.draw_cpu(&mut ctx, Affine::translate((5., 40.)));
        ctx.flush();
        let mut picture = vello_cpu::Pixmap::new(64, 64);
        ctx.render(&mut picture, &mut vello_cpu::Resources::new());
    }
    if let Ok(font) = skrifa::FontRef::from_index(file, 0) {
        for glyph in (0..12).map(skrifa::GlyphId::new) {
            let _ = bae_text::emoji::is_drawn(&font, glyph);
            for size in [13., 400.] {
                let drawn = bae_text::emoji::drawn(&font, glyph, size);
                assert!(drawn.is_none_or(|d| d.pixels.len() == d.size[0] * d.size[1]));
            }
        }
    }
    true
}

#[test]
fn a_damaged_font_ends_nothing() {
    let files: [(&[u8], &str); 4] = [
        (
            include_bytes!("fonts/emoji.ttf"),
            "\u{1f600}\u{2764}\u{fe0f}1\u{fe0f}\u{20e3}",
        ),
        (include_bytes!("fonts/bitmaps.ttf"), "ABCD"),
        (include_bytes!("fonts/colors.ttf"), "ABCD"),
        (include_bytes!("fonts/gradients.ttf"), "ABCDEF"),
    ];
    let mut numbers = Numbers(0x9e37_79b9_7f4a_7c15);
    let mut taken = 0;
    for round in 0..1200 {
        let (file, text) = files[round % files.len()];
        let mut file = file.to_vec();
        for _ in 0..1 + numbers.below(4) {
            // (Behind the first numbers: with others there it is no font at all.)
            let at = 12 + numbers.below(file.len() - 14);
            let new = [numbers.below(256) as u8, 0xff, 0, 0x7f, 0xff][numbers.below(5)];
            file[at] = new;
            if numbers.below(2) == 0 {
                file[at + 1] = 0xff;
            }
        }
        taken += usize::from(draw(&file, text));
    }
    // (The others are no fonts any more.)
    assert!(taken > 600, "{taken} were drawn");
}
