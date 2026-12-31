//! The first drawing of an effect somebody else wrote: a small one, and timed.
//!
//! That its loops end ([`crate::loops`]) does not say how long they take. A drawing that keeps the
//! graphics card for two seconds has Windows reset it, and everything on the screen with it. So
//! before an effect is drawn for the first time it is drawn into 16 × 16 pixels, then into more,
//! as long as the next step is known to be short: with its first values, and with every slider at
//! its end. What a pixel takes is written down, for this card and these shaders, and not asked
//! again. An effect that is too slow is not drawn at all; its plug-in is switched off, and the
//! user is told. One that is slow only with some values is drawn in parts.

use std::collections::BTreeMap;
use std::io;
use std::sync::Mutex;

use bae_platform::settings::SettingsFile;

use crate::native::{Notice, NoticeKind, Notices};
use crate::settings::PluginSettings;

/// What came of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// It began and never ended: BAE did, or the graphics driver.
    Trying,
    /// Nobody can work with it, and at full size it could hang the graphics card.
    TooSlow,
    /// Nanoseconds a pixel takes in the slowest pass.
    Takes {
        /// With its first values.
        usual: f64,
        /// With every slider at its end.
        most: f64,
    },
}

impl Outcome {
    /// As it is written down: `trying`, `too slow`, or the two times. (One line of text is what
    /// the settings are read and written with already.)
    pub(crate) fn text(self) -> String {
        match self {
            Self::Trying => "trying".into(),
            Self::TooSlow => "too slow".into(),
            Self::Takes { usual, most } => format!("{usual} {most}"),
        }
    }

    /// `None`: a later BAE wrote something this one does not know.
    pub(crate) fn of(text: &str) -> Option<Self> {
        match text {
            "trying" => Some(Self::Trying),
            "too slow" => Some(Self::TooSlow),
            text => {
                let (usual, most) = text.split_once(' ')?;
                Some(Self::Takes {
                    usual: usual.parse().ok()?,
                    most: most.parse().ok()?,
                })
            }
        }
    }
}

/// How long is too long, in nanoseconds.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// A pixel. The least that can be drawn at a time is 16 rows: with 8192 pixels each that
    /// takes a second then.
    pub slowest: f64,
    /// What is submitted at a time.
    pub part: f64,
    /// What must never be submitted at a time: Windows waits for two seconds.
    pub longest: f64,
    /// Whether an effect is tried where the processor draws, too: only tests want that. No card
    /// can hang there, and everything is slow.
    pub software: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            slowest: 7_600.0,
            part: 200e6,
            longest: 1.5e9,
            software: false,
        }
    }
}

/// Keeps what came of it, beside what the user decided about plug-ins.
#[derive(Debug)]
pub struct Trials {
    settings: SettingsFile<PluginSettings>,
    notices: Notices,
    /// (Tests have others.)
    pub limits: Limits,
}

impl Trials {
    /// Kept in `settings`; who is too slow is said in `notices`.
    pub fn new(settings: SettingsFile<PluginSettings>, notices: Notices) -> Self {
        Self {
            settings,
            notices,
            limits: Limits::default(),
        }
    }

    pub(crate) fn outcome(&self, key: &Key) -> Option<Outcome> {
        let tried = self.settings.load().value.tried;
        Outcome::of(tried.get(&key.text())?)
    }

    pub(crate) fn write(&self, key: &Key, outcome: Outcome) {
        self.change(|settings| {
            // (Of what it was before nobody wants to know.)
            settings.tried.retain(|text, _| !key.replaces(text));
            settings.tried.insert(key.text(), outcome.text());
        });
    }

    fn change(&self, f: impl FnOnce(&mut PluginSettings)) {
        if let Err(error) = change(&self.settings, f) {
            tracing::warn!("plugins.json: {error}");
        }
    }

