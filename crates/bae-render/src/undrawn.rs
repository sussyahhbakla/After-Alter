//! Characters that nothing draws: their font has neither an outline nor a picture of them. A
//! frame without them looks finished, so whoever renders is told.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use bae_model::PrimPath;

/// Characters of a text layer that are missing in its picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndrawnText {
    /// The layer.
    pub layer: PrimPath,
    /// The PostScript name of the font they are set in.
    pub font: String,
    /// They, each once.
    pub characters: String,
}

impl UndrawnText {
    /// The warning that says so.
    pub fn warning(&self) -> String {
        format!(
            "\u{201c}{}\u{201d} of layer {} is missing in the picture: the font \u{201c}{}\u{201d} has no outlines for it",
            self.characters, self.layer, self.font
        )
    }
}

/// By layer, what its last picture lacks.
static NOW: Mutex<BTreeMap<PrimPath, Vec<UndrawnText>>> = Mutex::new(BTreeMap::new());
/// Whether there is any: the lock is not worth taking for every text of every frame.
static ANY: AtomicBool = AtomicBool::new(false);

/// `layer` is drawn without `missing`: characters by font.
pub(crate) fn note(layer: &PrimPath, missing: Vec<(String, String)>) -> Vec<UndrawnText> {
    if missing.is_empty() && !ANY.load(Ordering::Acquire) {
        return Vec::new();
    }
    let found: Vec<UndrawnText> = missing
        .into_iter()
        .map(|(font, characters)| UndrawnText {
            layer: layer.clone(),
            font,
            characters,
        })
        .collect();
    let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    if found.is_empty() {
        now.remove(layer);
    } else if now.get(layer) != Some(&found) {
        for text in &found {
            tracing::warn!("{}", text.warning());
        }
        now.insert(layer.clone(), found.clone());
    }
    ANY.store(!now.is_empty(), Ordering::Release);
    found
}

/// What is missing in the last picture of a text layer.
pub fn undrawn_text(layer: &PrimPath) -> Vec<UndrawnText> {
    if !ANY.load(Ordering::Acquire) {
        return Vec::new();
    }
    let now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    now.get(layer).cloned().unwrap_or_default()
}

/// `more` into `all`: one for each layer and font.
pub(crate) fn add(all: &mut Vec<UndrawnText>, more: &UndrawnText) {
    let same = |t: &&mut UndrawnText| (&t.layer, &t.font) == (&more.layer, &more.font);
    let Some(known) = all.iter_mut().find(same) else {
        all.push(more.clone());
        return;
    };
    for c in more.characters.chars() {
        if !known.characters.contains(c) {
            known.characters.push(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_layer_lacks_is_known_until_it_is_drawn_whole() {
        let layer = PrimPath::new("/comps/undrawn/layers/a").unwrap();
        let missing = || vec![("SomeFont".to_owned(), "宋体".to_owned())];
        let found = note(&layer, missing());
        assert_eq!(found, undrawn_text(&layer));
        assert_eq!(found[0].characters, "宋体");
        let said = found[0].warning();
        for part in ["宋体", "SomeFont", "/comps/undrawn/layers/a"] {
            assert!(said.contains(part), "{said}");
        }
        assert!(note(&layer, Vec::new()).is_empty());
        assert!(undrawn_text(&layer).is_empty());
    }

    #[test]
    fn a_report_has_each_layer_and_font_once() {
        let text = |layer: &str, font: &str, characters: &str| UndrawnText {
            layer: PrimPath::new(layer).unwrap(),
            font: font.to_owned(),
            characters: characters.to_owned(),
        };
        let mut all = Vec::new();
        for (layer, font, characters) in [
            ("/a", "X", "宋"),
            ("/a", "X", "体宋"),
            ("/a", "Y", "宋"),
            ("/b", "X", "字"),
        ] {
            add(&mut all, &text(layer, font, characters));
        }
        let all: Vec<_> = all.iter().map(|t| t.characters.as_str()).collect();
        assert_eq!(all, ["宋体", "宋", "字"]);
    }
}
