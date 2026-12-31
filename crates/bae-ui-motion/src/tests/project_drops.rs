//! Files dragged from the Finder or the Explorer over the Project panel.

use super::*;

/// One frame with files over `at`: where the panel says that they go.
fn lit(h: &Harness, panel: &mut ProjectPanel, at: Option<Pos2>) -> Option<Rect> {
    let mut requests = PanelRequests::default();
    let id = PanelId::new("project");
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(700.0, 900.0))),
        events: at.map(Event::PointerMoved).into_iter().collect(),
        hovered_files: at
            .map(|_| egui::HoveredFile::default())
            .into_iter()
            .collect(),
        ..Default::default()
    };
    let mut out = h.ctx.run_ui(raw, |ui| {
        let (stage, author, resources) = (&h.stage, &h.author, &h.resources);
        let mut cx = PanelContext::new(&id, "project", stage, author, resources, &mut requests);
        panel.ui(ui, &mut cx);
    });
    out.textures_delta.clear();
    out.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Rect(r) if r.stroke.color == bae_ui::theme::color::ACCENT => Some(r.rect),
        _ => None,
    })
}

/// The folder under the pointer lights up, so that one sees before the button is let go where the
/// files go; beside the folders it is the whole panel.
#[test]
fn the_folder_that_files_are_dragged_over_lights_up() {
    let mut h = Harness::new();
    for name in ["One", "Two"] {
        h.run("folder.create", json!({ "name": name }));
    }
    let mut panel = ProjectPanel::default();
    assert_eq!(lit(&h, &mut panel, None), None, "nothing is dragged");
    // (From the empty lower part of the panel up over the rows.)
    let mut seen: Vec<Rect> = Vec::new();
    for y in (150..880).rev().step_by(5) {
        let at = pos2(200.0, y as f32);
        let now = lit(&h, &mut panel, Some(at)).expect("the panel takes them");
        assert!(
            now.expand(3.0).contains(at) || now.height() > 400.0,
            "{now:?} for {at:?}"
        );
        if seen.last() != Some(&now) {
            seen.push(now);
        }
    }
    let rows: Vec<_> = seen.iter().filter(|r| r.height() < 40.0).collect();
    assert_eq!(rows.len(), 2, "both folders, one after the other: {seen:?}");
    assert!(seen[0].height() > 400.0, "first the panel: {seen:?}");
}
