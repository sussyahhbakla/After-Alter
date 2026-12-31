//! What plug-ins ask about layers while no frame is drawn: in idle time, for a command of
//! theirs in the menus, and once they changed the project while the user works with them. BAE
//! says all of the layer's comp as it is then ([`bae_aex_host::ipc::Scene`]), and it is read
//! like a frame's. It is read again when the project is another one.
//!
//! A property a plug-in holds is known by where it is in the layer ([`Node`]), since the tree
//! is another one after a change.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use bae_aex_host::ipc::{MaskPath, Scene, StreamGroup};

use super::{draws, idle, script};
use crate::host::tree::TreeEntry;
use crate::host::{FrameCall, running};

/// A comp that was asked about, in a state of the project.
struct Known {
    stamp: u64,
    frame: Box<FrameCall>,
    /// The layers BAE said all of; of the others it said where and when they are.
    whole: HashSet<u32>,
    /// How many layers it is asked for the next time: one that looks at them all has them in
    /// ever larger parts, one that wants a single property has one layer.
    next: usize,
}

/// What is in the scripts that have BAE describe a comp.
pub(super) const ASKS: &str = ".__scene(";

/// BAE says no more layers at once, which takes it a moment.
const MOST_AT_ONCE: usize = 64;

thread_local! {
    static COMPS: RefCell<Vec<Known>> = const { RefCell::new(Vec::new()) };
}

/// The comp `of` (an ExtendScript expression) gives, at comp second `at` or where its time is:
/// all of the layers `whole`, and, unless there are to be `only` these, where the others are.
fn read(of: &str, at: Option<f64>, whole: &[u32], only: bool) -> Option<Scene> {
    let at = at.map_or("undefined".into(), |t| t.to_string());
    let text = idle::run(&format!(
        "(function () {{ var c = {of}; return c ? c{ASKS}{at}, {whole:?}, {only}) : ''; }})()"
    ));
    let text = text.ok().filter(|t| !t.is_empty())?;
    match bae_model::read_json(text.as_bytes()) {
        Ok(scene) => Some(scene),
        Err(e) => {
            eprintln!("bae-aex-runner: BAE described a comp in a way that is not known: {e}");
            None
        }
    }
}

/// The layers `scene` says all of.
fn whole(scene: &Scene) -> impl Iterator<Item = u32> {
    let told = scene.layers.iter().filter(|l| l.tree.is_some());
    told.map(|l| l.id)
}

/// Layer `layer` of comp `comp` at comp second `t`.
pub(crate) fn scene_at(comp: u32, t: f64, layer: u32) -> Option<Scene> {
    read(&idle::comp_expr(comp), Some(t), &[layer], true)
}

