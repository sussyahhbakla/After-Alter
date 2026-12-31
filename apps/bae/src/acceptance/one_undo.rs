//! What the user does once is undone once, however many layers it is for: one
//! click, one key or one menu command, then one Edit ▸ Undo, and the project is
//! to the letter what it was (AE 26.2.1, measured:
//! `docs/reference/ae/interaction/undo-steps.md`).
//!
//! Random layers in a random order, at random times, and every command that is
//! for the selected layers. The same seed does the same things:
//!
//! ```text
//! BAE_ONE_UNDO_SEEDS=1..20 BAE_ONE_UNDO_ALL=1 cargo test -p bae what_is_done_once
//! ```
//!
//! `BAE_ONE_UNDO_ALL`: every command of the menus and shortcuts that may change
//! a layer, not only [`FOR_THE_LAYERS`] and some of the others.

use bae_model::{Time, Value};
use bae_ui_motion::actions::ids as motion;
use bae_ui_motion::catalog;
use egui_kittest::kittest::Queryable as _;
use serde_json::json;

use super::monkey::{Rng, difference, lines};
use super::*;

const POSITION: &str = "transform:position";

/// The commands that change every selected layer, or every selected keyframe.
const FOR_THE_LAYERS: &[&str] = &[
    motion::TOGGLE_KEY,
    motion::LAYER_SWITCH,
    motion::QUALITY,
    motion::FRAME_BLENDING,
    motion::SAMPLING,
    motion::LABEL,
    motion::BLENDING_MODE_STEP,
    motion::TRACK_MATTE,
    motion::DUPLICATE,
    motion::SPLIT,
    motion::DELETE,
    motion::ORDER,
    motion::TRIM_IN,
    motion::TRIM_OUT,
    motion::MOVE_IN,
    motion::MOVE_OUT,
    motion::STRETCH_IN,
    motion::STRETCH_OUT,
    motion::IN_TO_COMP_START,
    motion::OUT_TO_COMP_END,
    motion::NUDGE_TIME,
    motion::NUDGE_KEYS,
    motion::NUDGE_ROTATION,
    motion::NUDGE_SCALE,
    motion::NUDGE_OPACITY,
    motion::EASE,
    motion::TOGGLE_HOLD,
    motion::REVERSE_KEYS,
    motion::FLIP_HORIZONTAL,
    motion::TIME_REMAP,
    motion::TIME_REVERSE,
    motion::FREEZE_FRAME,
    motion::CUT,
];

/// Others whose names begin so are about layers too.
const ABOUT_LAYERS: &[&str] = &[
    "motion.anim.",
    "motion.edit.",
    "motion.effect.",
    "motion.layer.",
    "motion.timeline.",
];

/// What of those asks for a file, looks at something or takes its time.
const LEAVE_ALONE: &[&str] = &[
    "apply", "browse", "cache", "copy", "import", "manage", "open", "original", "purge", "reveal",
    "save", "select", "stereo", "template", "track", "warp", "zoom",
];

fn run(h: &mut Ui, id: &str, params: serde_json::Value) {
    let inv = Invocation::with_params(id, params);
    let outcome = h.state_mut().doc.run(&inv);
    assert!(matches!(outcome, Outcome::Changed), "{id}: {outcome:?}");
}

