//! Editing several selected layers at once: values and switches.

use super::*;

#[test]
fn editing_one_of_several_selected_layers_edits_them_all_in_one_undo_step() {
    use crate::common::Edit;
    const OP: &str = "transform:opacity";
    let mut h = H::new();
    let comp = h.comp.clone();
    let a = h.layer.clone();
    let b = path(&h.run("layer.create", json!({"comp": comp, "kind": "solid"}))["path"]);
    let c = path(&h.run("layer.create", json!({"comp": comp, "kind": "solid"}))["path"]);
    h.run(
        "attr.set",
        json!({"path": c, "attr": OP, "value": {"type": "float", "value": 50.0}}),
    );
    let opacity = |h: &H| -> Vec<f64> {
        [&a, &b, &c]
            .iter()
            .map(|l| {
                query::sample_attr(&h.stage, l, OP, Time::ZERO)
                    .and_then(|v| v.as_f64())
                    .unwrap()
            })
            .collect()
    };
    h.session().lock().selected_layers = vec![a.clone(), b.clone(), c.clone()];

    // A drag moves the others by as much (100 → 80: c 50 → 30), previewed live.
    h.edit(&a, OP, Edit::Live(Value::Float(80.0)));
    let scrub = h.session().lock().scrub.clone().unwrap();
    assert_eq!(scrub.value_for(&c, OP), Some(&Value::Float(30.0)));
    let r = h.edit(&a, OP, Edit::Commit(Value::Float(80.0)));
    assert_eq!(r.invocations.len(), 1);
    assert_eq!(r.invocations[0].id, "attr.set_many");
    h.apply(&r);
    assert_eq!(opacity(&h), [80.0, 80.0, 30.0]);
    h.undo();
    assert_eq!(opacity(&h), [100.0, 100.0, 50.0]);
    // As far as the property goes: Opacity ends at 0.
    h.edit(&a, OP, Edit::Live(Value::Float(20.0)));
    h.apply(&h.edit(&a, OP, Edit::Commit(Value::Float(20.0))));
    assert_eq!(opacity(&h), [20.0, 20.0, 0.0]);
    h.undo();

    // A typed value sets them all; a locked layer keeps its value.
    h.run(
        "layer.set_attr",
        json!({"layers": [b], "attr": "locked", "value": {"type": "bool", "value": true}}),
    );
    h.apply(&h.edit(&a, OP, Edit::Commit(Value::Float(40.0))));
    assert_eq!(opacity(&h), [40.0, 100.0, 40.0]);

    // Only the edited layer when it is not among the selected ones.
    h.session().lock().selected_layers = vec![b.clone(), c.clone()];
    let r = h.edit(&a, OP, Edit::Commit(Value::Float(10.0)));
    assert_eq!(r.invocations[0].id, "attr.set_at");
    h.apply(&r);
    assert_eq!(opacity(&h), [10.0, 100.0, 40.0]);

    // Properties selected across layers: Cmd-clicked Opacity of a and c.
    {
        let s = h.session();
        let mut s = s.lock();
        s.selected_layers = vec![a.clone()];
        s.selected_props = vec![(a.clone(), OP.into()), (c.clone(), OP.into())];
    }
    h.apply(&h.edit(&a, OP, Edit::Commit(Value::Float(70.0))));
    assert_eq!(opacity(&h), [70.0, 100.0, 70.0]);
}

#[test]
fn clicking_a_switch_of_one_selected_layer_sets_all_selected() {
    let mut h = H::new();
    for _ in 0..2 {
        h.run("layer.create", json!({"comp": h.comp, "kind": "solid"}));
    }
    let mut tl = h.bars();
    let mut rows = tl.last_bars.clone();
    rows.sort_by(|a, b| a.1.center().y.total_cmp(&b.1.center().y));
    let layers: Vec<PrimPath> = rows.iter().map(|(p, _)| p.clone()).collect();
    let enabled = |h: &H| -> Vec<bool> {
        layers
            .iter()
            .map(|l| {
                query::static_value(&h.stage.prim(l).unwrap(), "enabled") == Some(Value::Bool(true))
            })
            .collect()
    };
    assert_eq!(enabled(&h), [true; 3]);
    // The top two selected: clicking the first one's eye turns both off.
    h.session().lock().selected_layers = vec![layers[0].clone(), layers[1].clone()];
    let r = h.click(&mut tl, pos2(12.0, rows[0].1.center().y), Modifiers::NONE);
    assert_eq!(r.invocations.len(), 1, "one undo step");
    h.apply(&r);
    assert_eq!(enabled(&h), [false, false, true]);
    // An unselected layer's switch changes only that layer.
    let r = h.click(&mut tl, pos2(12.0, rows[2].1.center().y), Modifiers::NONE);
    h.apply(&r);
    assert_eq!(enabled(&h), [false, false, false]);
}

