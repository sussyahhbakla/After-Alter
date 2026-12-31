//! Text whose font is missing is drawn with the fonts that have its glyphs
//! (AE keeps the missing font's name and draws a substitute).

use bae_model::TextDocument;
use bae_text::{FontMatch, FontSystem, layout_text, render::preview_image};

/// No system fonts, no generic family: only a collection whose second face
/// has the Han characters. Two missing fonts still draw every character
/// with a real glyph, from the right face of the collection; the document
/// keeps its fonts.
#[test]
fn missing_fonts_draw_with_the_faces_that_have_the_glyphs() {
    let mut fonts = FontSystem::without_system_fonts();
    fonts.register_font_data(include_bytes!("fonts/mixed.ttc").to_vec());
    let mut doc = TextDocument::new("A中，", "BAEFixtureMissing-Bold", 48.);
    doc.edit_styles(1..2, |s| s.font = "AnotherMissing-Italic".into());
    let before = doc.clone();
    let layout = layout_text(&mut fonts, &doc);
    assert_eq!(layout.font, FontMatch::Missing);
    let glyphs: Vec<_> = layout.runs.iter().flat_map(|r| &r.glyphs).collect();
    assert_eq!(glyphs.len(), 3);
    assert!(glyphs.iter().all(|g| g.id != 0), "no .notdef");
    assert!(
        layout.runs.iter().any(|r| r.font.index == 1),
        "the Han face"
    );
    let (_, image) = preview_image(&layout, 1.).unwrap();
    assert!(
        image
            .data_as_u8_slice()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] > 0)
    );
    assert_eq!(doc, before);
}

/// A damaged font file, its table of sizes gone, is not registered: text set
/// in it is drawn with a substitute, every advance a number.
#[test]
fn a_damaged_font_is_not_used() {
    let mut damaged = include_bytes!("fonts/mixed.ttc").to_vec();
    // Rename every face's `head` table in the table directories.
    let at: Vec<_> = damaged
        .windows(4)
        .enumerate()
        .filter(|(_, w)| *w == b"head")
        .map(|(i, _)| i)
        .collect();
    assert!(!at.is_empty());
    for i in at {
        damaged[i..i + 4].copy_from_slice(b"hexx");
    }
    let mut fonts = FontSystem::without_system_fonts();
    assert!(fonts.register_font_data(damaged).is_empty());
    assert!(fonts.register_font_data(b"not a font".to_vec()).is_empty());
    let faces = fonts.register_font_data(include_bytes!("fonts/mixed.ttc").to_vec());
    assert!(!faces.is_empty(), "the file itself is fine");
    let doc = TextDocument::new("A中", faces[0].postscript_name.clone(), 48.);
    let layout = layout_text(&mut fonts, &doc);
    assert!(layout.chars.iter().all(|c| c.advance.is_finite()));
}

/// Skia (macOS) counts its weight from 1, 0.48 to 3.2. The Chinese it lacks is drawn with a font that
/// counts from 100 to 900, and was the thinnest there is. As in After Effects 26.2.1 (Heiti SC Light for
/// all of them) it is regular, whatever Skia is, by itself or beside Skia's own characters.
#[test]
fn what_skia_lacks_is_regular() {
    let mut fonts = FontSystem::new();
    if fonts.resolve("Skia-Regular") == FontMatch::Missing {
        return;
    }
    let mut ink = |text: &str, font: &str| {
        let mut doc = TextDocument::new(text, "Skia-Regular", 200.);
        doc.edit_styles(0..text.chars().count(), |s| s.font = font.into());
        let layout = layout_text(&mut fonts, &doc);
        let (_, image) = preview_image(&layout, 1.).unwrap();
        let pixels = image.data_as_u8_slice().as_chunks::<4>().0.iter();
        pixels.map(|p| f64::from(p[3])).sum::<f64>() / 255.
    };
    let own = ink("\u{5b57}", "PingFangSC-Regular");
    for font in [
        "Skia-Regular",
        "Skia_2.700wght_1.000wdth",
        "Skia_0.500wght_1.000wdth",
    ] {
        let alone = ink("\u{5b57}", font);
        let beside = ink("A\u{5b57}", font) - ink("A", font);
        assert!(
            (alone / own - 1.).abs() < 0.05,
            "{font}: {alone}, not {own}"
        );
        assert!(
            (beside / own - 1.).abs() < 0.05,
            "{font}: {beside}, not {own}"
        );
    }
}