/// Six layers that differ in what the commands go by: kind, times, blending
/// mode, a mask, and keyframes: some have one at 1 s, some elsewhere, some none.
fn scene(h: &mut Ui) {
    let solid = "motion.layer.new.solid";
    comp_with(
        h,
        &[
            solid,
            "motion.layer.new.text",
            "shape:rect",
            solid,
            "motion.layer.new.null",
            solid,
        ],
    );
    let layers = h.state().layers();
    assert_eq!(layers.len(), 6);
    let modes = ["normal", "add", "multiply", "normal", "normal", "screen"];
    for (i, (layer, mode)) in layers.iter().zip(modes).enumerate() {
        let later = Time::from_seconds(0.2 * i as f64);
        if later > Time::ZERO {
            run(
                h,
                "layer.shift_time",
                json!({"layers": [layer], "delta": later}),
            );
        }
        if mode != "normal" {
            let mode = json!({"type": "enum", "value": mode});
            let params = json!({"layers": [layer], "attr": "blend_mode", "value": mode});
            run(h, "layer.set_attr", params);
        }
    }
    for (layer, seconds) in [(0, 1.0), (1, 2.0), (3, 1.0), (3, 3.0)] {
        let path = &layers[layer];
        let at = Time::from_seconds(seconds);
        let time = bae_motion::query::to_key_time(h.state().stage(), path, at);
        let value = Value::Vec3([seconds * 50.0, 80.0, 0.0]);
        let edit = json!({"path": path, "attr": POSITION, "time": time, "value": value});
        run(
            h,
            "attr.set_many",
            json!({"edits": [edit], "auto_key": true}),
        );
    }
    run(
        h,
        "effect.apply",
        json!({"layers": [layers[0], layers[3]], "match_name": "ADBE Gaussian Blur 2"}),
    );
    settle(h);
}

/// Nothing open, nothing edited.
fn at_rest(h: &mut Ui) {
    for _ in 0..2 {
        key(h, Modifiers::NONE, Key::Escape);
    }
    if h.state().is_playing() {
        key(h, Modifiers::NONE, Key::Space);
    }
}

/// Selects some layers, two at least, in a random order, sometimes their
/// keyframes, and goes to a random time.
fn choose(h: &mut Ui, rng: &mut Rng, keys: bool) {
    let mut left = h.state().layers();
    let some = 2 + rng.below(left.len() - 1);
    let chosen: Vec<PrimPath> = (0..some)
        .map(|_| left.remove(rng.below(left.len())))
        .collect();
    let stage = h.state().stage();
    let mut selected = Vec::new();
    for layer in chosen.iter().filter(|_| keys) {
        let spec = bae_motion::query::attr_spec(stage, layer, POSITION);
        for time in spec.iter().flat_map(|a| a.keyframes.keys()) {
            selected.push(bae_motion::KeyRef::new(layer.clone(), POSITION, *time));
        }
    }
    let comp = h.state().active_comp().expect("a comp");
    let info = bae_motion::query::comp_info(stage, &comp).expect("a comp");
    let at = Time::from_seconds(*rng.of(&[0.0, 1.0, 1.0, 2.2]));
    {
        let session = h.state().session();
        let mut s = session.lock();
        s.selected_groups.clear();
        s.selected_effects.clear();
        s.selected_props.clear();
        s.selected_layers = chosen;
        s.selected_keys = selected;
        s.set_time(&info, at);
    }
    settle(h);
}

/// What `act` changes, one Edit ▸ Undo takes back, and Redo brings again. The
/// name of the step; `None`: it changed nothing.
fn undone_once(h: &mut Ui, act: impl FnOnce(&mut Ui)) -> Result<Option<String>, String> {
    h.state_mut().doc.clear_undo();
    let before = lines(h.state().stage());
    act(h);
    settle(h);
    if dialog_open(h) {
        // OK: what the dialog does is done once as well.
        key(h, Modifiers::NONE, Key::Enter);
        settle(h);
    }
    at_rest(h);
    let after = lines(h.state().stage());
    let name = h.state().doc.undo_state().0;
    if after == before {
        return match name {
            None => Ok(None),
            Some(name) => Err(format!("changed nothing, but left “{name}” to undo")),
        };
    }
    let undo = |h: &mut Ui| {
        h.state_mut().dispatch(Invocation::new(ids::UNDO));
        frame(h);
        lines(h.state().stage())
    };
    let mut times = 1;
    let mut now = undo(h);
    while now != before && times < 12 && h.state().doc.undo_state().0.is_some() {
        now = undo(h);
        times += 1;
    }
    if let Some(how) = difference(&before, &now) {
        // (The scene is not what it was: nothing after this counts.)
        panic!("“{name:?}” is not undone: it leaves the project {how}");
    }
    if times != 1 || h.state().doc.undo_state().0.is_some() {
        return Err(format!("takes {times} undos, the last of them of {name:?}"));
    }
    h.state_mut().dispatch(Invocation::new(ids::REDO));
    frame(h);
    if let Some(how) = difference(&after, &lines(h.state().stage())) {
        return Err(format!("redo is not what it was: {how}"));
    }
    if undo(h) != before {
        return Err("undone again it is not what it was".into());
    }
    Ok(name)
}

