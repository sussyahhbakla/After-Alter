//! Layer bars: move, snap, trim, slip edit; double-click opens the Layer panel.

use super::*;

#[test]
fn layer_bar_drags_move_snap_and_trim() {
    let mut h = H::new();
    let info = query::comp_info(&h.stage, &h.comp).unwrap();
    let layer = h.layer.clone();
    h.run(
        "layer.trim",
        json!({"layers": [layer], "in_point": 2 * SEC, "out_point": 6 * SEC}),
    );
    h.session().lock().set_time(&info, Time::from_seconds(3.0));
    let mut tl = h.bars();
    let b = bar_rect(&tl, &layer);
    // Shift-drag the body to 3 pt short of the CTI: In snaps onto it (R1, AE 26).
    let from = b.center();
    let to = from + vec2(x_of(&tl, 3.0) - x_of(&tl, 2.0) - 3.0, 0.0);
    let r = h.drag(&mut tl, from, to, Modifiers::SHIFT);
    assert_eq!(r.invocations[0].id, "layer.shift_time");
    h.apply(&r);
    let t = query::layer_timing(&h.stage, &layer);
    assert_eq!((t.in_point, t.out_point), (Time(3 * SEC), Time(7 * SEC)));
    h.undo();
    // Alt-dragging the body moves it too (AE 26: no slip edit).
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let to = from + vec2(x_of(&tl, 3.0) - x_of(&tl, 2.0), 0.0);
    let r = h.drag(&mut tl, from, to, alt());
    assert_eq!(r.invocations[0].id, "layer.shift_time");
    // Dragging the left edge trims In only.
    let edge = pos2(b.left() + 1.0, b.center().y);
    let to = pos2(x_of(&tl, 3.0) + 1.0, edge.y);
    let r = h.drag(&mut tl, edge, to, Modifiers::NONE);
    assert_eq!(r.invocations[0].id, "layer.trim");
    h.apply(&r);
    let t = query::layer_timing(&h.stage, &layer);
    assert_eq!(t.start_time, Time::ZERO);
    assert_eq!(t.out_point, Time(6 * SEC));
    assert!(
        (t.in_point - Time(3 * SEC)).0.abs() <= SEC / 30,
        "{:?}",
        t.in_point
    );
}

#[test]
fn dragging_the_pale_source_bar_slip_edits() {
    let mut h = H::new();
    let comp = h.comp.clone();
    let inner = path(&h.run("comp.create", json!({"width": 64, "height": 64, "fps": 30}))["path"]);
    h.session().lock().open_comp(&comp);
    let pre = path(
        &h.run(
            "layer.create",
            json!({"comp": comp, "kind": "pre_comp", "source": inner}),
        )["path"],
    );
    h.run(
        "layer.trim",
        json!({"layers": [pre], "in_point": 2 * SEC, "out_point": 5 * SEC}),
    );
    let mut tl = TimelinePanel::default();
    h.session().lock().selected_layers = vec![pre.clone()];
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let b = bar_rect(&tl, &pre);
    // The source (0 .. 10 s) shows pale beyond the bar (2 .. 5 s): drag it 1 s left.
    let from = pos2(x_of(&tl, 7.0), b.center().y);
    let to = pos2(x_of(&tl, 6.0), b.center().y);
    let r = h.drag(&mut tl, from, to, Modifiers::NONE);
    assert_eq!(r.invocations[0].id, "layer.slip");
    h.apply(&r);
    let t = query::layer_timing(&h.stage, &pre);
    assert_eq!((t.in_point, t.out_point), (Time(2 * SEC), Time(5 * SEC)));
    assert_eq!(t.start_time, Time(-SEC));
    h.undo();
    assert_eq!(query::layer_timing(&h.stage, &pre).start_time, Time::ZERO);
    // With others selected they slip, too, each as far as its source goes (AE 26.2.1); a solid
    // has none.
    let precomp = json!({"comp": comp, "kind": "pre_comp", "source": inner});
    let [near, other] = [(SEC / 2, 9 * SEC), (3 * SEC, 6 * SEC)].map(|(from, to)| {
        let made = path(&h.run("layer.create", precomp.clone())["path"]);
        let span = json!({"layers": [made], "in_point": from, "out_point": to});
        h.run("layer.trim", span);
        made
    });
    let solid = h.layer.clone();
    h.session().lock().selected_layers = vec![pre.clone(), near.clone(), other.clone(), solid];
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let y = bar_rect(&tl, &pre).center().y;
    let (from, to) = (pos2(x_of(&tl, 7.0), y), pos2(x_of(&tl, 8.0), y));
    let r = h.drag(&mut tl, from, to, Modifiers::NONE);
    h.apply(&r);
    let starts = |h: &H| [&pre, &near, &other].map(|l| query::layer_timing(&h.stage, l).start_time);
    assert_eq!(starts(&h), [Time(SEC), Time(SEC / 2), Time(SEC)]);
    h.undo();
    assert_eq!(starts(&h), [Time::ZERO; 3]);
}

