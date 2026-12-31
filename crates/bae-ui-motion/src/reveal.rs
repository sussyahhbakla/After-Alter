//! What the Timeline lists under a layer when a key asks for it (P, S, E, M, U …),
//! and what each of these keys does to the list, as measured in AE 26.2
//! (docs/reference/ae/interaction/reveal-keys.md): a key says what it asks for,
//! and that is compared with what is listed.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use bae_model::{PrimPath, Stage, Time, Value, schema};
use bae_motion::{KeyRef, query};
use bae_ui::PanelContext;
use serde_json::json;

use crate::common;
use crate::props::{self, Node};
use crate::session::{Pending, Pressed, Reveal, Session, SharedSession, hidden_prop_key};

/// What a list has: a property of a prim, an effect as a whole (no attribute:
/// its row, with what is in it under its arrow), a layer's waveform or, after what
/// is in it, the row of the options AA asks for (`#` and the group's name).
pub(crate) type Item = (PrimPath, String);

const WAVEFORM: &str = "audio:waveform";
/// The second press of a key counts as one with the first (UU, MM …).
const TWICE: Duration = Duration::from_millis(450);

/// Says of the properties and groups of a layer whether a reveal lists them.
struct Lister<'a> {
    stage: &'a Stage,
    layer: &'a PrimPath,
    reveal: &'a Reveal,
    /// Listed as well ([`Session::besides`]).
    besides: &'a [Item],
    kind: String,
    three_d: bool,
    masks: String,
    effects: String,
}

impl<'a> Lister<'a> {
    fn new(stage: &'a Stage, layer: &'a PrimPath, reveal: &'a Reveal, besides: &'a [Item]) -> Self {
        let kind = query::layer_kind(stage, layer).unwrap_or_default();
        Self {
            stage,
            layer,
            reveal,
            besides,
            three_d: matches!(kind.as_str(), "camera" | "light") || common::is_3d(stage, layer),
            kind,
            masks: format!("{layer}/masks/"),
            effects: format!("{layer}/effects/"),
        }
    }

    fn asks(&self, what: &str) -> bool {
        matches!(self.reveal, Reveal::Attrs(list) if list.iter().any(|a| a == what))
    }

    fn holds(&self, path: &PrimPath, attr: &str) -> bool {
        match self.reveal {
            Reveal::Props(list) | Reveal::Grouped(list) => {
                list.iter().any(|(p, a)| p == path && a == attr)
            }
            _ => false,
        }
    }

    fn property(&self, path: &PrimPath, attr: &str) -> bool {
        if self.besides.iter().any(|(p, a)| p == path && a == attr) {
            return true;
        }
        let spec = || query::attr_spec(self.stage, path, attr);
        match self.reveal {
            Reveal::Keyframed => spec().is_some_and(|s| s.is_animated()),
            Reveal::Animated => spec().is_some_and(|s| s.is_animated() || s.expression.is_some()),
            Reveal::Modified => is_modified(self.stage, self.layer, path, attr),
            Reveal::Props(_) | Reveal::Grouped(_) => self.holds(path, attr),
            Reveal::Attrs(list) => list.iter().any(|ask| self.asked(ask, path, attr)),
        }
    }

    /// Whether the key for `ask` is one for this property.
    fn asked(&self, ask: &str, path: &PrimPath, attr: &str) -> bool {
        if path != self.layer {
            let of_mask = match ask {
                "mask_path" => attr == "path",
                "mask_feather" => attr == "feather",
                "mask_opacity" => attr == "opacity",
                "masks" => true,
                _ => false,
            };
            return of_mask && path.as_str().starts_with(&self.masks);
        }
        // A camera and a light have a Point of Interest where other layers keep
        // the anchor point; a light has no Opacity but an Intensity.
        let aims = matches!(self.kind.as_str(), "camera" | "light");
        ask == attr
            || match ask {
                "transform:position" => bae_motion::dimensions::COMPONENTS.contains(&attr),
                "transform:rotation" if self.three_d => matches!(
                    attr,
                    "transform:orientation" | "transform:rotation_x" | "transform:rotation_y"
                ),
                "transform:anchor_point" if aims => attr == "transform:point_of_interest",
                "transform:opacity" if self.kind == "light" => attr == "light:intensity",
                // AA: the options of a camera, a light or a 3D layer.
                "options" => (["camera:", "light:", "material:"].iter())
                    .any(|options| attr.starts_with(options)),
                _ => false,
            }
    }