/// #593: a value drag is evaluated live (children through parenting follow),
/// commits as one command, and stays shown until that command has run.
#[test]
fn value_drags_are_evaluated_live_and_commit_once() {
    use crate::common::{Edit, EvalCache};
    let mut h = H::new();
    let comp = h.comp.clone();
    let parent = h.layer.clone();
    let child = path(&h.run("layer.create", json!({"comp": comp, "kind": "null"}))["path"]);
    h.run(
        "attr.set",
        json!({"path": child, "attr": "parent", "value": {"type": "prim_ref", "value": parent}}),
    );
    let mut eval = EvalCache::default();
    let child_x = |h: &H, eval: &mut EvalCache| {
        let mut requests = PanelRequests::default();
        let id = PanelId::new("composition");
        let cx = PanelContext::new(
            &id,
            "composition",
            &h.stage,
            &h.author,
            &h.resources,
            &mut requests,
        );
        let ec = crate::viewer::live_evaluator(eval, &cx, &h.session())
            .evaluate_comp(&h.stage, &comp, Time::ZERO)
            .unwrap();
        ec.layer(&child).unwrap().world_matrix.w_axis.x
    };
    let before = child_x(&h, &mut eval);
    let start = match query::attr_spec(&h.stage, &parent, POS).and_then(|s| s.value.clone()) {
        Some(Value::Vec3(v)) => v,
        _ => [0.0; 3],
    };
    // Dragging: no command, the child already moves with the parent.
    let to = Value::Vec3([start[0] + 200.0, start[1], start[2]]);
    let r = h.edit(&parent, POS, Edit::Live(to.clone()));
    assert!(r.invocations.is_empty(), "no command while dragging");
    assert!(
        (child_x(&h, &mut eval) - (before + 200.0)).abs() < 1e-6,
        "live"
    );
    // Release: one command; until it runs, the value stays shown.
    let r = h.edit(&parent, POS, Edit::Commit(to));
    assert_eq!(r.invocations.len(), 1);
    assert!(
        (child_x(&h, &mut eval) - (before + 200.0)).abs() < 1e-6,
        "no flash back"
    );
    h.apply(&r);
    h.session().lock().sync(&h.stage);
    assert!(
        h.session().lock().scrub.is_none(),
        "done once the command ran"
    );
    assert!(
        (child_x(&h, &mut eval) - (before + 200.0)).abs() < 1e-6,
        "committed"
    );
    h.undo();
    h.session().lock().sync(&h.stage);
    assert!(
        (child_x(&h, &mut eval) - before).abs() < 1e-6,
        "one undo step"
    );
}

/// AE: with the current time on one of several selected keyframes of a
/// property, a typed value goes to all of them and a drag moves each by as
/// much; unselected keys stay (one undo step).
#[test]
fn editing_a_value_changes_every_selected_keyframe_of_the_property() {
    use crate::common::Edit;
    let mut h = H::new();
    h.keys(
        ROT,
        &[(0.0, float(0.0)), (1.0, float(10.0)), (2.0, float(20.0))],
    );
    let layer = h.layer.clone();
    let values = |h: &H| -> Vec<f64> {
        h.spec(ROT)
            .keyframes
            .values()
            .map(|k| k.value.as_f64().unwrap())
            .collect()
    };
    h.session().lock().selected_keys = vec![h.key(ROT, 0.0), h.key(ROT, 2.0)];
    h.edit(&layer, ROT, Edit::Live(Value::Float(5.0)));
    let r = h.edit(&layer, ROT, Edit::Commit(Value::Float(5.0)));
    h.apply(&r);
    assert_eq!(
        values(&h),
        [5.0, 10.0, 25.0],
        "a drag moves each by as much"
    );
    let r = h.edit(&layer, ROT, Edit::Commit(Value::Float(50.0)));
    h.apply(&r);
    assert_eq!(
        values(&h),
        [50.0, 10.0, 50.0],
        "a typed value sets them all"
    );
    h.undo();
    assert_eq!(values(&h), [5.0, 10.0, 25.0]);
}