#[test]
fn double_clicking_a_layer_bar_opens_it_in_the_layer_panel() {
    let mut h = H::new();
    let layer = h.layer.clone();
    let mut tl = h.bars();
    let at = bar_rect(&tl, &layer).center();
    h.click(&mut tl, at, Modifiers::NONE);
    let r = h.click(&mut tl, at, Modifiers::NONE);
    assert!(r.open.iter().any(|p| p.kind() == "layer"), "{:?}", r.open);
    assert_eq!(h.session().lock().layer_panel.as_ref(), Some(&layer));
    // The panel shows the layer alone, at its own size, from the origin.
    let comp = bae_anim::evaluate_comp(&h.stage, &h.comp, Time::ZERO).unwrap();
    let (one, min) = crate::layer_panel::alone(&comp, &layer, 0).unwrap();
    let l = &one.layers[0];
    assert_eq!(one.layers.len(), 1);
    let (a, b) = crate::render::layer_bounds(l).unwrap();
    assert_eq!(
        l.world_matrix.transform_point3(a.extend(0.0)).truncate(),
        a - min
    );
    assert_eq!(
        (f64::from(one.width), f64::from(one.height)),
        ((b - a).x.ceil(), (b - a).y.ceil())
    );
}

/// AE: double-clicking a text layer's bar edits its text in the Composition
/// panel, all of it selected (no Layer panel).
#[test]
fn double_clicking_a_text_layer_bar_edits_its_text() {
    let mut h = H::new();
    h.resources.insert(crate::tools::SharedTools::default());
    let text = path(
        &h.run(
            "text.create",
            json!({"comp": h.comp, "text": "Hello", "position": [10.0, 50.0]}),
        )["path"],
    );
    let mut tl = h.bars();
    let at = bar_rect(&tl, &text).center();
    h.click(&mut tl, at, Modifiers::NONE);
    let r = h.click(&mut tl, at, Modifiers::NONE);
    assert!(
        r.open.iter().any(|p| p.kind() == "composition"),
        "{:?}",
        r.open
    );
    assert_eq!(h.session().lock().layer_panel, None);
    let tools = crate::tools::shared(&h.resources);
    let t = tools.lock();
    assert_eq!(t.edit_text_request.as_ref(), Some(&text));
    assert!(t.edit_text_select_all);
}

/// Time Remap: the bar stops at the source end until remapping is on, then
/// runs past it; the Time Remap row's timecode scrubs live and keys once on
/// release (AE).
#[test]
fn time_remap_row_scrubs_and_the_bar_runs_past_the_source() {
    let mut h = H::new();
    let comp = h.comp.clone();
    let inner = path(
        &h.run(
            "comp.create",
            json!({"width": 64, "height": 64, "fps": 30, "duration": 2 * SEC}),
        )["path"],
    );
    h.session().lock().open_comp(&comp);
    let pre = path(
        &h.run(
            "layer.create",
            json!({"comp": comp, "kind": "pre_comp", "source": inner}),
        )["path"],
    );
    let out = |h: &H| query::layer_timing(&h.stage, &pre).out_point;
    assert_eq!(out(&h), Time(2 * SEC));
    let mut tl = TimelinePanel::default();
    h.session().lock().selected_layers = vec![pre.clone()];
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let trim_to_4s = |h: &mut H, tl: &mut TimelinePanel| {
        let b = bar_rect(tl, &pre);
        let edge = pos2(b.right() - 1.0, b.center().y);
        let to = pos2(x_of(tl, 4.0), edge.y);
        let r = h.drag(tl, edge, to, Modifiers::NONE);
        h.apply(&r);
        h.frame(tl, Vec::new(), Modifiers::NONE);
    };
    trim_to_4s(&mut h, &mut tl);
    assert_eq!(out(&h), Time(2 * SEC), "stops at the source end");

    h.run(
        "layer.time_remap",
        json!({"layers": [pre], "enabled": true}),
    );
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    trim_to_4s(&mut h, &mut tl);
    assert!(
        (out(&h) - Time(4 * SEC)).0.abs() <= SEC / 30,
        "{:?}",
        out(&h)
    );

    // The row (U shows it: it has keys) at 1 s reads 0:00:01:00.
    {
        let info = query::comp_info(&h.stage, &comp).unwrap();
        let s = h.session();
        let mut s = s.lock();
        s.reveal
            .insert(pre.clone(), crate::session::Reveal::Animated);
        s.set_time(&info, Time::from_seconds(1.0));
    }
    h.painted_text = Some(Vec::new());
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let texts = h.painted_text.clone().unwrap();
    let label = texts
        .iter()
        .find(|(s, _)| s == bae_ui::tr("Time Remap"))
        .map(|(_, r)| *r)
        .expect("Time Remap row");
    let value = texts
        .iter()
        .find(|(s, r)| s == "0:00:01:00" && (r.center().y - label.center().y).abs() < 4.0)
        .map(|(_, r)| r.center())
        .expect("timecode value on the row");
    // Drag 15 points right: 15 frames later, live, then one key on release.
    let to = value + vec2(15.0, 0.0);
    h.frame(&mut tl, vec![Event::PointerMoved(value)], Modifiers::NONE);
    h.frame(
        &mut tl,
        vec![button(value, true, Modifiers::NONE)],
        Modifiers::NONE,
    );
    for i in 1..=5 {
        let p = value + (to - value) * (i as f32 / 5.0);
        let r = h.frame(&mut tl, vec![Event::PointerMoved(p)], Modifiers::NONE);
        assert!(r.invocations.is_empty());
    }
    let live = h.session().lock().scrub.as_ref().map(|s| s.value.clone());
    let Some(Value::Time(t)) = live else {
        panic!("live scrub: {live:?}")
    };
    assert!(t > Time::from_seconds(1.0), "{t:?}");
    // The viewer drops the live value on pointer-up before the Timeline draws
    // the release frame: the dragged value still lands.
    h.session().lock().scrub = None;
    let r = h.frame(
        &mut tl,
        vec![button(to, false, Modifiers::NONE)],
        Modifiers::NONE,
    );
    assert_eq!(r.invocations.len(), 1, "{:?}", r.invocations);
    h.apply(&r);
    let spec = query::attr_spec(&h.stage, &pre, "time_remap")
        .cloned()
        .unwrap();
    let key = spec
        .keyframes
        .get(&Time::from_seconds(1.0))
        .expect("key at the current time");
    assert_eq!(key.value, Value::Time(t));
}

