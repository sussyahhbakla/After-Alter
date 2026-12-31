//! Alt+Shift+P, S, R, T, A, L, M, F, and the Mac's Option+P …: which properties get a
//! keyframe at the current time, or lose the one there, what is selected then and
//! what is listed, as measured in AE 26.2
//! (docs/reference/ae/interaction/reveal-keys.md).

use super::reveal_keys::{listed, press_keys, solid};
use super::*;
use crate::actions::ids;

const SCALE: &str = "transform:scale";
const TURNS: [&str; 4] = [
    "transform:orientation",
    "transform:rotation_x",
    "transform:rotation_y",
    ROT,
];

fn at(h: &H, seconds: f64) {
    let info = query::comp_info(&h.stage, &h.comp).unwrap();
    h.session()
        .lock()
        .set_time(&info, Time::from_seconds(seconds));
}

fn toggle(h: &mut H, tl: &mut TimelinePanel, attr: &str) {
    let inv = Invocation::with_params(ids::TOGGLE_KEY, json!({ "attr": attr }));
    let r = h.action(tl, inv);
    // A frame before the commands have run must not lose what is selected.
    h.frame(tl, Vec::new(), Modifiers::NONE);
    h.apply(&r);
    h.frame(tl, Vec::new(), Modifiers::NONE);
}

/// How many keyframes each has.
fn count(h: &H, prim: &PrimPath, attrs: &[&str]) -> Vec<usize> {
    let keys =
        |attr: &&str| query::attr_spec(&h.stage, prim, attr).map_or(0, |s| s.keyframes.len());
    attrs.iter().map(keys).collect()
}

/// The properties selected, and how many keyframes.
fn selected(h: &H) -> (Vec<String>, usize) {
    let session = h.session();
    let s = session.lock();
    let attrs = s.selected_props.iter().map(|(_, a)| a.clone()).collect();
    (attrs, s.selected_keys.len())
}

fn select(h: &H, layers: &[&PrimPath]) {
    h.session().lock().selected_layers = layers.iter().map(|l| (*l).clone()).collect();
}

#[test]
fn a_keyframe_comes_and_goes_and_its_row_stays() {
    let (mut h, layer) = solid();
    select(&h, &[&layer]);
    at(&h, 2.0);
    let mut tl = TimelinePanel::default();
    for (only, keys, chosen) in [(false, 2, 1), (false, 1, 0), (true, 2, 1), (true, 1, 0)] {
        let params = json!({"attr": POS, "only": only});
        let r = h.action(&mut tl, Invocation::with_params(ids::TOGGLE_KEY, params));
        h.apply(&r);
        h.frame(&mut tl, Vec::new(), Modifiers::NONE);
        assert_eq!(count(&h, &layer, &[POS]), [keys]);
        assert_eq!(selected(&h), (vec![POS.to_owned()], chosen));
        assert_eq!(listed(&h, &mut tl, &layer), "Position");
    }
    // Besides what is listed.
    for (keys, attr, want) in [
        ("P", SCALE, "Position|Scale"),
        ("S", POS, "Position|Scale"),
        ("E", POS, "Gaussian Blur>|Fill>|Position"),
    ] {
        h.session().lock().reveal.clear();
        let mut tl = TimelinePanel::default();
        press_keys(&mut h, &mut tl, &[], keys);
        toggle(&mut h, &mut tl, attr);
        assert_eq!(listed(&h, &mut tl, &layer), want, "{keys}, {attr}");
        h.undo();
    }
}

