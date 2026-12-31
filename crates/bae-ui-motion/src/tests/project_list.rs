//! The list of the Project panel: its order, and the box that selects.

use super::project_columns::{drawn, drawn_in, texts};
use super::*;
use egui::Modifiers;

fn folders(names: impl IntoIterator<Item = String>) -> Harness {
    let mut h = Harness::new();
    for name in names {
        h.run("folder.create", json!({ "name": name }));
    }
    h
}

fn name_of(h: &Harness, item: &PrimPath) -> String {
    bae_motion::query::display_name_of(&h.stage, item)
}

/// What the list shows, from the top.
fn shown(h: &Harness, panel: &ProjectPanel) -> Vec<String> {
    let items = panel.shown_items(&h.stage, None);
    items.iter().map(|item| name_of(h, item)).collect()
}

/// What is selected, in the order it was.
fn selected(h: &Harness) -> Vec<String> {
    let items = h.session().lock().selected_items.clone();
    items.iter().map(|item| name_of(h, item)).collect()
}

fn button(pos: Pos2, pressed: bool, modifiers: Modifiers) -> Vec<Event> {
    let press = Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    };
    vec![
        Event::ModifiersChanged(modifiers),
        Event::PointerMoved(pos),
        press,
    ]
}

fn click(h: &Harness, panel: &mut ProjectPanel, at: Pos2) {
    drawn(h, panel, vec![Event::PointerMoved(at)]);
    drawn(h, panel, button(at, true, Modifiers::NONE));
    drawn(h, panel, button(at, false, Modifiers::NONE));
    drawn(h, panel, Vec::new());
}

/// Presses at `from` and goes to `to`; the button is still down.
fn pull(h: &Harness, panel: &mut ProjectPanel, from: Pos2, to: Pos2, mods: Modifiers) {
    drawn(h, panel, vec![Event::PointerMoved(from)]);
    drawn(h, panel, button(from, true, mods));
    for part in [0.3, 0.6, 1.0] {
        let at = Event::PointerMoved(from.lerp(to, part));
        drawn(h, panel, vec![Event::ModifiersChanged(mods), at]);
    }
}

/// [`pull`], and lets go.
fn drag(h: &Harness, panel: &mut ProjectPanel, from: Pos2, to: Pos2, mods: Modifiers) {
    pull(h, panel, from, to, mods);
    drawn(h, panel, button(to, false, mods));
    drawn(h, panel, vec![Event::ModifiersChanged(Modifiers::NONE)]);
}

/// Where the text `text` is.
fn place(shapes: &[egui::epaint::ClippedShape], text: &str) -> Rect {
    let found = texts(shapes, text);
    let whole = found.iter().find(|(t, ..)| t == text);
    whole.unwrap_or_else(|| panic!("no {text} in {found:?}")).1
}

/// A click on a column's title sorts by it, another one the other way round; what is the same
/// there goes by its kind and its name; each column keeps its way (AE 26.2.1).
#[test]
fn a_click_on_a_columns_title_sorts_the_list() {
    let mut h = Harness::new();
    for (name, fps) in [
        ("Shot 10", 24.0),
        ("Shot 2", 30.0),
        ("shot 1", 12.0),
        ("b", 24.0),
    ] {
        let comp = json!({"name": name, "width": 640, "height": 360, "fps": fps});
        h.run("comp.create", comp);
    }
    h.run("folder.create", json!({"name": "Zoo"}));
    let mut panel = ProjectPanel::default();
    drawn(&h, &mut panel, Vec::new());
    let shapes = drawn(&h, &mut panel, Vec::new());
    let by_name = ["b", "shot 1", "Shot 2", "Shot 10", "Zoo"];
    assert_eq!(shown(&h, &panel), by_name);

    let turned: Vec<&str> = by_name.into_iter().rev().collect();
    let by_rate = ["Zoo", "shot 1", "b", "Shot 10", "Shot 2"];
    let by_rate_down: Vec<&str> = by_rate.into_iter().rev().collect();
    for (title, order) in [
        ("Name", &turned[..]),
        ("Name", &by_name),
        ("Name", &turned),
        ("Frame Rate", &by_rate),
        ("Frame Rate", &by_rate_down),
        ("Name", &turned),
        ("Frame Rate", &by_rate_down),
    ] {
        click(&h, &mut panel, place(&shapes, title).center());
        assert_eq!(shown(&h, &panel), order, "{title}");
    }

    // The workspace has it, and it shows in the list at once.
    let sort = panel.save_state().unwrap()["sort"].clone();
    let sort: crate::project_order::Order = serde_json::from_value(sort).unwrap();
    assert!(sort.by == "Frame Rate" && sort.is_descending());
    let item = panel.shown_items(&h.stage, None)[4].clone();
    let name = json!({"type": "string", "value": "Later"});
    h.run(
        "attr.set",
        json!({"path": item, "attr": "name", "value": name}),
    );
    click(&h, &mut panel, place(&shapes, "Name").center());
    click(&h, &mut panel, place(&shapes, "Name").center());
    let renamed = ["b", "Later", "shot 1", "Shot 2", "Shot 10"];
    assert_eq!(shown(&h, &panel), renamed);
}

