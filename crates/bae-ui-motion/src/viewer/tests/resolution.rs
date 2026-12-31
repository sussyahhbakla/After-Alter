//! Resolution: the comp's or Auto, nested comps, shortcuts.

use super::*;

#[test]
fn the_viewer_renders_at_the_comps_resolution_or_auto() {
    let mut h = H::new();
    assert_eq!(h.viewer.render_factor, [1; 2]);
    // View > Resolution > Half (Cmd/Ctrl+Shift+J): the comp's resolution, which
    // Composition Settings shows too.
    let r = tool_action(&h, crate::tools::ids::RESOLUTION, json!({"factor": 2}));
    let p = one(&r, "comp.set_settings");
    assert_eq!(p["resolution"], json!([2, 2]));
    h.apply(&r);
    assert_eq!(
        h.value(&h.comp, "resolution"),
        Some(Value::Vec2([2.0, 2.0]))
    );
    assert_eq!(h.viewer.render_factor, [2; 2]);
    // Composition Settings changing it: the viewer follows.
    h.run(
        "comp.set_settings",
        json!({"comp": h.comp, "resolution": [3, 3]}),
    );
    h.frame(Vec::new(), Modifiers::NONE);
    assert_eq!(h.viewer.render_factor, [3; 2]);
    // One undo step.
    h.stage.undo(&h.author).unwrap();
    h.frame(Vec::new(), Modifiers::NONE);
    assert_eq!(h.viewer.render_factor, [2; 2]);
    // Auto: the step the magnification hides.
    h.session().lock().fixed_resolution = false;
    for (zoom, factor) in [(1.0, 1), (0.5, 2), (0.333, 3), (0.25, 4), (2.0, 1)] {
        h.viewer.zoom = Some(zoom);
        h.frame(Vec::new(), Modifiers::NONE);
        assert_eq!(h.viewer.render_factor, [factor; 2], "{zoom}");
    }
    // Choosing a resolution turns Auto off.
    let r = tool_action(&h, crate::tools::ids::RESOLUTION, json!({"factor": 1}));
    h.apply(&r);
    assert!(h.session().lock().fixed_resolution);
    assert_eq!(h.viewer.render_factor, [1; 2]);
}

#[test]
fn resolution_recurse_sets_nested_comps_and_ae_shortcuts_are_bound() {
    let mut h = H::new();
    let inner = path(&h.run("comp.create", json!({"width": 100, "height": 100}))["path"]);
    h.run(
        "layer.create",
        json!({"comp": h.comp, "kind": "pre_comp", "source": inner}),
    );
    let r = tool_action(
        &h,
        crate::tools::ids::RESOLUTION,
        json!({"factor": 4, "nested": true}),
    );
    assert_eq!(r.invocations.len(), 2, "{:?}", r.invocations);
    h.apply(&r);
    assert_eq!(h.value(&inner, "resolution"), Some(Value::Vec2([4.0, 4.0])));
    // AE's shortcuts (Cmd/Ctrl+J, +Shift, …).
    let bound = crate::actions::bindings().bindings;
    let half = bound
        .iter()
        .find(|b| b.action == crate::tools::ids::RESOLUTION && b.params == json!({"factor": 2}))
        .expect("Half bound");
    assert_eq!(half.chord.to_string(), "Cmd+Shift+J");
}

#[test]
fn mouse_wheel_over_resolution_field_steps_and_clamps_resolution() {
    let mut h = H::new();
    // Default session uses Auto resolution, shown in parentheses as "(Full)".
    let pos = h.labeled("(Full)").expect("resolution field");
    let scroll = |h: &mut H, dy: f32| {
        h.move_to(pos, Modifiers::NONE, Vec::new());
        h.move_to(
            pos,
            Modifiers::NONE,
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: vec2(0.0, dy),
                modifiers: Modifiers::NONE,
                phase: egui::TouchPhase::Move,
            }],
        )
    };

    // Scrolling up at (Full) (1) clamps without emitting a command.
    let r = scroll(&mut h, 1.0);
    assert!(r.invocations.is_empty(), "{:?}", r.invocations);
    assert_eq!(h.viewer.render_factor, [1; 2]);

    // Scroll down through Half (2), Third (3), Quarter (4); stepping fixes resolution.
    for expected in [2u32, 3, 4] {
        let r = scroll(&mut h, -1.0);
        let p = one(&r, "comp.set_settings");
        assert_eq!(p["resolution"], json!([expected, expected]));
        h.apply(&r);
        assert!(h.session().lock().fixed_resolution);
        assert_eq!(h.viewer.render_factor, [expected; 2]);
    }

    // Scrolling down at Quarter (4) clamps without emitting a command.
    let r = scroll(&mut h, -1.0);
    assert!(r.invocations.is_empty(), "{:?}", r.invocations);
    assert_eq!(h.viewer.render_factor, [4; 2]);

    // Scroll back up to Third (3), Half (2), Full (1).
    for expected in [3u32, 2, 1] {
        let r = scroll(&mut h, 1.0);
        let p = one(&r, "comp.set_settings");
        assert_eq!(p["resolution"], json!([expected, expected]));
        h.apply(&r);
        assert_eq!(h.viewer.render_factor, [expected; 2]);
    }

    // Scrolling up at fixed Full (1) clamps without emitting a command.
    let r = scroll(&mut h, 1.0);
    assert!(r.invocations.is_empty(), "{:?}", r.invocations);
    assert_eq!(h.viewer.render_factor, [1; 2]);
}

/// A trackpad's many small movements are one step per notch's worth, not one
/// each; what is left over is forgotten when the pointer goes elsewhere.
#[test]
fn a_trackpad_steps_the_resolution_once_per_notch() {
    let mut h = H::new();
    let pos = h.labeled("(Full)").expect("resolution field");
    let swipe = |h: &mut H, dy: f32| {
        let event = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, dy),
            modifiers: Modifiers::NONE,
            phase: egui::TouchPhase::Move,
        };
        h.move_to(pos, Modifiers::NONE, vec![event])
    };
    h.move_to(pos, Modifiers::NONE, Vec::new());
    for _ in 0..4 {
        let r = swipe(&mut h, -10.0);
        assert!(r.invocations.is_empty(), "{:?}", r.invocations);
    }
    let r = swipe(&mut h, -10.0);
    assert_eq!(one(&r, "comp.set_settings")["resolution"], json!([2, 2]));
    h.apply(&r);
    assert!(swipe(&mut h, -40.0).invocations.is_empty());
    h.move_to(pos + vec2(0.0, -300.0), Modifiers::NONE, Vec::new());
    h.move_to(pos, Modifiers::NONE, Vec::new());
    assert!(swipe(&mut h, -40.0).invocations.is_empty());
}
