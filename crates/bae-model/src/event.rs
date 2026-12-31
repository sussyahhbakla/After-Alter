//! Change notifications (ARCHITECTURE §4.5). Render caches invalidate from these.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ids::{AuthorId, SublayerId};
use crate::path::PrimPath;
use crate::time::TimeRange;

/// What changed. Paths are composed-stage paths. A change in a weak sublayer may be
/// hidden by a stronger opinion; events are conservative and still report it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    PrimCreated {
        path: PrimPath,
    },
    /// The prim and all its descendants are gone (from that sublayer).
    PrimRemoved {
        path: PrimPath,
    },
    /// The prim (and its subtree) moved or was renamed, or was reordered (`from == to`).
    PrimMoved {
        from: PrimPath,
        to: PrimPath,
    },
    /// Type, specifier or references changed.
    PrimChanged {
        path: PrimPath,
    },
    /// An attribute's opinion changed; values in `range` may differ.
    AttrChanged {
        path: PrimPath,
        attr: String,
        range: TimeRange,
    },
    /// Anything under `path` may have changed (layer stack edits, bulk imports).
    Resynced {
        path: PrimPath,
    },
}

impl Change {
    /// The primary path affected (for moves, the destination).
    pub fn path(&self) -> &PrimPath {
        match self {
            Change::PrimCreated { path }
            | Change::PrimRemoved { path }
            | Change::PrimChanged { path }
            | Change::AttrChanged { path, .. }
            | Change::Resynced { path } => path,
            Change::PrimMoved { to, .. } => to,
        }
    }
}

/// Why an event happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EventOrigin {
    /// A local transaction (command, script, importer).
    Local,
    Undo,
    Redo,
    /// Updates imported from a collaborator (`bae-sync`).
    Remote,
    /// Layer stack or edit target changes.
    Stack,
    /// A dialog's preview, shown or taken back ([`crate::Stage::preview`]):
    /// nothing in the project's documents changed.
    Preview,
}

/// What the author of a step should be told about it (not a change itself;
/// the changes are in [`StageEvent::changes`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EditNote {
    /// A user edited an attribute an agent's proposal decided: the user took
    /// it over. The proposal's opinion moved into the user's edit target (the
    /// edit applied on it) and is no longer part of the proposal.
    TakenOver {
        path: PrimPath,
        attr: String,
        /// The proposal sublayer (`agent/<name>`).
        proposal: SublayerId,
    },
    /// A user edited an attribute that a stronger sublayer, not an agent's
    /// proposal, decides: the edit is stored but hidden by `by`.
    Hidden {
        path: PrimPath,
        attr: String,
        by: SublayerId,
    },
    /// The step was given a number that cannot be, and the nearest one that
    /// can was written ([`crate::limits`]).
    Adjusted {
        path: PrimPath,
        /// The attribute or the parameter.
        what: String,
        given: f64,
        used: f64,
        /// The least and the most it can be, where there is a limit.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        least: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        most: Option<f64>,
    },
    /// Accepting a proposal kept someone's value of an attribute they changed
    /// after the agent proposed it; the proposed value is set aside in the
    /// proposal (`proposal.use_proposed`).
    Kept {
        path: PrimPath,
        attr: String,
        proposal: SublayerId,
    },
    /// Rejecting a proposal left comps, layers and footage the agent had made,
    /// which are the person's now.
    Stayed {
        proposal: SublayerId,
        /// The person has made or changed something in these.
        holds: Vec<PrimPath>,
        /// They only use these (as a source, a parent, a matte).
        used: Vec<PrimPath>,
    },
    /// The static value of an attribute was set (`attr.set`), which has
    /// keyframes: what is shown is still theirs.
    Animated {
        path: PrimPath,
        attr: String,
        keyframes: usize,
    },
}

/// Emitted after every committed transaction, undo, redo, remote import or layer
/// stack change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StageEvent {
    pub origin: EventOrigin,
    /// `None` for remote imports (authors are in the CRDT history instead).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<AuthorId>,
    /// Sublayers that were written.
    pub sublayers: Vec<SublayerId>,
    pub changes: Vec<Change>,
    /// What the step's author should be told (local transactions only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<EditNote>,
}

impl StageEvent {
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// Whether anything at or below `path` may have changed.
    pub fn touches(&self, path: &PrimPath) -> bool {
        self.changes.iter().any(|c| match c {
            Change::PrimMoved { from, to } => {
                path.is_prefix_of(from)
                    || path.is_prefix_of(to)
                    || from.is_prefix_of(path)
                    || to.is_prefix_of(path)
            }
            Change::PrimRemoved { path: p } | Change::Resynced { path: p } => {
                path.is_prefix_of(p) || p.is_prefix_of(path)
            }
            other => path.is_prefix_of(other.path()),
        })
    }
}

impl EditNote {
    /// What an agent is told in the answer to its call, in words: that something
    /// did not come out as it may think.
    pub fn told(&self) -> Option<String> {
        let list = |paths: &[PrimPath]| {
            let paths: Vec<&str> = paths.iter().map(PrimPath::as_str).collect();
            paths.join(", ")
        };
        match self {
            EditNote::Animated {
                path,
                attr,
                keyframes,
            } => Some(format!(
                "{attr} of {path} has {keyframes} keyframe(s): what is shown did not change. To \
                 change it at a time, use key.set; to have it still, remove its keyframes first \
                 (attr.set_animated with animated false)"
            )),
            EditNote::Stayed { holds, used, .. } => {
                let one = |why: &str, paths: &[PrimPath]| {
                    (!paths.is_empty()).then(|| format!("{why}: {}", list(paths)))
                };
                let holds = one("Kept, somebody made or changed something in them", holds);
                let used = one("Kept, something of theirs uses them", used);
                let said: Vec<String> = holds.into_iter().chain(used).collect();
                (!said.is_empty()).then(|| said.join(". "))
            }
            _ => None,
        }
    }
}
