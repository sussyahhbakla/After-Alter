//! Who has the window drawn again: for finding out what keeps BAE busy while nobody
//! does anything with it (#2658, `tools/perf/idle_use.py`).
//!
//! `BAE_LOG=info,bae_why=debug` says it of every picture. A minute with many pictures
//! nobody's hand asked for is in the log without that: the next one who says that BAE
//! keeps the graphics card busy has the reason in the file they send.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::Location;
use std::time::{Duration, Instant};

use bae_model::ColdSort as _;

const MINUTE: Duration = Duration::from_secs(60);
/// So many pictures in a minute without input are worth a line.
const MANY: u32 = 120;
/// Not again for so long.
const SAID_FOR: Duration = Duration::from_secs(600);

/// See the module documentation.
#[derive(Debug, Default)]
pub(super) struct Redraws {
    /// The shell's own requests since the last picture.
    asked: RefCell<Vec<&'static Location<'static>>>,
    since: Option<Instant>,
    pictures: u32,
    by: BTreeMap<String, u32>,
    said: Option<Instant>,
}

impl Redraws {
    /// The shell asks for a picture.
    pub(super) fn asked(&self, at: &'static Location<'static>) {
        let mut asked = self.asked.borrow_mut();
        if asked.len() < 8 && !asked.contains(&at) {
            asked.push(at);
        }
    }

    /// One is drawn at `now`, with so many `events` of the user's in it. `busy`: BAE plays
    /// or renders, and is to draw. What to say of the minute that is over.
    pub(super) fn drawn(
        &mut self,
        now: Instant,
        egui: &[egui::RepaintCause],
        events: usize,
        busy: bool,
    ) -> Option<String> {
        let mut names: Vec<String> = Vec::new();
        let own = self.asked.get_mut().drain(..);
        let own = own.map(|at| (at.file(), at.line()));
        for (file, line) in own.chain(egui.iter().map(|c| (c.file, c.line))) {
            let name = format!("{}:{line}", short(file));
            if !names.contains(&name) {
                names.push(name);
            }
        }
        if names.is_empty() {
            // egui draws once more after each request, for what comes a picture late.
            names.push(if events > 0 { "input" } else { "once more" }.to_owned());
        }
        tracing::debug!(target: "bae_why", events, busy, why = names.join(" + "));

        let since = *self.since.get_or_insert(now);
        let over = now.saturating_duration_since(since);
        let told = (over >= MINUTE).then(|| self.told(now, over)).flatten();
        if events == 0 && !busy {
            self.pictures += 1;
            for name in names {
                *self.by.entry(name).or_default() += 1;
            }
        }
        told
    }

    fn told(&mut self, now: Instant, over: Duration) -> Option<String> {
        self.since = Some(now);
        let (pictures, by) = (
            std::mem::take(&mut self.pictures),
            std::mem::take(&mut self.by),
        );
        let said = |at: Instant| now.saturating_duration_since(at) < SAID_FOR;
        // (Not a few in each of several minutes nobody drew in.)
        let a_minute = f64::from(pictures) * 60.0 / over.as_secs_f64();
        if a_minute < f64::from(MANY) || self.said.is_some_and(said) {
            return None;
        }
        self.said = Some(now);
        let mut by: Vec<_> = by.into_iter().collect();
        by.cold_sort_by_key(|(_, times)| std::cmp::Reverse(*times));
        let by: Vec<_> = by
            .iter()
            .take(5)
            .map(|(n, t)| format!("{n} {t}×"))
            .collect();
        Some(format!(
            "the window was drawn {pictures} times in {} s without input: {}",
            over.as_secs(),
            by.join(", ")
        ))
    }
}

/// `bae-ui-motion/src/playback.rs` of a path in this repository or among the crates.
fn short(file: &str) -> String {
    let parts: Vec<&str> = file.split(['/', '\\']).collect();
    let from = parts.iter().rposition(|p| *p == "src").unwrap_or(0);
    parts[from.saturating_sub(1)..].join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minute_of_pictures_nobody_asked_for_is_said_once() {
        let mut redraws = Redraws::default();
        let start = Instant::now();
        let mut told = Vec::new();
        for n in 0..3 * 60 * 10 {
            redraws.asked(Location::caller());
            let now = start + Duration::from_millis(100 * n);
            told.extend(redraws.drawn(now, &[egui::RepaintCause::new()], 0, false));
        }
        assert_eq!(told.len(), 1, "{told:?}");
        let said = &told[0];
        assert!(said.contains("drawn 600 times in 60 s"), "{said}");
        assert!(said.contains("bae/src/shell/redraws.rs:"), "{said}");
    }

    #[test]
    fn what_the_user_does_and_playback_are_not_said() {
        let start = Instant::now();
        for (events, busy) in [(1, false), (0, true)] {
            let mut redraws = Redraws::default();
            for n in 0..2000 {
                let now = start + Duration::from_millis(50 * n);
                assert_eq!(redraws.drawn(now, &[], events, busy), None);
            }
        }
        // Nor one now and then.
        let mut redraws = Redraws::default();
        for n in 0..300 {
            let now = start + Duration::from_secs(n);
            assert_eq!(redraws.drawn(now, &[], 0, false), None);
        }
    }

    #[test]
    fn files_are_named_shortly() {
        for (file, name) in [
            (
                "crates/bae-ui-motion/src/viewer/mod.rs",
                "bae-ui-motion/src/viewer/mod.rs",
            ),
            ("apps\\bae\\src\\updates.rs", "bae/src/updates.rs"),
            (
                "/x/index.crates.io-1/egui-0.36.2/src/context.rs",
                "egui-0.36.2/src/context.rs",
            ),
            ("lib.rs", "lib.rs"),
        ] {
            assert_eq!(short(file), name);
        }
    }
}
