//! Preferences ▸ Memory & CPU: who has how much of the graphics card's memory, looked at
//! once a second while the page is open.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use bae_media::memory::Shares;
use bae_ui::settings::MemoryBar;

use crate::i18n::tr;

/// The page it is on.
pub const PAGE: &str = "memory_cpu";

/// How often it is looked at.
const EVERY: Duration = Duration::from_secs(1);

/// What BAE holds and of how much, and who has the rest of a card with memory of its own.
type Seen = (Option<(u64, u64)>, Option<Shares>);

#[derive(Default)]
pub struct CardMemory {
    asked: Option<Instant>,
    /// (Asking takes tens of milliseconds: not on the window's thread.)
    seen: Arc<Mutex<Option<Seen>>>,
}

impl CardMemory {
    /// The page is there: its bar.
    pub fn bar(
        &mut self,
        ctx: &egui::Context,
        media: Option<&bae_media::MediaLibrary>,
    ) -> MemoryBar {
        if self.asked.is_none_or(|at| at.elapsed() >= EVERY) {
            self.asked = Some(Instant::now());
            let (seen, ctx) = (self.seen.clone(), ctx.clone());
            let look = move || {
                let own = bae_media::gpu_memory().map(|memory| (memory.used, memory.total));
                let shares = bae_media::memory::shares(&plug_ins());
                *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some((own, shares));
                ctx.request_repaint();
            };
            // (Without a thread the last figures stay.)
            _ = std::thread::Builder::new()
                .name("bae-card-memory".into())
                .spawn(look);
        }
        ctx.request_repaint_after(EVERY);
        let footage = media.map_or(0, |media| media.cache().stats().bytes);
        let rendered = bae_media::memory::rendered().bytes();
        let seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        bar(seen.clone().unwrap_or_default(), rendered, footage)
    }

    /// The page closed: next time it is looked at once more before anything is shown.
    pub fn closed(&mut self) {
        if self.asked.take().is_some() {
            self.seen = Arc::default();
        }
    }
}

/// The processes of BAE's plug-ins: those that draw, and those that stay.
fn plug_ins() -> Vec<u32> {
    let mut all = bae_aex::effect::processes();
    let stay = bae_aex::stay::processes();
    all.extend(stay.into_iter().map(|(process, _)| process));
    all
}

fn bar((own, shares): Seen, rendered: u64, footage: u64) -> MemoryBar {
    let gb = |name: &str, bytes: u64| {
        let gb = bytes as f64 / (1_u64 << 30) as f64;
        format!("{name}: {gb:.1} GB")
    };
    let (used, total) = own.unwrap_or_default();
    let of_bae = format!(
        "{}\n{}",
        gb(tr("Drawn layers"), rendered),
        gb(tr("Decoded footage"), footage)
    );
    let bae = |bytes| (bae_platform::APP_NAME.to_owned(), bytes, of_bae.clone());
    let Some(shares) = shares else {
        // (Of the system's memory nobody says who has how much for graphics.)
        let parts = if total == 0 {
            Vec::new()
        } else {
            vec![bae(used)]
        };
        let free = None;
        return MemoryBar { total, parts, free };
    };
    let most = shares.most.as_ref();
    let most = most.map_or_else(String::new, |(name, bytes)| {
        gb(&tr("Most: {program}").replace("{program}", name), *bytes)
    });
    MemoryBar {
        total,
        parts: vec![
            bae(shares.bae),
            (tr("Plug-ins").to_owned(), shares.plugins, String::new()),
            (tr("Other programs").to_owned(), shares.others, most),
        ],
        free: Some((tr("Free").to_owned(), shares.free)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_a_part_of_the_bar() {
        let gib = 1_u64 << 30;
        let shares = Shares {
            bae: 3 * gib,
            plugins: gib / 2,
            others: 5 * gib / 2,
            most: Some(("chrome".into(), 6 * gib / 5)),
            free: 2 * gib,
        };
        let seen = (Some((3 * gib, 8 * gib)), Some(shares));
        let whole = bar(seen, gib / 2, gib);
        assert_eq!(whole.total, 8 * gib);
        let bytes: Vec<u64> = whole.parts.iter().map(|part| part.1).collect();
        assert_eq!(bytes, [3 * gib, gib / 2, 5 * gib / 2]);
        assert_eq!(whole.free.map(|free| free.1), Some(2 * gib));
        assert!(whole.parts[0].2.contains("1.0 GB") && whole.parts[2].2.contains("chrome"));
        // A Mac's graphics memory is the system's; before the first look nothing is known.
        let mac = bar((Some((4 * gib, 10 * gib)), None), 0, 0);
        assert_eq!((mac.parts.len(), mac.free), (1, None));
        assert_eq!(bar((None, None), 0, 0), MemoryBar::default());
    }
}