/// What the list is sorted by changes in a comp itself: it is at its new place in the next frame.
#[test]
fn a_comp_that_changes_goes_to_its_new_place() {
    let mut h = Harness::new();
    let mut comps = Vec::new();
    for (name, seconds) in [("a", 1.0), ("b", 2.0), ("c", 3.0)] {
        let duration = Time::from_seconds(seconds);
        let comp = json!({
            "name": name, "width": 640, "height": 360, "fps": 25.0, "duration": duration
        });
        comps.push(h.run("comp.create", comp)["path"].clone());
    }
    let mut panel = ProjectPanel::default();
    drawn(&h, &mut panel, Vec::new());
    let shapes = drawn(&h, &mut panel, Vec::new());
    let title = |name: &str| place(&shapes, name).center();

    click(&h, &mut panel, title("Out Point"));
    assert_eq!(shown(&h, &panel), ["a", "b", "c"]);
    let longer = json!({"comp": comps[0], "duration": Time::from_seconds(9.0)});
    h.run("comp.set_settings", longer);
    drawn(&h, &mut panel, Vec::new());
    assert_eq!(shown(&h, &panel), ["b", "c", "a"]);

    // (Label has a picture for a title, left of Type.)
    let label = title("Type") - vec2(35.0, 0.0);
    click(&h, &mut panel, label);
    let sort = panel.save_state().unwrap()["sort"].clone();
    assert_eq!(sort["by"], "Label");
    // (They have all the same yet.)
    assert_eq!(shown(&h, &panel), ["a", "b", "c"]);
    for (comp, label, order) in [(0, 16, ["b", "c", "a"]), (2, 1, ["c", "b", "a"])] {
        let value = json!({"type": "int", "value": label});
        let set = json!({"path": comps[comp], "attr": "label", "value": value});
        h.run("attr.set", set);
        drawn(&h, &mut panel, Vec::new());
        assert_eq!(shown(&h, &panel), order);
    }
}