    /// The effect whose row the group is.
    fn effect_of(&self, id: &str) -> Option<PrimPath> {
        let (_, path) = id.split_once('#')?;
        (path.starts_with(&self.effects) && !path.contains('#'))
            .then(|| PrimPath::new(path).ok())
            .flatten()
            .filter(|path| bae_motion::effect::layer_of_effect(path).is_some())
    }

    /// E, and FF: the effects whose plug-in is missing.
    fn whole(&self, effect: &PrimPath) -> bool {
        self.asks("effects")
            || self.holds(effect, "")
            || self.asks("missing_effects") && crate::effects::is_missing(self.stage, effect)
    }

    /// Whether the waveform is listed, and if so drawn whatever is twirled: L has
    /// its row below Audio Levels, LL has it open.
    fn waveform(&self) -> Option<bool> {
        if self.asks(WAVEFORM) {
            Some(true)
        } else {
            (self.asks("audio:levels") || self.holds(self.layer, WAVEFORM)).then_some(false)
        }
    }

    /// Whether the group is one AA asks for: a layer's material options …
    fn options(&self, id: &str) -> bool {
        id.strip_prefix(self.layer.as_str()).is_some_and(|group| {
            group.starts_with('#')
                && group.ends_with("_options")
                && !group.contains('/')
                && (self.asks("options") || self.holds(self.layer, group))
        })
    }

    /// The groups that keep their row (AE 26.2): each mask and effect, a text
    /// selector, the transform of a shape group, a light's options, those AA
    /// asks for. Masks, Effects, Transform, a shape or an animator have none:
    /// what they hold is listed under the layer itself. UU and SS name all.
    fn named(&self, id: &str) -> bool {
        if matches!(self.reveal, Reveal::Modified | Reveal::Grouped(_)) {
            return true;
        }
        let Some((owner, rest)) = id.split_once('#') else {
            // A motion tracker and its points.
            return true;
        };
        if owner != self.layer.as_str() {
            return rest != "animator";
        }
        rest == "light_options"
            || self.options(id)
            || rest.starts_with(&self.masks)
            || rest.starts_with(&self.effects)
            || rest.starts_with('/') && rest.ends_with("#transform")
    }

    fn any(&self, nodes: &[Node]) -> bool {
        nodes.iter().any(|n| match n {
            Node::Group { children, .. } => self.any(children),
            Node::Prop { path, attr, .. } => self.property(path, attr),
        })
    }

    fn items(&self, nodes: &[Node], out: &mut Vec<Item>) {
        for node in nodes {
            match node {
                Node::Group { id, children, .. } => {
                    if props::is_waveform(id) && self.waveform().is_some() {
                        out.push((self.layer.clone(), WAVEFORM.to_owned()));
                    }
                    if let Some(effect) = self.effect_of(id).filter(|e| self.whole(e)) {
                        out.push((effect, String::new()));
                    }
                    self.items(children, out);
                    if self.options(id) {
                        out.push((
                            self.layer.clone(),
                            id[self.layer.as_str().len()..].to_owned(),
                        ));
                    }
                }
                Node::Prop { path, attr, .. } if self.property(path, attr) => {
                    out.push((path.clone(), attr.clone()));
                }
                Node::Prop { .. } => {}
            }
        }
    }

    /// `nodes` as they are listed; into `twirled` the groups that are open or
    /// closed as they were twirled, not because they are asked for.
    fn list(&self, nodes: Vec<Node>, twirled: &mut HashSet<String>, out: &mut Vec<Node>) {
        for node in nodes {
            match node {
                Node::Group { ref id, .. } if props::is_waveform(id) => {
                    if let Some(drawn) = self.waveform() {
                        if !drawn {
                            twirled.insert(id.clone());
                        }
                        out.push(node);
                    }
                }
                Node::Group {
                    id,
                    label,
                    mut children,
                } => {
                    let whole = self.effect_of(&id).is_some_and(|e| self.whole(&e));
                    if whole && !self.any(&children) {
                        twirled.insert(id.clone());
                        group_ids(&children, twirled);
                    } else if self.named(&id) {
                        let mut kept = Vec::new();
                        self.list(children, twirled, &mut kept);
                        if kept.is_empty() {
                            continue;
                        }
                        children = kept;
                    } else {
                        self.list(children, twirled, out);
                        continue;
                    }
                    out.push(Node::Group {
                        id,
                        label,
                        children,
                    });
                }
                Node::Prop {
                    ref path, ref attr, ..
                } if self.property(path, attr) => out.push(node),
                Node::Prop { .. } => {}
            }
        }
    }
}