/// The comp layer `layer` is in, as it is now, with all of that layer.
pub(super) fn comp_of<'a>(layer: u32) -> Option<&'a mut FrameCall> {
    let now = script::idle_stamp()?.now;
    /// What there is of the layer: nothing, where it is (and what is to be asked for: the comp,
    /// its time, the layers), or all.
    enum There {
        No,
        Part(u32, f64, Vec<u32>),
        Whole,
    }
    let there = COMPS.with_borrow_mut(|all| {
        let found = all
            .iter_mut()
            .find(|k| k.stamp == now && k.frame.has(layer));
        let Some(k) = found else {
            return There::No;
        };
        if k.whole.contains(&layer) {
            return There::Whole;
        }
        let Some(comp) = k.frame.still_comp() else {
            return There::No;
        };
        // The next ones, or those before it: some begin with the lowest layer.
        let all: Vec<u32> = k.frame.still_layers().collect();
        let (before, from) = all.split_at(all.iter().position(|id| *id == layer).unwrap_or(0));
        let near = from.iter().chain(before.iter().rev()).copied();
        let ids = near.filter(|id| !k.whole.contains(id)).take(k.next);
        let ids: Vec<u32> = ids.collect();
        k.next = (k.next * 2).min(MOST_AT_ONCE);
        There::Part(comp, k.frame.when.comp_seconds(), ids)
    });
    // (No comp is held while BAE is asked.)
    match there {
        There::Whole => {}
        There::Part(comp, at, ids) => {
            let more = read(&idle::comp_expr(comp), Some(at), &ids, true)?;
            COMPS.with_borrow_mut(|all| {
                let k = all
                    .iter_mut()
                    .find(|k| k.stamp == now && k.frame.has(layer))?;
                k.whole.extend(whole(&more));
                // (One BAE says nothing of is not asked for again.)
                k.whole.extend(ids);
                k.frame.tell_more(more);
                Some(())
            })?;
        }
        There::No => {
            let of = format!(
                "(function (l) {{ return l ? l.containingComp : null; }})(app.project.layerByID({layer}))"
            );
            let Some(scene) = read(&of, None, &[layer], false) else {
                nodes().forget(layer);
                return None;
            };
            let all_of: HashSet<u32> = whole(&scene).collect();
            let frame = Box::new(FrameCall::of_scene(scene));
            COMPS.with_borrow_mut(|all| {
                // (Who is still at one of before goes on with it: the last two stay.)
                let old = all.iter().filter(|k| k.stamp != now).count();
                let mut gone = old.saturating_sub(2);
                all.retain(|k| {
                    let goes = gone > 0 && k.stamp != now;
                    gone -= usize::from(goes);
                    !goes
                });
                all.push(Known {
                    stamp: now,
                    frame,
                    whole: all_of,
                    next: 1,
                });
            });
            sweep();
        }
    }
    let found = COMPS.with_borrow_mut(|all| {
        let found = all
            .iter_mut()
            .find(|k| k.stamp == now && k.frame.has(layer));
        found.map(|k| &raw mut *k.frame)
    })?;
    // SAFETY: boxes stay where they are, and as long as the caller, which asks for no other
    // project twice meanwhile.
    Some(unsafe { &mut *found })
}

/// The frame layer `layer` is told of in: the one that is open as long as it is as in the
/// project, else the layer's comp as it is now.
///
/// # Safety
/// Called while the plug-in runs a command or an idle hook, with no other reference to the
/// frame.
pub(super) unsafe fn frame_of<'a>(layer: u32) -> Option<&'a mut FrameCall> {
    // SAFETY: as the caller accepts.
    let open = unsafe { running() }.and_then(|c| c.frame.as_mut());
    match open {
        Some(frame) if draws() || !script::moved_on() && frame.slot(layer).is_some() => Some(frame),
        open => comp_of(layer).or(open),
    }
}

/// The masks of layer `layer` at comp second `at`, or where the comp's time is.
pub(super) fn masks_at(layer: u32, at: Option<f64>) -> Vec<MaskPath> {
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let Some(frame) = (unsafe { frame_of(layer) }) else {
        return Vec::new();
    };
    let masks = frame.masks_of(layer);
    let other = at.filter(|t| (t - frame.when.comp_seconds()).abs() > 1e-4);
    match (other, frame.still_comp()) {
        (Some(t), Some(comp)) if !masks.is_empty() => {
            let then = scene_at(comp, t, layer).map(FrameCall::of_scene);
            then.map_or(masks, |f| f.masks_of(layer))
        }
        _ => masks,
    }
}

/// What is drawn of layer `layer`, a text or shapes, at comp second `at`: left, top, right and
/// bottom in the layer.
pub(super) fn drawn_at(layer: u32, at: f64) -> Option<[f64; 4]> {
    let text = idle::run(&format!(
        "(function (l) {{ var r = l.sourceRectAtTime({at}, false); \
         return [r.left, r.top, r.left + r.width, r.top + r.height].join(' '); }})(app.project.layerByID({layer}))"
    ));
    let text = text.ok()?;
    let mut numbers = text.split(' ').map(|n| n.parse().ok());
    Some([
        numbers.next()??,
        numbers.next()??,
        numbers.next()??,
        numbers.next()??,
    ])
}

/// Where a property is in its layer: the groups it is in and itself, each with its place in the
/// one before.
type Path = Vec<(String, u32)>;

/// A property plug-ins hold.
struct Node {
    layer: u32,
    path: Path,
    /// How many handles there are to it.
    held: usize,
}