/// Every command of the menus and the shortcuts that may be for layers, those
/// of [`FOR_THE_LAYERS`] first.
fn commands(h: &Ui) -> (Vec<Invocation>, Vec<Invocation>) {
    let parsed = |params: &str| match params {
        "" => serde_json::Value::Null,
        params => serde_json::from_str(params).expect("the catalog's params"),
    };
    let shortcuts = catalog::keys().iter().filter(|k| k.status.works());
    let mut all: Vec<Invocation> = shortcuts
        .map(|k| Invocation::with_params(k.action, parsed(k.params)))
        .collect();
    all.extend(h.state().menu_items().into_iter().map(|i| i.invocation));
    let mut seen = std::collections::BTreeSet::new();
    all.retain(|i| {
        let about = FOR_THE_LAYERS.contains(&i.id.as_str())
            || ABOUT_LAYERS.iter().any(|a| i.id.starts_with(a))
                && !LEAVE_ALONE.iter().any(|no| i.id.contains(no));
        about && seen.insert(format!("{} {}", i.id, i.params))
    });
    all.into_iter()
        .partition(|i| FOR_THE_LAYERS.contains(&i.id.as_str()))
}

fn seeds() -> std::ops::Range<u64> {
    let told = std::env::var("BAE_ONE_UNDO_SEEDS").ok();
    let told = told.as_deref().and_then(|s| s.split_once(".."));
    told.map_or(1..2, |(a, b)| a.parse().unwrap()..b.parse().unwrap())
}

/// What the Animation menu adds to two texts at once is undone at once: an animator for each, or
/// a part of the one something is selected in.
#[test]
fn what_two_texts_get_is_undone_once() {
    use bae_motion::text_animators::{animators_of, selectors_of};
    use bae_ui_motion::session::group_id;
    let mut h = gui();
    let text = "motion.layer.new.text";
    comp_with(&mut h, &[text, text]);
    let texts = h.state().layers();
    let added = [
        (motion::ADD_TEXT_SELECTOR, json!({"selector": "wiggly"})),
        (motion::ANIMATE_TEXT, json!({"property": "opacity"})),
    ];
    let select = |h: &mut Ui, animators: bool| {
        let stage = h.state().stage();
        let all = texts.iter().flat_map(|l| animators_of(stage, l));
        let groups = all.filter(|_| animators).filter_map(|a| group_id(&a));
        let groups: Vec<String> = groups.collect();
        let session = h.state().session();
        let mut s = session.lock();
        s.selected_layers = texts.clone();
        s.selected_props.clear();
        s.selected_keys.clear();
        s.selected_groups = groups;
    };
    let choose = |h: &mut Ui, (id, params): &(&str, serde_json::Value)| {
        h.state_mut()
            .dispatch(Invocation::with_params(*id, params.clone()));
    };
    for what in &added {
        select(&mut h, false);
        let name = undone_once(&mut h, |h| choose(h, what)).unwrap();
        assert!(name.is_some(), "{what:?} did nothing");
    }
    // Into the animators there are.
    select(&mut h, false);
    choose(
        &mut h,
        &(motion::ANIMATE_TEXT, json!({"property": "scale"})),
    );
    settle(&mut h);
    for what in &added {
        select(&mut h, true);
        let name = undone_once(&mut h, |h| {
            choose(h, what);
            settle(h);
            for text in &texts {
                let stage = h.state().stage();
                let animators = animators_of(stage, text);
                assert_eq!(animators.len(), 1, "{what:?}");
                let more = selectors_of(stage, &animators[0]).len() == 2
                    || bae_motion::query::attr_spec(stage, &animators[0], "animator:opacity")
                        .is_some();
                assert!(more, "{what:?}");
            }
        });
        assert!(name.unwrap().is_some());
    }
}