/// Every group id in `nodes`.
pub(crate) fn group_ids(nodes: &[Node], out: &mut HashSet<String>) {
    for n in nodes {
        if let Node::Group { id, children, .. } = n {
            out.insert(id.clone());
            group_ids(children, out);
        }
    }
}

/// What `reveal` lists of `layer`, and what is listed besides, for the Timeline's rows, and
/// the groups in it that are open or closed as they were twirled; the others are open.
pub(crate) fn listed(
    stage: &Stage,
    layer: &PrimPath,
    reveal: &Reveal,
    s: &Session,
) -> (Vec<Node>, HashSet<String>) {
    let (mut nodes, mut twirled) = (Vec::new(), HashSet::new());
    let lister = Lister::new(stage, layer, reveal, besides(s, layer));
    lister.list(props::layer_tree(stage, layer), &mut twirled, &mut nodes);
    (nodes, twirled)
}

/// The same as items, of the property tree of `layer`: what is compared.
fn items_in(stage: &Stage, layer: &PrimPath, tree: &[Node], reveal: &Reveal) -> Vec<Item> {
    let mut out = Vec::new();
    Lister::new(stage, layer, reveal, &[]).items(tree, &mut out);
    out
}

/// What `reveal` lists of `layer`.
#[cfg(test)]
pub(crate) fn items(stage: &Stage, layer: &PrimPath, reveal: &Reveal) -> Vec<Item> {
    items_in(stage, layer, &props::layer_tree(stage, layer), reveal)
}

/// What is listed besides what the keys asked for. That does not count as listed by them (AE).
fn besides<'a>(s: &'a Session, layer: &PrimPath) -> &'a [Item] {
    match s.besides.get(layer) {
        Some((with, items)) if s.reveal.get(layer) == Some(with) => items,
        _ => &[],
    }
}

/// A group of the list of `layer` is opened with its arrow: all that is in it is listed from
/// then on, not only what the key asked for (AE: M, then Mask 1 closed and opened). The groups
/// inside that nothing was listed of before: they are closed.
pub(crate) fn open_group(
    stage: &Stage,
    s: &mut Session,
    layer: &PrimPath,
    id: &str,
) -> Vec<String> {
    let mut closed = Vec::new();
    let tree = props::layer_tree(stage, layer);
    let (Some(now), Some(nodes)) = (s.reveal.get(layer), find_group(&tree, id)) else {
        return closed;
    };
    let mut all = besides(s, layer).to_vec();
    let mut shown = items_in(stage, layer, &tree, now);
    shown.extend(all.iter().cloned());
    add_group(nodes, &shown, &mut all, &mut closed);
    let now = now.clone();
    s.besides.insert(layer.clone(), (now, all));
    closed
}

/// What is in the group `id`.
fn find_group<'a>(nodes: &'a [Node], id: &str) -> Option<&'a [Node]> {
    nodes.iter().find_map(|node| match node {
        Node::Group {
            id: this, children, ..
        } if this == id => Some(&children[..]),
        Node::Group { children, .. } => find_group(children, id),
        Node::Prop { .. } => None,
    })
}

/// The properties in `nodes` into `all`, and the groups with none of `shown` in them into
/// `closed`. Whether there was one of those.
fn add_group(
    nodes: &[Node],
    shown: &[Item],
    all: &mut Vec<Item>,
    closed: &mut Vec<String>,
) -> bool {
    let mut any = false;
    for node in nodes {
        any |= match node {
            Node::Group { id, children, .. } => {
                let inside = add_group(children, shown, all, closed);
                if !inside {
                    closed.push(id.clone());
                }
                inside
            }
            Node::Prop { path, attr, .. } => {
                let item = (path.clone(), attr.clone());
                let was = shown.contains(&item);
                if !all.contains(&item) {
                    all.push(item);
                }
                was
            }
        };
    }
    any
}

