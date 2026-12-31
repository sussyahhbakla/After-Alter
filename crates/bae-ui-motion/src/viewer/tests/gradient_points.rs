//! The ends and the highlight of a selected shape's gradients, dragged in the viewer as in After
//! Effects 26.2.1 (`docs/reference/ae/interaction/tool-fill-stroke.md`).

use super::*;

/// A shape layer in the middle of the comp, its group and its gradient fill from -40, -20 to
/// 60, 40.
fn gradient(h: &mut H, kind: &str) -> (PrimPath, PrimPath, PrimPath) {
    let comp = h.comp.clone();
    let fill = json!({"color": [1.0, 1.0, 1.0, 1.0], "paint": kind});
    let shape = json!({"comp": comp, "kind": "rect", "position": [0.0, 0.0],
                       "size": [100.0, 100.0], "fill": fill});
    let out = h.run("shape.add", shape);
    let (layer, group) = (path(&out["layer"]), path(&out["group"]));
    let item = h.stage.children(&group.child("contents").unwrap())[1].clone();
    for (attr, at) in [("start_point", [-40.0, -20.0]), ("end_point", [60.0, 40.0])] {
        let value = Value::Vec2(at);
        h.run(
            "attr.set",
            json!({"path": item, "attr": attr, "value": value}),
        );
    }
    h.select(&[&layer]);
    h.tools().lock().set(Tool::Selection);
    (layer, group, item)
}

/// Drags from one place of the layer to another; the number of commands it makes.
fn drag(h: &mut H, from: [f64; 2], to: [f64; 2], mods: Modifiers) -> usize {
    let (from, to) = (
        (320.0 + from[0], 180.0 + from[1]),
        (320.0 + to[0], 180.0 + to[1]),
    );
    h.frame(Vec::new(), Modifiers::NONE);
    h.drag_to(from, to, mods);
    let r = h.release(to, mods);
    h.apply(&r);
    r.invocations.len()
}

#[test]
fn the_ends_of_a_gradient_are_dragged() {
    let mut h = H::new();
    let (layer, group, item) = gradient(&mut h, "linear_gradient");
    let ends = |h: &H| ["start_point", "end_point"].map(|a| vec2v(h.value(&item, a)));
    let position = h.value(&layer, "transform:position");
    h.session().lock().selected_groups = vec![crate::session::group_id(&group).unwrap()];
    // Not to where the pointer is, but by as much; caught beside the dot, too.
    let made = drag(&mut h, [65.0, 40.0], [85.0, 10.0], Modifiers::NONE);
    assert_eq!(made, 1, "one undo step");
    assert!(close(ends(&h)[1], [80.0, 10.0]), "{:?}", ends(&h));
    h.stage.undo(&h.author).unwrap();
    drag(&mut h, [-40.0, -20.0], [-70.0, -30.0], Modifiers::NONE);
    assert!(close(ends(&h)[0], [-70.0, -30.0]), "{:?}", ends(&h));
    h.stage.undo(&h.author).unwrap();
    drag(&mut h, [60.0, 40.0], [100.0, 50.0], Modifiers::SHIFT);
    assert!(close(ends(&h)[1], [100.0, 40.0]), "{:?}", ends(&h));
    h.stage.undo(&h.author).unwrap();
    assert_eq!(h.value(&layer, "transform:position"), position);
    // With the layer alone selected there is nothing to catch.
    h.session().lock().selected_groups.clear();
    drag(&mut h, [60.0, 40.0], [80.0, 40.0], Modifiers::NONE);
    assert!(close(ends(&h)[1], [60.0, 40.0]), "{:?}", ends(&h));
}

/// The ring turns and lengthens the highlight, up to the end of the gradient.
#[test]
fn the_highlight_of_a_radial_gradient_is_dragged() {
    let mut h = H::new();
    let (_, group, item) = gradient(&mut h, "radial_gradient");
    h.session().lock().selected_groups = vec![crate::session::group_id(&group).unwrap()];
    let is = |h: &H, want: [f64; 2]| {
        let of = |attr| h.value(&item, attr).unwrap().as_f64().unwrap();
        let got = ["highlight_length", "highlight_angle"].map(of);
        let near = (0..2).all(|i| (got[i] - want[i]).abs() < 0.01);
        assert!(near, "{got:?}, not {want:?}");
    };
    // The dot is over the ring's middle: beside it, the ring is caught.
    let made = drag(&mut h, [-30.0, -20.0], [20.0, 10.0], Modifiers::NONE);
    assert_eq!(made, 1);
    is(&h, [50.0, 0.0]);
    for (attr, v) in [("highlight_length", 50.0), ("highlight_angle", 90.0)] {
        let value = Value::Float(v);
        h.run(
            "attr.set",
            json!({"path": item, "attr": attr, "value": value}),
        );
    }
    // From -70, 30: as After Effects has it.
    drag(&mut h, [-70.0, 30.0], [-50.0, 30.0], Modifiers::NONE);
    is(&h, [43.7237, 70.3462]);
    h.stage.undo(&h.author).unwrap();
    drag(&mut h, [-70.0, 30.0], [-200.0, 120.0], Modifiers::NONE);
    is(&h, [100.0, 107.8503]);
    h.stage.undo(&h.author).unwrap();
    drag(&mut h, [-70.0, 30.0], [-50.0, 50.0], Modifiers::SHIFT);
    is(&h, [60.6339, 0.0]);
}

/// A locked layer has nothing to catch, and a drag that ends without a place, or because its
/// gradient is no longer selected, leaves no preview behind.
#[test]
fn a_gradient_is_let_go_of_cleanly() {
    let mut h = H::new();
    let (layer, group, item) = gradient(&mut h, "linear_gradient");
    let end = |h: &H| vec2v(h.value(&item, "end_point"));
    let previewed = |h: &H| h.session().lock().key_preview.is_some();
    let id = crate::session::group_id(&group).unwrap();
    h.session().lock().selected_groups = vec![id.clone()];
    let lock = |h: &mut H, on: bool| {
        let value = Value::Bool(on);
        h.run(
            "attr.set",
            json!({"path": layer, "attr": "locked", "value": value}),
        );
    };
    lock(&mut h, true);
    let made = drag(&mut h, [60.0, 40.0], [80.0, 40.0], Modifiers::NONE);
    assert_eq!((made, previewed(&h)), (0, false));
    lock(&mut h, false);
    // (That press was on nothing.)
    let select = |h: &H| {
        h.select(&[&layer]);
        h.session().lock().selected_groups = vec![id.clone()];
    };
    select(&h);
    // Far out of the viewer and let go there: where it is then.
    h.frame(Vec::new(), Modifiers::NONE);
    h.drag_to((380.0, 220.0), (400.0, 220.0), Modifiers::NONE);
    assert!(previewed(&h));
    let r = h.release((4000.0, 220.0), Modifiers::NONE);
    h.apply(&r);
    assert_eq!(r.invocations.len(), 1);
    assert!(end(&h)[0] > 1000.0, "{:?}", end(&h));
    h.stage.undo(&h.author).unwrap();
    // The selection goes while it is held.
    h.frame(Vec::new(), Modifiers::NONE);
    h.drag_to((380.0, 220.0), (400.0, 220.0), Modifiers::NONE);
    h.session().lock().selected_groups.clear();
    h.frame(Vec::new(), Modifiers::NONE);
    assert!(!previewed(&h));
    let r = h.release((400.0, 220.0), Modifiers::NONE);
    h.apply(&r);
    assert!(close(end(&h), [60.0, 40.0]), "{:?}", end(&h));
}