/// AE's in / out and work-area keys: relative moves and trims keep the
/// layers' offsets, Ctrl+Alt+B spans the selection, Shift+End and
/// Ctrl+Alt+Shift+Right move the CTI, Alt+Home aligns to the comp start,
/// Ctrl+Alt+, stretches the out point to the CTI.
#[test]
fn in_out_and_work_area_shortcuts() {
    use crate::actions::ids;
    let mut h = H::new();
    let comp = h.comp.clone();
    let info = query::comp_info(&h.stage, &comp).unwrap();
    let a = h.layer.clone();
    let b = path(&h.run("layer.create", json!({"comp": comp, "kind": "solid"}))["path"]);
    h.run(
        "layer.trim",
        json!({"layers": [a], "in_point": SEC, "out_point": 4 * SEC}),
    );
    h.run(
        "layer.trim",
        json!({"layers": [b], "in_point": 2 * SEC, "out_point": 6 * SEC}),
    );
    let mut tl = h.bars();
    let span = |h: &H, l: &PrimPath| {
        let t = query::layer_timing(&h.stage, l);
        (t.in_point.0 / (SEC / 30), t.out_point.0 / (SEC / 30))
    };
    let run = |h: &mut H, tl: &mut TimelinePanel, inv: Invocation| {
        let r = h.action(tl, inv);
        h.apply(&r);
    };
    let relative = |id: &str| Invocation::with_params(id, json!({"relative": true}));
    h.session().lock().selected_layers = vec![a.clone(), b.clone()];
    // Shift+[ at 3 s: a starts at 3 s, b keeps its 1 s offset.
    h.session().lock().set_time(&info, Time::from_seconds(3.0));
    run(&mut h, &mut tl, relative(ids::MOVE_IN));
    assert_eq!((span(&h, &a), span(&h, &b)), ((90, 180), (120, 240)));
    // Alt+Shift+] at 7 s: the latest out point (b, 8 s) trims back by 1 s, a too.
    h.session()
        .lock()
        .set_time(&info, Time::from_seconds(7.0) - info.frame_duration());
    run(&mut h, &mut tl, relative(ids::TRIM_OUT));
    assert_eq!((span(&h, &a), span(&h, &b)), ((90, 150), (120, 210)));
    // Ctrl+Alt+B: the work area spans both.
    run(
        &mut h,
        &mut tl,
        Invocation::new(ids::WORK_AREA_TO_SELECTION),
    );
    let wa = query::comp_info(&h.stage, &comp).unwrap().work_area;
    assert_eq!((wa.start, wa.end), (Time(3 * SEC), Time(7 * SEC)));
    // Shift+End: the work area's last frame; Ctrl+Alt+Shift+Left from there:
    // the previous layer edge (a's last frame, 5 s - 1 frame).
    run(&mut h, &mut tl, Invocation::new(ids::GO_WORK_AREA_END));
    let now = |h: &H| h.session().lock().time(&comp);
    let frame = info.frame_duration();
    assert_eq!(now(&h), Time(7 * SEC) - frame);
    run(&mut h, &mut tl, Invocation::new(ids::GO_PREV_IN_OUT));
    assert_eq!(now(&h), Time(5 * SEC) - frame);
    // Alt+Home on a: its in point to 0.
    h.session().lock().selected_layers = vec![a.clone()];
    run(&mut h, &mut tl, Invocation::new(ids::IN_TO_COMP_START));
    assert_eq!(span(&h, &a), (0, 60));
    // Ctrl+Alt+, at 3 s: a's out point stretches to 3 s (+1 frame), in stays.
    h.session().lock().set_time(&info, Time::from_seconds(3.0));
    run(&mut h, &mut tl, Invocation::new(ids::STRETCH_OUT));
    assert_eq!(span(&h, &a), (0, 91));
    // I / O with both: the earliest In point, the latest Out point.
    h.session().lock().selected_layers = vec![b.clone(), a.clone()];
    run(&mut h, &mut tl, Invocation::new(ids::GO_IN));
    assert_eq!(now(&h), Time::ZERO);
    run(&mut h, &mut tl, Invocation::new(ids::GO_OUT));
    assert_eq!(now(&h), Time(7 * SEC) - frame);
    // Ctrl+Alt+B with nothing selected: the whole comp.
    h.session().lock().selected_layers.clear();
    run(
        &mut h,
        &mut tl,
        Invocation::new(ids::WORK_AREA_TO_SELECTION),
    );
    let wa = query::comp_info(&h.stage, &comp).unwrap().work_area;
    assert_eq!((wa.start, wa.end), (Time::ZERO, info.duration));
    // Double-clicking the work area bar does the same.
    h.run(
        "comp.set_work_area",
        json!({"comp": comp, "start": Time(3 * SEC), "end": Time(7 * SEC)}),
    );
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let bar = tl.last_work_area.unwrap().center();
    h.click(&mut tl, bar, Modifiers::NONE);
    let r = h.click(&mut tl, bar, Modifiers::NONE);
    h.apply(&r);
    let wa = query::comp_info(&h.stage, &comp).unwrap().work_area;
    assert_eq!((wa.start, wa.end), (Time::ZERO, info.duration));
    // A click shows the work area in the Info panel (AE 26.2's wording).
    let s = h.session();
    let lines = crate::ae_panels::info::message_lines(&h.stage, &s.lock());
    assert_eq!(
        lines,
        [
            "Start: 0:00:03:00, End: 0:00:06:29",
            "Work Area Duration: 0:00:04:00"
        ]
    );
}