/// The properties of `layer` that have an expression.
pub(crate) fn with_expression(stage: &Stage, layer: &PrimPath) -> Vec<Item> {
    props::all_props(stage, layer)
        .into_iter()
        .filter(|(path, attr)| {
            query::attr_spec(stage, path, attr).is_some_and(|s| s.expression.is_some())
        })
        .collect()
}

/// What a key asks for when it is pressed twice.
fn twice(what: &str, s: &Session) -> Option<&'static str> {
    Some(match what {
        "animated" => "modified",
        "effects" => "expressions",
        "mask_path" => "masks",
        "mask_feather" => "missing_effects",
        "audio:levels" => WAVEFORM,
        "transform:opacity" => "mask_opacity",
        "transform:anchor_point" => "options",
        "transform:scale" if !s.selected_props.is_empty() => "selected",
        _ => return None,
    })
}

/// The list `ask` alone makes of `layer`.
fn wanted(stage: &Stage, s: &Session, layer: &PrimPath, ask: &str) -> Reveal {
    match ask {
        "animated" => Reveal::Keyframed,
        "animation" => Reveal::Animated,
        "modified" => Reveal::Modified,
        "expressions" => Reveal::Props(with_expression(stage, layer)),
        "selected" => {
            let inside = format!("{layer}/");
            let of_layer = |(p, _): &&Item| p == layer || p.as_str().starts_with(&inside);
            Reveal::Grouped(s.selected_props.iter().filter(of_layer).cloned().collect())
        }
        _ => Reveal::Attrs(vec![ask.to_owned()]),
    }
}

/// A list Shift has taken the last from: the layer stays open.
pub(crate) fn is_emptied(reveal: &Reveal) -> bool {
    matches!(reveal, Reveal::Props(list) | Reveal::Grouped(list) if list.is_empty())
}

/// One of the keys: `what` it asks for, alone or (`add`, with Shift) besides what
/// is listed. `targets`: the selected layers as they were selected, or all where
/// none is.
///
/// The first thing it asks for, in the first of the layers that has one, decides
/// for all of them (AE 26.2): listed already, the layers are closed, or with Shift
/// what the key asks for goes from the lists; else it is what they list, or joins
/// what they list.
pub(crate) fn press(stage: &Stage, s: &mut Session, targets: &[PrimPath], what: &str, add: bool) {
    let again = s
        .last_reveal
        .take()
        .is_some_and(|p| p.what == what && p.add == add && p.at.elapsed() < TWICE);
    let second = twice(what, s).filter(|_| again);
    if second.is_none() {
        s.last_reveal = Some(Pressed {
            at: Instant::now(),
            what: what.to_owned(),
            add,
        });
    }
    match (add, second) {
        (false, None) => {
            let close = closes(stage, s, targets, what);
            show(stage, s, targets, what, close);
        }
        (false, Some(second)) => show(stage, s, targets, second, false),
        (true, None) => toggle(stage, s, targets, what),
        (true, Some(second)) => {
            // What the first press did is undone.
            toggle(stage, s, targets, what);
            toggle(stage, s, targets, second);
        }
    }
}

/// Whether a key without Shift closes the layers.
fn closes(stage: &Stage, s: &Session, targets: &[PrimPath], ask: &str) -> bool {
    for layer in targets {
        let tree = props::layer_tree(stage, layer);
        let want = wanted(stage, s, layer, ask);
        let asked = items_in(stage, layer, &tree, &want);
        let Some(first) = asked.first() else {
            continue;
        };
        let state =
            |r: &Reveal| matches!(r, Reveal::Keyframed | Reveal::Animated | Reveal::Modified);
        return match s.reveal.get(layer) {
            // Between U and the commands of the Animation menu; UU has it all.
            Some(now) if state(now) && state(&want) => *now == want || *now == Reveal::Modified,
            Some(now) => items_in(stage, layer, &tree, now).contains(first),
            None => false,
        };
    }
    false
}

