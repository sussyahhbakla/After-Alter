//! A rename, and an edit of an expression that names the same thing, made by two people at once.
//!
//! A rename rewrites the expressions that name the thing ([`RenameFollower`]), those this program
//! knows. If somebody else is writing one at that moment, there are two edits of one expression and
//! only one stays: either it names what is not there any more, or what the other one wrote is gone,
//! for a rename they hardly noticed. So whoever wrote it puts it right as soon as the rename comes:
//! their expression, with the new name. If they are gone by then somebody else does, a while later
//! ([`Stage::join_left_twins`]).
//!
//! The same with undo: a rename taken back leaves what others wrote into the expressions since, and
//! an expression put back as it was names what it names as that is called by now.
//!
//! What this program wrote is remembered since the project was opened, while others may write too
//! ([`Stage::others_may_write`]).

use std::collections::VecDeque;

use loro::{ContainerID, ID, IdSpan, JsonMapOp, JsonOpContent, LoroValue, TreeID, VersionVector};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::ColdSort as _;
use crate::attr::Expression;
use crate::commands::rename_follower;
use crate::event::{Change, EventOrigin, StageEvent};
use crate::ids::{AuthorId, SublayerId};
use crate::op::Op;
use crate::path::PrimPath;
use crate::stage::Stage;
use crate::sublayer::{Revert, Sublayer};
use crate::value::Value;

/// `name` as a string literal of an expression, in either quotes.
pub fn name_literals(name: &str) -> [String; 2] {
    ['"', '\''].map(|quote| {
        let mut s = String::with_capacity(name.len() + 2);
        s.push(quote);
        for c in name.chars() {
            match c {
                '\\' => s.push_str("\\\\"),
                '\n' => s.push_str("\\n"),
                '\r' => s.push_str("\\r"),
                c if c == quote => {
                    s.push('\\');
                    s.push(c);
                }
                c => s.push(c),
            }
        }
        s.push(quote);
        s
    })
}

/// `source` with every string literal that is exactly `old` made `new`, in its quotes.
pub fn rename_literals(source: &str, old: &str, new: &str) -> String {
    let mut out = source.to_owned();
    for (old, new) in name_literals(old).iter().zip(name_literals(new)) {
        if out.contains(old) {
            out = out.replace(old, &new);
        }
    }
    out
}

/// Old names and new ones, in the order things were renamed.
type Names = Vec<Name>;
type Name = (String, String);

fn with_names(expression: &Option<Expression>, names: &[Name]) -> Option<Expression> {
    let mut expression = expression.clone()?;
    for (old, new) in names {
        expression.source = rename_literals(&expression.source, old, new);
    }
    Some(expression)
}

/// The old ones as expressions write them.
fn old_literals(names: &[Name]) -> FxHashSet<String> {
    let old = names.iter().flat_map(|(old, _)| name_literals(old));
    old.collect()
}

/// Whether an expression that is on has one of `literals`.
fn says_any(expression: &Expression, literals: &FxHashSet<String>) -> bool {
    /// Quotes a name may have in it.
    const WITHIN: usize = 8;
    let source = &expression.source;
    let says = |quote: char| {
        let quotes: Vec<usize> = source.match_indices(quote).map(|(at, _)| at).collect();
        quotes.iter().enumerate().any(|(i, from)| {
            let mut ends = quotes[i + 1..].iter().take(WITHIN);
            ends.any(|to| literals.contains(&source[*from..=*to]))
        })
    };
    expression.enabled && !literals.is_empty() && (says('"') || says('\''))
}

/// The expression of an attribute, whatever the prim's path is by now.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Place {
    sublayer: SublayerId,
    node: TreeID,
    attr: String,
}

struct Renamed {
    sublayer: SublayerId,
    /// An op not before the rename, of whoever made it.
    at: ID,
    old: String,
    new: String,
}

/// What this program wrote into one expression.
struct Written {
    place: Place,
    /// Each time: up to which of our ops, and what was there before.
    steps: Vec<(i32, Option<Expression>)>,
    now: Option<Expression>,
}

/// An expression to be put right by whoever is still there.
struct Left {
    place: Place,
    /// As long as it says this.
    is: Option<Expression>,
    should: Option<Expression>,
    /// It is only wrong if it does not work.
    if_it_fails: bool,
    /// An op of the edit that is put right.
    of: ID,
}