/// #769: Freeze Frame at 2:03 with Time Remapping on shows 0:00:02:03 in the
/// Time Remap row (the held source time), not 0.
#[test]
fn freeze_frame_shows_the_held_source_time() {
    use crate::actions::ids;
    let mut h = H::new();
    let comp = h.comp.clone();
    let inner = path(
        &h.run(
            "comp.create",
            json!({"width": 64, "height": 64, "fps": 30, "duration": 10 * SEC}),
        )["path"],
    );
    h.session().lock().open_comp(&comp);
    let pre = path(
        &h.run(
            "layer.create",
            json!({"comp": comp, "kind": "pre_comp", "source": inner}),
        )["path"],
    );
    let info = query::comp_info(&h.stage, &comp).unwrap();
    let at = Time::from_seconds(2.0) + Time(3 * SEC / 30);
    {
        let s = h.session();
        let mut s = s.lock();
        s.selected_layers = vec![pre.clone()];
        s.set_time(&info, at);
        s.reveal.insert(
            pre.clone(),
            crate::session::Reveal::Attrs(vec!["time_remap".into()]),
        );
    }
    // Time Remapping already on (the identity), as after Ctrl+Alt+T.
    h.run(
        "layer.time_remap",
        json!({"layers": [pre], "enabled": true}),
    );
    let mut tl = TimelinePanel::default();
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let r = h.action(&mut tl, Invocation::new(ids::FREEZE_FRAME));
    h.apply(&r);
    h.painted_text = Some(Vec::new());
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let texts = h.painted_text.clone().unwrap();
    let label = texts
        .iter()
        .find(|(s, _)| s == bae_ui::tr("Time Remap"))
        .map(|(_, r)| *r)
        .expect("Time Remap row");
    let on_row: Vec<&String> = texts
        .iter()
        .filter(|(_, r)| (r.center().y - label.center().y).abs() < 4.0)
        .map(|(s, _)| s)
        .collect();
    assert!(
        on_row.iter().any(|s| *s == "0:00:02:03"),
        "row shows {on_row:?}"
    );
    let _ = info;
}