/// A key without Shift: what it asks for is all the layers list, or they are closed.
fn show(stage: &Stage, s: &mut Session, targets: &[PrimPath], ask: &str, close: bool) {
    for layer in targets {
        s.hidden_rows.remove(layer);
        let list = wanted(stage, s, layer, ask);
        close_texts(s, layer);
        s.besides.remove(layer);
        if close || is_emptied(&list) {
            s.reveal.remove(layer);
            s.close_groups.push(layer.to_string());
        } else {
            open_texts(stage, s, layer, ask);
            close_groups(stage, s, layer, ask);
            s.reveal.insert(layer.clone(), list);
        }
    }
}

/// A key without Shift closes the text of every expression (AE: EE, then R, and R again
/// lists Rotation alone).
fn close_texts(s: &mut Session, layer: &PrimPath) {
    let inside = format!("{layer}/");
    (s.open_expressions).retain(|(p, _)| p != layer && !p.as_str().starts_with(&inside));
}

/// What lists expressions opens their text.
fn open_texts(stage: &Stage, s: &mut Session, layer: &PrimPath, ask: &str) {
    if matches!(ask, "animation" | "modified" | "expressions") {
        s.open_expressions.extend(with_expression(stage, layer));
    }
}

/// E lists the effects closed and L the waveform, however they were twirled (AE).
fn close_groups(stage: &Stage, s: &mut Session, layer: &PrimPath, ask: &str) {
    match ask {
        "effects" | "missing_effects" => (s.close_groups).extend(
            bae_motion::effect::effects_of(stage, layer)
                .iter()
                .map(|effect| format!("{layer}#{effect}")),
        ),
        "audio:levels" => s.close_groups.push(format!("{layer}#waveform")),
        _ => {}
    }
}

/// A key with Shift, on the layers that are open; a closed one stays closed. One
/// that is twirled open hides the rows, or shows them again.
fn toggle(stage: &Stage, s: &mut Session, targets: &[PrimPath], ask: &str) {
    let mut take_out = None;
    for layer in targets {
        let now = s.reveal.get(layer);
        if now.is_none() && !s.twirled.contains(layer) {
            continue;
        }
        let tree = props::layer_tree(stage, layer);
        let have = now.map(|now| items_in(stage, layer, &tree, now));
        // (Nothing was found in it, U without keyframes: closed as well.)
        if have.as_ref().is_some_and(Vec::is_empty) && !now.is_some_and(is_emptied) {
            continue;
        }
        let asked = items_in(stage, layer, &tree, &wanted(stage, s, layer, ask));
        let Some(first) = asked.first() else {
            continue;
        };
        let hidden = s.hidden_rows.get(layer);
        let take_out = *take_out.get_or_insert_with(|| match &have {
            Some(have) => have.iter().any(|listed| covers(first, listed)),
            None => !hidden.is_some_and(|h| h.contains(&hidden_key(layer, first))),
        });
        let (Some(now), Some(have)) = (now.cloned(), have) else {
            let hidden = s.hidden_rows.entry(layer.clone()).or_default();
            for key in asked.iter().map(|item| hidden_key(layer, item)) {
                if take_out {
                    hidden.insert(key);
                } else {
                    hidden.remove(&key);
                }
            }
            continue;
        };
        // What is listed besides goes on with it, but for what is taken out.
        let mut others = besides(s, layer).to_vec();
        if take_out {
            others.retain(|item| !asked.iter().any(|gone| covers(gone, item)));
        }
        let next = if take_out {
            // An effect listed as a whole goes alone: what else had listed something
            // in it still does (EE, then Shift+E twice).
            let goes = |item: &Item| {
                let with = |gone: &Item| gone == item || !have.contains(gone) && covers(gone, item);
                asked.iter().any(with)
            };
            let kept = have.iter().filter(|item| !goes(item)).cloned().collect();
            joined(&now, kept, Vec::new(), "")
        } else {
            open_texts(stage, s, layer, ask);
            close_groups(stage, s, layer, ask);
            joined(&now, have, asked, ask)
        };
        // LL has the waveform open, not as it was twirled.
        let drawn =
            |r: &Reveal| matches!(r, Reveal::Attrs(asks) if asks.iter().any(|a| a == WAVEFORM));
        if (drawn(&now) || ask == WAVEFORM && !take_out) && !drawn(&next) {
            s.open_groups.push(format!("{layer}#waveform"));
        }
        relist(s, layer, next, others);
    }
}

