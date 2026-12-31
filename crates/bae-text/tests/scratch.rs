use bae_model::TextDocument;
use bae_text::{FontSystem, layout_text};

#[test]
fn look() {
    let mut fonts = FontSystem::new();
    for text in ["中日、文12A", "中日文", "中日、文", "，中，中，中"] {
        for boxed in [None, Some([300., 101.])] {
            let mut d = TextDocument::new(text, "DejaVuSans", 50.);
            d.line_orientation = bae_model::LineOrientation::Vertical;
            d.box_size = boxed;
            let l = layout_text(&mut fonts, &d);
            println!("{text} {boxed:?} overset {}", l.overset);
            for line in &l.lines {
                println!(
                    "  line {:?} base {} w {}",
                    line.chars, line.baseline, line.width
                );
            }
            for c in &l.chars {
                println!(
                    "  char {:?} line {} at {:?} advance {} {:?}",
                    c.source, c.line, c.origin, c.advance, c.kind
                );
            }
            for r in &l.runs {
                println!(
                    "  run {:?} {:?}",
                    bae_text::fonts::postscript_name(r.font.data.as_ref(), r.font.index),
                    r.glyphs
                        .iter()
                        .map(|g| (g.id, g.char_index))
                        .collect::<Vec<_>>()
                );
            }
        }
    }
}
