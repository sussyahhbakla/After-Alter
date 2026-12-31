//! Rulers, guides, grids and safe areas (View menu).

use super::*;

/// View ▸ Show Rulers; a guide dragged out of the top ruler (guides hidden:
/// they show again); Snap to Guides; a guide dragged back onto the ruler goes
/// away (each one undo step).
#[test]
fn rulers_guides_and_snapping_to_guides() {
    let mut h = H::new();
    let solid = h.solid([100.0, 100.0], [320.0, 180.0]);
    tool_action(&h, "motion.view.show_rulers", json!({}));
    assert!(h.session().lock().view_options.rulers);
    tool_action(&h, "motion.view.show_guides", json!({}));
    assert!(!h.session().lock().view_options.guides);
    h.frame(Vec::new(), Modifiers::NONE);
    // Out of the top ruler (16 points under the Composition Navigator) to
    // comp y ≈ 100.
    let ruler = crate::viewer::navigator::HEIGHT + 8.0;
    let to = h.screen(320.0, 100.0);
    let from = egui::pos2(to.x, ruler);
    h.move_to(from, Modifiers::NONE, Vec::new());
    h.pointer_button(from, true, Modifiers::NONE);
    for i in 1..=4 {
        h.move_to(
            from + (to - from) * (i as f32 / 4.0),
            Modifiers::NONE,
            Vec::new(),
        );
    }
    let r = h.pointer_button(to, false, Modifiers::NONE);
    h.apply(&r);
    let g = crate::viewer::guides::guides_of(&h.stage, &h.comp);
    assert_eq!(g.len(), 1);
    assert!(!g[0].vertical && (g[0].at - 100.0).abs() <= 1.0, "{g:?}");
    assert!(h.session().lock().view_options.guides, "shown again");
    // Snap to Guides: grabbed near its top edge (y 130 is the nearest feature),
    // dragged up 26 px to 104, the solid's top snaps to the guide.
    // (On from the start, as in AE.)
    assert!(h.session().lock().view_options.snap_guides);
    h.select(&[&solid]);
    h.frame(Vec::new(), Modifiers::NONE);
    let r = h.drag((320.0, 140.0), (320.0, 114.0), Modifiers::NONE);
    h.apply(&r);
    let p = h.v3(&solid, "transform:position");
    assert!((p[1] - (g[0].at + 50.0)).abs() < 1e-6, "{p:?}");
    // Back onto the ruler: removed.
    h.session().lock().selected_layers.clear();
    h.frame(Vec::new(), Modifiers::NONE);
    let on = h.screen(100.0, g[0].at);
    h.move_to(on, Modifiers::NONE, Vec::new());
    h.pointer_button(on, true, Modifiers::NONE);
    for i in 1..=4 {
        h.move_to(
            on + (egui::pos2(on.x, ruler) - on) * (i as f32 / 4.0),
            Modifiers::NONE,
            Vec::new(),
        );
    }
    let r = h.pointer_button(egui::pos2(on.x, ruler), false, Modifiers::NONE);
    h.apply(&r);
    assert!(crate::viewer::guides::guides_of(&h.stage, &h.comp).is_empty());
}

/// The rulers' zero point: dragged out of the corner where the rulers meet
/// onto the comp, double-clicking the corner puts it back on the top-left.
#[test]
fn ruler_origin_is_dragged_out_of_the_corner() {
    let mut h = H::new();
    tool_action(&h, "motion.view.show_rulers", json!({}));
    h.frame(Vec::new(), Modifiers::NONE);
    let corner = egui::pos2(8.0, crate::viewer::navigator::HEIGHT + 8.0);
    let to = h.screen(200.0, 120.0);
    h.move_to(corner, Modifiers::NONE, Vec::new());
    h.pointer_button(corner, true, Modifiers::NONE);
    for i in 1..=4 {
        let p = corner + (to - corner) * (i as f32 / 4.0);
        h.move_to(p, Modifiers::NONE, Vec::new());
    }
    let r = h.pointer_button(to, false, Modifiers::NONE);
    assert!(r.invocations.is_empty(), "not project data");
    let origin = h.viewer.rulers.origin(Some(&h.comp));
    assert!(
        (origin - DVec2::new(200.0, 120.0)).length() <= 1.0,
        "{origin:?}"
    );
    // No guide was made on the way.
    assert!(crate::viewer::guides::guides_of(&h.stage, &h.comp).is_empty());
    h.move_to(corner, Modifiers::NONE, Vec::new());
    for _ in 0..2 {
        h.pointer_button(corner, true, Modifiers::NONE);
        h.pointer_button(corner, false, Modifiers::NONE);
    }
    assert_eq!(h.viewer.rulers.origin(Some(&h.comp)), DVec2::ZERO);
}

