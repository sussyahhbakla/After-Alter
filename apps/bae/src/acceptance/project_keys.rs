//! The keys of Edit and Layer while the Project panel, the Render Queue or the flowchart is in
//! front: they work on what is selected there, never on the layers selected in the Timeline
//! (AE 26.2.1, `docs/reference/ae/interaction/project-panel-keys-1224.md`).

use super::*;
use bae_motion::items::items;
use bae_motion::query;
use egui_kittest::kittest::Queryable as _;

const SHIFT_CMD: Modifiers = Modifiers {
    shift: true,
    ..Modifiers::COMMAND
};

/// A comp "Main" with a solid, which is selected; folder "G" and comp "Shot 09".
fn project() -> (Ui, [PrimPath; 3]) {
    let mut h = gui();
    let run = |h: &mut Ui, id: &str, params: serde_json::Value| {
        h.state_mut().dispatch(Invocation::with_params(id, params));
        settle(h);
    };
    let name = |n: &str| serde_json::json!({ "name": n });
    run(&mut h, "comp.create", name("Main"));
    run(&mut h, "folder.create", name("G"));
    run(&mut h, "comp.create", name("Shot 09"));
    let find = |n: &str| item(&h, n);
    let [main, g, shot] = ["Main", "G", "Shot 09"].map(find);
    h.state().session().lock().open_comp(&main);
    settle(&mut h);
    new_solid(&mut h);
    let layers = h.state().layers();
    assert_eq!(layers.len(), 1);
    h.state().session().lock().selected_layers = layers;
    (h, [main, g, shot])
}

fn item(h: &Ui, name: &str) -> PrimPath {
    let stage = h.state().stage();
    let mut all = items(stage).into_iter();
    all.find(|i| h.state().name(i) == name)
        .unwrap_or_else(|| panic!("no item {name}"))
}

fn names(h: &Ui, items: &[PrimPath]) -> Vec<String> {
    items.iter().map(|i| h.state().name(i)).collect()
}

/// `panel` in front, and `items` selected in the Project panel.
fn front(h: &mut Ui, panel: &str, items: &[&PrimPath]) {
    h.state_mut().workspace.focus_panel(panel);
    let items = items.iter().map(|i| (*i).clone()).collect();
    h.state().session().lock().selected_items = items;
    settle(h);
    assert_eq!(h.state().workspace.focused_kind().as_deref(), Some(panel));
}

fn selected(h: &Ui) -> Vec<String> {
    let items = h.state().session().lock().selected_items.clone();
    names(h, &items)
}

/// The layers and what is selected of them.
fn layers(h: &Ui) -> (Vec<PrimPath>, Vec<PrimPath>) {
    let selected = h.state().session().lock().selected_layers.clone();
    (h.state().layers(), selected)
}

