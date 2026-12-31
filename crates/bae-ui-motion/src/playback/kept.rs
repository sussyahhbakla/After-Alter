//! The RAM preview of what a viewer does not show at the moment: the comp at another
//! resolution (Preview ▸ Resolution is one only while it plays), other comps. It is there
//! again when that is shown again, as in After Effects, and it is the first to go when the
//! memory is needed.

use super::ram::RamFrame;
use super::{SceneKey, new_layer_span};
use bae_model::{Stage, StageEvent, Time};
use bae_render::cache::FrameCache;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub(super) type RamFrames = FrameCache<Arc<RamFrame>>;

/// At most so many: on Auto a window that is resized leaves one at every step.
const VIEWS: usize = 16;

struct View {
    viewer: u64,
    /// Its frames know of the edits up to `key.revision`, and of `key.fonts`.
    key: SceneKey,
    frames: RamFrames,
}

/// Of all viewers, the one shown last at the end.
type Views = Mutex<VecDeque<View>>;

/// Those of one viewer. The memory is one: each makes room for the frames of any.
pub(super) struct Kept {
    all: &'static Views,
    viewer: u64,
}

impl Default for Kept {
    fn default() -> Self {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        #[cfg(not(test))]
        static ALL: Views = Mutex::new(VecDeque::new());
        Self {
            #[cfg(not(test))]
            all: &ALL,
            // (Like the budget they count against.)
            #[cfg(test)]
            all: Box::leak(Box::default()),
            viewer: NUMBER.fetch_add(1, Ordering::Relaxed),
        }
    }
}

impl Kept {
    /// `frames` of the view `key` leave the screen.
    pub(super) fn put(&self, key: SceneKey, frames: RamFrames) {
        if frames.stats().entries == 0 {
            return;
        }
        let viewer = self.viewer;
        let mut all = self.all.lock().unwrap();
        all.push_back(View {
            viewer,
            key,
            frames,
        });
        if all.len() > VIEWS {
            all.pop_front();
        }
    }

    /// The frames of the view `key`, which comes on screen.
    pub(super) fn take(&self, key: &SceneKey) -> Option<RamFrames> {
        let mut all = self.all.lock().unwrap();
        let is = |v: &View| v.viewer == self.viewer && v.key.same_view(key);
        let at = all.iter().position(is)?;
        all.remove(at).map(|v| v.frames)
    }

    /// The frames hear of the edits up to `now`, of `stage`, and of other fonts: those that may have
    /// changed are checked before they are shown. What is of another project, or was drawn from files or
    /// by effects that are others now, goes.
    /// (`heard`: [`super::only_heard`].)
    pub(super) fn follow(
        &self,
        stage: &Stage,
        now: &SceneKey,
        heard: impl Fn(&bae_model::Change) -> bool,
    ) {
        let follows = |view: &mut View| {
            if !view.key.same_sources(now) {
                return false;
            }
            let Some(edits) = stage.changes_since(view.key.revision) else {
                return false;
            };
            for edit in edits {
                view.frames
                    .suspect_with(edit, |path| new_layer_span(stage, path), &heard);
            }
            if view.key.fonts != now.fonts {
                view.frames.suspect_all();
            }
            (view.key.revision, view.key.fonts) = (now.revision, now.fonts);
            true
        };
        let mut all = self.all.lock().unwrap();
        all.retain_mut(|view| view.viewer != self.viewer || follows(view));
    }

    /// Drops frames until `bytes` more fit the budget, those of the view shown least recently
    /// first.
    pub(super) fn make_room(&self, bytes: u64) {
        let mut all = self.all.lock().unwrap();
        for view in all.iter_mut() {
            view.frames.make_room(bytes);
        }
        all.retain(|view| view.frames.stats().entries > 0);
    }

    /// What all of them take.
    pub(super) fn bytes(&self) -> u64 {
        let all = self.all.lock().unwrap();
        all.iter().map(|view| view.frames.stats().bytes).sum()
    }

    /// The frames that are there of the comp of `now` at another `resolution`.
    pub(super) fn times(&self, now: &SceneKey, resolution: [u32; 2]) -> Option<Vec<Time>> {
        let key = SceneKey {
            resolution,
            ..now.clone()
        };
        let all = self.all.lock().unwrap();
        let is = |v: &&View| v.viewer == self.viewer && v.key.same_view(&key);
        Some(all.iter().find(is)?.frames.cached_times(&now.path))
    }

    /// What `event` is about was made anew.
    pub(super) fn invalidate(&self, event: &StageEvent) {
        let mut all = self.all.lock().unwrap();
        for view in all.iter_mut().filter(|v| v.viewer == self.viewer) {
            view.frames.invalidate(event);
        }
    }

    pub(super) fn clear(&self) {
        let mut all = self.all.lock().unwrap();
        all.retain(|view| view.viewer != self.viewer);
    }

    /// The comps and resolutions, with how many frames each has.
    #[cfg(test)]
    pub(super) fn list(&self) -> Vec<(bae_model::PrimPath, [u32; 2], usize)> {
        let of = |v: &View| {
            let frames = v.frames.stats().entries;
            (v.key.path.clone(), v.key.resolution, frames)
        };
        self.all.lock().unwrap().iter().map(of).collect()
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        self.clear();
    }
}
