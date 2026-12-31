//! What stands in for missing fonts and has their other characters, where fontconfig has rules of
//! the user's. (A test of its own: they are read from the environment, once.)

#![cfg(target_os = "linux")]

use bae_model::TextDocument;
use bae_text::{FontMatch, FontSystem, GlyphRun, layout_text};
use skrifa::{MetadataProvider, string::StringId};

#[path = "fonts/made.rs"]
mod made;
use made::Made;

const RULES: &str = r#"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>FOLDER</dir>
  <cachedir>FOLDER/cache</cachedir>
  <alias binding="same">
    <family>Verdana</family>
    <accept><family>Own Serif</family></accept>
  </alias>
  <alias>
    <family>Unheard</family>
    <default><family>serif</family></default>
  </alias>
  <alias><family>sans-serif</family><prefer><family>Own Sans</family></prefer></alias>
  <alias><family>serif</family><prefer><family>Own Serif</family></prefer></alias>
  <alias><family>monospace</family><prefer><family>Own Mono</family></prefer></alias>
</fontconfig>
"#;

/// The font a run is drawn with.
fn name(run: &GlyphRun) -> String {
    let font = skrifa::FontRef::from_index(run.font.data.as_ref(), run.font.index).unwrap();
    let mut names = font.localized_strings(StringId::POSTSCRIPT_NAME);
    names.next().unwrap().to_string()
}

#[test]
fn the_rules_of_the_system_count() {
    let dir = std::env::temp_dir().join(format!("bae-missing-fonts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (family, postscript_name, weight) in [
        ("Own Sans", "OwnSans-Regular", 400),
        ("Own Sans", "OwnSans-Bold", 700),
        ("Own Serif", "OwnSerif-Regular", 400),
        ("Own Mono", "OwnMono-Regular", 400),
        ("Liberation Sans", "LiberationSans", 400),
        // The first by its name.
        ("Another Sans", "AnotherSans-Regular", 400),
    ] {
        let font = Made {
            family,
            postscript_name,
            weight,
            italic: false,
            size: [600, 700],
            ..Made::default()
        };
        std::fs::write(dir.join(format!("{postscript_name}.ttf")), font.file()).unwrap();
    }
    let rules = dir.join("fonts.conf");
    std::fs::write(&rules, RULES.replace("FOLDER", dir.to_str().unwrap())).unwrap();
    // SAFETY: this is the only test in the process, and no other thread is there yet.
    unsafe { std::env::set_var("FONTCONFIG_FILE", &rules) };

    let mut fonts = FontSystem::new();
    for (font, drawn) in [
        // The user's rule goes before the table, which has DejaVu Sans.
        ("Verdana-Bold", "OwnSerif-Regular"),
        ("ArialMT", "LiberationSans"),
        ("UnheardOfSerif", "OwnSerif-Regular"),
        ("UnheardOfMono-Bold", "OwnMono-Regular"),
        // The rules say that it has serifs.
        ("Unheard", "OwnSerif-Regular"),
        ("NobodyKnowsIt-Bold", "OwnSans-Bold"),
    ] {
        assert_eq!(fonts.resolve(font), FontMatch::Missing, "{font}");
        let layout = layout_text(&mut fonts, &TextDocument::new("Text", font, 40.));
        let runs: Vec<_> = layout.runs.iter().map(name).collect();
        assert_eq!(runs, [drawn], "{font}");
        assert_eq!(layout.font, FontMatch::Missing, "{font}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
