//! Free Transform Points on a mask.

use super::*;

#[test]
fn free_transform_points_moves_and_scales_a_mask() {
    let mut h = H::new();
    let a = h.solid([200.0, 100.0], [320.0, 180.0]);
    h.run(
        "mask.create",
        json!({"layer": a, "kind": "rect", "position": [100.0, 50.0], "size": [100.0, 50.0]}),
    );
    let mask = h.children(&a.child("masks").unwrap())[0].clone();
    h.select(&[&a]);
    h.tools().lock().set(Tool::Selection);
    // Double-click the top edge of the mask (comp y 155).
    h.click(320.0, 155.0, Modifiers::NONE);
    h.click(320.0, 155.0, Modifiers::NONE);
    assert!(h.viewer.select.free.is_some(), "free transform box");
    // Drag inside the box (away from the movable center anchor): every vertex
    // moves; the layer does not.
    let r = h.drag((340.0, 190.0), (360.0, 200.0), Modifiers::NONE);
    one(&r, "path.set_vertices");
    h.apply(&r);
    let b = h.bezier(&mask);
    assert!(
        near(b.vertices[0], [170.0, 35.0]) && near(b.vertices[2], [70.0, 85.0]),
        "{:?}",
        b.vertices
    );
    assert!(close3(h.v3(&a, "transform:position"), [320.0, 180.0, 0.0]));
    h.stage.undo(&h.author).unwrap();
    h.frame(Vec::new(), Modifiers::NONE);
    // The bottom-right handle (comp (370, 205)) out by (50, 25): 1.5 times
    // the size, the opposite (top-left) corner staying put (AE).
    let r = h.drag((370.0, 205.0), (420.0, 230.0), Modifiers::NONE);
    h.apply(&r);
    let b = h.bezier(&mask);
    assert!(
        near(b.vertices[0], [200.0, 25.0]) && near(b.vertices[2], [50.0, 100.0]),
        "{:?}",
        b.vertices
    );
    h.stage.undo(&h.author).unwrap();
    h.frame(Vec::new(), Modifiers::NONE);
    // Cmd/Ctrl: around the box's anchor (its center): twice the size.
    let r = h.drag((370.0, 205.0), (420.0, 230.0), Modifiers::COMMAND);
    h.apply(&r);
    let b = h.bezier(&mask);
    assert!(
        near(b.vertices[0], [200.0, 0.0]) && near(b.vertices[2], [0.0, 100.0]),
        "{:?}",
        b.vertices
    );
    // Esc ends it; the menu command starts it again on the mask selected in
    // the Timeline.
    h.key(Key::Escape);
    assert!(h.viewer.select.free.is_none());
    h.session().lock().selected_groups = vec![format!("{a}#{mask}")];
    let mut requests = PanelRequests::default();
    {
        let pid = PanelId::new("timeline");
        let mut cx = PanelContext::new(
            &pid,
            "Timeline",
            &h.stage,
            &h.author,
            &h.resources,
            &mut requests,
        );
        use bae_ui::ActionHandler as _;
        let inv = Invocation::new(crate::tools::ids::FREE_TRANSFORM);
        assert!(crate::tools::ToolActions.handle(&inv, &mut cx));
    }
    h.frame(Vec::new(), Modifiers::NONE);
    assert!(h.viewer.select.free.is_some());
    // Enter ends it, too, and does not open the layer; the next one does.
    let opened = |h: &H| h.session().lock().layer_panel.clone();
    let enter = crate::actions::ids::OPEN_SOURCE;
    assert!(h.action(enter));
    assert!(h.viewer.select.free.is_none());
    assert_eq!(opened(&h), None);
    assert!(h.action(enter));
    assert_eq!(opened(&h), Some(a));
}