/// See the module.
#[derive(Default)]
pub(crate) struct Crossed {
    renames: VecDeque<Renamed>,
    /// Renames that were forgotten ([`Self::KEEP`]).
    forgotten: usize,
    /// By the map that holds the attribute.
    written: FxHashMap<ContainerID, Written>,
    left: Vec<Left>,
}

/// The expressions a step rewrote because of its renames.
pub(crate) type Followed = Vec<(SublayerId, TreeID, String)>;

impl Crossed {
    const KEEP: usize = 4096;

    /// How many renames there were so far.
    pub(crate) fn renames(&self) -> usize {
        self.forgotten + self.renames.len()
    }

    /// Those since there were `seen`.
    fn names_since(&self, seen: usize) -> Names {
        let known = seen.saturating_sub(self.forgotten);
        let new = self.renames.iter().skip(known);
        new.map(|r| (r.old.clone(), r.new.clone())).collect()
    }

    fn renamed(&mut self, renamed: Renamed) {
        self.renames.push_back(renamed);
        if self.renames.len() > Self::KEEP {
            self.renames.pop_front();
            self.forgotten += 1;
        }
    }

    fn wrote(
        &mut self,
        at: ContainerID,
        place: Place,
        until: i32,
        before: Option<Expression>,
        now: Option<Expression>,
    ) {
        /// Of one expression.
        const STEPS: usize = 32;
        if self.written.len() >= Self::KEEP && !self.written.contains_key(&at) {
            self.written.clear();
        }
        let written = self.written.entry(at).or_insert_with(|| Written {
            place,
            steps: Vec::new(),
            now: None,
        });
        if written.steps.len() == STEPS {
            written.steps.remove(0);
        }
        written.steps.push((until, before));
        written.now = now;
    }
}

/// What the author of the first of the ops that came in `span` knew by then.
fn knew(layer: &Sublayer, span: IdSpan) -> VersionVector {
    let doc = layer.doc();
    let first = doc.get_change(ID::new(span.peer, span.counter.start));
    first
        .and_then(|c| doc.frontiers_to_vv(&c.deps))
        .unwrap_or_default()
}

/// The last thing that was written in `span` into the expressions of the attributes in `maps`.
fn expressions_in(
    layer: &Sublayer,
    span: IdSpan,
    maps: &FxHashMap<ContainerID, Written>,
    found: &mut FxHashMap<ContainerID, (ID, Option<Expression>)>,
) {
    /// Read as they are; more are halved as long as only one half says something.
    const FEW: i32 = 64;
    let (doc, start, end) = (layer.doc(), span.counter.start, span.counter.end);
    let long = usize::try_from(end - start).unwrap_or(0);
    let id = ID::new(span.peer, start);
    if long == 0
        || !doc
            .get_changed_containers_in(id, long)
            .iter()
            .any(|c| maps.contains_key(c))
    {
        return;
    }
    if end - start > FEW {
        let middle = start + (end - start) / 2;
        expressions_in(layer, IdSpan::new(span.peer, start, middle), maps, found);
        expressions_in(layer, IdSpan::new(span.peer, middle, end), maps, found);
        return;
    }
    for change in doc.export_json_in_id_span(span) {
        for op in &change.ops {
            let JsonOpContent::Map(said) = &op.content else {
                continue;
            };
            let (key, value) = match said {
                JsonMapOp::Insert { key, value } => (key, Some(value)),
                JsonMapOp::Delete { key } => (key, None),
            };
            let expression = match value {
                Some(LoroValue::String(s)) => serde_json::from_str(s).ok(),
                _ => None,
            };
            if key == Sublayer::EXPRESSION && maps.contains_key(&op.container) {
                let id = ID::new(change.id.peer, op.counter);
                found.insert(op.container.clone(), (id, expression));
            }
        }
    }
}

impl Stage {
    /// What a prim that is there says in `place`.
    fn expression_at(&self, place: &Place) -> Option<Option<&Expression>> {
        let layer = self.sublayers.get(&place.sublayer)?;
        let path = layer.node_path(place.node)?;
        Some(layer.expression(path, &place.attr))
    }