/// The properties plug-ins hold, each by a number of its own as long as there is a handle to it.
#[derive(Default)]
struct Nodes {
    all: HashMap<u32, Node>,
    /// The number of a property by its layer and place. (Those that are gone from their group
    /// are in none.)
    numbers: HashMap<u32, HashMap<Path, u32>>,
    last: u32,
}

impl Nodes {
    /// The number of the property at `path` of `layer`, which has one handle more.
    fn hold(&mut self, layer: u32, path: Path) -> u32 {
        let there = self.numbers.entry(layer).or_default();
        let number = *there.entry(path).or_insert_with_key(|path| {
            self.last = self.last.wrapping_add(1);
            let node = Node {
                layer,
                path: path.clone(),
                held: 0,
            };
            self.all.insert(self.last, node);
            self.last
        });
        if let Some(node) = self.all.get_mut(&number) {
            node.held += 1;
        }
        number
    }

    /// A handle to property `number` is gone.
    fn release(&mut self, number: u32) {
        let Some(node) = self.all.get_mut(&number) else {
            return;
        };
        node.held = node.held.saturating_sub(1);
        if node.held > 0 {
            return;
        }
        let Some(node) = self.all.remove(&number) else {
            return;
        };
        if let Some(there) = self.numbers.get_mut(&node.layer) {
            if there.get(&node.path) == Some(&number) {
                there.remove(&node.path);
            }
            if there.is_empty() {
                self.numbers.remove(&node.layer);
            }
        }
    }

    /// Layer `layer` is gone, and what plug-ins hold of it is nothing any more.
    fn forget(&mut self, layer: u32) {
        if self.numbers.remove(&layer).is_some() {
            self.all.retain(|_, node| node.layer != layer);
        }
    }
}

static NODES: LazyLock<Mutex<Nodes>> = LazyLock::new(Mutex::default);

fn nodes() -> MutexGuard<'static, Nodes> {
    NODES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A plug-in that gives no handle back would have the properties of all projects it ever saw
/// kept: once there are many, those of layers that are gone are forgotten.
fn sweep() {
    const MANY: usize = 10_000;
    static NEXT: Mutex<usize> = Mutex::new(MANY);
    // (It is swept already: this is a window of the plug-in's, told something meanwhile.)
    let Ok(mut next) = NEXT.try_lock() else {
        return;
    };
    let layers: Vec<u32> = {
        let nodes = nodes();
        if nodes.all.len() < *next {
            return;
        }
        nodes.numbers.keys().copied().collect()
    };
    let there = idle::run(&format!(
        "(function () {{ var all = {layers:?}, o = [], i; for (i = 0; i < all.length; i++) \
         if (app.project.layerByID(all[i])) o.push(all[i]); return o.join(' '); }})()"
    ));
    let mut nodes = nodes();
    if let Ok(there) = there {
        let there: HashSet<u32> = there.split(' ').filter_map(|n| n.parse().ok()).collect();
        for layer in layers.iter().filter(|l| !there.contains(l)) {
            nodes.forget(*layer);
        }
    }
    *next = MANY.max(2 * nodes.all.len());
}

fn path_of(tree: &[TreeEntry], index: u32) -> Option<Path> {
    let mut path = Vec::new();
    let mut at = index;
    while let Some(parent) = tree.get(at as usize)?.parent {
        let place = (tree.get(parent as usize)?.children.iter()).position(|c| *c == at)?;
        path.push((tree[at as usize].match_name.to_string(), place as u32));
        at = parent;
    }
    path.reverse();
    Some(path)
}

/// A number for property `index` of `layer`'s tree that stays its number: to be asked for
/// again with [`found`], until it was [`release`]d as often as it was given. None while a frame
/// is drawn, which has one tree.
pub(super) fn node(layer: u32, index: u32) -> Option<u32> {
    if draws() {
        return None;
    }
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let path = path_of(unsafe { frame_of(layer) }?.slot(layer)?.entries(), index)?;
    Some(nodes().hold(layer, path))
}

