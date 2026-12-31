//! Drags of layers whose properties have expressions, with the numbers After Effects 26.2.1 has
//! after the same drags (a real mouse in its Composition panel): the value under the expression
//! moves by as much as the pointer, whatever the expression makes of it.

use bae_model::Time;

use super::*;

/// A layer at 60, 150 with `source` on its Position, which shows it at 160, 150.
fn layer(h: &mut H, source: &str) -> PrimPath {
    let a = h.solid([120.0, 80.0], [60.0, 150.0]);
    expression(h, &a, "transform:position", source);
    h.select(&[&a]);
    a
}

fn expression(h: &mut H, path: &PrimPath, attr: &str, source: &str) {
    let params = json!({"path": path, "attr": attr, "source": source});
    h.run("attr.set_expression", params);
}

/// The value under the expression, and what it gives.
fn both(h: &H, path: &PrimPath, attr: &str) -> [[f64; 3]; 2] {
    let own = query::sample_attr(&h.stage, path, attr, Time::ZERO);
    let mut eval = bae_anim::Evaluator::new();
    let shown = eval.evaluate_attribute(&h.stage, path, attr, Time::ZERO);
    [own, shown.ok()].map(|v| match v {
        Some(Value::Vec3(v)) => v.map(|x| (x * 1000.0).round() / 1000.0),
        other => panic!("{attr}: {other:?}"),
    })
}

#[test]
fn a_drag_moves_the_value_under_the_expression() {
    for (source, shown) in [
        ("value + [100, 0]", [140.0, 210.0]),
        ("[160, 150]", [160.0, 150.0]),
        ("value * 2 + [40, -150]", [120.0, 270.0]),
    ] {
        let mut h = H::new();
        let a = layer(&mut h, source);
        let r = h.drag((160.0, 150.0), (140.0, 210.0), Modifiers::NONE);
        h.apply(&r);
        let [own, now] = both(&h, &a, "transform:position");
        assert_eq!(own[..2], [40.0, 210.0], "{source}");
        assert_eq!(now[..2], shown, "{source}");
    }
}

/// The keyframe at the current time is what moves.
#[test]
fn a_drag_moves_the_keyframe_under_the_expression() {
    let mut h = H::new();
    let a = layer(&mut h, "value + [100, 0]");
    for (seconds, y) in [(0, 150.0), (2, 250.0)] {
        let value = Value::Vec3([60.0, y, 0.0]);
        let time = seconds * Time::FLICKS_PER_SECOND;
        let key = json!({"path": a, "attr": "transform:position", "time": time, "keyframe": {"value": value}});
        h.run("key.set", key);
    }
    let r = h.drag((160.0, 150.0), (140.0, 210.0), Modifiers::NONE);
    h.apply(&r);
    let spec = query::attr_spec(&h.stage, &a, "transform:position").unwrap();
    let keys: Vec<&Value> = spec.keyframes.values().map(|k| &k.value).collect();
    let [Value::Vec3(first), Value::Vec3(last)] = keys[..] else {
        panic!("{keys:?}");
    };
    assert_eq!((first[..2].to_vec(), last[1]), (vec![40.0, 210.0], 250.0));
}

#[test]
fn an_arrow_key_moves_it_by_a_pixel() {
    let mut h = H::new();
    let a = layer(&mut h, "value + [100, 0]");
    h.nudge(1.0, 0.0);
    h.nudge(1.0, 0.0);
    let [own, shown] = both(&h, &a, "transform:position");
    assert_eq!((own[0], shown[0]), (62.0, 162.0));
}

/// Scale by a corner: in proportion. 150 % shown becomes 200 %, 100 % under it 133.3 % (AE).
#[test]
fn a_corner_scales_the_value_under_the_expression_in_proportion() {
    let mut h = H::new();
    let a = h.solid([120.0, 80.0], [320.0, 180.0]);
    expression(&mut h, &a, "transform:scale", "value * 1.5");
    h.select(&[&a]);
    h.frame(Vec::new(), Modifiers::NONE);
    // The lower right corner of what is 180 by 120 now.
    let r = h.drag((410.0, 240.0), (440.0, 260.0), Modifiers::NONE);
    h.apply(&r);
    let [own, shown] = both(&h, &a, "transform:scale");
    assert_eq!(shown[..2], [200.0, 200.0]);
    assert_eq!(own[..2], [133.333, 133.333]);
}

/// Two layers, one with an expression: both go with the pointer.
#[test]
fn layers_with_and_without_expressions_move_together() {
    let mut h = H::new();
    let a = layer(&mut h, "value + [100, 0]");
    let b = h.solid([60.0, 60.0], [400.0, 60.0]);
    h.select(&[&a, &b]);
    let r = h.drag((160.0, 150.0), (140.0, 210.0), Modifiers::NONE);
    h.apply(&r);
    assert_eq!(both(&h, &a, "transform:position")[1][..2], [140.0, 210.0]);
    assert_eq!(both(&h, &b, "transform:position")[1][..2], [380.0, 120.0]);
}

/// The Pan Behind tool moves the anchor point and the layer against it: 20 pixels to the right,
/// both values under their expressions are 20 more (AE).
#[test]
fn pan_behind_moves_both_values_under_their_expressions() {
    let mut h = H::new();
    let a = layer(&mut h, "value + [100, 0]");
    expression(&mut h, &a, "transform:anchor_point", "value + [10, 0]");
    h.tools().lock().set(Tool::PanBehind);
    h.frame(Vec::new(), Modifiers::NONE);
    let r = h.drag((160.0, 150.0), (180.0, 150.0), Modifiers::NONE);
    h.apply(&r);
    assert_eq!(both(&h, &a, "transform:anchor_point")[0][..2], [80.0, 40.0]);
    assert_eq!(both(&h, &a, "transform:position")[0][..2], [80.0, 150.0]);
}