/// AE's Time Navigator: double-click zooms to frames and back; dragging its
/// middle scrolls, dragging an end zooms.
#[test]
fn the_time_navigator_zooms_and_scrolls() {
    let mut h = H::new();
    let mut tl = h.bars();
    let axis = |tl: &TimelinePanel| tl.last_axis.unwrap();
    let full = axis(&tl).span;
    let nav = tl.last_navigator.unwrap();
    h.click(&mut tl, nav.center(), Modifiers::NONE);
    h.click(&mut tl, nav.center(), Modifiers::NONE);
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let frames = axis(&tl).span;
    assert!(frames < full, "zoomed to frames: {frames:?} < {full:?}");
    // Drag the right end out: a wider span, the start stays.
    let nav = tl.last_navigator.unwrap();
    let start = axis(&tl).start;
    h.drag(
        &mut tl,
        nav.right_center(),
        nav.right_center() + vec2(200.0, 0.0),
        Modifiers::NONE,
    );
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    assert!(axis(&tl).span > frames);
    assert_eq!(axis(&tl).start, start);
    // Drag the middle: same span, later start.
    let (span, start) = (axis(&tl).span, axis(&tl).start);
    let nav = tl.last_navigator.unwrap();
    h.drag(
        &mut tl,
        nav.center(),
        nav.center() + vec2(100.0, 0.0),
        Modifiers::NONE,
    );
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    assert_eq!(axis(&tl).span, span);
    assert!(axis(&tl).start > start);
}

/// Each end of the work area bar goes alone, pressed on its blue cap and moved
/// a point at a time as a mouse does; the middle moves both.
#[test]
fn the_work_area_ends_drag_one_at_a_time() {
    let mut h = H::new();
    let comp = h.comp.clone();
    let info = query::comp_info(&h.stage, &comp).unwrap();
    let frame = info.frame_duration();
    let set = |h: &mut H, start: Time, end: Time| {
        h.run(
            "comp.set_work_area",
            json!({"comp": comp, "start": start, "end": end}),
        );
    };
    let mut tl = h.bars();
    let mut dragged = |h: &mut H, from: Pos2, dx: f32| {
        h.frame(&mut tl, vec![Event::PointerMoved(from)], Modifiers::NONE);
        h.frame(
            &mut tl,
            vec![button(from, true, Modifiers::NONE)],
            Modifiers::NONE,
        );
        let steps = dx.abs().ceil() as i32;
        for i in 1..=steps {
            let at = from + vec2(dx * i as f32 / steps as f32, 0.0);
            let r = h.frame(&mut tl, vec![Event::PointerMoved(at)], Modifiers::NONE);
            assert!(r.invocations.is_empty(), "{:?}", r.invocations);
        }
        let end = from + vec2(dx, 0.0);
        let r = h.frame(
            &mut tl,
            vec![button(end, false, Modifiers::NONE)],
            Modifiers::NONE,
        );
        h.apply(&r);
        h.frame(&mut tl, Vec::new(), Modifiers::NONE);
        let wa = query::comp_info(&h.stage, &comp).unwrap().work_area;
        (wa.start, wa.end)
    };
    let (start, end) = (Time(3 * SEC), Time(7 * SEC));
    set(&mut h, start, end);
    let mut probe = h.bars();
    h.frame(&mut probe, Vec::new(), Modifiers::NONE);
    let second = x_of(&probe, 1.0) - x_of(&probe, 0.0);
    let bar = probe.last_work_area.unwrap();
    let y = bar.center().y;
    // On the cap, just outside the bar, and just inside it.
    for off in [-4.0, 0.0, 4.0] {
        for seconds in [1.0, -1.0] {
            let moved = Time(seconds as i64 * SEC);
            set(&mut h, start, end);
            let got = dragged(&mut h, pos2(bar.left() + off, y), seconds * second);
            assert_eq!(got, (start + moved, end), "start, {off} pt, {seconds} s");
            set(&mut h, start, end);
            let got = dragged(&mut h, pos2(bar.right() + off, y), seconds * second);
            assert_eq!(got, (start, end + moved), "end, {off} pt, {seconds} s");
        }
    }
    set(&mut h, start, end);
    let got = dragged(&mut h, bar.center(), second);
    assert_eq!(got, (Time(4 * SEC), Time(8 * SEC)), "the middle");
    // An end stops a frame before the other; all of it stops at the comp's.
    set(&mut h, start, end);
    let got = dragged(&mut h, pos2(bar.left(), y), 6.0 * second);
    assert_eq!(got, (end - frame, end));
    set(&mut h, start, end);
    let got = dragged(&mut h, pos2(bar.right(), y), -6.0 * second);
    assert_eq!(got, (start, start + frame));
    set(&mut h, start, end);
    let got = dragged(&mut h, bar.center(), -6.0 * second);
    assert_eq!(got, (Time::ZERO, Time(4 * SEC)));
    set(&mut h, start, end);
    let got = dragged(&mut h, bar.center(), 30.0 * second);
    assert_eq!(got, (info.duration - (end - start), info.duration));
    // Neither end leaves the comp.
    set(&mut h, start, end);
    let got = dragged(&mut h, pos2(bar.left(), y), -6.0 * second);
    assert_eq!(got, (Time::ZERO, end));
    set(&mut h, start, end);
    let got = dragged(&mut h, pos2(bar.right(), y), 30.0 * second);
    assert_eq!(got, (start, info.duration));
}