/// AE: with Timeline ▸ Enable Auto-keyframe on, changing a number keys it
/// at the current time; off (the default) it sets the value.
#[test]
fn auto_keyframe_keys_edited_numbers() {
    use crate::common::Edit;
    const OP: &str = "transform:opacity";
    let mut h = H::new();
    let layer = h.layer.clone();
    let r = h.edit(&layer, OP, Edit::Commit(Value::Float(60.0)));
    h.apply(&r);
    assert!(!h.spec(OP).is_animated(), "off by default");
    h.session().lock().auto_key = true;
    let r = h.edit(&layer, OP, Edit::Commit(Value::Float(40.0)));
    h.apply(&r);
    let spec = h.spec(OP);
    assert!(spec.is_animated());
    assert_eq!(
        spec.keyframes.get(&Time::ZERO).map(|k| k.value.clone()),
        Some(Value::Float(40.0))
    );
}

/// A number an expression gives is dragged from what it shows, and the value under the expression
/// goes by as much; what is typed is that value (AE 26.2.1: 60, 150 under `value + [100, 0]`,
/// dragged by 20 pixels, is 80; the field opens with 60).
#[test]
fn a_number_under_an_expression_is_dragged_and_typed() {
    use crate::common::{self, Edit};
    const POS: &str = "transform:position";
    let mut h = H::new();
    let a = h.layer.clone();
    let value = |x: f64, y: f64| Value::Vec3([x, y, 0.0]);
    h.run(
        "attr.set",
        json!({"path": a, "attr": POS, "value": value(60.0, 150.0)}),
    );
    let source = json!({"path": a, "attr": POS, "source": "value + [100, 0]"});
    h.run("attr.set_expression", source);
    let own = |h: &H| query::sample_attr(&h.stage, &a, POS, Time::ZERO).unwrap();
    let under = common::under_expression(&h.stage, &a, POS, Time::ZERO, &value(160.0, 150.0));
    assert_eq!(under, Some(value(60.0, 150.0)), "typed over");
    h.edit(&a, POS, Edit::Live(value(180.0, 150.0)));
    h.apply(&h.edit(&a, POS, Edit::Commit(value(180.0, 150.0))));
    assert_eq!(own(&h), value(80.0, 150.0));
    h.undo();
    assert_eq!(own(&h), value(60.0, 150.0));
    h.session().lock().scrub = None;
    h.apply(&h.edit(&a, POS, Edit::Commit(value(90.0, 150.0))));
    assert_eq!(own(&h), value(90.0, 150.0), "typed");
    // A keyframe made there (the diamond, Add Keyframe) keeps it, too.
    let mut eval = bae_anim::Evaluator::new();
    let keyed = common::value_to_key(&mut eval, &h.stage, &a, POS, Time::ZERO);
    assert_eq!(keyed, Some(value(90.0, 150.0)));
}

/// The rows of `attr` in the panel, from the top: the navigator's diamond and the stopwatch.
fn swept(tl: &TimelinePanel, attr: &str) -> Vec<(Pos2, Pos2)> {
    let mut rows: Vec<_> = tl.last_swept.iter().filter(|r| r.1 == attr).collect();
    rows.sort_by(|a, b| a.3.center().y.total_cmp(&b.3.center().y));
    rows.iter().map(|r| (r.2.center(), r.3.center())).collect()
}