/// A handle to property `node` was given back.
pub(super) fn release(node: u32) {
    nodes().release(node);
}

/// The layer of property `node`, and its place in the layer's tree as it is now.
pub(super) fn found(node: u32) -> Option<(u32, u32)> {
    let (layer, path) = {
        let nodes = nodes();
        let node = nodes.all.get(&node)?;
        (node.layer, node.path.clone())
    };
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let tree = unsafe { frame_of(layer) }?.slot(layer)?.entries();
    let mut at = 0;
    for (name, place) in &path {
        let group = tree.get(at as usize)?;
        let same = |c: &&u32| tree[**c as usize].match_name == *name.as_str();
        let there = group.children.get(*place as usize).filter(same);
        // (Of one name there is one, but in groups that count.)
        let other = || match group.group {
            StreamGroup::Indexed => None,
            _ => group.children.iter().find(same),
        };
        at = *there.or_else(other)?;
    }
    Some((layer, at))
}

/// The layer of property `node`, and its place in the group it is in.
pub(super) fn place(node: u32) -> Option<(u32, usize)> {
    let nodes = nodes();
    let node = nodes.all.get(&node)?;
    let place = node.path.last()?.1;
    (place != u32::MAX).then_some((node.layer, place as usize))
}

/// The members of the group `node` is in are at other places now: `to` says where the one at
/// a place is, none if it is gone. (What a plug-in holds goes with them.)
fn moved(node: u32, to: impl Fn(u32) -> Option<u32>) {
    let mut nodes = nodes();
    let Nodes { all, numbers, .. } = &mut *nodes;
    let Some((layer, path)) = all.get(&node).map(|n| (n.layer, n.path.clone())) else {
        return;
    };
    let (Some((_, around)), Some(there)) = (path.split_last(), numbers.get_mut(&layer)) else {
        return;
    };
    let inside = |path: &Path| path.len() > around.len() && path.starts_with(around);
    let moving: Vec<(Path, u32)> = there.extract_if(|path, _| inside(path)).collect();
    for (mut path, number) in moving {
        // (A place nothing is at.)
        let place = &mut path[around.len()].1;
        *place = to(*place).unwrap_or(u32::MAX);
        let gone = *place == u32::MAX;
        if let Some(node) = all.get_mut(&number) {
            node.path.clone_from(&path);
        }
        if !gone {
            there.insert(path, number);
        }
    }
}

/// The member at place `at` of the group `node` is in is gone.
pub(super) fn taken(node: u32, at: u32) {
    moved(node, |place| match place.cmp(&at) {
        std::cmp::Ordering::Less => Some(place),
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some(place - 1),
    });
}

/// There is another member in the group `node` is in, at place `at`.
pub(super) fn put_in(node: u32, at: u32) {
    moved(node, |place| Some(place + u32::from(place >= at)));
}

/// The member of the group at place `from` is at place `to` of it now.
pub(super) fn carried(node: u32, from: u32, to: u32) {
    moved(node, |place| {
        Some(match place {
            p if p == from => to,
            p if from < p && p <= to => p - 1,
            p if to <= p && p < from => p + 1,
            p => p,
        })
    });
}

/// The ExtendScript expression for property `index` of `layer`'s tree, with `l` the layer.
pub(super) fn expression(layer: u32, index: u32) -> Option<String> {
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let tree = unsafe { frame_of(layer) }?.slot(layer)?.entries();
    let path = path_of(tree, index)?;
    let mut out = String::from("l");
    let mut group = tree.first()?;
    let mut around: &str = "";
    for (name, place) in &path {
        // Members of a group that counts are told by their place; so are an effect's own
        // parameters, the first of which is the layer it is on.
        let counts = group.group == StreamGroup::Indexed;
        let number = name.rsplit_once('-').map_or("", |(_, number)| number);
        let parameter = around == "ADBE Effect Parade"
            && number.len() == 4
            && number.bytes().all(|b| b.is_ascii_digit());
        out += &match (counts, parameter) {
            (true, _) => format!(".property({})", place + 1),
            (_, true) => format!(".property({place})"),
            _ => format!(".property({})", idle::quoted(name)),
        };
        around = &group.match_name;
        group = &tree[*group.children.get(*place as usize)? as usize];
    }
    Some(out)
}

