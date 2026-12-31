//! What After Effects 26.2.1 draws for a font that is not installed, and Faux Bold and Faux Italic: on
//! what it draws them and on what not.

use bae_model::TextDocument;
use bae_text::{FontMatch, FontSystem, layout_text, render::preview_image};

/// Faux Bold and Faux Italic as After Effects 26.2.1 draws them: on an installed font without axes, not
/// on what is drawn for a missing one, whose box is that of the text without them. The stroke stays and
/// so do the document's ticks.
#[test]
fn a_missing_font_gets_no_faux_styles() {
    let mut fonts = FontSystem::without_system_fonts();
    let faces = fonts.register_font_data(include_bytes!("fonts/mixed.ttc").to_vec());
    let installed = faces[0].postscript_name.clone();
    let missing = "BAEFixtureMissing-Regular";
    let mut of = |font: &str, faux: bool, second: Option<&str>| {
        let mut doc = TextDocument::new("AA\u{4e2d}", font, 48.);
        (doc.style.faux_bold, doc.style.faux_italic) = (faux, faux);
        doc.style.stroke_color = Some([1.; 4]);
        doc.style.stroke_width = 3.;
        if let Some(second) = second {
            doc.edit_styles(1..3, |s| s.font = second.into());
        }
        let before = doc.clone();
        let layout = layout_text(&mut fonts, &doc);
        assert_eq!(doc, before);
        layout
    };
    let faux = |layout: &bae_text::TextLayout| -> Vec<bool> {
        let mut drawn = vec![false; 3];
        for run in &layout.runs {
            assert_eq!(run.embolden != 0., run.skew_degrees != 0.);
            for glyph in &run.glyphs {
                drawn[glyph.char_index] = run.embolden != 0.;
            }
        }
        drawn
    };
    let plain = of(missing, false, None);
    let ticked = of(missing, true, None);
    assert_eq!(faux(&ticked), [false; 3]);
    assert_eq!(ticked.source_rect(), plain.source_rect());
    assert_eq!(faux(&of(&installed, true, None)), [true; 3]);
    let both = of(missing, true, Some(&installed));
    assert_eq!(faux(&both), [false, true, true]);
    let both = of(&installed, true, Some(missing));
    assert_eq!(faux(&both), [true, false, false]);
}

/// A variable font (Skia, on macOS) gets none either, and the Chinese it lacks, from a font without
/// axes, does.
#[test]
fn a_variable_font_gets_no_faux_styles() {
    let mut fonts = FontSystem::new();
    if fonts.resolve("Skia-Regular") == FontMatch::Missing {
        return;
    }
    let mut doc = TextDocument::new("A\u{5b57}\u{5b57}B", "Skia-Regular", 200.);
    (doc.style.faux_bold, doc.style.faux_italic) = (true, true);
    let layout = layout_text(&mut fonts, &doc);
    let mut drawn = [false; 4];
    for run in &layout.runs {
        for glyph in &run.glyphs {
            drawn[glyph.char_index] = run.embolden != 0. && run.skew_degrees != 0.;
        }
    }
    assert_eq!(drawn, [false, true, true, false]);
}

/// How much of the picture `doc` covers, in pixels.
fn ink(fonts: &mut FontSystem, doc: &TextDocument) -> f64 {
    let (_, image) = preview_image(&layout_text(fonts, doc), 1.).unwrap();
    let pixels = image.data_as_u8_slice().as_chunks::<4>().0.iter();
    pixels.map(|p| f64::from(p[3])).sum::<f64>() / 255.
}

/// Faux Bold thickens the fill, not the stroke: that is drawn round the character as its font has it. A
/// stroke wide enough to cover both looks the same with it and without.
#[test]
fn a_stroke_is_not_made_bold() {
    let mut fonts = FontSystem::new();
    let mut installed = ["ArialMT", "LiberationSans"].into_iter();
    let Some(font) = installed.find(|f| fonts.resolve(f) != FontMatch::Missing) else {
        return;
    };
    let mut of = |bold: bool, fill: bool, stroke: f64| {
        let mut doc = TextDocument::new("A", font, 100.);
        doc.style.faux_bold = bold;
        doc.style.fill_color[3] = f64::from(u8::from(fill));
        doc.style.stroke_color = (stroke > 0.).then_some([1., 0., 0., 1.]);
        doc.style.stroke_width = stroke;
        ink(&mut fonts, &doc)
    };
    assert!(of(true, true, 0.) > of(false, true, 0.) * 1.05);
    for width in [1., 4., 12.] {
        let (bold, plain) = (of(true, false, width), of(false, false, width));
        assert!((bold / plain - 1.).abs() < 0.01, "{width}: {bold} {plain}");
    }
    let (bold, plain) = (of(true, true, 12.), of(false, true, 12.));
    assert!((bold / plain - 1.).abs() < 0.01, "{bold} {plain}");
}