/// AE 26.2.1: only Timeline and Effect Controls share these four Composition shortcuts.
#[test]
fn composition_shortcuts_reach_timeline_and_effect_controls_but_not_project() {
    let keys = crate::actions::bindings().bindings;
    for chord in ["Slash", "Quote", "Alt+Quote", "Shift+Quote"] {
        let chord = bae_ui::Chord::parse(chord).unwrap();
        let in_panel = |panel: &str| {
            keys.iter()
                .find(|k| k.chord == chord && k.when.as_deref() == Some(panel))
        };
        let comp = in_panel("composition").unwrap();
        for panel in ["timeline", "effect_controls"] {
            let got = in_panel(panel).unwrap_or_else(|| panic!("{panel}: {chord}"));
            assert_eq!(got.action, comp.action);
            assert_eq!(got.params, comp.params);
        }
        assert!(in_panel("project").is_none());
    }
}

/// Shift+' is AE's other Show/Hide Grid key (TitleActionSafeToggle; every
/// AE dictionary names it Show/Hide Grid); ' toggles Title/Action Safe.
#[test]
fn apostrophe_keys_toggle_grid_safe_zones_and_proportional_grid() {
    let keys = crate::actions::bindings().bindings;
    let action = |chord: &str| {
        keys.iter()
            .find(|b| b.chord.to_string() == chord && b.when.as_deref() == Some("composition"))
            .map(|b| b.action.clone())
    };
    assert_eq!(
        action("Shift+Quote").as_deref(),
        Some("motion.view.show_grid")
    );
    assert_eq!(
        action("Quote").as_deref(),
        Some("motion.view.title_action_safe")
    );
    assert_eq!(
        action("Alt+Quote").as_deref(),
        Some("motion.view.proportional_grid")
    );
}

/// Snap to Grid snaps to the gridlines and their subdivisions (Preferences >
/// Grids & Guides: every 80 px, 4 subdivisions by default).
#[test]
fn snap_to_grid_reaches_subdivisions() {
    let h = H::new();
    let info = bae_motion::query::comp_info(&h.stage, &h.comp).unwrap();
    let grid = bae_ui::settings::GridGuides::from_prefs(&bae_prefs::Preferences::default());
    tool_action(&h, "motion.view.snap_to_grid", json!({}));
    let o = h.session().lock().view_options;
    let lines = crate::viewer::guides::snap_lines(&h.stage, &info, &o, &grid);
    let step = f64::from(grid.spacing) / f64::from(grid.subdivisions);
    assert_eq!(step, 20.0);
    assert!(lines.contains(&(true, 20.0)) && lines.contains(&(false, 340.0)));
    assert!(!lines.contains(&(true, 10.0)));
}