/// Two layers with Opacity and Rotation shown, both animated from 0 s; the time is 1 s.
fn two_animated() -> (H, TimelinePanel, [PrimPath; 2]) {
    let mut h = H::new();
    let a = h.layer.clone();
    let b = path(&h.run("layer.create", json!({"comp": h.comp, "kind": "solid"}))["path"]);
    for l in [&a, &b] {
        for attr in ["transform:opacity", ROT] {
            h.run(
                "attr.set_animated",
                json!({"path": l, "attr": attr, "animated": true, "time": 0}),
            );
        }
    }
    let info = query::comp_info(&h.stage, &h.comp).unwrap();
    let mut tl = TimelinePanel::default();
    {
        let s = h.session();
        let mut s = s.lock();
        s.graph_editor = false;
        for l in [&a, &b] {
            s.reveal.insert(l.clone(), crate::session::Reveal::Animated);
        }
        s.set_time(&info, Time::from_seconds(1.0));
    }
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    (h, tl, [a, b])
}

fn count(h: &H, layer: &PrimPath, attr: &str) -> usize {
    query::attr_spec(&h.stage, layer, attr).map_or(0, |s| s.keyframes.len())
}

#[test]
fn the_diamond_of_one_of_several_selected_layers_keys_them_all() {
    let (mut h, mut tl, [a, b]) = two_animated();
    h.session().lock().selected_layers = vec![a.clone(), b.clone()];
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let at = swept(&tl, ROT)[0].0;
    let r = h.click(&mut tl, at, Modifiers::NONE);
    h.apply(&r);
    assert_eq!([count(&h, &a, ROT), count(&h, &b, ROT)], [2, 2]);
    assert_eq!(count(&h, &a, "transform:opacity"), 1, "no other property");
    // And off again, in one step.
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let r = h.click(&mut tl, at, Modifiers::NONE);
    h.apply(&r);
    assert_eq!([count(&h, &a, ROT), count(&h, &b, ROT)], [1, 1]);
    h.undo();
    assert_eq!([count(&h, &a, ROT), count(&h, &b, ROT)], [2, 2]);
}

#[test]
fn a_stroke_down_the_diamonds_or_the_stopwatches_sets_each_it_crosses() {
    let (mut h, mut tl, [a, b]) = two_animated();
    h.session().lock().selected_layers.clear();
    let both = ["transform:opacity", ROT];
    let all = |h: &H| [&a, &b].map(|l| both.map(|attr| count(h, l, attr)));
    let rows = |tl: &TimelinePanel| {
        let mut rows = [swept(tl, both[0]), swept(tl, both[1])].concat();
        rows.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        rows
    };
    let at = rows(&tl);
    assert_eq!(at.len(), 4);
    let r = h.drag(&mut tl, at[0].0, at[3].0, Modifiers::NONE);
    h.apply(&r);
    assert_eq!(all(&h), [[2; 2]; 2], "a keyframe on each");
    h.undo();
    assert_eq!(all(&h), [[1; 2]; 2], "one step");
    // Stopwatches go on this way, but never off, with all their keyframes.
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let r = h.drag(&mut tl, at[0].1, at[3].1, Modifiers::NONE);
    assert!(r.invocations.is_empty());
    for l in [&a, &b] {
        h.session().lock().reveal.insert(
            l.clone(),
            crate::session::Reveal::Attrs(both.map(str::to_owned).to_vec()),
        );
        for attr in both {
            h.run(
                "attr.set_animated",
                json!({"path": l, "attr": attr, "animated": false, "time": 0}),
            );
        }
    }
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let at = rows(&tl);
    let r = h.drag(&mut tl, at[0].1, at[3].1, Modifiers::NONE);
    h.apply(&r);
    assert_eq!(all(&h), [[1; 2]; 2], "all four on");
}

