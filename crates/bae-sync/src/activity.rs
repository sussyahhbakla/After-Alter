//! The project's activity (Window ▸ Collaborate ▸ Activity, spec 5.8):
//! every edit in the histories of the stage's sublayers, who made it and
//! when, newest first. Nothing is sent for it: every commit carries its
//! author (`Stage::transact`'s message) and time, whether made here, synced
//! from others as they edit, or merged after working offline.
//!
//! [`Activity::update`] reads what is new since the last call (a span of
//! each peer's ops per sublayer); [`Activity::entries`] lists it, a run of
//! edits of one property by one person (a drag) as one entry.

use bae_model::ColdSort as _;
use std::collections::BTreeMap;

use bae_model::loro::{
    Counter, ID, IdSpan, Lamport, LoroDoc, LoroMap, LoroValue, PeerID, TreeID, TreeParentId,
    ValueOrContainer, VersionVector,
};
use bae_model::{AuthorId, PrimPath, Stage, SublayerId};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::conflicts::Element;
use crate::ops::{Target, Walker};

/// Edits of one property by one person this close together (seconds) are
/// one entry, with nobody else's in between.
const RUN_GAP: i64 = 120;
const TREE: &str = "prims";

/// What one edit touched.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Touch {
    Attr {
        node: TreeID,
        attr: String,
        key: bool,
    },
    Created {
        node: TreeID,
        parent: Option<TreeID>,
    },
    Deleted(TreeID),
    Moved(TreeID),
    Other(TreeID),
}

/// One commit of one sublayer.
#[derive(Clone, Debug)]
struct Commit {
    sublayer: SublayerId,
    id: ID,
    end: Counter,
    lamport: Lamport,
    at: i64,
    author: Option<AuthorId>,
    agent: Option<String>,
    label: Option<String>,
    what: What,
}

/// What an entry did (one edit, or a run of them on one property).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// One property of one prim: its value, expression or keyframes
    /// (`keyframes`: only keyframes).
    Changed {
        node: TreeID,
        attr: String,
        keyframes: bool,
    },
    /// Several properties of one prim.
    ChangedSeveral {
        node: TreeID,
        attrs: Vec<String>,
    },
    /// A prim made (`more`: others made with it, not below it).
    Created {
        node: TreeID,
        more: usize,
    },
    /// A prim deleted, with everything below it.
    Deleted {
        node: TreeID,
        more: usize,
    },
    Moved {
        node: TreeID,
    },
    /// Anything else on one prim (its name, type, references), or edits of
    /// several prims (`more`: the others).
    Edited {
        node: TreeID,
        more: usize,
    },
}

impl What {
    /// The prim the entry is about.
    pub fn node(&self) -> TreeID {
        match self {
            What::Changed { node, .. }
            | What::ChangedSeveral { node, .. }
            | What::Created { node, .. }
            | What::Deleted { node, .. }
            | What::Moved { node }
            | What::Edited { node, .. } => *node,
        }
    }
}

/// One line of the activity: one edit, or a run of edits of one property by
/// one person.
#[derive(Clone, Debug)]
pub struct Entry {
    pub sublayer: SublayerId,
    /// `None`: the commit names nobody (an older build, or bookkeeping).
    pub author: Option<AuthorId>,
    /// The agent that made it in the author's name (an agent connected to the window).
    pub agent: Option<String>,
    /// Unix seconds of the first and the last edit.
    pub first_at: i64,
    pub last_at: i64,
    /// The commit label of the last edit (the command's title).
    pub label: Option<String>,
    pub what: What,
    /// How many edits (commits) the entry holds.
    pub edits: usize,
    /// The ops of its edits: `(peer, start, end)`, in order.
    pub spans: Vec<(PeerID, Counter, Counter)>,
    /// The first edit's op and Lamport time: what was before it.
    pub first: (ID, Lamport),
}

/// The activity of a stage's sublayers, read as their histories grow.
#[derive(Debug, Default)]
pub struct Activity {
    seen: BTreeMap<SublayerId, VersionVector>,
    commits: Vec<Commit>,
    /// Earliest commit that may have changed the grouping in the last refresh.
    regroup: usize,
}