/// View ▸ Export / Import Guides: the files of After Effects 26.2.1 (this one is its own, of a guide at
/// 320 and one at 151), and those of BAE up to 0.2.8, which it did not read.
#[test]
fn guide_files_are_those_of_ae() {
    use crate::viewer::guides::{guides_json, parse_guides};
    // Its color of Preferences > Grids & Guides: as BAE's.
    const USUAL: [f64; 3] = [32.0 / 255.0, 224.0 / 255.0, 1.0];
    let size = [1280, 720];
    let read = |text: &str| parse_guides(text, size, USUAL);
    let ae = r#"{"guideTemplates":[{"guides":[{"color:blue":1,"color:green":0.8784313797950745,"color:red":0.125490203499794,"orientationType":1,"pinToOpposite":false,"position":320,"positionType":0},{"color:blue":1,"color:green":0.8784313797950745,"color:red":0.125490203499794,"orientationType":0,"pinToOpposite":false,"position":151,"positionType":0}],"name":""}],"version":1}"#;
    let both = vec![guide(true, 320.0, None), guide(false, 151.0, None)];
    assert_eq!(read(ae), Some(both.clone()));
    // What BAE writes of the same guides has the same words, and nothing else.
    let words = |file: &serde_json::Value| {
        let one = &file["guideTemplates"][0]["guides"][0];
        let keys = |v: &serde_json::Value| v.as_object().unwrap().keys().cloned().collect();
        let all: [std::collections::BTreeSet<String>; 3] =
            [keys(file), keys(&file["guideTemplates"][0]), keys(one)];
        all
    };
    let ours = guides_json(&both, USUAL);
    assert_eq!(words(&ours), words(&serde_json::from_str(ae).unwrap()));
    assert_eq!(read(&ours.to_string()), Some(both));
    let red = vec![guide(false, 50.5, Some([1.0, 0.0, 0.0]))];
    assert_eq!(read(&guides_json(&red, USUAL).to_string()), Some(red));
    // In percent, and counted from the right.
    let one = |more: &str| {
        let one = format!(r#"{{"orientationType":1,"position":25,{more}}}"#);
        let file = format!(r#"{{"guideTemplates":[{{"guides":[{one}]}}],"version":1}}"#);
        read(&file).unwrap()[0].at
    };
    assert_eq!(one(r#""positionType":1"#), 320.0);
    assert_eq!(one(r#""positionType":0,"pinToOpposite":true"#), 1255.0);
    // BAE up to 0.2.8.
    let old = r#"{"guides":[{"orientationType":1,"positionType":1,"position":50}]}"#;
    assert_eq!(read(old), Some(vec![guide(true, 640.0, None)]));
    assert_eq!(read("not json"), None);
}

/// View ▸ Use Display Color Management (on by default) and View ▸ Simulate
/// Output: a managed project's viewers convert to the display; off, or an
/// unmanaged project, shows the numbers as they are.
#[test]
fn display_color_management_and_simulate_output() {
    use crate::display_color::{SimulateOutput, update};
    let _alone = crate::display_color::testing::changes();
    let mut h = H::new();
    let now = |h: &H| {
        let o = h.session().lock().view_options;
        update(&h.stage, o.display_color_management, o.simulate_output)
    };
    assert!(h.session().lock().view_options.display_color_management);
    // Unmanaged (no working space): nothing to convert.
    assert!(now(&h).1.is_none());
    h.run(
        "project.set_settings",
        json!({"working_space": "HDTV (Rec. 709)"}),
    );
    h.frame(Vec::new(), Modifiers::NONE);
    assert!(now(&h).1.is_some(), "Rec. 709 converts to the sRGB display");
    tool_action(&h, "motion.view.use_display_color_management", json!({}));
    assert!(!h.session().lock().view_options.display_color_management);
    assert!(now(&h).1.is_none(), "off: the numbers as they are");
    tool_action(&h, "motion.view.use_display_color_management", json!({}));
    tool_action(
        &h,
        "motion.view.simulate_output",
        json!({"profile": "legacy_mac"}),
    );
    assert_eq!(
        h.session().lock().view_options.simulate_output,
        SimulateOutput::LegacyMac
    );
    assert!(crate::viewer::guides::simulate_checked(
        &h.resources,
        "legacy_mac"
    ));
    let mac = now(&h);
    assert!(mac.1.is_some());
    tool_action(
        &h,
        "motion.view.simulate_output",
        json!({"profile": "none"}),
    );
    assert_ne!(now(&h).0, mac.0, "another transform");
}

/// AE's View ▸ Export Guides… writes a `.guides` file.
#[test]
fn export_guides_writes_a_guides_file() {
    use bae_ui::files::{FilePicker, OpenRequest, SaveRequest, SharedFilePicker};
    use std::sync::{Arc, Mutex};
    struct Save(std::path::PathBuf, Arc<Mutex<Option<String>>>);
    impl FilePicker for Save {
        fn open(&self, _: &OpenRequest) -> Vec<std::path::PathBuf> {
            Vec::new()
        }
        fn save(&self, request: &SaveRequest) -> Option<std::path::PathBuf> {
            *self.1.lock().unwrap() = Some(request.file_name.clone());
            Some(self.0.clone())
        }
    }
    let mut h = H::new();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("out.guides");
    let asked = Arc::new(Mutex::new(None));
    h.resources
        .insert(SharedFilePicker::new(Save(file.clone(), asked.clone())));
    {
        let mut requests = bae_ui::PanelRequests::default();
        let pid = bae_ui::PanelId::new("composition");
        let mut cx = bae_ui::PanelContext::new(
            &pid,
            "Composition",
            &h.stage,
            &h.author,
            &h.resources,
            &mut requests,
        );
        assert!(crate::viewer::guides::handle(
            &bae_ui::Invocation::new("motion.view.export_guides"),
            &mut cx
        ));
    }
    let name = asked.lock().unwrap().clone().expect("a save panel");
    assert!(name.ends_with(".guides"), "{name}");
    let comp = h.session().lock().active_comp.clone().unwrap();
    let info = bae_motion::query::comp_info(&h.stage, &comp).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        crate::viewer::guides::parse_guides(&text, [info.width, info.height], [0.0; 3]).is_some()
    );
}

/// AE: with Snap to Guides on, a dragged mask vertex snaps to a guide too.
#[test]
fn dragged_mask_vertices_snap_to_guides() {
    let mut h = H::new();
    let a = h.solid([200.0, 100.0], [320.0, 180.0]);
    h.run(
        "mask.create",
        json!({"layer": a, "kind": "rect", "position": [100.0, 50.0], "size": [100.0, 50.0]}),
    );
    let mask = h.children(&a.child("masks").unwrap())[0].clone();
    // The layer's top-left corner is at comp (220, 130).
    let v = h.bezier(&mask).vertices[2];
    let (x, y) = (v[0] + 220.0, v[1] + 130.0);
    let comp = h.comp.clone();
    h.run(
        "attr.set",
        json!({"path": comp, "attr": "guides", "value": {"type": "float_list", "value": [1.0, x + 30.0]}}),
    );
    h.select(&[&a]);
    h.tools().lock().set(Tool::Selection);
    h.click(x, y, Modifiers::NONE);
    assert_eq!(h.viewer.select.vertices.indices, [2]);
    let r = h.drag((x, y), (x + 27.0, y + 5.0), Modifiers::NONE);
    h.apply(&r);
    let moved = h.bezier(&mask).vertices[2];
    assert!((moved[0] + 220.0 - (x + 30.0)).abs() < 1e-6, "{moved:?}");
    assert!((moved[1] + 130.0 - (y + 5.0)).abs() < 1e-6, "{moved:?}");
}

/// AE 26.2.1: the Pan Behind tool's anchor point snaps to a guide, without Cmd/Ctrl; one
/// that is not shown pulls at nothing.
#[test]
fn a_dragged_anchor_point_snaps_to_guides() {
    let mut h = H::new();
    let a = h.solid([100.0, 100.0], [320.0, 180.0]);
    let comp = h.comp.clone();
    h.run(
        "attr.set",
        json!({"path": comp, "attr": "guides", "value": {"type": "float_list", "value": [1.0, 350.0]}}),
    );
    h.select(&[&a]);
    h.tools().lock().set(Tool::PanBehind);
    let dragged = |h: &mut H| {
        h.frame(Vec::new(), Modifiers::NONE);
        let r = h.drag((320.0, 180.0), (345.0, 184.0), Modifiers::NONE);
        h.apply(&r);
        let x = h.v3(&a, "transform:position")[0];
        h.stage.undo(&h.author).unwrap();
        x
    };
    assert!((dragged(&mut h) - 350.0).abs() < 1e-6);
    h.session().lock().view_options.guides = false;
    assert!((dragged(&mut h) - 345.0).abs() < 1.0);
}

/// Puts guides into the comp as an older BAE wrote them.
fn guides_at(h: &mut H, places: &[f64]) {
    let comp = h.comp.clone();
    h.run(
        "attr.set",
        json!({"path": comp, "attr": "guides", "value": {"type": "float_list", "value": places}}),
    );
    h.session().lock().selected_layers.clear();
    h.frame(Vec::new(), Modifiers::NONE);
}

/// The guide's dialog that is open, changed by `change` and closed with OK.
fn edited(h: &mut H, change: impl FnOnce(&mut crate::dialogs::guide::EditGuide)) {
    let open = crate::dialogs::shared(&h.resources).lock().open.take();
    let Some(crate::dialogs::Dialog::EditGuide(mut dialog)) = open else {
        panic!("Edit Guide is open, not {open:?}");
    };
    change(&mut dialog);
    let r = asked(h, |cx| dialog.accept(cx));
    h.apply(&r);
    h.frame(Vec::new(), Modifiers::NONE);
}

/// What `ask` asks for.
fn asked(h: &H, ask: impl FnOnce(&mut PanelContext<'_>)) -> PanelRequests {
    let mut requests = PanelRequests::default();
    let pid = PanelId::new("composition");
    let (stage, author, resources) = (&h.stage, &h.author, &h.resources);
    ask(&mut PanelContext::new(
        &pid,
        "Composition",
        stage,
        author,
        resources,
        &mut requests,
    ));
    requests
}

fn guide(vertical: bool, at: f64, color: Option<[f64; 3]>) -> crate::viewer::guides::Guide {
    crate::viewer::guides::Guide {
        vertical,
        at,
        color,
    }
}

/// A right-click on a guide opens the guide's menu, also over a layer; beside it the layer's.
/// Its place is changed in numbers, as a share too, it gets a color of its own, which goes along
/// when it is dragged, and it is taken away; each is one step.
#[test]
fn a_guide_is_changed_from_its_menu() {
    let mut h = H::new();
    h.resources.insert(crate::SharedDialogs::default());
    h.solid([300.0, 200.0], [320.0, 180.0]);
    guides_at(&mut h, &[1.0, 300.0, 0.0, 40.0]);
    let all = |h: &H| crate::viewer::guides::guides_of(&h.stage, &h.comp);
    h.right_click(330.0, 200.0);
    assert!(
        h.labeled("Edit Position...  (300.00)").is_none(),
        "not beside it"
    );
    h.escape();
    h.right_click(300.0, 200.0);
    let r = h.choose("Edit Position...  (300.00)");
    assert!(r.invocations.is_empty(), "only the dialog opens");
    edited(&mut h, |d| d.guide.at = 160.0);
    assert_eq!(
        all(&h),
        [guide(true, 160.0, None), guide(false, 40.0, None)]
    );
    let value = |h: &H, attr: &str| h.value(&h.comp.clone(), attr);
    assert_eq!(value(&h, "guide_colors"), None, "nothing new in the file");

    let red = Some([1.0, 0.0, 0.0]);
    h.right_click(160.0, 200.0);
    h.choose("Edit Position...  (160.00)");
    edited(&mut h, |d| d.guide.color = red);
    assert_eq!(all(&h)[0], guide(true, 160.0, red));
    assert_eq!(
        value(&h, "guides"),
        Some(Value::FloatList(vec![1.0, 160.0, 0.0, 40.0]))
    );
    let drawn = |h: &H, color: egui::Color32| {
        let lines = h.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::LineSegment { points, stroke } if stroke.color == color => {
                Some(points[0].x)
            }
            _ => None,
        });
        lines.collect::<Vec<_>>()
    };
    let x = h.screen(160.0, 0.0).x;
    let red_lines = drawn(&h, egui::Color32::from_rgb(255, 0, 0));
    assert!(
        red_lines.iter().any(|at| (at - x).abs() < 0.6),
        "{red_lines:?}, not {x}"
    );
    let r = h.drag((160.0, 200.0), (200.0, 200.0), Modifiers::NONE);
    h.apply(&r);
    assert_eq!(all(&h)[0], guide(true, 200.0, red), "with its color");
    assert_eq!(all(&h)[1], guide(false, 40.0, None));

    h.right_click(200.0, 200.0);
    let r = h.choose("Remove Guide");
    assert_eq!(r.invocations.len(), 1, "one step");
    h.apply(&r);
    assert_eq!(all(&h), [guide(false, 40.0, None)]);
    // Locked guides are not in the way of the layers' menu.
    tool_action(&h, "motion.view.lock_guides", json!({}));
    h.right_click(320.0, 40.0);
    assert!(h.labeled("Remove Guide").is_none());
}

/// The guides kept as a template come to the same place in a comp of another size, with their
/// colors, instead of those that are there; a name that is no file name is not taken.
#[test]
fn guides_are_kept_as_a_template() {
    use crate::viewer::guide_menu::{can_be_named, save};
    let dir = tempfile::tempdir().unwrap();
    let mut h = H::new();
    h.resources
        .insert(bae_platform::AppDirs::under_root(dir.path()));
    let blue = Some([0.0, 0.0, 1.0]);
    guides_at(&mut h, &[1.0, 100.0, 0.0, 90.0]);
    let comp = h.comp.clone();
    let r = asked(&h, |cx| {
        let all = [guide(true, 100.0, blue), guide(false, 90.0, None)];
        crate::viewer::guides::set_guides(cx, &comp, &all);
    });
    h.apply(&r);
    asked(&h, |cx| save(cx, &comp, "Titles 片头"));
    let large = path(&h.run("comp.create", json!({"width": 1280, "height": 720}))["path"]);
    h.comp = large.clone();
    h.session().lock().open_comp(&large);
    guides_at(&mut h, &[1.0, 5.0]);
    h.right_click(5.0, 300.0);
    h.choose(&format!(
        "Guide Templates {}",
        bae_ui::widgets::SUBMENU_ARROW
    ));
    h.frame(Vec::new(), Modifiers::NONE);
    let r = h.choose("Titles 片头");
    h.apply(&r);
    let all = crate::viewer::guides::guides_of(&h.stage, &large);
    assert_eq!(all, [guide(true, 200.0, blue), guide(false, 180.0, None)]);
    for (name, good) in [
        ("Titles 片头", true),
        ("", false),
        ("a/b", false),
        ("a:b", false),
        (".a", false),
        ("a.", false),
        ("CON", false),
        ("nul", false),
        ("Com1", false),
        ("lpt9.old", false),
        ("COM\u{b2}", false),
        ("Console", true),
        ("COM10", true),
        ("com 1", true),
        ("片头1", true),
    ] {
        assert_eq!(can_be_named(name), good, "{name:?}");
    }
}
