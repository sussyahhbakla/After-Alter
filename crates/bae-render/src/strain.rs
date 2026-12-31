//! What a frame does without on a small graphics card, on Linux on any that is full
//! ([`bae_gpu::lends`]).
//!
//! Where a card has no memory for a frame, it is drawn again, each time with half of what it
//! may have at a time ([`crate::exec`]'s parts). On a small card that is every frame, so the
//! frames after it begin where it ended, not with the same failures; after a while they try
//! with more. And with an eighth, what still finds no room there goes to the computer's
//! memory ([`bae_gpu::OnlyOnTheCard`]): that is slower, but there is a picture.
//!
//! On any other card nothing of this happens, nor on Linux where the card has room: the level
//! is 0, and stays so.

use std::sync::atomic::{AtomicU32, Ordering};

/// So often the share is halved; from there on the computer's memory is used as well.
const MOST: u32 = 3;
/// After so many frames in a row one tries with twice as much.
const GOOD: u32 = 100;

/// Of all renderers: they share the card.
static FRAMES: Strain = Strain::new();

struct Strain {
    level: AtomicU32,
    /// Frames drawn at that level since it changed.
    drawn: AtomicU32,
}

/// How often the share of the next frame is halved before it is drawn for the first time.
pub(crate) fn level() -> u32 {
    match bae_gpu::lends() {
        true => FRAMES.level(),
        false => 0,
    }
}

/// While a frame of such a card can still do without more, what finds no room fails.
pub(crate) fn only_on_the_card(level: u32) -> Option<bae_gpu::OnlyOnTheCard> {
    (bae_gpu::lends() && level < MOST).then(bae_gpu::OnlyOnTheCard::begin)
}

/// The card had no memory for a frame at `level`. `wait`: it is tried again right away, not
/// by somebody who has to have a picture now.
pub(crate) fn failed(level: u32, wait: bool) {
    if bae_gpu::lends() {
        FRAMES.failed(level, wait);
    }
}

/// A frame was drawn at `level`.
pub(crate) fn drawn(level: u32) {
    if bae_gpu::lends() {
        FRAMES.drawn(level);
    }
}

impl Strain {
    const fn new() -> Self {
        Strain {
            level: AtomicU32::new(0),
            drawn: AtomicU32::new(0),
        }
    }

    fn level(&self) -> u32 {
        self.level.load(Ordering::Relaxed)
    }

    fn failed(&self, level: u32, wait: bool) {
        let next = if wait { level + 1 } else { MOST };
        self.level.fetch_max(next.min(MOST), Ordering::Relaxed);
        self.drawn.store(0, Ordering::Relaxed);
    }

    fn drawn(&self, level: u32) {
        if level > 0 && self.drawn.fetch_add(1, Ordering::Relaxed) + 1 >= GOOD {
            self.drawn.store(0, Ordering::Relaxed);
            let less = level - 1;
            let _ =
                (self.level).compare_exchange(level, less, Ordering::Relaxed, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_begin_where_the_last_one_ended_and_try_with_more_after_a_while() {
        let frames = Strain::new();
        let draw = |level, times| (0..times).for_each(|_| frames.drawn(level));
        frames.failed(0, true);
        draw(1, GOOD - 1);
        assert_eq!(frames.level(), 1);
        draw(1, 1);
        assert_eq!(frames.level(), 0);
        // One that cannot wait goes all the way at once.
        frames.failed(0, false);
        assert_eq!(frames.level(), MOST);
        frames.failed(MOST, true);
        assert_eq!(frames.level(), MOST);
        for left in (0..MOST).rev() {
            draw(left + 1, GOOD);
            assert_eq!(frames.level(), left);
        }
        draw(0, 2 * GOOD);
        assert_eq!(frames.level(), 0);
    }
}