/// A paint stroke's row (AE): its eye and blend mode, and its duration bar,
/// which moves and trims in layer time.
#[test]
fn a_paint_strokes_row_switches_mixes_and_drags() {
    let mut h = H::new();
    let layer = h.layer.clone();
    h.run(
        "paint.add_stroke",
        json!({"layer": layer, "points": [[10.0, 10.0], [50.0, 20.0]], "time": 0}),
    );
    let effect = bae_motion::effect::effects_of(&h.stage, &layer).remove(0);
    let stroke = bae_motion::paint::strokes_of(&h.stage, &effect).remove(0);
    let span = json!({"stroke": stroke, "in_point": SEC, "out_point": 3 * SEC});
    h.run("paint.set_span", span);
    let mut tl = TimelinePanel::default();
    for id in [
        layer.to_string(),
        format!("{layer}#effects"),
        format!("{layer}#{effect}"),
        format!("{layer}#{stroke}"),
        format!("{layer}#{stroke}#options"),
    ] {
        tl.expanded.insert(id);
    }
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let span = |h: &H| {
        let view = h.stage.prim(&stroke).unwrap();
        ["in_point", "out_point"].map(|a| view.value(a).and_then(|v| v.as_time()).unwrap())
    };
    let bar = bar_rect(&tl, &stroke);
    assert!((bar.left() - x_of(&tl, 1.0)).abs() < 1.0, "{bar:?}");
    assert!((bar.right() - x_of(&tl, 3.0)).abs() < 1.0, "{bar:?}");
    // The body moves both ends, an end trims.
    let second = vec2(x_of(&tl, 2.0) - x_of(&tl, 1.0), 0.0);
    let r = h.drag(
        &mut tl,
        bar.center(),
        bar.center() + second,
        Modifiers::NONE,
    );
    assert_eq!(r.invocations[0].id, "paint.set_span");
    h.apply(&r);
    assert_eq!(span(&h), [Time(2 * SEC), Time(4 * SEC)]);
    h.undo();
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let end = pos2(bar.right() - 1.0, bar.center().y);
    let r = h.drag(&mut tl, end, end + second, Modifiers::NONE);
    h.apply(&r);
    assert_eq!(span(&h), [Time(SEC), Time(4 * SEC)]);
    // Clone settings are the Clone Stamp's only; the Brush has a color.
    let rows = |h: &H| {
        let props = crate::props::all_props(&h.stage, &layer);
        let of = props.into_iter().filter(|(p, _)| *p == stroke);
        of.map(|(_, attr)| attr).collect::<Vec<_>>()
    };
    assert!(rows(&h).contains(&"color".to_owned()));
    assert!(!rows(&h).iter().any(|a| a.starts_with("clone:")));
    let tool = json!({"path": stroke, "attr": "tool", "value": {"type": "enum", "value": "clone"}});
    h.run("attr.set", tool);
    let shown = rows(&h);
    for attr in ["clone:source", "clone:offset", "clone:time_shift"] {
        assert!(shown.contains(&attr.to_owned()), "{shown:?}");
    }
    assert!(!shown.contains(&"color".to_owned()), "{shown:?}");
}