/// `layer` lists `next` from now on, and `others` besides.
fn relist(s: &mut Session, layer: &PrimPath, next: Reveal, others: Vec<Item>) {
    s.besides.remove(layer);
    if !others.is_empty() {
        s.besides.insert(layer.clone(), (next.clone(), others));
    }
    s.reveal.insert(layer.clone(), next);
}

/// `now`, which lists `list`, with `new`, what `ask` asks for.
fn joined(now: &Reveal, mut list: Vec<Item>, mut new: Vec<Item>, ask: &str) -> Reveal {
    let of_key = !(ask.is_empty() || is_list(ask));
    match now {
        Reveal::Attrs(asks) if of_key => {
            let mut asks = asks.clone();
            if !asks.iter().any(|a| a == ask) {
                asks.push(ask.to_owned());
            }
            Reveal::Attrs(asks)
        }
        now => {
            new.retain(|item| !list.contains(item));
            list.append(&mut new);
            let grouped = matches!(now, Reveal::Modified | Reveal::Grouped(_))
                || matches!(ask, "modified" | "selected");
            match grouped {
                true => Reveal::Grouped(list),
                false => Reveal::Props(list),
            }
        }
    }
}

/// What asks for more than the properties of a key: [`Reveal::Attrs`] has no such.
fn is_list(ask: &str) -> bool {
    matches!(
        ask,
        "animated" | "animation" | "modified" | "expressions" | "selected"
    )
}

/// Alt+Shift+P …, and Option+P on the Mac: a keyframe at the current time for
/// each property the key lists, in one step, or the ones there go. The first of
/// them decides (AE 26.2): with a keyframe here they go, without one those that
/// have none get one. What changed is selected, and its row is listed besides the
/// others. False where there is nothing to do it to.
pub(crate) fn toggle_keys(
    cx: &mut PanelContext<'_>,
    s: &mut Session,
    targets: &[PrimPath],
    ask: &str,
    now: Time,
) -> bool {
    let stage = cx.stage;
    let alone = Reveal::Attrs(vec![ask.to_owned()]);
    let mut here = Vec::new();
    // (AE changes locked layers as well when no layer is selected; they are locked
    // to stay as they are.)
    for layer in targets.iter().filter(|l| !query::is_locked(stage, l)) {
        let tree = props::layer_tree(stage, layer);
        let mut asked = items_in(stage, layer, &tree, &alone);
        asked.retain(|(path, _)| path == layer || !crate::masks::locked(stage, path));
        if asked.is_empty() {
            continue;
        }
        if let Some(hidden) = s.hidden_rows.get_mut(layer) {
            hidden.retain(|key| !asked.iter().any(|item| hidden_key(layer, item) == *key));
        }
        let listed = s.reveal.get(layer).cloned();
        let have = (listed.as_ref()).map(|now| items_in(stage, layer, &tree, now));
        match (listed, have) {
            (Some(now), Some(have)) if !have.is_empty() || is_emptied(&now) => {
                let next = joined(&now, have, asked.clone(), ask);
                let others = besides(s, layer).to_vec();
                relist(s, layer, next, others);
            }
            (None, _) if s.twirled.contains(layer) => {}
            _ => {
                s.reveal.insert(layer.clone(), alone.clone());
            }
        }
        asked.retain(|(_, attr)| attr != WAVEFORM);
        here.extend(asked.into_iter().map(|(path, attr)| {
            let there = common::key_here(stage, &path, &attr, now);
            let time = there.unwrap_or_else(|| query::to_key_time(stage, &path, now));
            (KeyRef::new(path, attr, time), there.is_some())
        }));
    }
    let Some(&(_, remove)) = here.first() else {
        return false;
    };
    here.retain(|(_, has)| *has == remove);
    let mut edits = Vec::new();
    let mut keys: Vec<KeyRef> = here.into_iter().map(|(key, _)| key).collect();
    if !remove {
        // (What has no value here gets no keyframe.)
        keys.retain(|k| {
            let value = query::sample_attr(stage, &k.path, &k.attr, k.time);
            edits.extend((value.as_ref()).map(
                |value| json!({"path": k.path, "attr": k.attr, "time": k.time, "value": value}),
            ));
            value.is_some()
        });
    }
    s.selected_props = keys
        .iter()
        .map(|k| (k.path.clone(), k.attr.clone()))
        .collect();
    cx.one_step_named("Toggle Keyframes", |cx| {
        if remove {
            cx.invoke_with("key.delete", json!({ "keys": keys }));
        } else if !edits.is_empty() {
            cx.invoke_with("attr.set_many", json!({"edits": edits, "auto_key": true}));
        }
    });
    s.selected_keys = if remove { Vec::new() } else { keys };
    s.expect(Pending::Keys(s.selected_keys.clone()));
    true
}