#[test]
fn duplicate_copies_the_items_and_selects_the_copies() {
    let (mut h, [main, g, shot]) = project();
    let before = layers(&h);
    front(&mut h, "project", &[&main]);
    key(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!(selected(&h), ["Main 2"]);
    key(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!(selected(&h), ["Main 3"], "the copy is copied");
    front(&mut h, "project", &[&shot, &g]);
    key(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!(selected(&h), ["Shot 10", "G 2"]);
    assert_eq!(layers(&h), before, "the selected layer stays as it is");
    // One step each.
    key(&mut h, Modifiers::COMMAND, Key::Z);
    let all = items(h.state().stage());
    assert!(!names(&h, &all).contains(&"Shot 10".to_owned()));
    assert!(names(&h, &all).contains(&"Main 3".to_owned()));
    // Nothing selected: nothing.
    let revision = h.state().stage().revision();
    front(&mut h, "project", &[]);
    key(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!(h.state().stage().revision(), revision);
    // The Timeline in front: the layer.
    front(&mut h, "timeline", &[&main]);
    key(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!(h.state().layers().len(), 2);
}

#[test]
fn select_all_label_and_the_clipboard_are_of_the_items() {
    let (mut h, [main, g, shot]) = project();
    let before = layers(&h);
    front(&mut h, "project", &[&shot]);
    key(&mut h, Modifiers::COMMAND, Key::A);
    let all = items(h.state().stage());
    assert_eq!(selected(&h), names(&h, &all));
    assert!(all.len() >= 4, "{:?}", names(&h, &all));
    key(&mut h, SHIFT_CMD, Key::A);
    assert!(selected(&h).is_empty());

    let label = |h: &Ui, p: &PrimPath| {
        let v = h.state().stage().prim(p).unwrap();
        query::static_value(&v, "label").and_then(|v| v.as_f64())
    };
    let layer = before.0[0].clone();
    let was = label(&h, &layer);
    front(&mut h, "project", &[&main]);
    let red = Invocation::with_params("motion.edit.label", serde_json::json!({"label": 1}));
    h.state_mut().invoke(red);
    settle(&mut h);
    assert_eq!((label(&h, &main), label(&h, &layer)), (Some(1.0), was));

    key(&mut h, Modifiers::COMMAND, Key::C);
    front(&mut h, "project", &[&g]);
    key(&mut h, Modifiers::COMMAND, Key::V);
    assert_eq!(selected(&h), ["Main 2"]);
    let copy = item(&h, "Main 2");
    assert_eq!(copy.parent().as_ref(), Some(&g), "into the selected folder");
    // Not into the Timeline, whose own clipboard this one has replaced.
    front(&mut h, "timeline", &[]);
    key(&mut h, Modifiers::COMMAND, Key::V);
    assert_eq!(layers(&h).0, before.0);
    // Cut and pasted, at the top.
    front(&mut h, "project", &[&shot]);
    key(&mut h, Modifiers::COMMAND, Key::X);
    assert!(!h.state().stage().has_prim(&shot));
    front(&mut h, "project", &[]);
    key(&mut h, Modifiers::COMMAND, Key::V);
    assert_eq!(selected(&h), ["Shot 10"]);
    // A layer that was copied is none for the Project panel.
    front(&mut h, "timeline", &[]);
    h.state().session().lock().selected_layers = before.0.clone();
    key(&mut h, Modifiers::COMMAND, Key::C);
    let revision = h.state().stage().revision();
    front(&mut h, "project", &[&g]);
    key(&mut h, Modifiers::COMMAND, Key::V);
    assert_eq!(h.state().stage().revision(), revision);
}

/// Every command of layers, by its menu item: greyed in front of these panels, and its key does
/// nothing to a layer.
#[test]
fn no_command_of_layers_reaches_a_layer_from_another_panel() {
    for panel in ["project", "render_queue", "flowchart"] {
        let (mut h, [main, _, _]) = project();
        let open = Invocation::with_params(ids::OPEN_PANEL, serde_json::json!({ "id": panel }));
        h.state_mut().invoke(open);
        settle(&mut h);
        front(&mut h, "timeline", &[]);
        let enabled = |h: &Ui| -> Vec<(String, Invocation)> {
            let items = h.state().menu_items().into_iter();
            let of_layers = |i: &MenuItemView| {
                i.enabled && matches!(i.path[0].as_str(), "Layer" | "Animation" | "Effect")
            };
            items
                .filter(of_layers)
                .map(|i| (i.id, i.invocation))
                .collect()
        };
        let reachable = enabled(&h);
        assert!(reachable.len() > 50, "{}", reachable.len());
        front(&mut h, panel, &[&main]);
        let still: Vec<String> = enabled(&h).into_iter().map(|(id, _)| id).collect();
        let before = layers(&h);
        let revision = h.state().stage().revision();
        for (id, inv) in reachable {
            if still.contains(&id) {
                continue;
            }
            h.state_mut().invoke(inv.clone());
            h.step();
            h.step();
            assert_eq!(h.state().stage().revision(), revision, "{panel}: {inv:?}");
            assert!(!dialog_open(&h), "{panel}: {inv:?} asks something");
        }
        assert_eq!(layers(&h), before);
        // What is still enabled there is of a comp or the project.
        let of_a_layer = [
            "duplicate",
            "transform",
            "mask",
            "blending",
            "switches",
            "time.",
        ];
        for id in &still {
            assert!(!of_a_layer.iter().any(|w| id.contains(w)), "{panel}: {id}");
        }
    }
}

/// What is made for the Timeline brings it in front, so that the next key is for that.
#[test]
fn a_new_comp_a_new_layer_and_a_drop_bring_the_timeline_in_front() {
    let (mut h, [main, _, shot]) = project();
    let kind = |h: &Ui| h.state().workspace.focused_kind().unwrap_or_default();
    front(&mut h, "project", &[&shot]);
    new_comp(&mut h);
    settle(&mut h);
    assert_ne!(kind(&h), "project", "a new comp");
    front(&mut h, "project", &[&shot]);
    new_solid(&mut h);
    settle(&mut h);
    assert_ne!(kind(&h), "project", "a new layer");
    key(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!(
        h.state().layers().len(),
        2,
        "the new layer is what is copied"
    );

    h.state().session().lock().open_comp(&main);
    settle(&mut h);
    front(&mut h, "project", &[]);
    let row = find_texts(&h, |t| t == "Shot 09");
    let from = row.into_iter().min_by(|a, b| a.left().total_cmp(&b.left()));
    let to = timeline_header(&h).unwrap().center() + egui::vec2(0.0, 100.0);
    drag(&mut h, from.unwrap().center(), to, Modifiers::NONE);
    assert_eq!(h.state().layers().len(), 2);
    assert_eq!(kind(&h), "timeline", "a drop");
}

#[test]
fn duplicate_in_the_render_queue_copies_the_render_item() {
    let (mut h, _) = project();
    let before = layers(&h);
    let (m, k) = (Modifiers::COMMAND | Modifiers::CTRL, Key::M);
    front(&mut h, "timeline", &[]);
    key(&mut h, m, k);
    let count = |h: &Ui| h.state().render_queue().lock().items().len();
    if count(&h) == 0 {
        h.state_mut()
            .invoke(Invocation::new("motion.add_to_render_queue"));
        settle(&mut h);
    }
    assert_eq!(count(&h), 1);
    h.state_mut().workspace.focus_panel("render_queue");
    settle(&mut h);
    let row = find_texts(&h, |t| t == "Main").into_iter();
    let row = row.max_by(|a, b| a.top().total_cmp(&b.top())).unwrap();
    click_at(&mut h, row.center());
    key(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!(count(&h), 2);
    assert_eq!(layers(&h), before);
}

/// A column of the Project panel is made wider by the edge of its header, in the whole window:
/// slowly, and all of it in one frame.
#[test]
fn a_column_of_the_project_panel_is_dragged_wider() {
    let mut h = gui();
    new_comp(&mut h);
    let name = bae_ui::a11y::context(&[bae_ui::tr("Column Width"), bae_ui::tr("Name")]);
    let edge = |h: &Ui| h.get_by_label(&name).rect().center();
    let from = edge(&h);
    drag(&mut h, from, from + egui::vec2(60.0, 0.0), Modifiers::NONE);
    settle(&mut h);
    let moved = edge(&h).x - from.x;
    assert!((moved - 60.0).abs() < 1.0, "slowly: {moved}");

    let from = edge(&h);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let mut events = vec![Event::PointerMoved(from), button(from, true)];
    let way = (1..=5).map(|i| from + egui::vec2(8.0 * i as f32, 0.0));
    events.extend(way.map(Event::PointerMoved));
    events.push(button(from + egui::vec2(40.0, 0.0), false));
    send_batch(&mut h, events);
    settle(&mut h);
    let moved = edge(&h).x - from.x;
    assert!((moved - 40.0).abs() < 1.0, "at once: {moved}");
}

/// What a row deep in folders has no room for is said beside the pointer, also right after the
/// column was dragged.
#[test]
fn a_row_deep_in_folders_says_where_it_is() {
    let mut h = gui();
    new_comp(&mut h);
    let mut parent = serde_json::Value::Null;
    for i in 1..=6 {
        let name = format!("{i} a project that was imported.aep");
        let folder = serde_json::json!({"name": name, "parent": parent});
        h.state_mut()
            .dispatch(Invocation::with_params("folder.create", folder));
        settle(&mut h);
        parent = serde_json::json!(item(&h, &name).as_str());
    }
    let row = |h: &Ui| h.get_by_label("6 a project that was imported.aep").rect();
    let says = |h: &Ui| find_texts(h, |t| t.starts_with("1 a project") && t.contains(" ▸ 6 a "));
    for dragged in [false, true] {
        if dragged {
            let name = bae_ui::a11y::context(&[bae_ui::tr("Column Width"), bae_ui::tr("Name")]);
            let from = h.get_by_label(&name).rect().center();
            drag(&mut h, from, from + egui::vec2(40.0, 0.0), Modifiers::NONE);
        }
        let at = egui::pos2(row(&h).left() + 60.0, row(&h).center().y);
        send(&mut h, Event::PointerMoved(at));
        let shown = (0..120).position(|_| {
            frame(&mut h);
            !says(&h).is_empty()
        });
        assert!(
            shown.is_some(),
            "dragged: {dragged}: {:?}",
            painted_texts(&h)
        );
    }
}