/// The work area ends right after its last frame, at the end of the comp, too (AE 26.2.1): the
/// marker bin is beside the time graph, not over that end, and the end goes alone from there.
#[test]
fn the_end_of_the_work_area_is_not_under_the_marker_bin() {
    let mut h = H::new();
    let comp = h.comp.clone();
    let duration = query::comp_info(&h.stage, &comp).unwrap().duration;
    let start = Time(2 * SEC);
    for off in [-5.0, 0.0, 4.0] {
        h.run(
            "comp.set_work_area",
            json!({"comp": comp, "start": start, "end": duration}),
        );
        let mut tl = h.bars();
        h.frame(&mut tl, Vec::new(), Modifiers::NONE);
        let second = x_of(&tl, 1.0) - x_of(&tl, 0.0);
        let (bar, bin) = (tl.last_work_area.unwrap(), tl.last_marker_bin.unwrap());
        assert!(bar.right() + 6.0 <= bin.left(), "{bar:?} {bin:?}");
        assert_eq!(bar.right(), tl.last_axis.unwrap().x(duration));
        let from = pos2(bar.right() + off, bar.center().y);
        h.frame(&mut tl, vec![Event::PointerMoved(from)], Modifiers::NONE);
        h.frame(
            &mut tl,
            vec![button(from, true, Modifiers::NONE)],
            Modifiers::NONE,
        );
        for i in 1..=20 {
            let at = from - vec2(second * i as f32 / 20.0, 0.0);
            h.frame(&mut tl, vec![Event::PointerMoved(at)], Modifiers::NONE);
        }
        let end = from - vec2(second, 0.0);
        let r = h.frame(
            &mut tl,
            vec![button(end, false, Modifiers::NONE)],
            Modifiers::NONE,
        );
        h.apply(&r);
        let wa = query::comp_info(&h.stage, &comp).unwrap().work_area;
        assert_eq!((wa.start, wa.end), (start, duration - Time(SEC)), "{off}");
    }
}

/// An end of one of several selected layers dragged (AE 26.2.1, the same numbers): all of them
/// are trimmed by as much, each as far as it goes, and one Undo takes it back. The end of a
/// layer that is not selected is that layer's alone.
#[test]
fn an_end_of_one_selected_layer_trims_them_all() {
    let mut h = H::new();
    let comp = h.comp.clone();
    let inner = h.run("comp.create", json!({"fps": 30, "duration": 5 * SEC}));
    h.session().lock().open_comp(&comp);
    let frame = SEC / 30;
    let mut layer = |params: Json, span: Option<(i64, i64)>| {
        let made = path(&h.run("layer.create", params)["path"]);
        if let Some((from, to)) = span {
            let span = json!({"layers": [made], "in_point": from * frame, "out_point": to * frame});
            h.run("layer.trim", span);
        }
        made
    };
    let e = layer(
        json!({"comp": comp, "kind": "pre_comp", "source": inner["path"]}),
        None,
    );
    let solid = json!({"comp": comp, "kind": "solid"});
    let [d, c, b, a] =
        [(0, 300), (90, 210), (60, 180), (30, 120)].map(|s| layer(solid.clone(), Some(s)));
    let all = [&a, &b, &c, &d, &e];
    let spans = |h: &H| {
        all.map(|l| {
            let t = query::layer_timing(&h.stage, l);
            (t.in_point.0 / frame, t.out_point.0 / frame)
        })
    };
    let first = [(30, 120), (60, 180), (90, 210), (0, 300), (0, 150)];
    assert_eq!(spans(&h), first);
    // (What is selected, whose end, at which of its ends, by how many frames, what is then.)
    let cases: [(&[&PrimPath], &PrimPath, bool, f32, _); 8] = [
        (
            &[&a, &b, &c],
            &b,
            true,
            30.0,
            [(30, 150), (60, 210), (90, 240), (0, 300), (0, 150)],
        ),
        (
            &[&a, &b, &c],
            &b,
            true,
            -30.0,
            [(30, 90), (60, 150), (90, 180), (0, 300), (0, 150)],
        ),
        (
            &[&a, &b, &c],
            &b,
            false,
            -15.0,
            [(15, 120), (45, 180), (75, 210), (0, 300), (0, 150)],
        ),
        (
            &[&a, &b, &c],
            &b,
            false,
            30.0,
            [(60, 120), (90, 180), (120, 210), (0, 300), (0, 150)],
        ),
        // No further than a frame is left of each.
        (
            &[&a, &b, &c],
            &b,
            true,
            -105.0,
            [(30, 31), (60, 75), (90, 105), (0, 300), (0, 150)],
        ),
        (
            &[&a, &b, &c],
            &b,
            false,
            105.0,
            [(119, 120), (165, 180), (195, 210), (0, 300), (0, 150)],
        ),
        // Nor than its source: a comp of five seconds.
        (
            &[&a, &b, &e],
            &b,
            true,
            30.0,
            [(30, 150), (60, 210), (90, 210), (0, 300), (0, 150)],
        ),
        // Not one of those selected.
        (
            &[&a, &b],
            &d,
            true,
            -30.0,
            [(30, 120), (60, 180), (90, 210), (0, 270), (0, 150)],
        ),
    ];
    for (selected, caught, out, by, then) in cases {
        let mut tl = h.bars();
        h.session().lock().selected_layers = selected.iter().map(|l| (*l).clone()).collect();
        h.frame(&mut tl, Vec::new(), Modifiers::NONE);
        let bar = bar_rect(&tl, caught);
        let x = if out {
            bar.right() - 1.0
        } else {
            bar.left() + 1.0
        };
        let from = pos2(x, bar.center().y);
        let second = x_of(&tl, 1.0) - x_of(&tl, 0.0);
        let to = from + vec2(by / 30.0 * second, 0.0);
        let asked = h.drag(&mut tl, from, to, Modifiers::NONE);
        h.apply(&asked);
        assert_eq!(
            spans(&h),
            then,
            "{} by {by}",
            if out { "out" } else { "in" }
        );
        h.stage.undo(&h.author).unwrap();
        assert_eq!(spans(&h), first, "one step");
    }
}