#[test]
fn what_is_done_once_to_several_layers_is_undone_once() {
    let all = std::env::var_os("BAE_ONE_UNDO_ALL").is_some();
    let mut faults = Vec::new();
    let mut names = std::collections::BTreeMap::new();
    let mut h = gui();
    scene(&mut h);
    let (always, mut others) = commands(&h);
    for id in FOR_THE_LAYERS {
        assert!(always.iter().any(|i| i.id == *id), "{id} is in no menu");
    }
    for seed in seeds() {
        let mut rng = Rng(seed);
        let mut todo = always.clone();
        if all {
            todo.extend(others.iter().cloned());
        } else {
            for _ in 0..12 {
                todo.push(others.swap_remove(rng.below(others.len())));
            }
        }
        for inv in todo {
            at_rest(&mut h);
            let of_keys = ["key", "ease", "hold"].iter().any(|k| inv.id.contains(k));
            let keys = of_keys && inv.id != motion::TOGGLE_KEY;
            choose(&mut h, &mut rng, keys);
            let what = format!("{} {}", inv.id, inv.params);
            let selected = h.state().selected_layers();
            let selected: Vec<_> = selected.iter().map(|l| h.state().name(l)).collect();
            match undone_once(&mut h, |h| h.state_mut().dispatch(inv)) {
                Ok(name) => {
                    names.insert(what, name);
                }
                Err(how) => faults.push(format!("{what} of {selected:?}: {how}")),
            }
        }
    }
    println!("{names:#?}");
    let did = names.values().flatten().count();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    assert!(did > FOR_THE_LAYERS.len(), "only {did} did anything");
    // AE's names for what BAE does with several commands. (The layers have no sound and no
    // masks: the keys for those do nothing, and leave nothing to undo.)
    let named = |params: serde_json::Value| {
        let what = format!("{} {params}", motion::TOGGLE_KEY);
        names[&what].as_deref()
    };
    assert_eq!(named(json!({"attr": POSITION})), Some("Toggle Keyframes"));
    assert_eq!(named(json!({"attr": "audio:levels"})), None);
}

fn key_times(h: &Ui, layers: &[PrimPath]) -> Vec<Vec<f64>> {
    let stage = h.state().stage();
    let of = |l: &PrimPath| {
        let spec = bae_motion::query::attr_spec(stage, l, POSITION);
        let keys = spec.iter().flat_map(|a| a.keyframes.keys());
        keys.map(|t| bae_motion::query::to_comp_time(stage, l, *t).as_seconds())
            .collect()
    };
    layers.iter().map(of).collect()
}

/// Alt+Shift+P on layers that differ: the one selected first decides (AE).
#[test]
fn the_layer_selected_first_says_whether_keyframes_come_or_go() {
    let mut h = gui();
    comp_with(&mut h, &["motion.layer.new.null"; 3]);
    let layers = h.state().layers();
    let comp = h.state().active_comp().unwrap();
    let info = bae_motion::query::comp_info(h.state().stage(), &comp).unwrap();
    // (Where the keyframes are, which layers are selected, where they are then.)
    let (none, here, elsewhere) = (vec![], vec![1.0], vec![2.0]);
    let both = vec![1.0, 2.0];
    let cases = [
        ([&none, &none, &none], [0, 1, 2], [&here, &here, &here]),
        ([&here, &none, &none], [0, 1, 2], [&none, &none, &none]),
        ([&here, &none, &none], [2, 1, 0], [&here, &here, &here]),
        ([&elsewhere, &here, &none], [0, 1, 2], [&both, &here, &here]),
        (
            [&here, &elsewhere, &none],
            [0, 1, 2],
            [&none, &elsewhere, &none],
        ),
    ];
    for (keys, order, want) in cases {
        for (layer, times) in layers.iter().zip(keys) {
            for t in times {
                let value = Value::Vec3([*t, 0.0, 0.0]);
                let at = Time::from_seconds(*t);
                let edit = json!({"path": layer, "attr": POSITION, "time": at, "value": value});
                run(
                    &mut h,
                    "attr.set_many",
                    json!({"edits": [edit], "auto_key": true}),
                );
            }
        }
        {
            let session = h.state().session();
            let mut s = session.lock();
            s.selected_layers = order.map(|i| layers[i].clone()).to_vec();
            s.set_time(&info, Time::from_seconds(1.0));
        }
        settle(&mut h);
        let mut after = Vec::new();
        let name = undone_once(&mut h, |h| {
            key(h, Modifiers::ALT | Modifiers::SHIFT, Key::P);
            after = key_times(h, &layers);
        });
        assert_eq!(name, Ok(Some("Toggle Keyframes".to_owned())));
        assert_eq!(
            after,
            want.map(|w| w.clone()),
            "{keys:?} selected {order:?}"
        );
        let there: Vec<_> = (layers.iter().zip(keys))
            .filter(|(_, k)| !k.is_empty())
            .collect();
        for (layer, _) in there {
            let params = json!({"path": layer, "attr": POSITION, "animated": false, "time": 0});
            run(&mut h, "attr.set_animated", params);
        }
    }
}