#[test]
fn free_transform_anchor_moves_and_pivots_scale_and_rotation() {
    let mut h = H::new();
    let a = h.solid([200.0, 100.0], [320.0, 180.0]);
    h.run(
        "mask.create",
        json!({"layer": a, "kind": "rect", "position": [100.0, 50.0], "size": [100.0, 50.0]}),
    );
    let mask = h.children(&a.child("masks").unwrap())[0].clone();
    h.select(&[&a]);
    h.tools().lock().set(Tool::Selection);
    h.click(320.0, 155.0, Modifiers::NONE);
    h.click(320.0, 155.0, Modifiers::NONE);
    assert!(h.viewer.select.free.is_some());

    // Drag the center anchor from (320, 180) to (350, 180) (layer space (130, 50)):
    // vertices stay untouched and no path.set_vertices command is emitted.
    let before = h.bezier(&mask).vertices;
    let r = h.drag((320.0, 180.0), (350.0, 180.0), Modifiers::NONE);
    assert!(
        r.invocations.is_empty(),
        "moving the anchor alone should not emit commands: {:?}",
        r.invocations
    );
    assert_eq!(h.bezier(&mask).vertices, before);

    // Cmd/Ctrl-drag the bottom-right handle (370, 205) to (390, 230): scales 2x
    // around the moved anchor (layer space (130, 50)), mapping (150, 75) -> (170, 100)
    // and (50, 25) -> (-30, 0).
    let r = h.drag((370.0, 205.0), (390.0, 230.0), Modifiers::COMMAND);
    one(&r, "path.set_vertices");
    h.apply(&r);
    let b = h.bezier(&mask);
    assert!(
        near(b.vertices[0], [170.0, 0.0]) && near(b.vertices[2], [-30.0, 100.0]),
        "expected scaling around moved anchor: {:?}",
        b.vertices
    );
    let center_at = |h: &mut H, x: f64, y: f64| {
        h.frame(Vec::new(), Modifiers::NONE);
        let center = h.viewer.select.free.as_ref().unwrap().center();
        let want = bae_anim::glam::DVec2::new(x, y);
        assert!((center - want).length() < 1e-6, "{center}, not {want}");
    };
    // It stays where it is, also when the box is moved or scaled about the opposite corner
    // (AE 26.2.1; the box is at (-30, 0) to (170, 100) in the layer, (190, 130) to (390, 230)
    // in the comp).
    center_at(&mut h, 130.0, 50.0);
    let r = h.drag((250.0, 200.0), (260.0, 205.0), Modifiers::NONE);
    h.apply(&r);
    center_at(&mut h, 130.0, 50.0);
    let r = h.drag((400.0, 235.0), (420.0, 255.0), Modifiers::NONE);
    h.apply(&r);
    assert!(near(h.bezier(&mask).vertices[2], [-20.0, 125.0]));
    center_at(&mut h, 130.0, 50.0);
    // Begun again it is in the middle, and goes along until it is moved.
    h.viewer.select.free = None;
    h.click(290.0, 135.0, Modifiers::NONE);
    h.click(290.0, 135.0, Modifiers::NONE);
    center_at(&mut h, 90.0, 65.0);
    let r = h.drag((250.0, 215.0), (260.0, 215.0), Modifiers::NONE);
    h.apply(&r);
    center_at(&mut h, 100.0, 65.0);
    let r = h.drag((430.0, 255.0), (450.0, 275.0), Modifiers::NONE);
    h.apply(&r);
    center_at(&mut h, 110.0, 75.0);
    // Shift holds it to no axis.
    let r = h.drag((330.0, 205.0), (350.0, 215.0), Modifiers::SHIFT);
    assert!(r.invocations.is_empty());
    center_at(&mut h, 130.0, 85.0);
}

