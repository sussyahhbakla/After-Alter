//! One moment in every comp: where somebody goes in one comp, the comps it shows and the comps
//! that show it go as well, so that a pre-comp opened, looked through and left again is at the
//! same picture all the way (Preferences ▸ Composition ▸ Synchronize Time of All Related Items;
//! measured in AE 26.2.1, docs/reference/ae/interaction/nested-comp-times.md).
//!
//! Whoever moves a comp's time only does that ([`Session::put_time`]); the others follow in the
//! next [`Session::sync`]. No way into a comp or out of it has to know.

use std::collections::{HashMap, HashSet};

use bae_model::{FrameRate, PrimPath, Stage, Time};
use bae_motion::query::{self, CompInfo};

use super::Session;
use crate::common::EvalCache;

#[derive(Debug, Default)]
pub(super) struct Moments {
    /// The comps somebody moved, and to where, in that order, until the others have followed.
    moved: Vec<(PrimPath, Time)>,
    /// The preference is off: every comp stays where it is.
    apart: bool,
    /// By the comp a layer is in and the comp it shows: the layer it was opened through last.
    /// Where several show the same comp, that one counts, on the way in as on the way out.
    through: HashMap<(PrimPath, PrimPath), PrimPath>,
    /// Which comp shows which, as of this revision of the stage.
    uses: Option<(u64, Vec<Use>)>,
    eval: Remaps,
}

/// Works out time remappings with an expression. It keeps the comps they are in compiled: a drag
/// of the time asks for every one of them at every frame it passes.
#[derive(Default)]
struct Remaps(EvalCache);

impl std::fmt::Debug for Remaps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Remaps")
    }
}

/// `layer`, in `outer`, shows `inner`.
#[derive(Clone, Debug)]
struct Use {
    outer: PrimPath,
    layer: PrimPath,
    inner: PrimPath,
}

/// The frame nearest to `t`, of two the later one (AE).
fn nearest(rate: FrameRate, t: Time) -> Time {
    rate.snap(Time(t.0.saturating_add(rate.frame_duration().0 / 2)))
}

/// The time in the comp pre-comp layer `layer` shows while its own comp is at `at`, also before
/// the layer's in point, past its out point and beyond the comp's ends.
fn inside(eval: &mut Remaps, stage: &Stage, layer: &PrimPath, at: Time) -> Time {
    const REMAP: &str = "time_remap";
    let remapped = || {
        let spec = query::attr_spec(stage, layer, REMAP);
        let value = if spec.is_some_and(|s| s.expression.as_ref().is_some_and(|e| e.enabled)) {
            let eval = eval.0.get(stage);
            eval.evaluate_attribute(stage, layer, REMAP, at).ok()
        } else {
            query::sample_attr(stage, layer, REMAP, query::to_key_time(stage, layer, at))
        }?;
        value
            .as_time()
            .or_else(|| value.as_f64().map(Time::from_seconds))
    };
    let shown = query::is_remapped(stage, layer).then(remapped).flatten();
    shown.unwrap_or_else(|| query::stored_timing(stage, layer).layer_time(at))
}

/// The other way round. AE goes by where the layer starts and how it is stretched alone: a time
/// remapping may show one time twice, or never.
fn outside(stage: &Stage, layer: &PrimPath, at: Time) -> Time {
    query::stored_timing(stage, layer).comp_time(at)
}

impl Session {
    /// Whether the comps go together (the preference).
    pub(crate) fn go_together(&mut self, together: bool) {
        self.moments.apart = !together;
    }

    /// `comp` is at `at` now: somebody, or a preview, went there.
    pub(super) fn put_time(&mut self, comp: &PrimPath, at: Time) {
        self.times.insert(comp.clone(), at);
        self.moments.moved(comp, at);
    }

    /// The times the comps have are how a project was left: none follows another.
    pub fn times_restored(&mut self) {
        self.moments.moved.clear();
    }

    /// The comps related to those that were moved follow; while a preview runs, they wait for
    /// where it ends.
    pub(super) fn follow_moved(&mut self, stage: &Stage) {
        if self.moments.moved.is_empty() || self.playback.is_some() {
            return;
        }
        let moved = std::mem::take(&mut self.moments.moved);
        if self.moments.apart {
            return;
        }
        for (comp, at) in moved {
            self.times.insert(comp.clone(), at);
            self.follow(stage, &comp, at, true);
            self.follow(stage, &comp, at, false);
        }
    }

