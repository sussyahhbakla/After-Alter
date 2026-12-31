//! A project item that goes to another folder, or whose folder does, is at another path in the
//! project and still the same item to whoever has it open: its tab, its time and what is
//! selected in it stay (AE 26.2.1), also when it goes back by Undo or somebody else moves it.

use std::collections::HashMap;

use bae_model::{Change, PrimPath, Stage};

use super::{Session, group_id, group_prim};

#[derive(Debug, Default)]
pub(super) struct Moves {
    /// The revision of the project up to which the session has followed.
    seen: Option<u64>,
    /// Every move there was, from where to where, for the panels
    /// ([`Session::items_moved`]).
    all: Vec<(PrimPath, PrimPath)>,
}

impl Moves {
    /// Another project is open.
    pub(super) fn for_another_project(self) -> Self {
        Moves { seen: None, ..self }
    }
}

/// Where `path` is after `moves`, if one of them took it along.
pub(crate) fn moved(moves: &[(PrimPath, PrimPath)], path: &PrimPath) -> Option<PrimPath> {
    moves.iter().fold(None, |now, (from, to)| {
        now.as_ref().unwrap_or(path).reparent(from, to).or(now)
    })
}

/// The same of a row's id in the Timeline: the paths in it are between `#`.
pub(crate) fn moved_id(moves: &[(PrimPath, PrimPath)], id: &str) -> Option<String> {
    let mut any = false;
    let parts: Vec<String> = id
        .split('#')
        .map(|part| {
            let now = PrimPath::new(part).ok().and_then(|p| moved(moves, &p));
            any |= now.is_some();
            now.map_or_else(|| part.to_owned(), |p| p.to_string())
        })
        .collect();
    any.then(|| parts.join("#"))
}

impl Session {
    pub(super) fn follow_items(&mut self, stage: &Stage) {
        let revision = stage.revision();
        let seen = self.moves.seen.replace(revision);
        if seen == Some(revision) {
            return;
        }
        // (Asked the first time, the stage begins to keep its changes.)
        let Some(events) = stage.changes_since(seen.unwrap_or(revision)) else {
            return;
        };
        let moves: Vec<_> = events
            .flat_map(|event| &event.changes)
            .filter_map(|change| match change {
                Change::PrimMoved { from, to }
                    if from != to && from.layer().is_none() && to.layer().is_none() =>
                {
                    Some((from.clone(), to.clone()))
                }
                _ => None,
            })
            .collect();
        if moves.is_empty() {
            return;
        }
        let now = |path: &PrimPath| moved(&moves, path);
        let go = |path: &mut PrimPath| {
            if let Some(to) = moved(&moves, path) {
                *path = to;
            }
        };
        self.open_comps.iter_mut().for_each(go);
        self.comp_flow.iter_mut().for_each(go);
        self.selected_items.iter_mut().for_each(go);
        self.closed_folders = self
            .closed_folders
            .iter()
            .map(|path| now(path).unwrap_or_else(|| path.clone()))
            .collect::<std::collections::BTreeSet<_>>()
            .into();
        self.selected_layers.iter_mut().for_each(go);
        self.selected_effects.iter_mut().for_each(go);
        for (path, _) in (self.selected_props.iter_mut()).chain(&mut self.graph_set) {
            go(path);
        }
        for key in &mut self.selected_keys {
            go(&mut key.path);
        }
        for group in &mut self.selected_groups {
            if let Some(id) = group_prim(group).and_then(|p| group_id(&now(&p)?)) {
                *group = id;
            }
        }
        for path in [
            &mut self.active_comp,
            &mut self.last_comp,
            &mut self.essential_comp,
            &mut self.vertex_path,
            &mut self.layer_panel,
            &mut self.footage_view,
            &mut self.flowchart_root,
        ]
        .into_iter()
        .flatten()
        {
            go(path);
        }
        if let Some(playback) = &mut self.playback {
            go(&mut playback.comp);
        }
        self.viewer_pins.values_mut().for_each(go);
        self.controls_views.values_mut().flatten().for_each(go);
        self.moments.follow_items(now);
        rekey(&mut self.times, now);
        rekey(&mut self.reveal, now);
        rekey(&mut self.views3d, now);
        let opened = std::mem::take(&mut self.open_expressions).into_iter();
        self.open_expressions = opened
            .map(|(path, attr)| (now(&path).unwrap_or(path), attr))
            .collect();
        self.moves.all.extend(moves);
    }

    /// The items that moved since a panel asked last, `seen` being what it keeps between two
    /// times; a new panel begins with those to come.
    pub(crate) fn items_moved(&self, seen: &mut Option<usize>) -> &[(PrimPath, PrimPath)] {
        let count = self.moves.all.len();
        &self.moves.all[seen.replace(count).unwrap_or(count)..]
    }
}

/// `map` with its entries at the keys `to` gives; what is there already stays.
fn rekey<K: Clone + Eq + std::hash::Hash, V>(
    map: &mut HashMap<K, V>,
    to: impl Fn(&K) -> Option<K>,
) {
    let moved: Vec<(K, K)> = map
        .keys()
        .filter_map(|k| Some((k.clone(), to(k)?)))
        .collect();
    for (from, to) in moved {
        if let Some(value) = map.remove(&from) {
            map.entry(to).or_insert(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_follows_every_move_and_only_whole_names_count() {
        let path = |p: &str| PrimPath::new(p).unwrap();
        let moves = [
            (path("/C"), path("/F/C")),
            (path("/F"), path("/G/F")),
            (path("/O"), path("/O_2")),
        ];
        let at = |p: &str| moved(&moves, &path(p)).map(|p| p.to_string());
        assert_eq!(at("/C/layers/a").as_deref(), Some("/G/F/C/layers/a"));
        assert_eq!(at("/F/D").as_deref(), Some("/G/F/D"));
        assert_eq!(at("/C2"), None);
        assert_eq!(
            moved_id(&moves, "/C/layers/a#/C/layers/a/effects/b").as_deref(),
            Some("/G/F/C/layers/a#/G/F/C/layers/a/effects/b")
        );
        assert_eq!(
            moved_id(&moves, "/O/layers/a#transform").as_deref(),
            Some("/O_2/layers/a#transform")
        );
        assert_eq!(moved_id(&moves, "/P/layers/a#transform"), None);
    }
}
