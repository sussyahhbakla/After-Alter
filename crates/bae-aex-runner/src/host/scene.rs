//! A comp of the project while nothing of it is drawn ([`Scene`]): as a frame of it would have
//! it, so that the suites read it like one.

use std::collections::HashMap;

use bae_aex_host::ipc::{Scene, SceneMask};

use super::*;

/// What a frame has besides, when nothing is drawn.
pub(crate) struct Still {
    /// The comp's item.
    pub(crate) comp: u32,
    masks: HashMap<u32, Vec<SceneMask>>,
    /// Where its layers are in it, by their ids.
    places: HashMap<u32, usize>,
}

impl Still {
    /// Which layer of the comp `id` is.
    pub(super) fn place(&self, id: u32) -> Option<usize> {
        self.places.get(&id).copied()
    }
}

/// So many other times of a comp are kept.
const MOST: usize = 40;

impl FrameCall {
    /// A frame of nothing: `comp` around a layer of its size that is no layer of it.
    pub(super) fn bare(when: When, comp: Vec<CompSlot>, layers: *const [CompLayer]) -> FrameCall {
        // SAFETY: all-zero is a valid PF_EffectWorld.
        let world = || unsafe { std::mem::zeroed::<ae::PF_EffectWorld>() };
        FrameCall {
            module: std::ptr::null(),
            when,
            instance: 0,
            animation: Animation::default(),
            curves: std::sync::OnceLock::new(),
            values: Vec::new(),
            comp_info: None,
            shutter: None,
            ocio: None,
            masks: Vec::new(),
            defs: Vec::new(),
            input: world(),
            output: world(),
            checkouts: Vec::new(),
            parts: Vec::new(),
            then: Vec::new(),
            whole: None,
            others: Vec::new(),
            layer_ids: Vec::new(),
            apart: Vec::new(),
            all: None,
            input_asked: None,
            asks_whole: false,
            wanted: Vec::new(),
            asked_values: std::sync::Mutex::default(),
            masks_move: false,
            moments: Vec::new(),
            moments_wanted: Vec::new(),
            arbitrary: Vec::new(),
            comp,
            default_camera: None,
            renders: Vec::new(),
            renders_wanted: Vec::new(),
            renders_read: Vec::new(),
            mixed: None,
            missed: 0,
            place: None,
            beside: Vec::new(),
            called: Vec::new(),
            layers,
            sounds: Vec::new(),
            heard: Vec::new(),
            handed: Vec::new(),
            sounds_wanted: Vec::new(),
            layers_wanted: None,
            ahead: false,
            queue_rendering: false,
            told_old: false,
            rendering: false,
            read: Vec::new(),
            late: false,
            still: None,
        }
    }

    /// The comp `scene` says.
    pub(crate) fn of_scene(mut scene: Scene) -> FrameCall {
        tree::learn(&mut scene.layers);
        let info = &scene.comp;
        let [scale, step] = info.frame_rate.map(|n| n.max(1));
        let when = When {
            at: FrameTime {
                time: (scene.time * f64::from(scale)).round() as i32,
                step: step as i32,
                scale,
            },
            scale: 1.0,
            layer: LayerInfo {
                start: 0.0,
                in_point: 0.0,
                out_point: info.duration,
                stretch: 1.0,
                draft: false,
                pixel_aspect: info.pixel_aspect,
                duration: info.duration,
                adjustment: false,
                three_d: false,
                solid: false,
                bounds: [0.0, 0.0, f64::from(info.width), f64::from(info.height)],
                comp_background: info.background,
                to_world: None,
                kind: LayerKind::Av,
                // (No layer has it.)
                id: 0,
            },
            linear: false,
            asked: None,
        };
        let layers = scene.layers.iter();
        let slots = layers.map(|l| comp_slot_at(&when, scene.time, l)).collect();
        let none: &[CompLayer] = &[];
        let mut frame = FrameCall::bare(when, slots, none);
        let ids = scene.layers.iter().map(|l| l.id);
        frame.still = Some(Still {
            comp: info.id,
            masks: scene.masks.into_iter().collect(),
            places: ids.zip(0..).collect(),
        });
        frame.comp_info = Some(scene.comp);
        frame
    }

