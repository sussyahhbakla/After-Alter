//! View Options, Panel Background Color, Custom Resolution and Create Camera
//! from 3D View.

use super::*;

/// View Options, Panel Background Color, Resolution (check marks, Custom…)
/// and Create Camera from 3D View.
#[test]
fn view_options_background_custom_resolution_and_camera_from_view() {
    use crate::dialogs::Dialog;
    use crate::viewer::view_options::{Background, ids as vo};
    use crate::viewer::view3d::{View3d, ViewCamera, ids};
    let mut h = H::new();
    let open = |h: &H| crate::dialogs::shared(&h.resources).lock().open.take();
    tool_action(&h, vo::VIEW_OPTIONS, json!({}));
    assert!(matches!(open(&h), Some(Dialog::ViewOptions(v)) if v.0.handles && v.0.masks && v.1));
    // Panel Background Color: the pasteboard and the menu's check mark.
    tool_action(&h, vo::PANEL_BACKGROUND, json!({"color": "white"}));
    assert_eq!(
        h.session().lock().panel_background.choice,
        Background::White
    );
    assert!(crate::viewer::view_options::background_checked(
        &h.resources,
        "white"
    ));
    assert!(!crate::viewer::view_options::background_checked(
        &h.resources,
        "medium_gray"
    ));
    // Custom Resolution: every 2nd pixel across, every 3rd down.
    tool_action(&h, vo::CUSTOM_RESOLUTION, json!({}));
    assert!(matches!(
        open(&h),
        Some(Dialog::CustomResolution {
            steps: [1, 1],
            nested: false
        })
    ));
    let mut requests = PanelRequests::default();
    {
        let pid = PanelId::new("composition");
        let mut cx = PanelContext::new(
            &pid,
            "Composition",
            &h.stage,
            &h.author,
            &h.resources,
            &mut requests,
        );
        crate::viewer::set_resolution(&mut cx, &h.session(), [2, 3], false);
    }
    h.apply(&requests);
    assert_eq!(crate::viewer::comp_steps(&h.stage, &h.comp), [2, 3]);
    // View ▸ Resolution's check marks follow the comp: Custom, then Half.
    let checked =
        |h: &H, f| crate::viewer::view_options::resolution_checked(&h.stage, &h.resources, f);
    assert!(checked(&h, None) && !checked(&h, Some(2)));
    let r = tool_action(&h, crate::tools::ids::RESOLUTION, json!({"factor": 2}));
    h.apply(&r);
    assert!(checked(&h, Some(2)) && !checked(&h, None) && !checked(&h, Some(1)));
    // Auto (the viewer picks): nothing checked.
    h.session().lock().fixed_resolution = false;
    assert!(!checked(&h, Some(2)));
    // Create Camera from 3D View: only away from Active Camera; the camera
    // stands where Custom View 1 looks from.
    assert!(!crate::viewer::view3d::can_create_camera(&h.resources));
    tool_action(&h, ids::SWITCH, json!({"view": "custom_1"}));
    assert!(crate::viewer::view3d::can_create_camera(&h.resources));
    let r = tool_action(&h, ids::CREATE_CAMERA, json!({}));
    h.apply(&r);
    let camera = query::comp_layers(&h.stage, &h.comp)
        .into_iter()
        .find(|l| query::layer_kind(&h.stage, l).as_deref() == Some("camera"))
        .expect("a camera");
    let size = DVec2::new(640.0, 360.0);
    let ViewCamera::Perspective {
        position, target, ..
    } = ViewCamera::initial(View3d::Custom(1), size, 1.0)
    else {
        panic!("perspective");
    };
    assert!(close3(
        h.v3(&camera, "transform:position"),
        position.to_array()
    ));
    assert!(close3(
        h.v3(&camera, "transform:point_of_interest"),
        target.to_array()
    ));
}

/// Off, the paths of masks and shapes show again once one is begun, not with the tool and not
/// for a selected mask (AE 26.2.1).
#[test]
fn mask_and_shape_paths_show_once_one_is_drawn() {
    let mut h = H::new();
    let a = h.solid([200.0, 100.0], [320.0, 180.0]);
    h.run(
        "mask.create",
        json!({"layer": a, "kind": "rect", "position": [100.0, 50.0], "size": [100.0, 50.0]}),
    );
    let mask = h.children(&a.child("masks").unwrap())[0].clone();
    h.select(&[&a]);
    let shown = |h: &H| h.session().lock().view_options.paths;
    let hide = |h: &mut H| {
        h.session().lock().view_options.paths = false;
        h.frame(Vec::new(), Modifiers::NONE);
        assert!(!shown(h));
    };
    h.tools().lock().set(Tool::Selection);
    hide(&mut h);
    for tool in [Tool::Pen, Tool::Rectangle, Tool::Selection] {
        h.tools().lock().set(tool);
        h.frame(Vec::new(), Modifiers::NONE);
        assert!(!shown(&h), "{tool:?} is only taken");
    }
    h.session().lock().selected_groups = vec![format!("{a}#{mask}")];
    h.frame(Vec::new(), Modifiers::NONE);
    assert!(!shown(&h), "the mask is only selected");
    let path = (mask.clone(), "path".to_owned());
    h.session().lock().selected_props = vec![path];
    h.frame(Vec::new(), Modifiers::NONE);
    assert!(!shown(&h), "its Mask Path is only selected");

    // The first point of the Pen.
    h.tools().lock().set(Tool::Pen);
    let r = h.click(260.0, 160.0, Modifiers::NONE);
    h.apply(&r);
    h.frame(Vec::new(), Modifiers::NONE);
    assert!(shown(&h));
    // Turned off by hand it stays off, and comes with the next point.
    hide(&mut h);
    h.frame(Vec::new(), Modifiers::NONE);
    assert!(!shown(&h));
    let r = h.click(300.0, 160.0, Modifiers::NONE);
    h.apply(&r);
    h.frame(Vec::new(), Modifiers::NONE);
    assert!(shown(&h));

    // A shape tool: with the press, drawn or not.
    h.tools().lock().set(Tool::Rectangle);
    hide(&mut h);
    let r = h.click(260.0, 160.0, Modifiers::NONE);
    h.apply(&r);
    h.frame(Vec::new(), Modifiers::NONE);
    assert!(shown(&h));
    hide(&mut h);
    h.drag_to((260.0, 160.0), (300.0, 200.0), Modifiers::NONE);
    assert!(shown(&h));
    let r = h.release((300.0, 200.0), Modifiers::NONE);
    h.apply(&r);
    h.frame(Vec::new(), Modifiers::NONE);
    assert!(shown(&h));
}