/// Selected properties of different kinds answer together, and the clicked one says how; the
/// diamond leaves those without keyframes alone (AE 26.2.1).
#[test]
fn selected_properties_of_different_kinds_are_keyed_together() {
    let (mut h, mut tl, [a, b]) = two_animated();
    let opacity = "transform:opacity";
    let still = (b.clone(), "transform:scale".to_owned());
    h.session().lock().selected_layers = vec![a.clone(), b.clone()];
    h.session().lock().selected_props = vec![
        (a.clone(), ROT.to_owned()),
        (b.clone(), opacity.to_owned()),
        still.clone(),
    ];
    let counts = |h: &H| {
        [
            count(h, &a, ROT),
            count(h, &b, opacity),
            count(h, &still.0, &still.1),
            count(h, &a, opacity),
        ]
    };
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let place = |tl: &TimelinePanel| {
        let mut rows = tl.last_swept.iter();
        let row = rows.find(|r| r.0 == a && r.1 == ROT).unwrap();
        (row.2.center(), row.3.center())
    };
    let r = {
        let at = place(&tl).0;
        h.click(&mut tl, at, Modifiers::NONE)
    };
    h.apply(&r);
    assert_eq!(counts(&h), [2, 2, 0, 1], "the diamond");
    h.undo();
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let r = {
        let at = place(&tl).1;
        h.click(&mut tl, at, Modifiers::NONE)
    };
    h.apply(&r);
    assert_eq!(counts(&h), [0, 0, 0, 1], "the stopwatch off");
    h.undo();
    assert_eq!(counts(&h), [1, 1, 0, 1], "one step");
}

/// The stopwatch and the diamond of one of several selected properties, on layers that begin at
/// other times too, each at the time it has there; a locked layer is left alone.
#[test]
fn selected_properties_of_shifted_and_locked_layers_are_keyed_each_in_its_time() {
    let mut h = H::new();
    let layer = h.layer.clone();
    let locked = path(&h.run("layer.create", json!({"comp": h.comp, "kind": "solid"}))["path"]);
    h.run(
        "attr.set",
        json!({"path": locked, "attr": "locked", "value": {"type": "bool", "value": true}}),
    );
    let shifted = path(&h.run("layer.create", json!({"comp": h.comp, "kind": "solid"}))["path"]);
    h.run(
        "layer.shift_time",
        json!({"layers": [shifted], "delta": -SEC}),
    );
    let mut tl = h.bars();
    {
        let session = h.session();
        let mut s = session.lock();
        s.reveal.insert(
            layer.clone(),
            crate::session::Reveal::Attrs(vec![POS.into(), ROT.into()]),
        );
        s.selected_props = vec![
            (layer.clone(), POS.into()),
            (layer.clone(), ROT.into()),
            (locked.clone(), ROT.into()),
            (shifted.clone(), ROT.into()),
        ];
    }
    // The diamond of Position (0), or its stopwatch (1).
    let click = |h: &mut H, tl: &mut TimelinePanel, which: usize| {
        h.frame(tl, vec![], Modifiers::NONE);
        let (diamond, watch) = swept(tl, POS)[0];
        let r = h.click(tl, [diamond, watch][which], Modifiers::NONE);
        h.apply(&r);
    };
    let shifted_keys = |h: &H| {
        let spec = query::attr_spec(&h.stage, &shifted, ROT).unwrap();
        spec.keyframes.keys().copied().collect::<Vec<_>>()
    };
    click(&mut h, &mut tl, 1);
    assert_eq!(shifted_keys(&h), [Time(SEC)]);
    assert_eq!(h.times(POS), [0]);
    assert_eq!(h.times(ROT), [0]);
    assert!(!query::attr_spec(&h.stage, &locked, ROT).is_some_and(|a| a.is_animated()));
    let info = query::comp_info(&h.stage, &h.comp).unwrap();
    h.session().lock().set_time(&info, Time(SEC));
    h.run(
        "attr.set_at",
        json!({"path": layer, "attr": ROT, "time": SEC, "value": float(45.0)}),
    );
    click(&mut h, &mut tl, 0);
    assert_eq!(h.times(POS), [0, SEC]);
    assert_eq!(h.spec(ROT).keyframes[&Time(SEC)].value, Value::Float(45.0));
    click(&mut h, &mut tl, 0);
    assert_eq!(shifted_keys(&h), [Time(SEC)]);
    assert_eq!(h.times(POS), [0]);
    assert_eq!(h.times(ROT), [0]);
    h.undo();
    assert_eq!(shifted_keys(&h), [Time(SEC), Time(2 * SEC)]);
    assert_eq!(h.times(POS), [0, SEC]);
    assert_eq!(h.times(ROT), [0, SEC]);
}
