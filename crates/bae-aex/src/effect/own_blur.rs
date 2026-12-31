//! Plug-ins that do not live through the motion blur they make themselves: told that the
//! layer is blurred, they draw it several times over at different times, and crash or stand
//! still. (Sapphire 2025.52's S_ZapTo and S_ZapFrom on Windows.) After a crash the frame is
//! drawn once more as it was: it may have come from something else, and an export is not to
//! lose the blur halfway. After another one, and where a plug-in stood still, it is drawn once
//! more and they are not told; if that helps, it stays so. BAE's own blur of a layer that moves
//! is another thing.

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

#[derive(Default)]
pub(super) struct OwnBlur(AtomicU8);

/// It is told.
const TOLD: u8 = 0;
/// It crashed once when it was told, and is told once more.
const AGAIN: u8 = 1;
/// It did it twice: frames come without.
const TRIES: u8 = 2;
/// It draws without, which it did not with it.
const WITHOUT: u8 = 3;
/// It crashes either way: it is told.
const NO_HELP: u8 = 4;

thread_local! {
    /// Whether the frame this thread draws came with it: others may be under way.
    static CAME: Cell<bool> = const { Cell::new(false) };
}

impl OwnBlur {
    /// What a frame says of the comp's `shutter`.
    pub(super) fn told(&self, shutter: Option<[f64; 2]>) -> Option<[f64; 2]> {
        let says = shutter.filter(|_| !self.withholds());
        CAME.set(says.is_some());
        says
    }

    /// Whether it is not told of motion blur there is.
    pub(super) fn withholds(&self) -> bool {
        [TRIES, WITHOUT].contains(&self.0.load(Relaxed))
    }

    /// It crashed, or stood still (`hung`): whether the frame is worth another try.
    pub(super) fn crashed(&self, hung: bool) -> bool {
        let came = CAME.get();
        let next = |was| match (was, came) {
            // (To wait for one that stands still takes long.)
            (TOLD, true) if !hung => Some(AGAIN),
            (TOLD | AGAIN, true) => Some(TRIES),
            (TRIES | WITHOUT, true) => Some(was),
            (TRIES, false) => Some(NO_HELP),
            _ => None,
        };
        self.0.try_update(Relaxed, Relaxed, next).is_ok() && came
    }

    /// It drew a frame: whether it did what it did not when it was told.
    pub(super) fn drew(&self) -> bool {
        let next = |was| match (was, CAME.get()) {
            // (The crash came from something else.)
            (AGAIN, true) => Some(TOLD),
            (TRIES, false) => Some(WITHOUT),
            _ => None,
        };
        self.0.try_update(Relaxed, Relaxed, next) == Ok(TRIES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHUTTER: Option<[f64; 2]> = Some([180.0, -90.0]);

    /// One that crashes with motion blur only draws on without it, and is told of it no more.
    #[test]
    fn a_plug_in_its_own_blur_ends_goes_on_without() {
        let blur = OwnBlur::default();
        assert_eq!(blur.told(SHUTTER), SHUTTER);
        assert!(!blur.drew() && !blur.withholds());
        assert!(blur.crashed(false));
        assert_eq!(blur.told(SHUTTER), SHUTTER, "once more as it was");
        assert!(blur.crashed(false));
        assert_eq!(blur.told(SHUTTER), None);
        assert!(blur.drew() && blur.withholds());
        assert!(!blur.drew(), "said once");
        assert_eq!(blur.told(SHUTTER), None);
        // Whatever ends it now is something else.
        assert!(!blur.crashed(false));
        assert_eq!(blur.told(SHUTTER), None);
    }

    /// One that crashed once is told of motion blur as before, in all frames after it.
    #[test]
    fn a_crash_by_chance_takes_no_blur_away() {
        let blur = OwnBlur::default();
        for _ in 0..3 {
            assert_eq!(blur.told(SHUTTER), SHUTTER);
            assert!(blur.crashed(false));
            for _ in 0..3 {
                assert_eq!(blur.told(SHUTTER), SHUTTER);
                assert!(!blur.drew() && !blur.withholds());
            }
        }
    }

    /// One that stands still is not waited for a second time.
    #[test]
    fn a_plug_in_that_hangs_goes_on_without_at_once() {
        let blur = OwnBlur::default();
        assert_eq!(blur.told(SHUTTER), SHUTTER);
        assert!(blur.crashed(true));
        assert_eq!(blur.told(SHUTTER), None);
        assert!(blur.drew() && blur.withholds());
    }

    /// One that crashes either way, or without being told, is what it was.
    #[test]
    fn a_plug_in_that_crashes_anyway_is_told_as_before() {
        let blur = OwnBlur::default();
        assert_eq!(blur.told(None), None);
        assert!(!blur.crashed(false));
        for _ in 0..2 {
            assert_eq!(blur.told(SHUTTER), SHUTTER);
            assert!(blur.crashed(false));
        }
        assert_eq!(blur.told(SHUTTER), None);
        assert!(!blur.crashed(false));
        assert_eq!(blur.told(SHUTTER), SHUTTER);
        assert!(!blur.crashed(false));
        assert!(!blur.drew() && !blur.withholds());
    }

    /// Frames drawn at the same time all came with it: each is drawn once more.
    #[test]
    fn frames_that_were_under_way_are_drawn_once_more_too() {
        let blur = OwnBlur::default();
        let (ready, is_ready) = std::sync::mpsc::channel();
        let (go, may_go) = std::sync::mpsc::channel::<()>();
        std::thread::scope(|scope| {
            let blur = &blur;
            let late = scope.spawn(move || {
                assert_eq!(blur.told(SHUTTER), SHUTTER);
                ready.send(()).unwrap();
                may_go.recv().unwrap();
                blur.crashed(false)
            });
            is_ready.recv().unwrap();
            for _ in 0..2 {
                assert_eq!(blur.told(SHUTTER), SHUTTER);
                assert!(blur.crashed(false));
            }
            assert_eq!(blur.told(SHUTTER), None);
            assert!(blur.drew());
            go.send(()).unwrap();
            assert!(late.join().unwrap());
        });
        assert_eq!(blur.told(SHUTTER), None);
    }
}
