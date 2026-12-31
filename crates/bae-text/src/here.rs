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

/// The PostScript name of the font that is here for `font`, which new text begins with: `font` itself,
/// or on a Linux that does not have it the one that is drawn for it, as Liberation Sans is for Arial. The
/// window's thread does not wait for the fonts: it gets what another found last, and `font` before that.
#[cfg(not(target_os = "linux"))]
pub fn font_here(font: &str) -> String {
    font.to_owned()
}
#[cfg(target_os = "linux")]
pub fn font_here(font: &str) -> String {
    use crate::FontMatch::Missing;
    static FOUND: parking_lot::Mutex<Option<(usize, [String; 2])>> = parking_lot::Mutex::new(None);
    let version = crate::fonts_version();
    let found = FOUND.lock().clone();
    let found = found.filter(|(_, [of, _])| of == font);
    #[cfg(feature = "render")]
    let waits = !bae_render::is_interactive_thread();
    #[cfg(not(feature = "render"))]
    let waits = true;
    match found {
        Some((of, [_, here])) if of == version || !waits => return here,
        None if !waits => return font.to_owned(),
        _ => {}
    }
    crate::wait_for_fonts();
    let version = crate::fonts_version();
    let here = crate::ask_fonts(|fonts| match fonts.resolve(font) {
        Missing => fonts.drawn_for(font).map(|(other, _)| other),
        _ => None,
    });
    let here = here.unwrap_or_else(|| font.to_owned());
    *FOUND.lock() = Some((version, [font.to_owned(), here.clone()]));
    here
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

    /// With the fonts of this computer.
    #[test]
    fn the_font_that_is_here() {
        let resolved = |font: &str| crate::ask_fonts(|fonts| Some(fonts.resolve(font))).unwrap();
        for font in ["ArialMT", "BAENoSuchFont-Bold"] {
            let here = font_here(font);
            assert_ne!(resolved(&here), crate::FontMatch::Missing, "{font}: {here}");
            // One that is here is taken as it is.
            assert_eq!(font_here(&here), here);
        }
    }
}
