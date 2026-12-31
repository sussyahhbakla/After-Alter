//! File ▸ Import ▸ After Effects Project…: an AE project exported with
//! `bridges/ae/bae-export.jsx` comes in as one undo step, and the report of
//! what did not map opens when it is ready. File ▸ Import ▸ File… takes the
//! same file the same way (and `.aep` files; the reader is tested in
//! bae-interop-ae).

use super::*;

struct PickOnce(std::sync::Arc<std::sync::Mutex<Vec<PathBuf>>>);

impl bae_ui::files::FilePicker for PickOnce {
    fn open(&self, _: &bae_ui::files::OpenRequest) -> Vec<PathBuf> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

#[test]
fn import_ae_failure_names_the_unreadable_part() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("broken.aep");
    std::fs::write(&file, b"RIFX\0\0\0\x04Egg!").unwrap();
    let mut h = gui();
    h.state_mut()
        .app
        .insert_resource(bae_ui::files::SharedFilePicker::new(PickOnce(
            std::sync::Arc::new(std::sync::Mutex::new(vec![file])),
        )));
    let id = h
        .state()
        .menu_items()
        .into_iter()
        .find(|i| i.invocation.id == "motion.file.import_file")
        .unwrap()
        .id;
    assert!(h.state_mut().menu(&id));
    wait_for_dialog(&mut h);
    let text = painted_texts(&h).join("\n");
    for part in ["broken.aep", "Fold", bae_platform::VERSION] {
        assert!(text.contains(part), "{text}");
    }
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert!(!dialog_open(&h));
    assert!(h.state().doc.undo_state().0.is_none());
}

#[test]
fn import_ae_expired_command_explains_the_failure() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Expired.aep");
    std::fs::write(&file, b"RIFX").unwrap();
    let mut h = gui();
    h.state_mut().dispatch(Invocation::with_params(
        "ae.import",
        serde_json::json!({"file": file, "prepared_ticket": 0}),
    ));
    let alert = h.state().workspace.current_alert().expect("failed command");
    for part in ["Expired.aep", "Import expired", bae_platform::VERSION] {
        assert!(alert.message.contains(part), "{}", alert.message);
    }
    assert!(h.state().doc.undo_state().0.is_none());
}

#[test]
fn import_ae_project_from_the_file_menu() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../bridges/ae/examples/ae26-fixture.bae-interchange.json");
    let mut h = gui();
    let picked = std::sync::Arc::new(std::sync::Mutex::new(vec![file.clone()]));
    h.state_mut()
        .app
        .insert_resource(bae_ui::files::SharedFilePicker::new(PickOnce(
            picked.clone(),
        )));
    let item = h
        .state()
        .menu_items()
        .into_iter()
        .find(|i| i.invocation.id == "motion.file.import_ae_project")
        .expect("File ▸ Import ▸ After Effects Project");
    assert_eq!(item.path, ["File", "Import"]);
    assert!(h.state_mut().menu(&item.id));
    wait_for_dialog(&mut h);
    // Everything in one folder, one undo step.
    let folder = PrimPath::new("/ae26-fixture").unwrap();
    assert!(
        h.state().stage().has_prim(&folder),
        "{:?}",
        h.state().outcomes
    );
    let comps = bae_motion::query::comps(h.state().stage());
    assert_eq!(comps.len(), 4, "{comps:?}");
    let (undo, _) = h.state().doc.undo_state();
    assert_eq!(undo.as_deref(), Some("Import AE Project"));
    // The dialog can open a frame before its text is painted (Windows CI).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let texts = painted_texts(&h);
        if texts.iter().any(|t| t.contains("ADBE CurvesCustom")) {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "{texts:?}");
        frame(&mut h);
    }
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert!(!dialog_open(&h));
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(!h.state().stage().has_prim(&folder));

    // File ▸ Import ▸ File… recognises the project too.
    picked.lock().unwrap().push(file);
    let item = h
        .state()
        .menu_items()
        .into_iter()
        .find(|i| i.invocation.id == "motion.file.import_file")
        .expect("File ▸ Import ▸ File");
    assert!(h.state_mut().menu(&item.id));
    wait_for_dialog(&mut h);
    assert!(h.state().stage().has_prim(&folder));
    let (undo, _) = h.state().doc.undo_state();
    assert_eq!(undo.as_deref(), Some("Import AE Project"));
    key(&mut h, Modifiers::NONE, Key::Enter);
}

fn wait_for_dialog(h: &mut Ui) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    // The progress indicator also counts as an open dialog.
    while !h
        .state()
        .app
        .resource::<bae_ui_motion::SharedDialogs>()
        .is_some_and(|d| d.lock().open.is_some())
    {
        assert!(std::time::Instant::now() < deadline, "no import result");
        std::thread::sleep(std::time::Duration::from_millis(10));
        frame(h);
    }
    settle(h);
}