    /// Switches the plug-in off for good, and says so.
    pub(crate) fn stop(&self, plugin: &str, effect: &str) {
        self.change(|settings| {
            settings.disabled.insert(plugin.to_owned());
        });
        self.notices.post(Notice {
            kind: NoticeKind::TooSlow,
            plugin: plugin.to_owned(),
            detail: effect.to_owned(),
        });
    }
}

/// Which effect it was, with which shaders, on which card.
#[derive(Clone, Debug)]
pub(crate) struct Key {
    pub effect: String,
    pub shaders: u64,
    pub card: String,
}

impl Key {
    fn text(&self) -> String {
        format!("{}#{:016x}@{}", self.effect, self.shaders, self.card)
    }

    /// Whether `text` is of the same effect on the same card.
    fn replaces(&self, text: &str) -> bool {
        text.strip_prefix(self.effect.as_str())
            .and_then(|rest| rest.strip_prefix('#')?.split_once('@'))
            .is_some_and(|(_, card)| card == self.card)
    }
}

/// Changes the settings. One at a time: what others wrote meanwhile would be lost.
pub(crate) fn change(
    file: &SettingsFile<PluginSettings>,
    f: impl FnOnce(&mut PluginSettings),
) -> io::Result<()> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let before = file.load().value;
    let mut settings = before.clone();
    f(&mut settings);
    match settings == before {
        true => Ok(()),
        false => file.save(&settings),
    }
}

/// Forgets that effects of `plugin` were too slow: the user wants it, so they are tried again.
pub(crate) fn forget(tried: &mut BTreeMap<String, String>, plugin: &str) {
    tried.retain(|text, outcome| !is_failure(text, outcome, plugin));
}

/// Whether an effect of `plugin` was too slow, or its trial never ended.
pub(crate) fn failed(tried: &BTreeMap<String, String>, plugin: &str) -> bool {
    (tried.iter()).any(|(text, outcome)| is_failure(text, outcome, plugin))
}

fn is_failure(text: &str, outcome: &str, plugin: &str) -> bool {
    let of_it = text.strip_prefix(plugin);
    of_it.is_some_and(|rest| rest.starts_with('/'))
        && !matches!(Outcome::of(outcome), Some(Outcome::Takes { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_came_of_it_is_kept_for_these_shaders_on_this_card() {
        let folder = tempfile::tempdir().unwrap();
        let settings = PluginSettings::file(folder.path());
        let trials = Trials::new(settings.clone(), Notices::default());
        let key = |shaders, card: &str| Key {
            effect: "com.example.glow/glow".into(),
            shaders,
            card: card.into(),
        };
        let takes = Outcome::Takes {
            usual: 1.5,
            most: 20.0,
        };
        assert_eq!(trials.outcome(&key(1, "A")), None);
        trials.write(&key(1, "A"), takes);
        trials.write(&key(1, "B"), Outcome::Trying);
        assert_eq!(trials.outcome(&key(1, "A")), Some(takes));
        // Other shaders are tried anew, and the old ones are not kept.
        assert_eq!(trials.outcome(&key(2, "A")), None);
        trials.write(&key(2, "A"), Outcome::TooSlow);
        assert_eq!(trials.outcome(&key(1, "A")), None);
        assert_eq!(settings.load().value.tried.len(), 2);

        assert!(!settings.load().value.too_slow("com.example.glow"));
        trials.stop("com.example.glow", "Glow");
        let now = settings.load().value;
        assert!(now.disabled.contains("com.example.glow"));
        assert!(now.too_slow("com.example.glow") && !now.too_slow("com.example"));
        assert_eq!(trials.notices.take()[0].kind, NoticeKind::TooSlow);
        // Wanted again: only what went well is still known.
        trials.write(&key(1, "C"), takes);
        change(&settings, |s| forget(&mut s.tried, "com.example")).unwrap();
        assert_eq!(settings.load().value.tried.len(), 3);
        change(&settings, |s| forget(&mut s.tried, "com.example.glow")).unwrap();
        assert_eq!(settings.load().value.tried.len(), 1);
    }
}