/// A drag by an item's name takes the item; one from a column beside it or from below the list
/// draws a box, which selects the items whose name it touches (AE 26.2.1).
#[test]
fn a_box_selects_the_items_it_touches() {
    let h = folders((1..=12).map(|i| format!("p{i}")));
    let mut panel = ProjectPanel::default();
    drawn(&h, &mut panel, Vec::new());
    let shapes = drawn(&h, &mut panel, Vec::new());
    let name = |i: usize| place(&shapes, &format!("p{i}")).center();
    let kind = place(&shapes, "Type").center().x;
    let beside = |i: usize| pos2(kind, name(i).y);
    let below = |x: f32| pos2(x, name(12).y + 60.0);
    let far = |i: usize| pos2(660.0, name(i).y);
    let p = |of: &[usize]| -> Vec<String> { of.iter().map(|i| format!("p{i}")).collect() };
    let is_dragged = || egui::DragAndDrop::has_any_payload(&h.ctx);
    let none = Modifiers::NONE;

    pull(&h, &mut panel, name(3), name(6), none);
    assert!(is_dragged() && selected(&h) == p(&[3]));
    drawn(&h, &mut panel, button(name(6), false, none));

    // As it grows, and as it gets smaller again.
    pull(&h, &mut panel, beside(3), name(6), none);
    assert!(!is_dragged());
    assert_eq!(selected(&h), p(&[3, 4, 5, 6]));
    drawn(&h, &mut panel, vec![Event::PointerMoved(name(4))]);
    drawn(&h, &mut panel, button(name(4), false, none));
    assert_eq!(selected(&h), p(&[3, 4]));
    // (It is over.)
    drawn(&h, &mut panel, vec![Event::PointerMoved(name(9))]);
    assert_eq!(selected(&h), p(&[3, 4]));

    for (from, to, mods, all) in [
        (below(60.0), name(10), none, p(&[10, 11, 12])),
        // Beside the names it touches nothing.
        (beside(3), beside(6), none, p(&[])),
        (far(2), name(1), none, p(&[1, 2])),
        // More of them; in or out.
        (beside(2), name(4), Modifiers::SHIFT, p(&[1, 2, 3, 4])),
        (beside(3), name(6), Modifiers::COMMAND, p(&[1, 2, 5, 6])),
        (beside(8), beside(9), Modifiers::SHIFT, p(&[1, 2, 5, 6])),
        (below(60.0), below(90.0), none, p(&[])),
    ] {
        drag(&h, &mut panel, from, to, mods);
        assert_eq!(selected(&h), all, "{from:?} {to:?} {mods:?}");
    }

    // As they are listed, from the top, wherever the box began.
    click(&h, &mut panel, place(&shapes, "Name").center());
    drag(&h, &mut panel, beside(3), name(1), none);
    assert_eq!(selected(&h), p(&[12, 11, 10]));
    // A click in a column takes the row, one right of them all is one on nothing.
    click(&h, &mut panel, beside(2));
    assert_eq!(selected(&h), p(&[11]));
    let at = pos2(1390.0, name(4).y);
    drawn_in(&h, &mut panel, 1400.0, vec![Event::PointerMoved(at)]);
    for pressed in [true, false] {
        assert_eq!(selected(&h), p(&[11]));
        let events = button(at, pressed, Modifiers::NONE);
        drawn_in(&h, &mut panel, 1400.0, events);
    }
    assert_eq!(selected(&h), p(&[]));
}

/// Held below the list, the box goes on through what was not to be seen; with 5000 items it
/// does not hold the window.
#[test]
fn a_box_scrolls_through_a_long_list() {
    let h = folders((1..=5000).map(|i| format!("p{i}")));
    let mut panel = ProjectPanel::default();
    let started = std::time::Instant::now();
    drawn(&h, &mut panel, Vec::new());
    let first = started.elapsed();
    let shapes = drawn(&h, &mut panel, Vec::new());
    let kind = place(&shapes, "Type").center().x;
    let from = pos2(kind, place(&shapes, "p3").center().y);
    let mut times = Vec::new();
    let mut frame = |panel: &mut ProjectPanel, events: Vec<Event>| {
        let started = std::time::Instant::now();
        drawn(&h, panel, events);
        times.push(started.elapsed());
    };
    pull(&h, &mut panel, from, pos2(60.0, 895.0), Modifiers::NONE);
    let before = selected(&h).len();
    for _ in 0..200 {
        frame(&mut panel, Vec::new());
    }
    let after = selected(&h);
    assert!(after.len() > before + 50, "{before}, then {}", after.len());
    assert_eq!(after[..2], ["p3", "p4"]);
    // Up again, all the way.
    for _ in 0..400 {
        frame(&mut panel, vec![Event::PointerMoved(pos2(60.0, 20.0))]);
    }
    assert_eq!(selected(&h), ["p1", "p2", "p3"]);
    let header = place(&shapes, "Name").center();
    drawn(
        &h,
        &mut panel,
        button(pos2(60.0, 20.0), false, Modifiers::NONE),
    );
    for events in [
        vec![Event::PointerMoved(header)],
        button(header, true, Modifiers::NONE),
        button(header, false, Modifiers::NONE),
        Vec::new(),
    ] {
        frame(&mut panel, events);
    }
    assert_eq!(shown(&h, &panel)[0], "p5000");
    let sorted = times.split_off(600).into_iter().max().unwrap();
    times.sort_unstable();
    println!(
        "5000 items: the first frame {first:?}; with the box {:?}, at most {:?}; sorted anew {sorted:?}",
        times[300], times[599]
    );
}