/// An expression is written: the Timeline opens down to it and has its text in
/// view, focused (AE). In an open layer that lists what a key asked for, the
/// property joins the list.
pub(crate) fn edit_expression(stage: &Stage, s: &mut Session, path: &PrimPath, attr: &str) {
    s.edit_expression(path, attr);
    let Some(layer) = query::owning_layer(stage, path) else {
        return;
    };
    let item = (path.clone(), attr.to_owned());
    let tree = props::layer_tree(stage, &layer);
    let mut above = Vec::new();
    if !groups_above(&tree, &item, &mut above) {
        return;
    }
    if let Some(hidden) = s.hidden_rows.get_mut(&layer) {
        hidden.remove(&hidden_key(&layer, &item));
        hidden.retain(|id| !above.contains(id));
    }
    if let Some(now) = s.reveal.get(&layer) {
        let list = items_in(stage, &layer, &tree, now);
        if !list.is_empty() || is_emptied(now) {
            if !list.contains(&item) {
                let next = joined(now, list, vec![item], "");
                let others = besides(s, &layer).to_vec();
                relist(s, &layer, next, others);
            }
            return;
        }
        s.reveal.remove(&layer);
    }
    s.open_groups.push(layer.to_string());
    s.open_groups.append(&mut above);
}

/// The magnifier of the bar about expression errors: the Timeline of its comp has the layer
/// selected (as in AE 26.2.1, a locked one is not) and lists this property alone, with the cursor
/// on the line of the error. What is folded, shy, hidden or left out by a search is there for it.
pub(crate) fn go_to_error(
    cx: &mut PanelContext<'_>,
    session: &SharedSession,
    error: &bae_anim::AttrError,
) {
    let stage = cx.stage;
    let Some(layer) = query::owning_layer(stage, &error.prim) else {
        return;
    };
    let item = (error.prim.clone(), error.attr.clone());
    let mut s = session.lock();
    if let Some(comp) = query::owning_comp(stage, &layer) {
        s.open_comp(&comp);
    }
    s.deselect_all();
    if !query::is_locked(stage, &layer) {
        s.selected_layers = vec![layer.clone()];
        s.selected_props = vec![item.clone()];
    }
    s.error_layer = Some(layer.clone());
    s.hidden_rows.remove(&layer);
    s.reveal.insert(layer, Reveal::Props(vec![item]));
    edit_expression(stage, &mut s, &error.prim, &error.attr);
    s.error_line = Some(error.line.unwrap_or(1));
    drop(s);
    cx.open_panel("timeline");
}

/// Enable Time Remapping: the Timeline lists Time Remap. A closed layer opens on it alone, it
/// joins what a key has listed, and a layer twirled open, which lists all it has, stays as it
/// is (AE 26.2.1).
pub(crate) fn time_remap(stage: &Stage, s: &mut Session, layers: &[PrimPath]) {
    const ATTR: &str = "time_remap";
    for layer in layers {
        let item = (layer.clone(), ATTR.to_owned());
        if let Some(hidden) = s.hidden_rows.get_mut(layer) {
            hidden.remove(&hidden_key(layer, &item));
        }
        let Some(now) = s.reveal.get(layer).cloned() else {
            if !s.twirled.contains(layer) {
                let alone = Reveal::Attrs(vec![item.1]);
                s.reveal.insert(layer.clone(), alone);
            }
            continue;
        };
        let list = items_in(stage, layer, &props::layer_tree(stage, layer), &now);
        let others = besides(s, layer).to_vec();
        let next = joined(&now, list, vec![item], ATTR);
        relist(s, layer, next, others);
    }
}