    /// The comp's item, when nothing of it is drawn.
    pub(crate) fn still_comp(&self) -> Option<u32> {
        self.still.as_ref().map(|s| s.comp)
    }

    /// The comp's layers, when nothing of it is drawn, the top one first.
    pub(crate) fn still_layers(&self) -> impl Iterator<Item = u32> {
        self.comp.iter().map(|s| s.when.layer.id)
    }

    /// Layer `id` is one of the comp itself, not of one in it.
    pub(crate) fn has(&self, id: u32) -> bool {
        self.still.as_ref().is_some_and(|s| s.place(id).is_some())
    }

    /// BAE says all of more of its layers, which stay where they are: plug-ins have handles to
    /// them.
    pub(crate) fn tell_more(&mut self, mut more: Scene) {
        tree::learn(&mut more.layers);
        let Some(still) = &mut self.still else {
            return;
        };
        for l in &more.layers {
            let Some(slot) = still.place(l.id).and_then(|at| self.comp.get_mut(at)) else {
                continue;
            };
            let CompSlot {
                when: _,
                effects,
                streams,
                keys,
                facts,
                tree,
                text_outlines,
                nested,
            } = comp_slot_at(&self.when, more.time, l);
            (slot.effects, slot.streams, slot.keys) = (effects, streams, keys);
            (slot.facts, slot.tree) = (facts, tree);
            (slot.text_outlines, slot.nested) = (text_outlines, nested);
        }
        still.masks.extend(more.masks);
    }

    /// What the property tree does not say of the masks of layer `id`.
    pub(crate) fn mask_facts(&self, id: u32) -> &[SceneMask] {
        let still = self.still.as_ref();
        still
            .and_then(|s| s.masks.get(&id))
            .map_or(&[], Vec::as_slice)
    }

    /// The masks of layer `id`, any of the comp's, as its property tree and [`Self::mask_facts`]
    /// say them.
    pub(crate) fn masks_of(&self, id: u32) -> Vec<MaskPath> {
        let Some(slot) = self.slot(id) else {
            return Vec::new();
        };
        let tree = slot.entries();
        let parade = tree.iter().find(|e| e.match_name == *"ADBE Mask Parade");
        let masks = parade.map_or(&[][..], |p| &p.children);
        let one = |(i, at): (usize, &u32)| {
            let parts = &tree[*at as usize].children;
            let part = |name: &str| {
                let mut parts = parts.iter().map(|c| &tree[*c as usize]);
                parts.find(|e| e.match_name == *name)
            };
            let value = |name: &str| part(name).map_or([0.0; 4], |e| e.value);
            let path = part("ADBE Mask Shape").and_then(|e| e.path.as_ref());
            let fact = self.mask_facts(id).get(i).cloned().unwrap_or_default();
            MaskPath {
                id: i as u32 + 1,
                name: fact.name,
                closed: path.is_none_or(|p| p.closed),
                inverted: fact.inverted,
                mode: fact.mode,
                vertices: path.map_or_else(Vec::new, |p| p.vertices.clone()),
                opacity: value("ADBE Mask Opacity")[0],
                feather: [0, 1].map(|k| value("ADBE Mask Feather")[k]),
                expansion: value("ADBE Mask Offset")[0],
                linear_falloff: fact.linear_falloff,
                feathers: path.map_or_else(Vec::new, |p| p.feathers.clone()),
            }
        };
        masks.iter().enumerate().map(one).collect()
    }

    /// Layer `layer` at comp second `t`, where nothing is drawn: BAE is asked for it at once.
    pub(super) fn moment_of_still(&mut self, t: f64, layer: u32) -> Option<()> {
        let comp = self.still.as_ref()?.comp;
        let mut scene = crate::aegp::scene_at(comp, t, layer)?;
        tree::learn(&mut scene.layers);
        let layers = scene.layers.iter();
        let comp = layers.map(|l| comp_slot_at(&self.when, t, l)).collect();
        if self.moments.len() == MOST {
            self.moments.remove(0);
        }
        self.moments.push(Moment {
            time: t,
            of: Some(layer),
            comp,
            masks: Vec::new(),
        });
        Some(())
    }
}