impl Activity {
    pub fn new() -> Self {
        Self::default()
    }

    /// Read the edits of `stage`'s sublayers made since the last call.
    /// Returns whether there are new ones. A sublayer whose history is not
    /// the one read before (another project or line) is read again.
    pub fn update(&mut self, stage: &Stage) -> bool {
        let stack = stage.layer_stack();
        let mut fresh = Vec::new();
        let old_len = self.commits.len();
        self.regroup = self.commits.len();
        let gone = self.seen.keys().any(|id| !stack.contains(id));
        if gone {
            self.seen.retain(|id, _| stack.contains(id));
            self.commits.retain(|c| stack.contains(&c.sublayer));
        }
        let mut changed = gone;
        for id in stack {
            let doc = stage.sublayer(id).expect("in stack").doc();
            let now = doc.oplog_vv();
            let seen = self.seen.entry(id.clone()).or_default();
            if !now.includes_vv(seen) {
                *seen = VersionVector::new();
                self.commits.retain(|c| c.sublayer != *id);
                changed = true;
            }
            let spans: Vec<IdSpan> = now.sub_iter(seen).collect();
            if spans.is_empty() {
                continue;
            }
            let mut walker = Walker::new(doc);
            for span in spans {
                // Loro may extend the previous change in place. Re-read it
                // as a whole, replacing the shorter span already listed.
                if span.counter.start > 0
                    && let Some(c) = doc.get_change(ID::new(span.peer, span.counter.start))
                    && c.id.counter < span.counter.start
                    && let Some(i) = self
                        .commits
                        .iter()
                        .rposition(|old| old.sublayer == *id && old.id == c.id)
                {
                    self.commits.remove(i);
                    self.regroup = self.regroup.min(i);
                }
                read_span(doc, id, span, &mut walker, &mut fresh);
            }
            *seen = now;
        }
        let before = self.commits.len();
        self.commits.extend(fresh);
        let key = |c: &Commit| (c.at, c.lamport, c.id);
        if changed {
            self.regroup = 0;
            self.commits.cold_sort_by_key(key);
        } else if self.commits.len() > before {
            // Every existing commit is in order. Sort just the arrivals and
            // merge from the first late edit (usually the previous end).
            self.commits[before..].cold_sort_by_key(key);
            let first = key(&self.commits[before]);
            let first_changed = self.commits[..before].partition_point(|c| key(c) <= first);
            self.regroup = self.regroup.min(first_changed);
            if first_changed < before {
                self.commits[first_changed..].cold_sort_by_key(key);
            }
            changed = true;
        }
        changed || self.regroup < old_len
    }

    /// Every entry, newest first.
    pub fn entries(&mut self) -> Vec<Entry> {
        let mut out = Vec::new();
        self.group(0, &mut out);
        out.reverse();
        out
    }

    /// Keep a newest-first list current. Include the group just before
    /// the first new commit: a drag may extend it, even across batches.
    /// Use a fresh list with a fresh Activity and refresh them together.
    pub fn refresh(&mut self, stage: &Stage, entries: &mut Vec<Entry>) {
        let old_len = self.commits.len();
        if !self.update(stage) {
            return;
        }
        if self.regroup == 0 || entries.is_empty() {
            *entries = self.entries();
            return;
        }
        let mut start = old_len;
        let remove = entries
            .iter()
            .take_while(|e| {
                if start < self.regroup {
                    return false;
                }
                start = start.saturating_sub(e.edits);
                true
            })
            .count();
        let mut recent = Vec::new();
        // Continue the last run without copying all of its old spans.
        if remove == 1 && self.regroup == old_len {
            recent.push(entries.remove(0));
            self.group(old_len, &mut recent);
        } else {
            entries.drain(..remove);
            self.group(start, &mut recent);
        }
        entries.splice(..0, recent.into_iter().rev());
    }