    /// The expression says something that is not there, or fails otherwise.
    fn fails(&self, place: &Place) -> bool {
        let layer = self.sublayers.get(&place.sublayer);
        let path = layer.and_then(|l| l.node_path(place.node));
        let (Some(path), Some(follower)) = (path, rename_follower()) else {
            return false;
        };
        follower.fails(self, path, &place.attr)
    }

    /// Notes what a step did that somebody else's may cross: `inverse` takes it back. Which
    /// expressions it rewrote because it renamed something.
    pub(crate) fn note_step(&mut self, inverse: &[(SublayerId, Revert)]) -> Followed {
        let shared = self.others_may_write();
        let mut made = FxHashSet::default();
        let mut names: Vec<(SublayerId, TreeID, String)> = Vec::new();
        let mut before: Vec<(Place, Option<Expression>)> = Vec::new();
        let mut seen = FxHashSet::default();
        for (sublayer, revert) in inverse {
            let Some(layer) = self.sublayers.get(sublayer) else {
                continue;
            };
            let Some(node) = layer.reverts(revert) else {
                continue;
            };
            let place = |attr: &str| Place {
                sublayer: sublayer.clone(),
                node,
                attr: attr.to_owned(),
            };
            let (attr, name, expression) = match &revert.op {
                Op::DeletePrim { .. } => {
                    made.insert(node);
                    continue;
                }
                Op::MovePrim { from, to, .. } if from.name() != to.name() => {
                    if layer.own_name(node).is_none() {
                        names.push((sublayer.clone(), node, to.name().to_owned()));
                    }
                    continue;
                }
                Op::SetValue { attr, value, .. } if attr == "name" => (attr, value.as_ref(), None),
                Op::SetExpression {
                    attr, expression, ..
                } => (attr, None, expression.as_ref()),
                Op::SetAttr { attr, spec, .. } => {
                    let spec = spec.as_ref();
                    let value = spec.and_then(|s| s.value.as_ref());
                    (attr, value, spec.and_then(|s| s.expression.as_ref()))
                }
                _ => continue,
            };
            if made.contains(&node) {
                continue;
            }
            if attr == "name" {
                let named = name.and_then(Value::as_str).filter(|n| !n.is_empty());
                let old = named.unwrap_or_else(|| revert.op.path().name());
                names.push((sublayer.clone(), node, old.to_owned()));
            } else {
                let is = layer
                    .node_path(node)
                    .and_then(|p| layer.expression(p, attr));
                if is != expression && seen.insert((node, attr.as_str())) {
                    before.push((place(attr), expression.cloned()));
                }
            }
        }
        // (Of one renamed twice in the step, the first is what it was.)
        let mut renamed = Names::new();
        let mut ends = FxHashMap::<&SublayerId, ID>::default();
        let mut once = FxHashSet::default();
        for (sublayer, node, old) in &names {
            let layer = &self.sublayers[sublayer];
            let new = layer.shown_name(*node).unwrap_or_default();
            if once.insert(*node) && old != new && !new.is_empty() {
                let at = *ends.entry(sublayer).or_insert_with(|| layer.last_own_op());
                renamed.push((old.clone(), new.to_owned()));
                self.crossed.renamed(Renamed {
                    sublayer: sublayer.clone(),
                    at,
                    old: old.clone(),
                    new: new.to_owned(),
                });
            }
        }
        let mut followed = Followed::new();
        for (place, was) in before {
            let now = self.expression_at(&place).flatten().cloned();
            if !renamed.is_empty() && with_names(&was, &renamed) == now {
                let Place {
                    sublayer,
                    node,
                    attr,
                } = place.clone();
                followed.push((sublayer, node, attr));
            }
            let layer = &self.sublayers[&place.sublayer];
            if shared && let Some(map) = layer.attr_map(place.node, &place.attr) {
                let end = layer.last_own_op().counter + 1;
                self.crossed.wrote(map, place, end, was, now);
            }
        }
        followed
    }

