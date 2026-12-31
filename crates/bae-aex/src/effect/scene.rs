//! A comp as plug-ins are told of it while nothing of it is drawn: in idle time, for a command
//! of theirs in the menus, and once they changed the project while the user works with them.
//! It is asked for with a script ([`Scene`]), and is what an effect in the comp is told.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use bae_aex_host::definitions::{each, param_streams};
use bae_aex_host::ipc::{LayerKind, MASK_MODES, Scene, SceneMask};
use bae_model::{PrimPath, PrimType, Stage, Time, Value};
use bae_plugin::AppEffectRegistries;
use bae_render::AnimEvaluator;
use bae_render::effect::LayerDetail;
use bae_render::graph::CompFrames;

use super::{comp_info, told_layers};

/// What the effects of a project are.
static REGISTRIES: OnceLock<AppEffectRegistries> = OnceLock::new();

pub(crate) fn knows(registries: &AppEffectRegistries) {
    let _ = REGISTRIES.set(registries.clone());
}

/// The comp that was asked about last, as it was worked out: who looks at its layers asks again
/// and again.
struct Last {
    /// The document's state, the comp, and its time.
    of: (u64, PrimPath, Time),
    drawn: bae_render::RenderComp,
    evaluator: AnimEvaluator,
}

thread_local! {
    static LAST: RefCell<Option<Last>> = const { RefCell::new(None) };
}

/// Comp `comp` at `time`: all of its layers `whole` (by AE's ids) and of those they hang on but
/// their pictures, and where and when the others are, unless there are to be `only` these.
/// `base`: the project's folder.
pub fn of(
    stage: &Stage,
    comp: &PrimPath,
    time: Time,
    base: Option<PathBuf>,
    whole: &[u32],
    only: bool,
) -> Result<Scene, String> {
    let of = (stage.revision(), comp.clone(), time);
    let last = LAST.take().filter(|last| last.of == of);
    let mut last = match last {
        Some(last) => last,
        None => {
            let mut evaluator = AnimEvaluator::new(base);
            // (No layer of it needs a picture.)
            let drawn = evaluator.evaluate_around(stage, comp, time, comp);
            Last {
                of,
                drawn: drawn.map_err(|e| e.to_string())?,
                evaluator,
            }
        }
    };
    let scene = told(stage, comp, time, &mut last, whole, only);
    LAST.set(Some(last));
    scene
}

fn told(
    stage: &Stage,
    comp: &PrimPath,
    time: Time,
    last: &mut Last,
    whole: &[u32],
    only: bool,
) -> Result<Scene, String> {
    let mut frames = bae_render::eval::EvaluatorFrames {
        stage,
        evaluator: &mut last.evaluator,
    };
    let facts = frames.comp_facts(comp).ok_or("no such composition")?;
    let mut layers = bae_render::graph::scene_layers(&last.drawn, None, LayerDetail::Facts);
    for l in &mut layers {
        l.ae_id = frames.ae_id(&l.path);
    }
    // Those that are asked for, and their parents, on which it depends where they go.
    let mut all_of = HashSet::new();
    let asked = layers
        .iter()
        .filter(|l| l.ae_id.is_some_and(|id| whole.contains(&id)));
    for l in asked {
        let mut path = Some(l.path.clone());
        while let Some(layer) = path.filter(|layer| all_of.insert(layer.clone())) {
            let parent = stage.prim(&layer);
            path = parent.and_then(|l| l.value("parent")?.as_prim_ref().cloned());
        }
    }
    for l in layers.iter_mut().filter(|l| all_of.contains(&l.path)) {
        l.properties = frames.layer_properties(&l.path, time);
        l.facts = frames.layer_facts(&l.path).map(Arc::new);
        l.curves = frames.layer_curves(&l.path).map(Arc::new);
        l.tree = frames.layer_tree(&l.path, time).map(Arc::new);
        l.active = (l.in_point..l.out_point).contains(&time);
        for p in &mut l.properties {
            if let Some(e) = &mut p.expression {
                e.value = frames.expressed(&l.path, p.attr, time);
            }
        }
    }
    let mut told = told_layers(REGISTRIES.get(), 1.0, &layers, true);
    // (Who asks may not have been told of them in a frame.)
    each(&mut told, &mut |d| {
        d.params = d.effect.as_deref().map(param_streams);
    });
    let mut masks = Vec::new();
    for (told, l) in told.iter_mut().zip(&layers) {
        if all_of.contains(&l.path) {
            let of = masks_of(stage, &l.path);
            masks.extend((!of.is_empty()).then_some((told.id, of)));
        } else {
            // (Where nothing is drawn, what is drawn does not say what it is.)
            let kind = stage.prim(&l.path);
            let kind = kind.and_then(|p| p.value("kind").and_then(Value::as_str));
            told.kind = match kind {
                Some("camera") => LayerKind::Camera,
                Some("light") => LayerKind::Light,
                Some("text") => LayerKind::Text,
                Some("shape") => LayerKind::Shape,
                _ => told.kind,
            };
        }
    }
    if only {
        // (Not before: they name others by their ids.)
        let mut paths = layers.iter();
        told.retain(|_| paths.next().is_some_and(|l| all_of.contains(&l.path)));
    }
    Ok(Scene {
        comp: comp_info(&facts, 1.0),
        time: time.as_seconds(),
        masks,
        layers: told,
    })
}

/// What the property tree of `layer` does not say of its masks, in its order.
fn masks_of(stage: &Stage, layer: &PrimPath) -> Vec<SceneMask> {
    let Ok(folder) = layer.child("masks") else {
        return Vec::new();
    };
    let one = |path: PrimPath| {
        let view = stage.prim(&path)?;
        if !view.is_a(&PrimType::MASK) {
            return None;
        }
        let token = |attr: &str| {
            let value = view.value(attr);
            value.and_then(Value::as_str).unwrap_or_default().to_owned()
        };
        let on = |attr: &str| view.value(attr).and_then(Value::as_bool) == Some(true);
        let place = |token: String, all: &[&str], other: usize| {
            all.iter().position(|t| *t == token).unwrap_or(other) as u8
        };
        Some(SceneMask {
            name: match token("name") {
                name if name.is_empty() => path.name().to_owned(),
                name => name,
            },
            mode: place(token("mode"), &MASK_MODES, 1),
            inverted: on("inverted"),
            locked: on("locked"),
            roto_bezier: on("roto_bezier"),
            linear_falloff: token("feather_falloff") == "linear",
            blur: place(token("motion_blur"), &["same_as_layer", "off", "on"], 0),
            color: match view.value("color") {
                Some(Value::Color([r, g, b, _])) => [*r, *g, *b],
                _ => [1.0, 1.0, 0.0],
            },
        })
    };
    stage
        .children(&folder)
        .into_iter()
        .filter_map(one)
        .collect()
}