    fn group(&self, from: usize, out: &mut Vec<Entry>) {
        for c in &self.commits[from..] {
            let span = (c.id.peer, c.id.counter, c.end);
            if let Some(last) = out.last_mut()
                && same_run(last, c)
            {
                last.last_at = c.at;
                last.label.clone_from(&c.label);
                last.edits += 1;
                last.spans.push(span);
                if let (
                    What::Changed { keyframes, .. },
                    What::Changed {
                        keyframes: also, ..
                    },
                ) = (&mut last.what, &c.what)
                {
                    *keyframes &= also;
                }
                continue;
            }
            out.push(Entry {
                sublayer: c.sublayer.clone(),
                author: c.author.clone(),
                agent: c.agent.clone(),
                first_at: c.at,
                last_at: c.at,
                label: c.label.clone(),
                what: c.what.clone(),
                edits: 1,
                spans: vec![span],
                first: (c.id, c.lamport),
            });
        }
    }
}

/// Whether commit `c` continues entry `e`: the same person, sublayer and
/// property, soon after.
fn same_run(e: &Entry, c: &Commit) -> bool {
    let (
        What::Changed {
            node: a, attr: x, ..
        },
        What::Changed {
            node: b, attr: y, ..
        },
    ) = (&e.what, &c.what)
    else {
        return false;
    };
    // Going back is an entry of its own, never part of a drag.
    !is_going_back(e.label.as_deref())
        && !is_going_back(c.label.as_deref())
        && e.sublayer == c.sublayer
        && e.author == c.author
        && e.agent == c.agent
        && a == b
        && x == y
        && c.at - e.last_at <= RUN_GAP
}

/// Read the commits in `span` of `doc` (sublayer `id`).
fn read_span(
    doc: &LoroDoc,
    id: &SublayerId,
    span: IdSpan,
    walker: &mut Walker<'_>,
    out: &mut Vec<Commit>,
) {
    let peer = span.peer;
    let mut at = span.counter.start;
    while at < span.counter.end {
        let Some(change) = doc.get_change(ID::new(peer, at)) else {
            return;
        };
        let start = change.id.counter;
        let end = start + Counter::try_from(change.len).unwrap_or(1);
        let mut touches = Vec::new();
        let mut seen = FxHashSet::default();
        let mut rollback = false;
        let mut author = None;
        walker.walk(IdSpan::new(peer, start, end), |op| {
            rollback |= op.rollback;
            if author.is_none() {
                author = op.author.cloned();
            }
            let touch = match op.target {
                Target::Create(node, parent) => Touch::Created { node, parent },
                Target::Delete(node) => Touch::Deleted(node),
                Target::Move(node) => Touch::Moved(node),
                Target::Element {
                    node,
                    attr,
                    element,
                    ..
                } => Touch::Attr {
                    node,
                    attr: attr.to_owned(),
                    key: matches!(element, Element::Keyframe(_)),
                },
                Target::Other(node) => Touch::Other(node),
                Target::Bookkeeping(_) => return,
            };
            if seen.insert(touch.clone()) {
                touches.push(touch);
            }
        });
        at = end.max(at + 1);
        if rollback {
            continue;
        }
        let Some(what) = what_of(&touches, &|node| is_scope(doc, node)) else {
            continue;
        };
        let message = (change.message.as_deref())
            .and_then(|m| serde_json::from_str::<serde_json::Value>(m).ok())
            .unwrap_or_default();
        let label = (message.get("label")).and_then(|l| l.as_str().map(str::to_owned));
        out.push(Commit {
            sublayer: id.clone(),
            id: ID::new(peer, start),
            end,
            lamport: change.lamport,
            at: change.timestamp,
            author,
            agent: crate::ops::agent_of(&message).map(str::to_owned),
            label,
            what,
        });
    }
}