#[test]
fn gaps_reveal_in_composition_selects_the_use_and_keeps_a_visible_time() {
    let mut h = Harness::new();
    let (source, _, _) = h.comp_with_layers();
    let (comp, _, _) = h.comp_with_layers();
    let made = h.run(
        "layer.create",
        json!({"comp":comp,"kind":"pre_comp","source":source}),
    );
    let layer = PrimPath::new(made["path"].as_str().unwrap()).unwrap();
    let start = Time::from_seconds(2.0);
    h.run(
        "layer.trim",
        json!({"layers":[layer],"in_point":start,"out_point":Time::from_seconds(5.0)}),
    );
    let session = h.session();
    session.lock().open_comp(&source);
    let revision = h.stage.revision();
    let pick = Invocation::with_params(
        crate::actions::ids::GO_TO,
        json!({"path":layer,"reveal_usage":true}),
    );
    let mut panel = ProjectPanel::default();
    h.action(&mut panel, pick.clone());
    {
        let mut s = session.lock();
        assert_eq!(s.active_comp.as_ref(), Some(&comp));
        assert_eq!(s.selected_layers, [layer]);
        assert_eq!(s.time(&comp), start);
        s.set_time(
            &query::comp_info(&h.stage, &comp).unwrap(),
            Time::from_seconds(3.0),
        );
    }
    h.action(&mut panel, pick);
    assert_eq!(session.lock().time(&comp), Time::from_seconds(3.0));
    assert_eq!(h.stage.revision(), revision);
}

#[test]
fn icon_view_is_optional_and_stored_with_the_panel() {
    let h = folders(["Shots".into()]);
    let mut panel = ProjectPanel::default();
    let labels = h.labels("project", &mut panel);
    assert!(labels.iter().any(|label| label == "Icon View"));
    assert_eq!(panel.save_state().unwrap()["icon_view"], false);
}

fn toggle_view(h: &Harness, panel: &mut ProjectPanel) {
    drawn(h, panel, vec![]);
    let at = pos2(686., panel.new_comp_button.unwrap().center().y);
    click(h, panel, at);
}

#[test]
fn icon_view_shares_picks_and_steps_by_one_grid_row() {
    use crate::render_queue::keys;
    let h = folders((0..10).map(|i| format!("Folder {i}")));
    let mut panel = ProjectPanel::default();
    toggle_view(&h, &mut panel);
    assert_eq!(panel.save_state().unwrap()["icon_view"], true);
    let shapes = drawn(&h, &mut panel, vec![]);
    let first = place(&shapes, "Folder 0").center();
    let next = place(&shapes, "Folder 1").center();
    let below = place(&shapes, "Folder 4").center();
    assert!(next.x > first.x && below.y > first.y);
    click(&h, &mut panel, first);
    assert_eq!(selected(&h), ["Folder 0"]);
    h.action(&mut panel, Invocation::new(keys::SELECT_NEXT));
    assert_eq!(selected(&h), ["Folder 4"]);
    h.action(&mut panel, Invocation::new(keys::TWIRL_OPEN));
    assert_eq!(selected(&h), ["Folder 5"]);
    h.action(
        &mut panel,
        Invocation::with_params(keys::SELECT_PREVIOUS, json!({"add":true})),
    );
    assert_eq!(
        selected(&h),
        ["Folder 1", "Folder 2", "Folder 3", "Folder 4", "Folder 5"]
    );
    let origin = pos2((first.x + next.x) / 2., first.y);
    drag(&h, &mut panel, origin, below, Modifiers::NONE);
    assert_eq!(selected(&h), ["Folder 0", "Folder 4"]);
    toggle_view(&h, &mut panel);
    assert_eq!(panel.save_state().unwrap()["icon_view"], false);
    assert_eq!(selected(&h), ["Folder 0", "Folder 4"]);
}