/// Three layers selected, the stopwatch of one of them clicked in the Timeline.
#[test]
fn a_stopwatch_answers_for_every_selected_layer_in_one_step() {
    let mut h = gui();
    comp_with(&mut h, &["motion.layer.new.null"; 3]);
    let layers = h.state().layers();
    h.state().session().lock().selected_layers = layers.clone();
    settle(&mut h);
    key(&mut h, Modifiers::NONE, Key::P);
    let name = h.state().name(&layers[1]);
    for on in [true, false] {
        let mut animated = Vec::new();
        let step = undone_once(&mut h, |h| {
            let stopwatch = h
                .query_all_by(|n| {
                    n.label().is_some_and(|l| {
                        l.contains(&format!("“{name}”")) && l.ends_with("Time-Vary Stopwatch")
                    })
                })
                .next()
                .expect("Position's stopwatch")
                .rect()
                .center();
            click_at(h, stopwatch);
            settle(h);
            animated = key_times(h, &layers)
                .iter()
                .map(|k| !k.is_empty())
                .collect();
        });
        let ae = ["Disable Stop Watch(es)", "Enable Stop Watch(es)"][usize::from(on)];
        assert_eq!(step, Ok(Some(ae.to_owned())));
        assert_eq!(animated, [on; 3]);
        // Undone: on, to be turned off next.
        h.state_mut().dispatch(Invocation::new(ids::REDO));
        settle(&mut h);
    }
}

/// Somebody locks one of three layers in the moment between the key and what
/// it does: the others change, the status bar says which did not, and one Undo
/// takes back what was done.
#[test]
fn a_layer_locked_meanwhile_does_not_keep_the_others() {
    let mut h = gui();
    comp_with(&mut h, &["motion.layer.new.null"; 3]);
    let layers = h.state().layers();
    let comp = h.state().active_comp().unwrap();
    let info = bae_motion::query::comp_info(h.state().stage(), &comp).unwrap();
    {
        let session = h.state().session();
        let mut s = session.lock();
        s.selected_layers = layers.clone();
        s.set_time(&info, Time::from_seconds(1.0));
    }
    settle(&mut h);
    let starts = |h: &Ui| -> Vec<f64> {
        let stage = h.state().stage();
        let of = |l| {
            bae_motion::query::layer_timing(stage, l)
                .in_point
                .as_seconds()
        };
        layers.iter().map(of).collect()
    };
    // Stretch In Point to Current Time asks for each; before that is done, the
    // second layer is locked.
    h.state_mut().dispatch(Invocation::new(motion::STRETCH_IN));
    let locked = json!({"type": "bool", "value": true});
    let params = json!({"layers": [layers[1]], "attr": "locked", "value": locked});
    run(&mut h, "layer.set_attr", params);
    let before = lines(h.state().stage());
    settle(&mut h);
    assert_eq!(starts(&h), [1.0, 0.0, 1.0]);
    let name = h.state().name(&layers[1]);
    let notice = &h.state().status.notice;
    assert!(notice.contains(&name), "says which was locked: {notice:?}");
    h.state_mut().dispatch(Invocation::new(ids::UNDO));
    settle(&mut h);
    assert_eq!(difference(&before, &lines(h.state().stage())), None);
}