    /// What is to be taken back with a step, if one of its expressions was only rewritten because
    /// of the step's rename and somebody wrote into it since: theirs, with the old name again.
    pub(crate) fn theirs_with_old_names(
        &self,
        sublayer: &SublayerId,
        revert: &Revert,
        followed: &[(SublayerId, TreeID, String)],
        names: &[Name],
    ) -> Option<Op> {
        let Op::SetExpression {
            attr, expression, ..
        } = &revert.op
        else {
            return None;
        };
        let layer = self.sublayers.get(sublayer)?;
        let node = layer.reverts(revert)?;
        let was_followed =
            |(s, n, a): &(SublayerId, TreeID, String)| s == sublayer && *n == node && a == attr;
        if !followed.iter().any(was_followed) {
            return None;
        }
        let path = layer.node_path(node)?;
        let is = layer.expression(path, attr).cloned();
        let forth: Names = names.iter().map(|(n, o)| (o.clone(), n.clone())).collect();
        if is == *expression || is == with_names(expression, &forth) {
            return None;
        }
        Some(Op::SetExpression {
            path: path.clone(),
            attr: attr.clone(),
            expression: with_names(&is, names),
        })
    }

    /// The names a step gives back: what those things are called now, and what they were.
    pub(crate) fn names_given_back(&self, edits: &[(SublayerId, Revert)]) -> Names {
        // (Of one renamed twice in the step, the last is what it was at first.)
        let mut names: Vec<(TreeID, String, String)> = Vec::new();
        for (sublayer, revert) in edits {
            let named = |value: Option<&Value>| {
                let name = value.and_then(Value::as_str);
                name.filter(|n| !n.is_empty()).map(str::to_owned)
            };
            let old = match &revert.op {
                Op::SetValue { attr, value, .. } if attr == "name" => named(value.as_ref()),
                // (A rollback writes attributes whole.)
                Op::SetAttr { attr, spec, .. } if attr == "name" => {
                    named(spec.as_ref().and_then(|s| s.value.as_ref()))
                }
                Op::MovePrim { from, to, .. } if from.name() != to.name() => {
                    Some(to.name().to_owned())
                }
                _ => continue,
            };
            let layer = self.sublayers.get(sublayer);
            let now = layer.and_then(|l| {
                let node = l.reverts(revert)?;
                Some((node, l.shown_name(node)?))
            });
            if let Some((node, now)) = now {
                let old = old.unwrap_or_else(|| revert.op.path().name().to_owned());
                names.retain(|(n, ..)| *n != node);
                names.push((node, now.to_owned(), old));
            }
        }
        let names = names.into_iter().map(|(_, now, old)| (now, old));
        names.filter(|(now, old)| now != old).collect()
    }

    /// What else is to be written after a step was taken back: `names` are those it gave back,
    /// `seen` how many renames there had been when it was made.
    pub(crate) fn after_taking_back(
        &self,
        edits: &[(SublayerId, Revert)],
        names: &[Name],
        seen: usize,
    ) -> Vec<(SublayerId, Op)> {
        let mut out = Vec::new();
        let mut put_right = |place: &Place, names: &[Name], literals: &FxHashSet<String>| {
            let Some(Some(is)) = self.expression_at(place) else {
                return;
            };
            if !says_any(is, literals) || self.is_locked_at(place) || !self.fails(place) {
                return;
            }
            let should = with_names(&Some(is.clone()), names);
            let path = self.sublayers[&place.sublayer].node_path(place.node);
            if let Some(path) = path.filter(|_| should.as_ref() != Some(is)) {
                let op = Op::SetExpression {
                    path: path.clone(),
                    attr: place.attr.clone(),
                    expression: should,
                };
                out.push((place.sublayer.clone(), op));
            }
        };
        // Expressions that came back, about something that has another name since.
        let gives_back = |(_, revert): &(SublayerId, Revert)| matches!(&revert.op, Op::SetExpression { expression, .. } if expression.is_some());
        let since = match edits.iter().any(gives_back) {
            true => self.crossed.names_since(seen),
            false => Names::new(),
        };
        if !since.is_empty() {
            let literals = old_literals(&since);
            for (sublayer, revert) in edits {
                if let Op::SetExpression {
                    attr,
                    expression: Some(_),
                    ..
                } = &revert.op
                    && let Some(node) = self.sublayers.get(sublayer).and_then(|l| l.reverts(revert))
                {
                    let place = Place {
                        sublayer: sublayer.clone(),
                        node,
                        attr: attr.clone(),
                    };
                    put_right(&place, &since, &literals);
                }
            }
        }
        // Expressions others wrote since, with the name that is gone again.
        if !names.is_empty() && (self.others_may_write() || self.has_several_authors()) {
            let literals = old_literals(names);
            for id in self.layer_stack() {
                for place in self.places_that_say(id, &literals) {
                    put_right(&place, names, &literals);
                }
            }
        }
        out
    }