/// As much as After Effects 26.2.1 draws (`saveFrameToPng`, 80 px): the stroke alone, and the fill with a
/// stroke under it.
#[test]
fn a_bold_stroke_covers_as_much_as_in_after_effects() {
    let mut fonts = FontSystem::new();
    for (font, text, width, alone, with_fill) in [
        ("ArialMT", "HIlb", 4., 3385., 4538.),
        ("ArialMT", "HIlb", 12., 8239., 8239.),
        ("STHeitiSC-Medium", "\u{6c38}\u{5b57}", 4., 4221., 5353.),
        ("STHeitiSC-Medium", "\u{6c38}\u{5b57}", 12., 9295., 9295.),
    ] {
        if fonts.resolve(font) == FontMatch::Missing {
            continue;
        }
        for (fill, ae) in [(0., alone), (1., with_fill)] {
            let mut doc = TextDocument::new(text, font, 80.);
            doc.style.faux_bold = true;
            doc.style.fill_color[3] = fill;
            doc.style.stroke_color = Some([1., 0., 0., 1.]);
            doc.style.stroke_width = width;
            let ours = ink(&mut fonts, &doc);
            assert!(
                (ours / ae - 1.).abs() < 0.02,
                "{font} {width} {fill}: {ours}, not {ae}"
            );
        }
    }
}

/// A missing font that is for Chinese or Korean, as its project says, is drawn with After Effects' font
/// for that script, Latin letters and all; one that is not known, or for Japanese, with the one for Latin.
/// Its name and its being missing stay, faux styles are not drawn, and an installed font is itself. The
/// boxes are `sourceRectAtTime` at 80 px.
#[cfg(target_os = "macos")]
#[test]
fn a_missing_font_is_drawn_as_after_effects_does_for_its_script() {
    let mut fonts = FontSystem::new();
    let version = bae_text::fonts_version();
    let said = r#"{"BAEGoneTC-Regular":[2,2],"BAEGoneSC-Regular":[3,2],"BAEGoneKR-Regular":[4,2],"BAEGoneJP-W3":[1,2],"ArialMT":[3,1]}"#;
    bae_text::know_fonts(said);
    assert!(bae_text::fonts_version() > version);
    let known = bae_text::fonts_version();
    bae_text::know_fonts(said);
    bae_text::know_fonts("nothing of the kind");
    assert_eq!(bae_text::fonts_version(), known);
    let latin = [1.2, -57.6, 125.0, 58.9];
    let chinese = [1.9, -64.6, 137.9, 61.2];
    let korean = [2.1, -62.7, 135.4, 63.8];
    let han = [3.6, -66.8, 146.2, 74.2];
    // (That font has no U+56FD, nor has the one for Latin: which one lends it to a program without a
    // bundle is the Mac's.)
    let hangul = [3.3, -65.0, 152.9, 71.7];
    for (font, text, ae) in [
        ("BAEGoneSC-Regular", "Ab1", chinese),
        ("BAEGoneTC-Regular", "Ab1", chinese),
        ("BAEGoneKR-Regular", "Ab1", korean),
        ("BAEGoneJP-W3", "Ab1", latin),
        ("BAEGoneOther-Regular", "Ab1", latin),
        ("BAEGoneSC-Regular", "\u{6c38}\u{56fd}", han),
        ("BAEGoneTC-Regular", "\u{6c38}\u{56fd}", han),
        ("BAEGoneKR-Regular", "\u{ac00}\u{b098}", hangul),
    ] {
        for faux in [false, true] {
            let mut doc = TextDocument::new(text, font, 80.);
            (doc.style.faux_bold, doc.style.faux_italic) = (faux, faux);
            let before = doc.clone();
            let layout = layout_text(&mut fonts, &doc);
            assert_eq!(doc, before);
            assert_eq!(layout.font, FontMatch::Missing, "{font}");
            let r = layout.source_rect().unwrap();
            let ours = [r.x0, r.y0, r.width(), r.height()];
            let near = ours.iter().zip(ae).all(|(a, b)| (a - b).abs() < 0.6);
            assert!(near, "{font} {text} faux {faux}: {ours:?}, not {ae:?}");
        }
    }
    let arial = |fonts: &mut FontSystem| {
        let layout = layout_text(fonts, &TextDocument::new("Ab1", "ArialMT", 80.));
        (layout.source_rect(), layout.font)
    };
    let mut without = FontSystem::new();
    assert_eq!(arial(&mut fonts), arial(&mut without));
    assert_ne!(arial(&mut fonts).1, FontMatch::Missing);
}