/// Whether `node` only holds others (a layer's `effects`, the project's `comps`): made with the
/// first of them, it is nothing somebody added.
fn is_scope(doc: &LoroDoc, node: TreeID) -> bool {
    let tree = doc.get_tree(TREE);
    let Ok(meta) = tree.get_meta(node) else {
        return false;
    };
    let text = |meta: &LoroMap, key: &str| match meta.get(key) {
        Some(ValueOrContainer::Value(LoroValue::String(s))) => Some(s.to_string()),
        _ => None,
    };
    let name = text(&meta, "name").unwrap_or_default();
    match text(&meta, "type").as_deref() {
        // (The project's settings: written down with the first that is changed.)
        None | Some("Project") => true,
        // Folders people make are in the project, or in one another; those of a layer, a comp or
        // a group hold its effects, masks, markers.
        Some("Folder") => match tree.parent(node) {
            Some(TreeParentId::Node(parent)) => {
                let above = tree.get_meta(parent).ok();
                match above.as_ref().and_then(|m| text(m, "type")).as_deref() {
                    Some("Folder") => {
                        name == "solids"
                            && above.and_then(|m| text(&m, "name")).as_deref() == Some("assets")
                    }
                    Some(_) => true,
                    // (Only the way to another's prim: it does not say what it is.)
                    None => matches!(
                        name.as_str(),
                        "effects" | "masks" | "markers" | "contents" | "animators" | "solids"
                    ),
                }
            }
            _ => matches!(name.as_str(), "comps" | "assets"),
        },
        Some(_) => false,
    }
}

/// What one commit's touches amount to; `None` for none.
fn what_of(touches: &[Touch], is_scope: &dyn Fn(TreeID) -> bool) -> Option<What> {
    // What was made, but not what is in it; what only holds it is not it either.
    let (mut top, mut scopes) = (Vec::new(), Vec::new());
    // Whether what is made in a node made here goes with something above it. (A node is made
    // before what is in it.)
    let mut goes_with: FxHashMap<TreeID, bool> = FxHashMap::default();
    for t in touches {
        let Touch::Created { node, parent } = t else {
            continue;
        };
        let within = parent.is_some_and(|p| goes_with.get(&p) == Some(&true));
        let scope = !within && is_scope(*node);
        goes_with.insert(*node, !scope);
        if scope {
            scopes.push(*node);
        } else if !within {
            top.push(*node);
        }
    }
    let sets = |t: &Touch| matches!(t, Touch::Attr { .. });
    // (An edit on another's prim makes the way to it in one's own sublayer: only an edit.)
    if top.is_empty() && !touches.iter().any(sets) {
        top.extend(scopes.first());
    }
    let made = |n: &TreeID| goes_with.contains_key(n);
    if let Some(&node) = top.first() {
        return Some(What::Created {
            node,
            more: top.len() - 1,
        });
    }
    let deleted: Vec<TreeID> = touches
        .iter()
        .filter_map(|t| match t {
            Touch::Deleted(n) => Some(*n),
            _ => None,
        })
        .collect();
    if let Some(&node) = deleted.first() {
        return Some(What::Deleted {
            node,
            more: deleted.len() - 1,
        });
    }
    let mut nodes: Vec<TreeID> = Vec::new();
    let mut attrs: Vec<(&str, bool)> = Vec::new();
    for t in touches {
        let node = match t {
            Touch::Attr { node, attr, key } => {
                if !attrs.iter().any(|(a, _)| a == attr) {
                    attrs.push((attr, *key));
                } else if !key {
                    attrs.iter_mut().find(|(a, _)| a == attr).expect("listed").1 = false;
                }
                *node
            }
            Touch::Other(n) if made(n) => continue,
            Touch::Moved(n) | Touch::Other(n) => *n,
            Touch::Created { .. } | Touch::Deleted(_) => continue,
        };
        if !nodes.contains(&node) {
            nodes.push(node);
        }
    }
    let &node = nodes.first()?;
    // Setting a property the first time also makes its map under the
    // prim: still only that property.
    let attr_nodes: Vec<TreeID> = touches
        .iter()
        .filter_map(|t| match t {
            Touch::Attr { node, .. } => Some(*node),
            _ => None,
        })
        .collect();
    let only_attrs = !attrs.is_empty()
        && touches.iter().all(|t| match t {
            Touch::Attr { .. } | Touch::Created { .. } => true,
            Touch::Other(n) => made(n) || attr_nodes.contains(n),
            _ => false,
        });
    Some(match (nodes.len(), only_attrs, attrs.as_slice()) {
        (1, true, [(attr, keyframes)]) => What::Changed {
            node,
            attr: (*attr).to_owned(),
            keyframes: *keyframes,
        },
        (1, true, _) => What::ChangedSeveral {
            node,
            attrs: attrs.iter().map(|(a, _)| (*a).to_owned()).collect(),
        },
        (1, false, _) if touches.iter().any(|t| matches!(t, Touch::Moved(_))) => {
            What::Moved { node }
        }
        (n, ..) => What::Edited { node, more: n - 1 },
    })
}

