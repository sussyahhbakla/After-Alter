//! What stays of a proposal that is rejected ([`crate::proposal`]): comps, layers and footage an
//! agent made in which a person has made or changed something, or which something of theirs uses
//! (a source, a parent, a matte). They go to the person as they are, with what they need
//! themselves: a comp has its size, a layer its text. What nobody touched is rejected.

use std::collections::{HashMap, HashSet};

use bae_model::commands::move_opinions;
use bae_model::{
    CommandError, EditNote, Op, PrimPath, PrimSpec, PrimType, Specifier, Stage, Sublayer,
    SublayerId, Transaction,
};

#[derive(Default)]
pub(crate) struct Stays {
    /// What the proposal says that stays, parents first.
    paths: Vec<PrimPath>,
    /// Comps, layers and footage with something of a person's in them.
    pub(crate) holds: Vec<PrimPath>,
    /// Those a person only uses.
    pub(crate) used: Vec<PrimPath>,
}

/// The comp, the layer or the footage that `path` is a part of; a folder is itself.
fn whole_of(stage: &Stage, path: &PrimPath) -> PrimPath {
    let mut at = Some(path.clone());
    while let Some(p) = at {
        if is_item(stage, &p) {
            return p;
        }
        at = p.parent();
    }
    path.clone()
}

fn is_item(stage: &Stage, path: &PrimPath) -> bool {
    let items = [PrimType::COMP, PrimType::LAYER, PrimType::ASSET];
    let prim = stage.prim(path);
    prim.is_some_and(|v| items.iter().any(|t| v.is_a(t)))
}

/// Each thing `path` is in, from the inside: its layer, its comp, the folders.
fn around(stage: &Stage, path: &PrimPath) -> Vec<PrimPath> {
    let mut out = Vec::new();
    let mut at = Some(path.clone());
    while let Some(p) = at.filter(|p| !p.is_root()) {
        let whole = whole_of(stage, &p);
        at = whole.parent();
        out.push(whole);
    }
    out
}

fn refers_to(spec: &PrimSpec) -> impl Iterator<Item = &PrimPath> {
    let values = spec.attrs.iter().flat_map(|(_, a)| {
        let keys = a.keyframes.values().map(|k| &k.value);
        a.value.iter().chain(keys)
    });
    let local = spec.references.iter().filter(|r| r.project.is_none());
    values
        .filter_map(|v| v.as_prim_ref())
        .chain(local.map(|r| &r.prim))
}

/// The sublayers people write in, the strongest first.
fn persons(stage: &Stage) -> Vec<&Sublayer> {
    let ids = stage.layer_stack().iter();
    ids.filter(|id| !id.is_agent_proposal())
        .filter_map(|id| stage.sublayer(id))
        .collect()
}

fn defines(layer: &Sublayer, path: &PrimPath) -> bool {
    let spec = layer.spec(path);
    spec.is_some_and(|s| s.specifier == Specifier::Def)
}

/// Of what `proposal` says about `scope` and below (everything when `None`).
pub(crate) fn what_stays(stage: &Stage, proposal: &SublayerId, scope: Option<&PrimPath>) -> Stays {
    let mut stays = Stays::default();
    let Some(layer) = stage.sublayer(proposal) else {
        return stays;
    };
    let persons = persons(stage);
    let paths = layer.ordered_paths(scope);
    let made: HashSet<&str> = paths
        .iter()
        .filter(|p| defines(layer, p) && !persons.iter().any(|l| defines(l, p)))
        .map(PrimPath::as_str)
        .collect();
    if made.is_empty() {
        return stays;
    }
    let is_made = |p: &PrimPath| made.contains(p.as_str());
    let in_made = |p: &PrimPath| p.self_and_ancestors().any(|p| made.contains(p));
    // What stays, and whether all that is in it does, too.
    let mut look: Vec<(PrimPath, bool)> = Vec::new();
    let mut told = HashSet::new();
    for person in &persons {
        for path in person.paths() {
            let Some(spec) = person.spec(path) else {
                continue;
            };
            if !spec.says_nothing() && in_made(path) {
                for whole in around(stage, path).into_iter().filter(|p| is_made(p)) {
                    if is_item(stage, &whole) && told.insert(whole.clone()) {
                        stays.holds.push(whole.clone());
                    }
                    look.push((whole, false));
                }
            }
            for used in refers_to(spec).filter(|p| in_made(p)) {
                let whole = whole_of(stage, used);
                if is_made(&whole) {
                    if is_item(stage, &whole) {
                        stays.used.push(whole.clone());
                    }
                    look.push((whole, true));
                }
            }
        }
    }
    let mut parts: HashMap<PrimPath, Vec<&PrimPath>> = HashMap::new();
    if !look.is_empty() {
        for path in &paths {
            parts.entry(whole_of(stage, path)).or_default().push(path);
        }
    }
    let mut kept: HashMap<PrimPath, bool> = HashMap::new();
    while let Some((whole, all)) = look.pop() {
        if kept.get(&whole).is_some_and(|had| *had || !all) {
            continue;
        }
        kept.insert(whole.clone(), all);
        if let Some(outside) = whole.parent() {
            let around = around(stage, &outside).into_iter();
            look.extend(around.filter(|p| is_made(p)).map(|p| (p, false)));
        }
        if all {
            let inside = parts.keys().filter(|p| whole.is_prefix_of(p) && is_made(p));
            look.extend(inside.map(|p| (p.clone(), true)));
        }
        for path in parts.get(&whole).into_iter().flatten() {
            let refers = layer.spec(path).into_iter().flat_map(refers_to);
            for used in refers.filter(|p| in_made(p)) {
                let whole = whole_of(stage, used);
                if is_made(&whole) {
                    look.push((whole, true));
                }
            }
        }
    }
    let staying = kept.keys().filter_map(|whole| parts.get(whole)).flatten();
    let staying: HashSet<&PrimPath> = staying.copied().collect();
    stays.used.retain(|p| told.insert(p.clone()));
    stays.holds.sort_unstable();
    stays.used.sort_unstable();
    stays.paths = paths
        .iter()
        .filter(|p| staying.contains(p))
        .cloned()
        .collect();
    stays
}

impl Stays {
    pub(crate) fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// Moves it out of `proposal` to the person. What they have changed there stays as they
    /// have it.
    pub(crate) fn keep(
        &self,
        tx: &mut Transaction<'_>,
        proposal: &SublayerId,
    ) -> Result<(), CommandError> {
        let into = SublayerId::root();
        for path in &self.paths {
            let stage = tx.stage();
            let Some(spec) = stage.sublayer(proposal).and_then(|l| l.spec(path)) else {
                continue;
            };
            let persons = persons(stage);
            let theirs = |attr: &str| persons.iter().any(|l| l.attr(path, attr).is_some());
            let names = spec.attrs.keys().map(|name| name.to_string());
            let changed: Vec<String> = names.filter(|name| theirs(name)).collect();
            for attr in changed {
                let (path, spec) = (path.clone(), None);
                tx.apply_to(proposal, Op::SetAttr { path, attr, spec })?;
            }
            move_opinions(tx, path, None, proposal, &into, true)?;
        }
        if !self.holds.is_empty() || !self.used.is_empty() {
            tx.note(EditNote::Stayed {
                proposal: proposal.clone(),
                holds: self.holds.clone(),
                used: self.used.clone(),
            });
        }
        Ok(())
    }
}
