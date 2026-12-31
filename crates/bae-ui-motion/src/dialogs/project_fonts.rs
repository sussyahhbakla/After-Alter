//! Fonts used in the newly opened document, including mixed styles and Source Text keys.
use super::{Dialog, SharedDialogs};
use crate::ae_panels::character;
use bae_model::{Stage, Value};
use bae_ui::tr;
use std::collections::BTreeSet;

pub(crate) fn recent(resources: &bae_app::Resources, count: usize) -> Vec<String> {
    let shared = super::shared(resources);
    let mut d = shared.lock();
    super::remember(resources, &mut d);
    d.recent_fonts.iter().take(count).cloned().collect()
}

pub(crate) fn favorites(resources: &bae_app::Resources) -> BTreeSet<String> {
    let shared = super::shared(resources);
    let mut d = shared.lock();
    super::remember(resources, &mut d);
    d.favorite_fonts.clone()
}

pub(crate) fn toggle_favorite(resources: &bae_app::Resources, family: &str) {
    let shared = super::shared(resources);
    let mut d = shared.lock();
    super::remember(resources, &mut d);
    if !d.favorite_fonts.remove(family) {
        d.favorite_fonts.insert(family.to_owned());
    }
    super::memory::save(&d);
}

pub(crate) fn selected(resources: &bae_app::Resources, family: &str) {
    let shared = super::shared(resources);
    let mut d = shared.lock();
    super::remember(resources, &mut d);
    if d.recent_fonts.first().is_some_and(|f| f == family) {
        return;
    }
    d.recent_fonts.retain(|f| f != family);
    d.recent_fonts.insert(0, family.to_owned());
    d.recent_fonts.truncate(15);
    super::memory::save(&d);
}

impl SharedDialogs {
    /// Start a fresh font check for this document. The native font catalog is
    /// prepared independently at application startup.
    pub fn check_project_fonts(&self, stage: &Stage, warn: bool) {
        let mut d = self.lock();
        d.pending_fonts.clear();
        if matches!(d.open, Some(Dialog::MissingFonts(_))) {
            d.open = None;
        }
        if !warn {
            return;
        }
        let mut names = BTreeSet::new();
        for path in stage.traverse() {
            let Some(source) = stage
                .prim(&path)
                .and_then(|p| p.attr(bae_motion::text::SOURCE))
            else {
                continue;
            };
            for value in source
                .value
                .iter()
                .chain(source.keyframes.values().map(|key| &key.value))
            {
                if let Value::TextDocument(doc) = value {
                    for name in std::iter::once(&doc.style.font)
                        .chain(doc.runs.iter().map(|run| &run.style.font))
                    {
                        if !name.is_empty() {
                            names.insert(name.clone());
                        }
                    }
                }
            }
        }
        d.pending_fonts = names.into_iter().collect();
    }
}

pub(super) fn warning(pending: &mut Vec<String>) -> Option<Dialog> {
    // (Asked for every frame: a package's fonts get into the font menu also
    // where nobody wants to be warned.)
    let catalog = character::whole_catalog()?;
    if pending.is_empty() {
        return None;
    }
    let missing: Vec<_> = std::mem::take(pending)
        .into_iter()
        .filter(|name| catalog.lookup(name).is_none() && !crate::fonts_used::nobody_lacks(name))
        .collect();
    #[cfg(target_os = "linux")]
    let missing = worth_a_box(missing);
    (!missing.is_empty()).then(|| {
        Dialog::MissingFonts(format!(
            "{}\n{}",
            tr("These fonts are missing from this computer:"),
            missing.join("\n")
        ))
    })
}

/// The missing fonts, each with what is drawn for it. None where the letters of all are as wide as they
/// should be: every project from elsewhere has Arial, and here it is Liberation Sans in every one.
#[cfg(target_os = "linux")]
fn worth_a_box(missing: Vec<String>) -> Vec<String> {
    let drawn: Vec<_> = missing.iter().map(|font| with_stand_in(font)).collect();
    if drawn.iter().all(|(_, as_wide)| *as_wide) {
        return Vec::new();
    }
    drawn.into_iter().map(|(said, _)| said).collect()
}

/// `font`, which is missing, with the one that is drawn for it, and whether the letters of that are as
/// wide.
#[cfg(target_os = "linux")]
pub(crate) fn with_stand_in(font: &str) -> (String, bool) {
    let Some((drawn, as_wide)) = bae_text::ask_fonts(|fonts| fonts.drawn_for(font)) else {
        return (font.to_owned(), false);
    };
    let said = tr("{font} (drawn with {other})");
    let said = said.replace("{font}", font).replace("{other}", &drawn);
    (said, as_wide)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    /// With the fonts of this computer: whatever stands in for Arial.
    #[test]
    fn a_box_opens_for_fonts_that_look_different() {
        let names = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
        let (arial, as_wide) = with_stand_in("ArialMT");
        if as_wide {
            assert!(
                arial.starts_with("ArialMT (") && arial.contains(" with "),
                "{arial}"
            );
            assert!(worth_a_box(names(&["ArialMT", "Arial-BoldMT"])).is_empty());
        }
        let said = worth_a_box(names(&["ArialMT", "NoSuchFont-Bold"]));
        assert_eq!(said.len(), 2, "{said:?}");
        assert_eq!(said[0], arial);
        assert!(said[1].starts_with("NoSuchFont-Bold"), "{said:?}");
        assert!(worth_a_box(Vec::new()).is_empty());
    }

    /// Every system has its own font for emoji, and After Effects one that is on no computer: any other
    /// one does for them.
    #[test]
    fn emoji_open_no_box() {
        let emoji = [bae_text::EMOJI, "SegoeUIEmoji", "AppleColorEmoji"];
        for font in emoji {
            let missing = worth_a_box(vec![font.to_owned()]);
            if with_stand_in(font).0 == font {
                // (There is no font for emoji here.)
                assert_eq!(missing, [font]);
            } else {
                assert!(missing.is_empty(), "{missing:?}");
            }
        }
    }
}
