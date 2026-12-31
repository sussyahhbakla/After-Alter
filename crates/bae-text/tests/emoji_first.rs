//! A rule of the user's fontconfig that puts a font of emoji before all others: every other program still
//! draws letters with the fonts that have them. (A test of its own: the rules are read from the
//! environment, once.)

#![cfg(target_os = "linux")]

use bae_model::TextDocument;
use bae_text::{FontMatch, FontSystem, layout_text};
use skrifa::{MetadataProvider, string::StringId};

#[path = "fonts/made.rs"]
mod made;
use made::Made;

const RULES: &str = r#"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>FOLDER</dir>
  <cachedir>FOLDER/cache</cachedir>
  <match target="pattern">
    <edit name="family" mode="prepend" binding="strong"><string>BAEFixtureEmoji</string></edit>
  </match>
  <alias><family>sans-serif</family><prefer><family>Noto Sans</family></prefer></alias>
  <alias><family>serif</family><prefer><family>Own Serif</family></prefer></alias>
</fontconfig>
"#;

#[test]
fn a_rule_for_emoji_leaves_the_letters_alone() {
    let dir = std::env::temp_dir().join(format!("bae-emoji-first-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (family, postscript_name, weight) in [
        ("Another Sans", "AnotherSans-Regular", 400),
        ("Noto Sans", "NotoSans-Regular", 400),
        ("Noto Sans", "NotoSans-Bold", 700),
        ("Own Serif", "OwnSerif-Regular", 400),
    ] {
        let font = Made {
            family,
            postscript_name,
            weight,
            size: [600, 700],
            ..Made::default()
        };
        std::fs::write(dir.join(format!("{postscript_name}.ttf")), font.file()).unwrap();
    }
    std::fs::write(dir.join("emoji.ttf"), include_bytes!("fonts/emoji.ttf")).unwrap();
    let rules = dir.join("fonts.conf");
    std::fs::write(&rules, RULES.replace("FOLDER", dir.to_str().unwrap())).unwrap();
    // SAFETY: this is the only test in the process, and no other thread is there yet.
    unsafe { std::env::set_var("FONTCONFIG_FILE", &rules) };

    let mut fonts = FontSystem::new();
    let families = ["Another Sans", "BAEFixtureEmoji", "Noto Sans", "Own Serif"];
    assert_eq!(fonts.families(), families);
    assert_eq!(fonts.faces("Noto Sans").len(), 2);
    for (font, text, is_there, drawn) in [
        ("AnotherSans-Regular", "Text", true, "AnotherSans-Regular"),
        ("NotoSans-Bold", "Text", true, "NotoSans-Bold"),
        ("NobodyKnowsIt-Bold", "Text", false, "NotoSans-Bold"),
        ("UnheardOfSerif", "Text", false, "OwnSerif-Regular"),
        ("NotoSans-Bold", "\u{1f600}", true, "BAEFixtureEmoji"),
    ] {
        let found = matches!(fonts.resolve(font), FontMatch::Found(_));
        assert_eq!(found, is_there, "{font}");
        let layout = layout_text(&mut fonts, &TextDocument::new(text, font, 40.));
        let run = &layout.runs[0];
        let file = skrifa::FontRef::from_index(run.font.data.as_ref(), run.font.index).unwrap();
        let mut names = file.localized_strings(StringId::POSTSCRIPT_NAME);
        assert_eq!(names.next().unwrap().to_string(), drawn, "{font}, {text}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