/// The ids of the groups that lead to a property; false where it is not listed.
fn groups_above(nodes: &[Node], item: &Item, above: &mut Vec<String>) -> bool {
    nodes.iter().any(|node| match node {
        Node::Group { id, children, .. } => {
            above.push(id.clone());
            let inside = groups_above(children, item, above);
            if !inside {
                above.pop();
            }
            inside
        }
        Node::Prop { path, attr, .. } => *path == item.0 && *attr == item.1,
    })
}

/// Whether taking out `item` takes `listed` with it: an effect goes with what is
/// listed in it (U, then Shift+E: AE).
fn covers(item: &Item, listed: &Item) -> bool {
    item == listed
        || item.1.is_empty()
            && (listed.0.as_str().strip_prefix(item.0.as_str()))
                .is_some_and(|inside| inside.is_empty() || inside.starts_with('/'))
}

/// An item's key in [`Session::hidden_rows`].
fn hidden_key(layer: &PrimPath, (path, attr): &Item) -> String {
    match attr.as_str() {
        "" => format!("{layer}#{path}"),
        WAVEFORM => format!("{layer}#waveform"),
        group if group.starts_with('#') => format!("{layer}{group}"),
        attr => hidden_prop_key(path, attr),
    }
}

/// UU: keyframes, an expression, or another value than it starts with (AE).
fn is_modified(stage: &Stage, layer: &PrimPath, path: &PrimPath, attr: &str) -> bool {
    let Some(spec) = query::attr_spec(stage, path, attr) else {
        return false;
    };
    if spec.is_animated() || spec.expression.is_some() {
        return true;
    }
    spec.value.as_ref().is_some_and(|value| {
        starting_value(stage, layer, path, attr).is_none_or(|start| !same_value(value, &start))
    })
}

/// What a new layer, mask, shape or effect has there.
fn starting_value(stage: &Stage, layer: &PrimPath, path: &PrimPath, attr: &str) -> Option<Value> {
    let view = stage.prim(path)?;
    if let Some(id) = bae_model::effect::param_id(attr) {
        let name = query::static_value(&view, "match_name")?;
        let def = crate::effects::definition(name.as_str()?)?;
        return bae_motion::effect::instance_default(stage, layer, def.param(id)?);
    }
    let kind = query::layer_kind(stage, layer).unwrap_or_default();
    if path == layer {
        let middle = |[w, h]: [f64; 2]| Value::Vec3([w / 2.0, h / 2.0, 0.0]);
        let aims = matches!(kind.as_str(), "camera" | "light");
        match attr {
            // (Where a camera or a light stands depends on more than its comp: AE
            // lists its Position, but not what it is aimed at in the middle.)
            "transform:position" | "transform:anchor_point" if aims => return None,
            "transform:position" | "transform:point_of_interest" => {
                let comp = query::comp_info(stage, &query::owning_comp(stage, layer)?)?;
                return Some(middle([f64::from(comp.width), f64::from(comp.height)]));
            }
            "transform:anchor_point" if !matches!(kind.as_str(), "null" | "shape" | "text") => {
                let source = view.value("source")?.as_prim_ref()?.clone();
                let (size, _) = bae_motion::layer::source_size_and_duration(stage, &source)?;
                return Some(middle(size));
            }
            "transform:opacity" if kind == "null" => return Some(Value::Float(0.0)),
            "camera:zoom" | "camera:focus_distance" => {
                let comp = query::comp_info(stage, &query::owning_comp(stage, layer)?)?;
                let zoom = bae_anim::default_camera_zoom(comp.width, comp.pixel_aspect);
                return Some(Value::Float(zoom));
            }
            _ => {}
        }
    }
    schema::attr_def(view.prim_type()?, attr)?
        .default
        .to_value()
}

/// The same but for what is lost in calculating.
fn same_value(a: &Value, b: &Value) -> bool {
    let near = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
    match (a, b) {
        (Value::Float(a), Value::Float(b)) => near(&[*a], &[*b]),
        (Value::Vec2(a), Value::Vec2(b)) => near(a, b),
        (Value::Vec3(a), Value::Vec3(b)) => near(a, b),
        (Value::Color(a), Value::Color(b)) => near(a, b),
        _ => a == b,
    }
}