/// The path `m` as a script's Shape.
pub(super) fn shape(m: &MaskPath) -> String {
    let points = |of: [usize; 2]| {
        let all = m
            .vertices
            .iter()
            .map(|v| format!("[{}, {}]", v[of[0]], v[of[1]]));
        all.collect::<Vec<_>>().join(", ")
    };
    let feathers = |of: usize| {
        let all = m.feathers.iter().map(|f| f[of].to_string());
        all.collect::<Vec<_>>().join(", ")
    };
    let feathered = match m.feathers.is_empty() {
        true => String::new(),
        false => format!(
            "s.featherSegLocs = [{}]; s.featherRelSegLocs = [{}]; s.featherRadii = [{}]; \
             s.featherRelCornerAngles = [{}]; s.featherTensions = [{}]; s.featherInterps = [{}]; \
             s.featherTypes = [{}]; ",
            feathers(0),
            feathers(1),
            feathers(2),
            feathers(3),
            feathers(4),
            feathers(5),
            feathers(6)
        ),
    };
    format!(
        "(function () {{ var s = new Shape(); s.vertices = [{}]; s.inTangents = [{}]; s.outTangents = [{}]; \
         s.closed = {}; {feathered}return s; }})()",
        points([0, 1]),
        points([2, 3]),
        points([4, 5]),
        m.closed
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use after_effects_sys as ae;
    use bae_aex_host::ipc::{CompInfo, StreamKind};

    use super::super::dynamic::tests::{layer, node};
    use super::super::{idle, ok, with_idle};
    use super::*;

    /// How many masks the layer has.
    static MASKS: Mutex<usize> = Mutex::new(2);

    /// Comp 9 with layer 7, whose masks are at 10, 20 …
    fn scene() -> Scene {
        let part = |name: &str, kind, value| bae_aex_host::ipc::StreamNode {
            kind,
            value: [value, 0.0, 0.0, 0.0],
            ..node(name, StreamGroup::Leaf, Vec::new())
        };
        let mask = |i: usize| {
            let mut path = part("ADBE Mask Shape", StreamKind::Path, 0.0);
            path.path = Some(MaskPath {
                id: 1,
                name: String::new(),
                closed: true,
                inverted: false,
                mode: 1,
                vertices: vec![[10.0 * (i + 1) as f64, 0.0, 0.0, 0.0, 0.0, 0.0]],
                opacity: 100.0,
                feather: [0.0; 2],
                expansion: 0.0,
                linear_falloff: false,
                feathers: Vec::new(),
            });
            let opacity = part("ADBE Mask Opacity", StreamKind::OneD, 50.0);
            node("ADBE Mask Atom", StreamGroup::Named, vec![path, opacity])
        };
        let many = *MASKS.lock().unwrap();
        let masks = (0..many).map(mask).collect();
        let masks = node("ADBE Mask Parade", StreamGroup::Indexed, masks);
        let root = node("ADBE AV Layer", StreamGroup::Named, vec![masks]);
        let fact = |i| bae_aex_host::ipc::SceneMask {
            name: format!("Mask {}", i + 1),
            mode: 2,
            locked: i == 1,
            ..Default::default()
        };
        Scene {
            comp: CompInfo {
                id: 9,
                width: 100,
                height: 100,
                pixel_aspect: 1.0,
                frame_rate: [25, 1],
                duration: 10.0,
                ..CompInfo::default()
            },
            time: 1.0,
            layers: vec![layer(7, Some(root))],
            masks: vec![(7, (0..many).map(fact).collect())],
        }
    }

    /// In idle time a plug-in gets a layer's second mask, reads it, and deletes the first one:
    /// what it holds is the same mask, which is the first one now.
    #[test]
    fn a_mask_stays_the_same_when_another_one_goes() {
        let mut sent: Vec<String> = Vec::new();
        let mut script = |source: &str| {
            sent.push(source.to_owned());
            Ok(match source {
                s if s.contains("__scene") => serde_json::to_string(&scene()).unwrap(),
                s if s.contains("p.remove();") => {
                    *MASKS.lock().unwrap() -= 1;
                    String::new()
                }
                s if s.contains("instanceof CameraLayer") => {
                    "[7,9,1,0,0,10,100,false,false,100,100,\"av\",1,25,[0,0,0],true,false,false,false,false,false,4212,1]".into()
                }
                _ => String::new(),
            })
        };
        let _one = crate::host::ONE_CALL
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let suite = super::super::masks::mask_suite(ae::kAEGPMaskSuiteVersion6 as i32).unwrap();
        // SAFETY: that version of the suite; every pointer is a local.
        let suite = unsafe { &*suite.cast::<ae::AEGP_MaskSuite6>() };
        // SAFETY: as above; the handles are the suite's.
        with_idle(None, 1, &mut script, || unsafe {
            let layer = idle::layer_handle(None, "app.project.layerByID(7)").unwrap();
            let mut many = 0;
            assert_eq!(suite.AEGP_GetLayerNumMasks.unwrap()(layer, &mut many), ok());
            assert_eq!(many, 2);
            let [mut first, mut second] = [std::ptr::null_mut(); 2];
            let by_index = suite.AEGP_GetLayerMaskByIndex.unwrap();
            assert_eq!(by_index(layer, 0, &mut first), ok());
            assert_eq!(by_index(layer, 1, &mut second), ok());
            assert_ne!(by_index(layer, 2, &mut std::ptr::null_mut()), ok());
            let locked = |mask| {
                let mut locked = 9;
                assert_eq!(
                    suite.AEGP_GetMaskLockState.unwrap()(mask, &mut locked),
                    ok()
                );
                locked
            };
            assert_eq!([locked(first), locked(second)], [0, 1]);
            let mut mode = 0;
            assert_eq!(suite.AEGP_GetMaskMode.unwrap()(second, &mut mode), ok());
            assert_eq!(mode as i64, ae::PF_MaskMode_SUBTRACT as i64);
            assert_eq!(suite.AEGP_SetMaskInvert.unwrap()(second, 1), ok());
            assert_eq!(suite.AEGP_DeleteMaskFromLayer.unwrap()(first), ok());
            // (The project is another one now.)
            COMPS.with_borrow_mut(Vec::clear);
            assert_ne!(suite.AEGP_GetMaskMode.unwrap()(first, &mut mode), ok());
            assert_eq!(suite.AEGP_GetMaskMode.unwrap()(second, &mut mode), ok());
            assert_eq!(suite.AEGP_SetMaskInvert.unwrap()(second, 0), ok());
            for mask in [first, second] {
                assert_eq!(suite.AEGP_DisposeMask.unwrap()(mask), ok());
            }
        });
        let changes: Vec<_> = sent.iter().filter(|s| s.contains("p.inverted")).collect();
        let place = |i: usize| format!(r#"l.property("ADBE Mask Parade").property({i})"#);
        assert!(changes[0].contains(&place(2)), "{changes:#?}");
        assert!(changes[1].contains(&place(1)), "{changes:#?}");
    }

    /// A plug-in that looks at every property of a thousand layers, and holds them all, is
    /// done at once: BAE is asked for ever more layers at a time, and says each once.
    #[test]
    fn a_large_comp_is_walked_in_no_time() {
        const LAYERS: usize = 1000;
        const EACH: u32 = 100;
        // (No other test has these.)
        let ids = 5001..5001 + LAYERS as u32;
        let tree = |id: u32| {
            let leaf = |i: u32| node(&format!("Part {i}"), StreamGroup::Leaf, Vec::new());
            let group = |g: u32| {
                let all = (0..10).map(|i| leaf(id % 7 + 10 * g + i)).collect();
                node(&format!("Group {g}"), StreamGroup::Named, all)
            };
            node(
                "ADBE AV Layer",
                StreamGroup::Named,
                (0..EACH / 10).map(group).collect(),
            )
        };
        let _one = crate::host::ONE_CALL
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        for up in [false, true] {
            let mut order: Vec<u32> = ids.clone().collect();
            if up {
                order.reverse();
            }
            let mut asked: Vec<usize> = Vec::new();
            let mut script = |source: &str| {
                let list = |text: &str| -> Vec<u32> {
                    let ids = text.split_once('[').and_then(|(_, t)| t.split_once(']'));
                    let ids = ids.map_or("", |(ids, _)| ids).split(", ");
                    ids.filter_map(|id| id.parse().ok()).collect()
                };
                let Some((_, rest)) = source.split_once(ASKS) else {
                    return Ok(String::new());
                };
                let (whole, only) = (list(rest), rest.contains("true)"));
                asked.push(whole.len());
                let layers = ids.clone().filter(|id| !only || whole.contains(id));
                let layers = layers.map(|id| layer(id, whole.contains(&id).then(|| tree(id))));
                let said = Scene {
                    layers: layers.collect(),
                    masks: Vec::new(),
                    ..scene()
                };
                Ok(serde_json::to_string(&said).unwrap())
            };
            COMPS.with_borrow_mut(Vec::clear);
            let mut held = Vec::new();
            let began = std::time::Instant::now();
            with_idle(None, 7, &mut script, || {
                for id in order {
                    let many = comp_of(id).unwrap().slot(id).unwrap().entries().len() as u32;
                    assert!(many > EACH, "{many}");
                    for index in 1..many {
                        let node = super::node(id, index).unwrap();
                        assert_eq!(found(node), Some((id, index)));
                        held.push(node);
                    }
                }
            });
            let took = began.elapsed();
            println!(
                "{} properties of {LAYERS} layers in {took:?}, asked {asked:?}",
                held.len()
            );
            assert_eq!(asked.iter().sum::<usize>(), LAYERS, "each once");
            assert!(asked.len() < 30 && asked[0] == 1, "{asked:?}");
            let kept = || nodes().numbers.keys().filter(|id| ids.contains(id)).count();
            assert_eq!(kept(), LAYERS);
            assert!(took.as_secs() < 30, "{took:?}");
            // Given back they are nowhere any more.
            held.into_iter().for_each(release);
            assert_eq!(kept(), 0);
        }
    }

    /// What plug-ins hold of a layer is forgotten with the layer.
    #[test]
    fn a_layer_takes_its_properties_with_it() {
        let _one = crate::host::ONE_CALL
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let path = |place| {
            vec![
                ("ADBE Mask Parade".to_owned(), 0),
                ("ADBE Mask Atom".to_owned(), place),
            ]
        };
        let of = |layer, place| nodes().hold(layer, path(place));
        let [first, again, second, other] = [of(3, 0), of(3, 0), of(3, 1), of(4, 0)];
        assert!(first == again && first != second && second != other);
        // The first mask goes: the second one is in its place, and nothing is the first.
        taken(second, 0);
        assert_eq!([place(first), place(second)], [None, Some((3, 0))]);
        assert_eq!(of(3, 0), second);
        // (There was a handle more.)
        release(second);
        assert_eq!(place(second), Some((3, 0)));
        nodes().forget(3);
        assert_eq!([place(second), place(other)], [None, Some((4, 0))]);
        release(other);
        assert_eq!(place(other), None);
    }

    #[test]
    fn a_path_is_a_shape_in_a_script() {
        let path = MaskPath {
            id: 1,
            name: String::new(),
            closed: false,
            inverted: false,
            mode: 1,
            vertices: vec![
                [1.0, 2.0, 0.0, -1.0, 0.5, 0.0],
                [3.0, 4.0, 0.0, 0.0, 0.0, 0.0],
            ],
            opacity: 100.0,
            feather: [0.0; 2],
            expansion: 0.0,
            linear_falloff: false,
            feathers: Vec::new(),
        };
        let script = shape(&path);
        assert!(
            script.contains("s.vertices = [[1, 2], [3, 4]];"),
            "{script}"
        );
        assert!(
            script.contains("s.outTangents = [[0.5, 0], [0, 0]];"),
            "{script}"
        );
        assert!(script.contains("s.closed = false;"), "{script}");
    }
}
