//! What this computer has for the texts that most projects are made of.

use bae_model::TextDocument;

use crate::fonts::postscript_name;
use crate::{FontSystem, layout_text};

/// Fonts that most projects from Windows and the Mac name, scripts and emoji, each with the PostScript
/// name of the font that is drawn for it; `None`: there is none. Waits until the fonts are known: for a
/// report, not for the window's thread.
pub fn drawn_here() -> Vec<(&'static str, Option<String>)> {
    crate::wait_for_fonts();
    let fonts = crate::system_fonts();
    let mut fonts = fonts.lock();
    let fonts = fonts.get_or_insert_with(FontSystem::new);
    drawn_with(fonts)
}

fn drawn_with(fonts: &mut FontSystem) -> Vec<(&'static str, Option<String>)> {
    let mut drawn = |text: &str, font: &str| {
        let layout = layout_text(fonts, &TextDocument::new(text, font, 40.));
        let run = layout.runs.first()?;
        let has = run.glyphs.iter().all(|glyph| glyph.id != 0);
        postscript_name(run.font.data.as_ref(), run.font.index).filter(|_| has)
    };
    let mut found = Vec::new();
    for font in [
        "ArialMT",
        "TimesNewRomanPSMT",
        "CourierNewPSMT",
        "Helvetica",
        "Calibri",
        "SegoeUI",
    ] {
        found.push((font, drawn("a", font)));
    }
    for (what, text) in [
        ("Chinese", "中"),
        ("Japanese", "か"),
        ("emoji", "\u{1f600}"),
    ] {
        found.push((what, drawn(text, "ArialMT")));
    }
    found
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn what_is_drawn_and_what_is_not_there() {
        let mut fonts = FontSystem::without_system_fonts();
        let none = drawn_with(&mut fonts);
        assert_eq!(none.len(), 9);
        assert!(none.iter().all(|(_, font)| font.is_none()), "{none:?}");
        let liberation = crate::made::Made {
            family: "Liberation Sans",
            postscript_name: "LiberationSans",
            weight: 400,
            size: [566, 688],
            ..Default::default()
        };
        fonts.register_font_data(liberation.file());
        let found = drawn_with(&mut fonts);
        assert_eq!(found[0], ("ArialMT", Some("LiberationSans".to_owned())));
        assert_eq!(found[6], ("Chinese", None));
    }
}