    /// Pre-comp layer `layer` was opened: the comp it shows goes to what it shows of it now, with
    /// the preference off as well (AE). The comp it was opened from stays where it is.
    pub(crate) fn enter(&mut self, stage: &Stage, layer: &PrimPath, inner: &CompInfo) {
        let Some(outer) = query::owning_comp(stage, layer) else {
            return;
        };
        let now = self.time(&outer);
        let at = nearest(
            inner.frame_rate,
            inside(&mut self.moments.eval, stage, layer, now),
        );
        self.times
            .insert(inner.path.clone(), inner.playhead_time(at));
        let ends = (outer, inner.path.clone());
        self.moments.through.insert(ends, layer.clone());
        if !self.moments.apart {
            self.follow(stage, &inner.path, at, true);
        }
    }

    /// The comps nested in `comp`, at any depth (`inward`), or those it is nested in, go to the
    /// moment at which `comp` is at `at`. A time outside of a comp counts on the way to the next
    /// one; the comp itself is at its first or last frame.
    fn follow(&mut self, stage: &Stage, comp: &PrimPath, at: Time, inward: bool) {
        let mut seen = HashSet::from([comp.clone()]);
        let mut all = vec![(comp.clone(), at)];
        let mut next = 0;
        while let Some((from, at)) = all.get(next).cloned() {
            next += 1;
            for Use {
                outer,
                layer,
                inner,
            } in self.moments.next_to(stage, &from, inward)
            {
                let (to, time) = if inward {
                    (inner, inside(&mut self.moments.eval, stage, &layer, at))
                } else {
                    (outer, outside(stage, &layer, at))
                };
                if !seen.insert(to.clone()) {
                    continue;
                }
                let Some(info) = query::comp_info(stage, &to) else {
                    continue;
                };
                let time = nearest(info.frame_rate, time);
                self.times.insert(to.clone(), info.playhead_time(time));
                all.push((to, time));
            }
        }
    }
}

impl Moments {
    /// Comps are at other paths: `now` says where, of one that moved.
    pub(super) fn follow_items(&mut self, now: impl Fn(&PrimPath) -> Option<PrimPath>) {
        let at = |path: PrimPath| now(&path).unwrap_or(path);
        let moved = std::mem::take(&mut self.moved).into_iter();
        self.moved = moved.map(|(comp, time)| (at(comp), time)).collect();
        let through = std::mem::take(&mut self.through).into_iter();
        self.through = through
            .map(|((outer, inner), layer)| ((at(outer), at(inner)), at(layer)))
            .collect();
    }

    /// `comp` went to `at`: the others are to follow.
    pub(super) fn moved(&mut self, comp: &PrimPath, at: Time) {
        match self.moved.last_mut() {
            Some((last, time)) if last == comp => *time = at,
            _ => self.moved.push((comp.clone(), at)),
        }
    }

    /// One use for every comp right inside `comp` (`inward`) or right around it: of several
    /// layers of one comp that show the same, the one it was opened through, else the topmost.
    fn next_to(&mut self, stage: &Stage, comp: &PrimPath, inward: bool) -> Vec<Use> {
        let revision = stage.revision();
        if self
            .uses
            .as_ref()
            .is_none_or(|(known, _)| *known != revision)
        {
            let mut uses = Vec::new();
            for outer in query::comps(stage) {
                for layer in query::comp_layers(stage, &outer) {
                    if let Some(inner) = query::precomp_source(stage, &layer) {
                        let outer = outer.clone();
                        uses.push(Use {
                            outer,
                            layer,
                            inner,
                        });
                    }
                }
            }
            self.uses = Some((revision, uses));
        }
        let mut found: Vec<Use> = Vec::new();
        for u in self.uses.iter().flat_map(|(_, uses)| uses) {
            if (if inward { &u.outer } else { &u.inner }) != comp {
                continue;
            }
            let same = |f: &&mut Use| f.outer == u.outer && f.inner == u.inner;
            match found.iter_mut().find(same) {
                None => found.push(u.clone()),
                Some(f) => {
                    let ends = (u.outer.clone(), u.inner.clone());
                    if self.through.get(&ends) == Some(&u.layer) {
                        f.layer = u.layer.clone();
                    }
                }
            }
        }
        found
    }
}