/// The first of the properties decides; one step to undo, whatever they had.
#[test]
fn every_property_of_the_key_is_keyed_in_one_step() {
    let mut h = H::new();
    let layer = h.layer.clone();
    h.run(
        "attr.set",
        json!({"path": layer, "attr": "three_d", "value": {"type": "bool", "value": true}}),
    );
    h.animate(&layer, TURNS[2]);
    select(&h, &[&layer]);
    let mut tl = TimelinePanel::default();
    // Y Rotation has one here: it stays as it is, the others get one.
    toggle(&mut h, &mut tl, ROT);
    assert_eq!(count(&h, &layer, &TURNS), [1, 1, 1, 1]);
    assert_eq!(
        selected(&h),
        ([TURNS[0], TURNS[1], TURNS[3]].map(String::from).to_vec(), 3)
    );
    let rows = "Orientation|X Rotation|Y Rotation|Z Rotation";
    assert_eq!(listed(&h, &mut tl, &layer), rows);
    h.undo();
    assert_eq!(count(&h, &layer, &TURNS), [0, 0, 1, 0]);
    // Orientation has one here: the ones here go.
    h.animate(&layer, TURNS[0]);
    toggle(&mut h, &mut tl, ROT);
    assert_eq!(count(&h, &layer, &TURNS), [0, 0, 0, 0]);
    assert_eq!(
        selected(&h),
        ([TURNS[0], TURNS[2]].map(String::from).to_vec(), 0)
    );
    h.undo();
    assert_eq!(count(&h, &layer, &TURNS), [1, 0, 1, 0]);

    // Each mask.
    h.mask(&layer);
    h.mask(&layer);
    let masks = crate::masks::masks_of(&h.stage, &layer);
    toggle(&mut h, &mut tl, "mask_path");
    let keyed = |h: &H| [&masks[0], &masks[1]].map(|m| count(h, m, &["path"])[0]);
    assert_eq!(keyed(&h), [1, 1]);
    assert_eq!(selected(&h), (vec!["path".to_owned(); 2], 2));
    h.undo();
    assert_eq!(keyed(&h), [0, 0]);
    // A locked one is left as it is.
    h.run(
        "attr.set",
        json!({"path": masks[0], "attr": "locked", "value": {"type": "bool", "value": true}}),
    );
    toggle(&mut h, &mut tl, "mask_path");
    assert_eq!(keyed(&h), [0, 1]);
}

#[test]
fn a_camera_a_light_and_separated_dimensions_are_keyed_as_the_key_lists_them() {
    let mut h = H::new();
    let layer = h.layer.clone();
    h.run(
        "transform.separate_dimensions",
        json!({"layers": [layer], "separated": true}),
    );
    let (camera, light) = (h.layer("camera"), h.layer("light"));
    for (layer, attr, keyed) in [
        (
            &layer,
            POS,
            &["transform:position_x", "transform:position_y"][..],
        ),
        (
            &camera,
            "transform:anchor_point",
            &["transform:point_of_interest"][..],
        ),
        (&light, "transform:opacity", &["light:intensity"][..]),
    ] {
        select(&h, &[layer]);
        let mut tl = TimelinePanel::default();
        toggle(&mut h, &mut tl, attr);
        assert_eq!(count(&h, layer, keyed), vec![1; keyed.len()], "{attr}");
        assert_eq!(selected(&h).1, keyed.len(), "{attr}");
    }
}

/// None selected: all layers, but for the locked ones.
#[test]
fn without_a_selection_every_layer_is_keyed() {
    let mut h = H::new();
    let locked = h.layer.clone();
    let (second, first) = (h.layer("solid"), h.layer("solid"));
    h.run(
        "layer.set_attr",
        json!({"layers": [locked], "attr": "locked", "value": {"type": "bool", "value": true}}),
    );
    h.animate(&second, POS);
    select(&h, &[]);
    let mut tl = TimelinePanel::default();
    let keyed = |h: &H| [&first, &second, &locked].map(|l| count(h, l, &[POS])[0]);
    toggle(&mut h, &mut tl, POS);
    assert_eq!(keyed(&h), [1, 1, 0], "the first had none");
    assert_eq!(selected(&h).1, 1, "only the new one");
    assert_eq!(listed(&h, &mut tl, &second), "Position");
    // With its Position the first layer is selected now, so it is the only one.
    toggle(&mut h, &mut tl, POS);
    assert_eq!(keyed(&h), [0, 1, 0]);
    // The first has one here again: they all go.
    h.animate(&first, POS);
    select(&h, &[]);
    h.session().lock().selected_props.clear();
    toggle(&mut h, &mut tl, POS);
    assert_eq!(keyed(&h), [0, 0, 0]);
    // Masks: nobody has one, and nothing happens.
    select(&h, &[]);
    h.session().lock().selected_props.clear();
    let r = h.action(
        &mut tl,
        Invocation::with_params(ids::TOGGLE_KEY, json!({"attr": "mask_path"})),
    );
    assert!(r.invocations.is_empty());
}