#[test]
fn icon_view_folder_breadcrumb_and_zoom() {
    let mut h = Harness::new();
    let folder = h.run("folder.create", json!({"name":"Shots"}))["path"].clone();
    h.run("folder.create", json!({"name":"Inside","parent":folder}));
    let mut panel = ProjectPanel::default();
    toggle_view(&h, &mut panel);
    assert_eq!(shown(&h, &panel), ["Shots"]);
    let at = place(&drawn(&h, &mut panel, vec![]), "Shots").center();
    click(&h, &mut panel, at);
    click(&h, &mut panel, at);
    assert_eq!(shown(&h, &panel), ["Inside"]);
    let top = place(&drawn(&h, &mut panel, vec![]), "Project").center();
    click(&h, &mut panel, top);
    assert_eq!(shown(&h, &panel), ["Shots"]);
    let size = panel.save_state().unwrap()["icon_size"].as_f64().unwrap();
    drawn(
        &h,
        &mut panel,
        vec![
            Event::PointerMoved(at),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., 40.),
                phase: egui::TouchPhase::Move,
                modifiers: Modifiers::COMMAND,
            },
        ],
    );
    assert!(panel.save_state().unwrap()["icon_size"].as_f64().unwrap() > size);
}

#[test]
fn returning_to_the_list_reveals_only_the_selected_icons_ancestors() {
    use crate::render_queue::keys;
    let mut h = folders(["Shots".into(), "Other".into()]);
    h.run("folder.create", json!({"name":"Inside","parent":"/Shots"}));
    h.run("folder.create", json!({"name":"Hidden","parent":"/Other"}));
    let path = |name| PrimPath::new(name).unwrap();
    let mut panel = ProjectPanel::default();
    drawn(&h, &mut panel, vec![]);
    h.session().lock().selected_items = vec![path("/Shots"), path("/Other")];
    h.action(&mut panel, Invocation::new(keys::TWIRL_CLOSED));
    assert_eq!(shown(&h, &panel), ["Other", "Shots"]);
    // The info area also draws the first selected name. Click the tile, not that label.
    h.session().lock().selected_items.clear();
    toggle_view(&h, &mut panel);
    let at = place(&drawn(&h, &mut panel, vec![]), "Shots").center();
    click(&h, &mut panel, at);
    click(&h, &mut panel, at);
    assert_eq!(shown(&h, &panel), ["Inside"]);
    let child = place(&drawn(&h, &mut panel, vec![]), "Inside").center();
    click(&h, &mut panel, child);
    toggle_view(&h, &mut panel);
    let mut other = ProjectPanel::default();
    drawn(&h, &mut other, vec![]);
    assert_eq!(shown(&h, &other), ["Other", "Shots", "Inside"]);
}