#[test]
fn free_transform_uses_rotate_icon_cursor_and_live_mask_preview() {
    let mut h = H::new();
    let a = h.solid([200.0, 100.0], [320.0, 180.0]);
    h.run(
        "mask.create",
        json!({"layer": a, "kind": "rect", "position": [100.0, 50.0], "size": [100.0, 50.0]}),
    );
    // Give the layer animated Position so we can also verify motion paths hide
    // during Free Transform Points.
    h.run(
        "attr.set_animated",
        json!({"path": a, "attr": "transform:position", "animated": true, "time": 0}),
    );
    h.run(
        "attr.set_at",
        json!({"path": a, "attr": "transform:position", "time": bae_model::Time::FLICKS_PER_SECOND, "value": {"type": "vec3", "value": [420.0, 180.0, 0.0]}}),
    );
    h.select(&[&a]);
    h.tools().lock().set(Tool::Selection);
    h.click(320.0, 155.0, Modifiers::NONE);
    h.click(320.0, 155.0, Modifiers::NONE);

    let view = h.viewer.last_view.unwrap();
    let f = h
        .viewer
        .select
        .free
        .as_ref()
        .expect("free transform active");
    // Outside the box within ROTATE_RING: custom Icon::Rotate cursor, not Alias.
    let outside = view.to_screen(bae_anim::glam::DVec2::new(382.0, 180.0));
    assert_eq!(
        f.cursor(&view, outside),
        Some(crate::tools::cursor::Cursor::Own(
            bae_ui::cursor::Shape::Icon {
                icon: bae_ui::icons::Icon::Rotate,
                hot: egui::vec2(8.0, 8.0),
                mark: None,
            }
        ))
    );
    // Motion path must stay hidden while Free Transform Points is active.
    h.frame(Vec::new(), Modifiers::NONE);
    assert!(
        h.viewer.motion_path.last.keys.is_empty() && h.viewer.motion_path.last.dots.is_empty(),
        "motion path should hide while editing free transform"
    );
    // The open box alone is no edit in progress, which would stop playback.
    assert!(h.viewer.select.path_editing() && !h.viewer.select.path_dragging());

    // Drag inside the box without releasing: last_comp must already hold the
    // previewed mask vertices live before mouse-up.
    h.drag_to((340.0, 190.0), (360.0, 200.0), Modifiers::NONE);
    assert!(h.viewer.select.path_dragging());
    let comp = h.viewer.last_comp.as_ref().expect("evaluated comp");
    let live_mask = &comp.layer(&a).unwrap().masks[0].shape;
    assert!(
        near(live_mask.vertices[0], [170.0, 35.0]) && near(live_mask.vertices[2], [70.0, 85.0]),
        "live comp should contain previewed mask vertices during drag: {:?}",
        live_mask.vertices
    );
    let r = h.release((360.0, 200.0), Modifiers::NONE);
    one(&r, "path.set_vertices");
}

/// While the box is dragged the picture is the one there will be: for a path another layer's
/// expression reads, and for one with an expression of its own.
#[test]
fn what_expressions_make_of_the_dragged_path_is_in_the_picture() {
    for own in [false, true] {
        let mut h = H::new();
        let layers = [0, 1].map(|_| h.solid([200.0, 100.0], [320.0, 180.0]));
        let mut masks = Vec::new();
        for layer in &layers {
            h.run(
                "mask.create",
                json!({"layer": layer, "kind": "rect", "position": [100.0, 50.0], "size": [100.0, 50.0]}),
            );
            masks.push(h.children(&layer.child("masks").unwrap())[0].clone());
        }
        let mut sources = vec![(&masks[1], "thisComp.layer(2).mask(1).maskPath")];
        if own {
            let path = "createPath([[10, 10], [60, 10], [60, 40], [10, 40]], [], [], true)";
            sources.push((&masks[0], path));
        }
        for (mask, source) in sources {
            h.run(
                "attr.set_expression",
                json!({"path": mask, "attr": "path", "source": source}),
            );
        }
        h.select(&[&layers[0]]);
        h.tools().lock().set(Tool::Selection);
        h.tools().lock().free_transform_request = true;
        h.frame(Vec::new(), Modifiers::NONE);
        h.frame(Vec::new(), Modifiers::NONE);
        let center = h.viewer.select.free.as_ref().expect("the box").center();
        let from = (center.x + 220.0 + 12.0, center.y + 130.0 + 8.0);
        let to = (from.0 + 20.0, from.1 + 10.0);
        let before = h.bezier(&masks[0]).vertices;
        h.drag_to(from, to, Modifiers::NONE);
        h.frame(Vec::new(), Modifiers::NONE);
        let shapes = |h: &H| {
            let comp = h.viewer.last_comp.clone().expect("evaluated comp");
            [0, 1].map(|i| {
                comp.layer(&layers[i]).unwrap().masks[0]
                    .shape
                    .vertices
                    .clone()
            })
        };
        let during = shapes(&h);
        let r = h.release(to, Modifiers::NONE);
        h.apply(&r);
        h.frame(Vec::new(), Modifiers::NONE);
        let after = shapes(&h);
        assert_ne!(h.bezier(&masks[0]).vertices, before, "nothing was dragged");
        for (now, then) in during.iter().zip(&after) {
            assert_eq!(now.len(), then.len());
            let same = now.iter().zip(then).all(|(a, b)| near(*a, *b));
            assert!(same, "own expression {own}: {during:?}, let go {after:?}");
        }
        assert!(near(during[0][0], during[1][0]), "the other follows");
    }
}