    fn is_locked_at(&self, place: &Place) -> bool {
        let layer = self.sublayers.get(&place.sublayer);
        let path = layer.and_then(|l| l.node_path(place.node));
        path.and_then(|p| self.layer_of(p))
            .is_some_and(|l| self.is_layer_locked(&l))
    }

    /// The expressions of a sublayer that have one of `literals`, by their paths.
    fn places_that_say(&self, sublayer: &SublayerId, literals: &FxHashSet<String>) -> Vec<Place> {
        let Some(layer) = self.sublayers.get(sublayer) else {
            return Vec::new();
        };
        let mut found: Vec<(PrimPath, Place)> = Vec::new();
        for (path, node, attr, expression) in layer.expressions() {
            if says_any(expression, literals) {
                let place = Place {
                    sublayer: sublayer.clone(),
                    node,
                    attr: attr.to_owned(),
                };
                found.push((path.clone(), place));
            }
        }
        found.cold_sort_by(|a, b| (&a.0, &a.1.attr).cmp(&(&b.0, &b.1.attr)));
        found.into_iter().map(|(_, place)| place).collect()
    }

    /// What this program needs to know of a sublayer before somebody's edits come into it.
    pub(crate) fn before_import(&self, sublayer: &SublayerId) -> Option<VersionVector> {
        let layer = self.sublayers.get(sublayer)?;
        // (While a project is opened there is nothing of ours.)
        (self.others_may_write() && !layer.is_empty()).then(|| layer.version())
    }