/// A prim of a sublayer as an entry names it: where it is now, else (it was
/// deleted) the name and type it was stored with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeInfo {
    /// Its path now; `None` once deleted.
    pub path: Option<PrimPath>,
    /// The name people gave it or see it by (a layer's or effect's `name` value).
    pub title: Option<String>,
    /// The name it is stored by, the last part of its path.
    pub name: String,
    /// Its prim type (`Comp`, `Layer`, `Effect`, …), if stored.
    pub kind: Option<String>,
    /// An effect's `match_name`: what its parameters are called depends on it.
    pub match_name: Option<String>,
}

/// [`NodeInfo`] of `node` in `stage`'s sublayer `sublayer`.
pub fn node_info(stage: &Stage, sublayer: &SublayerId, node: TreeID) -> Option<NodeInfo> {
    let layer = stage.sublayer(sublayer)?;
    let tree = layer.doc().get_tree(TREE);
    let path = layer.node_path(node).cloned();
    let meta = tree.get_meta(node).ok()?;
    let text = |v: Option<ValueOrContainer>| match v {
        Some(ValueOrContainer::Value(LoroValue::String(s))) => Some(s.to_string()),
        _ => None,
    };
    let attrs = match meta.get("attrs") {
        Some(ValueOrContainer::Container(bae_model::loro::Container::Map(attrs))) => Some(attrs),
        _ => None,
    };
    // A value is stored as its JSON: `{"type":"string","value":"Title"}`.
    let said = |attr: &str| match attrs.as_ref()?.get(attr)? {
        ValueOrContainer::Container(bae_model::loro::Container::Map(a)) => {
            match serde_json::from_str(&text(a.get("value"))?).ok()? {
                bae_model::Value::String(s) if !s.is_empty() => Some(s),
                _ => None,
            }
        }
        _ => None,
    };
    let name = text(meta.get("name")).or_else(|| path.as_ref().map(|p| p.name().to_owned()))?;
    Some(NodeInfo {
        path,
        title: said("name"),
        name,
        kind: text(meta.get("type")),
        match_name: said("match_name"),
    })
}

/// The layer `node` is or was in (itself for a layer), also when both are deleted; else `node`.
pub fn node_layer(stage: &Stage, sublayer: &SublayerId, node: TreeID) -> TreeID {
    let Some(layer) = stage.sublayer(sublayer) else {
        return node;
    };
    let tree = layer.doc().get_tree(TREE);
    let is_layer = |n: TreeID| {
        tree.get_meta(n).is_ok_and(|m| {
            matches!(m.get("type"), Some(ValueOrContainer::Value(LoroValue::String(s))) if s.as_str() == "Layer")
        })
    };
    let mut at = node;
    loop {
        if is_layer(at) {
            return at;
        }
        match tree.parent(at) {
            Some(TreeParentId::Node(parent)) => at = parent,
            _ => return node,
        }
    }
}

/// Whether `node` is in the tree of `stage`'s sublayer (not deleted).
pub fn is_live(stage: &Stage, sublayer: &SublayerId, node: TreeID) -> bool {
    stage.sublayer(sublayer).is_some_and(|l| {
        !matches!(
            l.doc().get_tree(TREE).parent(node),
            None | Some(TreeParentId::Deleted | TreeParentId::Unexist)
        )
    })
}

mod rollback;
pub use rollback::{
    GO_BACK_LABEL, UNDO_ONE_LABEL, can_undo_one, go_back, is_going_back, overwritten,
    rollback_version, undo_one,
};

#[cfg(test)]
mod tests;