/// AE 26.2.1: footage of 24 frames per second ends between two frames of a comp of 30. A
/// dragged end that comes near it, with Shift or without, lands on a frame; so does that
/// end itself when it is trimmed.
#[test]
fn a_dragged_end_lands_on_a_frame_beside_footage_that_ends_between_two() {
    let mut h = H::new();
    let other = path(
        &h.run(
            "comp.create",
            json!({"width": 64, "height": 36, "fps": 24, "duration": Time::from_seconds(101.0 / 24.0)}),
        )["path"],
    );
    let film = path(
        &h.run(
            "layer.create",
            json!({"comp": h.comp, "kind": "pre_comp", "source": other}),
        )["path"],
    );
    let layer = h.layer.clone();
    h.run(
        "layer.trim",
        json!({"layers": [layer], "in_point": 0, "out_point": Time::from_seconds(3.0)}),
    );
    let out = |h: &H, l: &PrimPath| query::layer_timing(&h.stage, l).out_point.0 as f64;
    let frame = (SEC / 30) as f64;
    assert_eq!(out(&h, &film) / frame, 126.25);
    let mut tl = h.bars();
    let y = |tl: &TimelinePanel, l: &PrimPath| {
        let bar = tl.last_bars.iter().find(|(p, _)| p == l).unwrap();
        bar.1.center().y
    };
    let at = pos2(x_of(&tl, 3.0) - 1.0, y(&tl, &layer));
    let near = pos2(x_of(&tl, 101.0 / 24.0) + 1.0, at.y);
    let r = h.drag(&mut tl, at, near, Modifiers::SHIFT);
    h.apply(&r);
    assert_eq!(out(&h, &layer) / frame, 126.0);
    // The film's own end, a second back.
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let at = pos2(x_of(&tl, 101.0 / 24.0) - 1.0, y(&tl, &film));
    let to = at - vec2(x_of(&tl, 1.0) - x_of(&tl, 0.0), 0.0);
    h.session().lock().selected_layers = vec![film.clone()];
    let r = h.drag(&mut tl, at, to, Modifiers::NONE);
    h.apply(&r);
    assert_eq!(out(&h, &film) / frame, 96.0);
}

#[test]
fn gaps_pan_behind_slips_the_trimmed_body_unless_alt_is_held() {
    let mut h = H::new();
    let comp = h.comp.clone();
    let inner = path(&h.run("comp.create", json!({"width": 64, "height": 64, "fps": 30}))["path"]);
    h.session().lock().open_comp(&comp);
    let pre = path(
        &h.run(
            "layer.create",
            json!({"comp": comp, "kind": "pre_comp", "source": inner}),
        )["path"],
    );
    h.run(
        "layer.trim",
        json!({"layers": [pre], "in_point": 2 * SEC, "out_point": 5 * SEC}),
    );
    let tools = crate::tools::SharedTools::default();
    tools.lock().set(crate::tools::Tool::PanBehind);
    h.resources.insert(tools);
    let mut tl = TimelinePanel::default();
    h.session().lock().selected_layers = vec![pre.clone()];
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let b = bar_rect(&tl, &pre);

    let from = pos2(x_of(&tl, 4.0), b.center().y);
    let to = pos2(x_of(&tl, 3.0), b.center().y);
    let r = h.drag(&mut tl, from, to, Modifiers::NONE);
    assert_eq!(r.invocations[0].id, "layer.slip");
    h.apply(&r);
    let t = query::layer_timing(&h.stage, &pre);
    assert_eq!((t.in_point, t.out_point), (Time(2 * SEC), Time(5 * SEC)));
    assert_eq!(t.start_time, Time(-SEC));
    h.undo();
    assert_eq!(query::layer_timing(&h.stage, &pre).start_time, Time::ZERO);
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let r = h.drag(&mut tl, from, to, alt());
    assert_eq!(r.invocations[0].id, "layer.shift_time");
}