    /// Puts expressions right that somebody's rename crossed, after an import into `sublayer`:
    /// `event` is what it changed, `before` the version it had.
    pub(crate) fn mend_crossed(&mut self, before: &VersionVector, event: &mut StageEvent) {
        let Some(sublayer) = event.sublayers.first().cloned() else {
            return;
        };
        let layer = self.sublayers.get_mut(&sublayer).expect("imported into");
        let came = layer.take_renamed();
        let me = layer.doc().peer_id();
        let nothing_known = self.crossed.written.is_empty() && self.crossed.renames.is_empty();
        if nothing_known && came.is_empty() {
            return;
        }
        let layer = &self.sublayers[&sublayer];
        let after = layer.version();
        let spans: Vec<IdSpan> = after.sub_iter(before).collect();
        let span_of = |peer: u64| spans.iter().find(|s| s.peer == peer).copied();
        // The renames that came, and what whoever made them knew of our edits.
        let mut names = Names::new();
        let mut known: Option<VersionVector> = None;
        let mut renames = Vec::new();
        for (node, old) in came {
            let (Some(new), Some(by)) = (layer.shown_name(node), layer.who_named(node)) else {
                continue;
            };
            let Some(span) = span_of(by) else {
                continue;
            };
            let knew = knew(layer, span);
            known = Some(known.map_or(knew.clone(), |all| all.intersection(&knew)));
            names.push((old.clone(), new.to_owned()));
            renames.push(Renamed {
                sublayer: sublayer.clone(),
                at: ID::new(by, span.counter.end - 1),
                old,
                new: new.to_owned(),
            });
        }
        let mut mend: Vec<(Place, Option<Expression>, ID)> = Vec::new();
        let mut left: Vec<Left> = Vec::new();

        // What we wrote is gone, for an expression that was only rewritten because of the rename.
        let mut gone = Vec::new();
        for (map, w) in &self.crossed.written {
            if w.place.sublayer != sublayer {
                continue;
            }
            let Some(is) = self.expression_at(&w.place) else {
                gone.push(map.clone());
                continue;
            };
            if is == w.now.as_ref() {
                continue;
            }
            gone.push(map.clone());
            let only_renamed = |(_, was): &(i32, Option<Expression>)| {
                was.as_ref() != is && with_names(was, &names).as_ref() == is
            };
            if w.steps.iter().any(only_renamed) {
                let should = with_names(&w.now, &names);
                if should.as_ref() != is {
                    let of = ID::new(me, w.steps.last().map_or(0, |(end, _)| end - 1));
                    mend.push((w.place.clone(), should, of));
                }
            }
        }

        // What somebody wrote is gone, for one we rewrote only because of our rename.
        let mut found = FxHashMap::default();
        for span in spans.iter().filter(|_| !self.crossed.renames.is_empty()) {
            let mut wrote = FxHashMap::default();
            expressions_in(layer, *span, &self.crossed.written, &mut wrote);
            if wrote.is_empty() {
                continue;
            }
            let knew = knew(layer, *span);
            let ours = self.crossed.renames.iter();
            let ours = ours.filter(|r| r.sublayer == sublayer && r.at.peer == me);
            let ours = ours.filter(|r| !knew.includes_id(r.at));
            let ours: Names = ours.map(|r| (r.old.clone(), r.new.clone())).collect();
            for (map, (id, theirs)) in wrote {
                let w = &self.crossed.written[&map];
                let is = self.expression_at(&w.place).flatten().cloned();
                let only_renamed = |(_, was): &(i32, Option<Expression>)| {
                    *was != w.now && with_names(was, &ours) == w.now
                };
                if is == w.now && theirs != is && w.steps.iter().any(only_renamed) {
                    let should = with_names(&theirs, &ours);
                    if should != is {
                        found.insert(w.place.clone(), (is, should, id));
                    }
                }
            }
        }
        left.extend(found.into_iter().map(|(place, (is, should, of))| Left {
            place,
            is,
            should,
            if_it_fails: false,
            of,
        }));

        // Expressions that name what somebody just renamed, not knowing of them.
        if let Some(known) = &known {
            for place in self.places_that_say(&sublayer, &old_literals(&names)) {
                if mend.iter().any(|(p, ..)| *p == place) || self.is_locked_at(&place) {
                    continue;
                }
                let Some(map) = layer.attr_map(place.node, &place.attr) else {
                    continue;
                };
                let last = match self.crossed.written.get(&map) {
                    Some(w) => w.steps.last().map(|(end, _)| ID::new(me, end - 1)),
                    None if place.node.peer == me => Some(place.node.id()),
                    None => None,
                };
                let by = layer.who_wrote(&map);
                // (Those who renamed it knew what they wrote themselves.)
                let theirs = |by: u64| renames.iter().any(|r| r.at.peer == by);
                let unknown = match (last, by) {
                    (Some(id), _) => !known.includes_id(id),
                    (None, Some(by)) if theirs(by) => false,
                    (None, Some(by)) => after
                        .get(&by)
                        .is_some_and(|end| !known.includes_id(ID::new(by, end - 1))),
                    (None, None) => false,
                };
                if !unknown || !self.fails(&place) {
                    continue;
                }
                let is = self.expression_at(&place).flatten().cloned();
                let should = with_names(&is, &names);
                match (last, by) {
                    (Some(of), _) => mend.push((place, should, of)),
                    (None, Some(by)) => left.push(Left {
                        place,
                        is,
                        should,
                        if_it_fails: true,
                        of: ID::new(by, after.get(&by).map_or(0, |end| end - 1)),
                    }),
                    (None, None) => {}
                }
            }
        }

        // Expressions that came, naming what was renamed and not knowing of that.
        let mut unknown = FxHashMap::<u64, (Names, FxHashSet<String>)>::default();
        for place in self.expressions_that_came(&sublayer, event) {
            let map = layer.attr_map(place.node, &place.attr);
            let by = map.and_then(|map| layer.who_wrote(&map));
            let Some(span) = by.filter(|by| *by != me).and_then(span_of) else {
                continue;
            };
            let (names, literals) = unknown.entry(span.peer).or_insert_with(|| {
                let knew = knew(layer, span);
                let renames = self.crossed.renames.iter();
                let renames = renames.filter(|r| r.sublayer == sublayer);
                let renames = renames.filter(|r| r.at.peer != span.peer && !knew.includes_id(r.at));
                let names: Names = renames.map(|r| (r.old.clone(), r.new.clone())).collect();
                let literals = old_literals(&names);
                (names, literals)
            });
            let Some(Some(is)) = self.expression_at(&place) else {
                continue;
            };
            if says_any(is, literals)
                && !left.iter().any(|l| l.place == place)
                && self.fails(&place)
            {
                let is = Some(is.clone());
                left.push(Left {
                    should: with_names(&is, names),
                    place,
                    is,
                    if_it_fails: true,
                    of: ID::new(span.peer, span.counter.end - 1),
                });
            }
        }

        for renamed in renames {
            self.crossed.renamed(renamed);
        }
        for map in gone {
            self.crossed.written.remove(&map);
        }
        let still: Vec<Left> = std::mem::take(&mut self.crossed.left);
        let still = still.into_iter().filter(|l| self.is_left(l));
        let still = still.filter(|l| !left.iter().any(|n| n.place == l.place));
        let mut all: Vec<Left> = still.collect();
        all.extend(left);
        self.crossed.left = all;
        let mut sublayers = Vec::new();
        let changes = self.write_expressions(mend, &mut sublayers);
        if !changes.is_empty() {
            let mended = self.publish(StageEvent {
                origin: EventOrigin::Remote,
                author: None,
                sublayers,
                changes,
                notes: Vec::new(),
            });
            event.changes.extend(mended.changes);
        }
    }