#[test]
fn project_label_swatch_edits_the_selection_once_and_selects_its_group() {
    let mut h = folders(["First", "Second", "Third"].map(str::to_owned));
    let mut panel = ProjectPanel::default();
    let items = panel.shown_items(&h.stage, None);
    let labels = |h: &Harness| {
        items
            .iter()
            .map(|p| crate::actions::label_of(&h.stage, p))
            .collect::<Vec<_>>()
    };
    for (item, n) in items.iter().zip([2, 3, 1]) {
        h.run(
            "attr.set",
            json!({"path":item,"attr":"label","value":Value::Int(n)}),
        );
    }
    let choose = |h: &mut Harness, panel: &mut ProjectPanel, name: &str| {
        drawn(h, panel, Vec::new());
        let shapes = drawn(h, panel, Vec::new());
        // The info area also shows the first selected item's name. Click the
        // actual painted swatch below the column headings, not that preview.
        let header = place(&shapes, "Type").bottom();
        let fill = bae_ui::theme::label_color(labels(h)[0] as usize);
        let swatch = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r)
                    if r.fill == fill
                        && r.rect.top() > header
                        && r.rect.size() == vec2(10.0, 10.0) =>
                {
                    Some(r.rect.center())
                }
                _ => None,
            })
            .expect("first row label swatch");
        click(h, panel, swatch);
        let shapes = drawn(h, panel, Vec::new());
        let line = place(&shapes, name).center();
        h.frame("project", panel, vec![Event::PointerMoved(line)]);
        h.frame("project", panel, button(line, true, Modifiers::NONE));
        let r = h.frame("project", panel, button(line, false, Modifiers::NONE));
        assert_eq!(r.invocations.len(), 1);
        let edit = h.action(panel, r.invocations.into_iter().next().unwrap());
        if name == "Red" {
            assert_eq!(edit.invocations.len(), 1);
            h.apply(edit);
        } else {
            assert!(edit.invocations.is_empty());
        }
    };
    h.session().lock().selected_items = items[..2].to_vec();
    choose(&mut h, &mut panel, "Red");
    assert_eq!(labels(&h), [1, 1, 1]);
    h.stage.undo(&h.author).unwrap();
    assert_eq!(labels(&h), [2, 3, 1]);
    h.session().lock().selected_items = vec![items[2].clone()];
    choose(&mut h, &mut panel, "Red");
    assert_eq!(labels(&h), [1, 3, 1]);
    choose(&mut h, &mut panel, "Select Label Group");
    assert_eq!(
        h.session().lock().selected_items,
        [items[0].clone(), items[2].clone()]
    );
}

#[test]
fn gaps_replace_selected_footage_with_precomps_together() {
    let mut h = Harness::new();
    let dir = tempfile::tempdir().unwrap();
    let files = ["Left.mov", "Right.mov"].map(|name| {
        let path = dir.path().join(name);
        std::fs::write(&path, b"x").unwrap();
        json!({"path":path, "attrs":{"width":Value::Int(320),"height":Value::Int(180)}})
    });
    let items = h.run("item.import", json!({"files":files}));
    let comp = h.run(
        "comp.create",
        json!({"name":"Main","width":320,"height":180}),
    )["path"]
        .clone();
    let mut layers = Vec::new();
    for source in items["items"].as_array().unwrap() {
        let out = h.run(
            "layer.create",
            json!({"comp":comp,"kind":"footage","source":source}),
        );
        layers.push(PrimPath::new(out["path"].as_str().unwrap()).unwrap());
    }
    let mut panel = ProjectPanel::default();
    h.session().lock().selected_items = serde_json::from_value(items["items"].clone()).unwrap();
    drawn(&h, &mut panel, Vec::new());
    let row = texts(&drawn(&h, &mut panel, Vec::new()), "Left.mov")
        .last()
        .unwrap()
        .1
        .center();
    drawn(&h, &mut panel, vec![Event::PointerMoved(row)]);
    for pressed in [true, false] {
        drawn(
            &h,
            &mut panel,
            vec![Event::PointerButton {
                pos: row,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    let at = place(&drawn(&h, &mut panel, Vec::new()), "Replace with Precomp").center();
    drawn(&h, &mut panel, vec![Event::PointerMoved(at)]);
    drawn(&h, &mut panel, button(at, true, Modifiers::NONE));
    let mut requests = PanelRequests::default();
    let id = PanelId::new("project");
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(700.0, 900.0))),
        events: button(at, false, Modifiers::NONE),
        ..Default::default()
    };
    let _ = h.ctx.run_ui(raw, |ui| {
        let mut cx = PanelContext::new(
            &id,
            "project",
            &h.stage,
            &h.author,
            &h.resources,
            &mut requests,
        );
        panel.ui(ui, &mut cx);
    });
    assert!(!requests.invocations.is_empty());
    h.apply(requests);
    assert!(
        layers
            .iter()
            .all(|l| query::precomp_source(&h.stage, l).is_some())
    );
    h.stage.undo(&h.author).unwrap();
    assert!(
        layers
            .iter()
            .all(|l| query::precomp_source(&h.stage, l).is_none())
    );
}