    /// Those an import changed or brought.
    fn expressions_that_came(&self, sublayer: &SublayerId, event: &StageEvent) -> Vec<Place> {
        let layer = &self.sublayers[sublayer];
        let mut places = Vec::new();
        if self.crossed.renames.is_empty() {
            return places;
        }
        let place = |node: TreeID, attr: &str| Place {
            sublayer: sublayer.clone(),
            node,
            attr: attr.to_owned(),
        };
        for change in &event.changes {
            match change {
                Change::AttrChanged { path, attr, .. } => {
                    if layer.expression(path, attr).is_some()
                        && let Some(node) = layer.node_id(path)
                    {
                        places.push(place(node, attr));
                    }
                }
                Change::PrimCreated { path } => {
                    for (node, attr) in layer.expressions_below(path) {
                        places.push(place(node, &attr));
                    }
                }
                _ => {}
            }
        }
        places
    }

    fn is_left(&self, left: &Left) -> bool {
        self.expression_at(&left.place)
            .is_some_and(|is| is == left.is.as_ref())
    }

    /// Expressions somebody should have put right by now ([`Stage::join_left_twins`]).
    pub(crate) fn has_crossed(&self) -> bool {
        self.crossed.left.iter().any(|l| self.is_left(l))
    }

    /// Puts them right: what that changed, in which sublayers.
    pub(crate) fn mend_left(&mut self, sublayers: &mut Vec<SublayerId>) -> Vec<Change> {
        let left = std::mem::take(&mut self.crossed.left);
        let left = left.into_iter().filter(|l| self.is_left(l));
        let left = left.filter(|l| !l.if_it_fails || self.fails(&l.place));
        let left = left.map(|l| (l.place, l.should, l.of)).collect();
        self.write_expressions(left, sublayers)
    }

    /// Writes expressions as part of the edits they belong to.
    fn write_expressions(
        &mut self,
        edits: Vec<(Place, Option<Expression>, ID)>,
        sublayers: &mut Vec<SublayerId>,
    ) -> Vec<Change> {
        let mut all = Vec::new();
        for (place, expression, of) in edits {
            let was = self.expression_at(&place).flatten().cloned();
            let Some(layer) = self.sublayers.get_mut(&place.sublayer) else {
                continue;
            };
            let Some(path) = layer.node_path(place.node).cloned() else {
                continue;
            };
            let applied = layer.apply(&Op::SetExpression {
                path,
                attr: place.attr.clone(),
                expression: expression.clone(),
            });
            match applied {
                Ok(applied) => all.extend(applied.changes),
                Err(error) => {
                    tracing::warn!("an expression two people changed at once: {error}");
                    continue;
                }
            }
            let message = layer.doc().get_change(of).and_then(|c| c.message);
            let message = message.map(|m| m.to_string()).unwrap_or_else(|| {
                let author = AuthorId::system();
                serde_json::json!({ "author": author, "label": "Rename" }).to_string()
            });
            layer.commit(&message);
            let end = layer.last_own_op().counter + 1;
            if let Some(map) = layer.attr_map(place.node, &place.attr) {
                let at = place.clone();
                self.crossed.wrote(map, at, end, was, expression);
            }
            if !sublayers.contains(&place.sublayer) {
                sublayers.push(place.sublayer);
            }
        }
        all
    }
}
