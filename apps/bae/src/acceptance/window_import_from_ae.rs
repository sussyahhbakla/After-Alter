//! File ▸ Import from After Effects…: its workspaces and script panels come over, and go
//! again with Put Back.

use egui_kittest::kittest::Queryable as _;

use super::*;
use crate::ae_import::workspaces::tests::file;

const OPEN: &str = "app.import_from_ae";
const TITLE: &str = "Import from After Effects";

fn open(h: &mut Ui) {
    h.state_mut().dispatch(Invocation::new(OPEN));
    settle(h);
}

fn button(h: &mut Ui, text: &str) {
    let at = h.get_by_label(bae_ui::tr(text)).rect().center();
    click_at(h, at);
    settle(h);
}

fn shows(h: &Ui, text: &str) -> bool {
    !find_texts(h, |t| t.contains(text)).is_empty()
}

/// The settings of an AE as it writes them, with the workspace `used` in use.
fn settings(root: &Path, used: &str, workspaces: &[&str]) -> PathBuf {
    let folder = root.join("AE settings/26.2");
    let made = folder.join("修改后的工作区");
    std::fs::create_dir_all(&made).unwrap();
    let main = format!(
        "# Text File Version 1.1\r[\"Workspace Preference Section 4\"]\r\t\"Current Workspace3\" = {}\r",
        used.bytes().map(|b| format!("{b:02X}")).collect::<String>()
    );
    std::fs::write(folder.join("Adobe After Effects 26.2 设置.txt"), main).unwrap();
    for (n, name) in workspaces.iter().enumerate() {
        std::fs::write(made.join(format!("UserWorkspace_{n}.xml")), file(name)).unwrap();
    }
    folder
}

#[test]
fn workspaces_of_ae_are_imported_and_put_back() {
    let root = tempfile::tempdir().unwrap();
    let mut gui = Gui::new();
    let dirs = bae_platform::AppDirs::under_root(root.path().join("bae"));
    gui.app.insert_resource(dirs);
    let mut h = gui_with(gui);
    let before = h.state().workspace.active_workspace_title().to_owned();
    let count = |h: &Ui| h.state().workspace.workspace_titles().len();
    let workspaces = count(&h);

    // Nothing of AE's is on this computer: it says what to copy, and there is nothing to import.
    open(&mut h);
    assert!(find_text(&h, bae_ui::tr(TITLE)).is_some());
    assert!(shows(&h, "Adobe"));
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert!(h.state_mut().workspace.ae_import().is_some());
    button(&mut h, "Choose Folder...");
    let asked = h.state_mut().workspace.take_settings_requests();
    assert_eq!(asked, [crate::ae_import::CHOOSE_FOLDER]);
    // A folder with something else in it.
    h.state_mut().workspace.add_ae_folder(root.path());
    settle(&mut h);
    assert!(h.state().workspace.current_alert().is_some());
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert!(h.state().workspace.current_alert().is_none());

    let folder = settings(root.path(), "剪辑台", &["调色", "剪辑台"]);
    h.state_mut().workspace.add_ae_folder(&folder);
    h.state_mut().workspace.ae_import().unwrap().wait();
    settle(&mut h);
    for text in [
        "After Effects 2026 (26.2)",
        "剪辑台",
        "调色",
        "com.example.none",
    ] {
        assert!(shows(&h, text), "{text}");
    }
    // Only the one in use.
    button(&mut h, "调色");
    button(&mut h, "Import");
    assert_eq!(h.state().workspace.active_workspace_title(), "剪辑台");
    assert_eq!(count(&h), workspaces + 1);
    let panels = h.state().workspace.open_panels();
    let panels: Vec<_> = panels.iter().map(|p| p.kind()).collect();
    for panel in ["project", "composition", "timeline", "character", "preview"] {
        assert!(panels.contains(&panel), "{panel}: {panels:?}");
    }
    // It says what was left out.
    assert!(find_text(&h, bae_ui::tr("Not Imported")).is_some());
    assert!(shows(&h, "com.example.none"));
    assert!(h.query_by_label(bae_ui::tr("Put Back")).is_some());
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert!(h.state_mut().workspace.ae_import().is_none());

    // Later: the window still can put it back.
    open(&mut h);
    button(&mut h, "Put Back");
    assert_eq!(h.state().workspace.active_workspace_title(), before);
    assert_eq!(count(&h), workspaces);
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert!(h.query_by_label(bae_ui::tr("Put Back")).is_none());
    // Nothing of AE's was touched.
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
}

/// The keyboard shortcuts the user changed in AE are a preset of their own in BAE.
#[test]
fn shortcuts_of_ae_are_used_and_put_back() {
    let root = tempfile::tempdir().unwrap();
    let mut gui = Gui::new();
    let dirs = bae_platform::AppDirs::under_root(root.path().join("bae"));
    gui.app.insert_resource(dirs);
    let mut h = gui_with(gui);
    let folder = settings(root.path(), "One", &[]);
    let main = "[\"General Section\"]\r\t\"Shortcut File Location\" = E68891E79A84\".txt\"\r";
    std::fs::write(folder.join("Adobe After Effects 26.2 设置.txt"), main).unwrap();
    let keys = folder.join("aeks");
    std::fs::create_dir(&keys).unwrap();
    let cmd = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    };
    let table = |settings: &str, transmit: &str| {
        format!(
            "[\"CEggApp\"]\r\t\"ToggleTransmit\" = \"({transmit})\"\r[\"CSwitchboard\"]\r\t\"CompSettings\" = \"({settings})\"\r"
        )
    };
    let default = table(&format!("{cmd}+K"), "PadSlash");
    std::fs::write(keys.join("After Effects 默认值.txt"), default).unwrap();
    std::fs::write(keys.join("我的.txt"), table("F5", "F6")).unwrap();

    let comp_settings = Invocation::new("motion.comp.composition_settings");
    let key_of = |h: &Ui| {
        let keymap = h.state().workspace.keymap();
        let chord = keymap.chord_for_invocation(&comp_settings);
        chord.map(ToString::to_string)
    };
    assert_eq!(key_of(&h).as_deref(), Some("Cmd+K"));
    open(&mut h);
    h.state_mut().workspace.add_ae_folder(&folder);
    h.state_mut().workspace.ae_import().unwrap().wait();
    settle(&mut h);
    button(&mut h, "Keyboard Shortcuts");
    for text in ["我的", "F5", "ToggleTransmit"] {
        assert!(shows(&h, text), "{text}");
    }
    button(&mut h, "Import");
    assert_eq!(key_of(&h).as_deref(), Some("F5"));
    assert!(shows(&h, "ToggleTransmit"));
    button(&mut h, "Put Back");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(key_of(&h).as_deref(), Some("Cmd+K"));

    // Changed again after the import: it stays, and that is said.
    button(&mut h, "Import");
    let workbench = h.state_mut().workspace.workbench();
    let mut mine = workbench.keymap_overrides("ae");
    mine.bind(bae_ui::Binding::new(
        "F7",
        "motion.comp.composition_settings",
    ));
    workbench.set_keymap_overrides("ae", mine);
    button(&mut h, "Put Back");
    let alert = h.state().workspace.current_alert().unwrap();
    let what = bae_ui::tr("Keyboard Shortcuts");
    assert!(alert.message.contains(what), "{}", alert.message);
    assert_eq!(key_of(&h).as_deref(), Some("F5"));
}

/// What the user changed in AE is chosen, what AE came with is only listed.
#[test]
fn preferences_of_ae_are_taken_and_put_back() {
    let root = tempfile::tempdir().unwrap();
    let mut gui = Gui::new();
    let dirs = bae_platform::AppDirs::under_root(root.path().join("bae"));
    gui.app.insert_resource(dirs);
    let mut h = gui_with(gui);
    let folder = settings(root.path(), "One", &[]);
    let general = "[\"Auto Save\"]\r\t\"Auto Save Interval\" = \"20\"\r[\"Main Pref Section v2\"]\r\
         \t\"Pref_TOOL_TIPS\" = 00\r\t\"Pref_GRID_COLOR\" = \"0xffff0000\"\r\t\"Enable Gradients\" = 01\r";
    let file = "Adobe After Effects 26.2 设置-indep-general.txt";
    std::fs::write(folder.join(file), general).unwrap();
    let now = |h: &Ui| {
        let prefs = h.state().prefs.current();
        (
            prefs.bool("appearance.show_tool_tips"),
            prefs.str("grids_guides.grid_color").to_owned(),
            prefs.int("project.auto_save_interval_minutes"),
        )
    };
    let before = now(&h);
    open(&mut h);
    h.state_mut().workspace.add_ae_folder(&folder);
    h.state_mut().workspace.ae_import().unwrap().wait();
    settle(&mut h);
    button(&mut h, "Preferences");
    for text in ["#ff0000", "20"] {
        assert!(shows(&h, text), "{text}");
    }
    button(&mut h, "Import");
    assert_eq!(now(&h), (false, "#ff0000".to_owned(), before.2));
    // Later one of them is changed again: that one stays.
    let mut mine = (*h.state().prefs.current()).clone();
    mine.set("grids_guides.grid_color", "#00ff00");
    h.state().prefs.set(mine).unwrap();
    button(&mut h, "Put Back");
    assert_eq!(now(&h), (before.0, "#00ff00".to_owned(), before.2));
    let alert = h.state().workspace.current_alert().unwrap();
    assert!(
        alert.message.contains(bae_ui::settings::text("Grid")),
        "{}",
        alert.message
    );
}

/// A template the user made in AE, and the projects opened there last.
#[test]
fn templates_and_recent_projects_are_added_and_taken_away() {
    let root = tempfile::tempdir().unwrap();
    let mut gui = Gui::new();
    let dirs = bae_platform::AppDirs::under_root(root.path().join("bae"));
    gui.app.insert_resource(dirs.clone());
    let mut h = gui_with(gui);
    let folder = settings(root.path(), "One", &[]);
    let project = root.path().join("shot.aep");
    std::fs::write(&project, "").unwrap();
    let path: String = (project.to_str().unwrap().bytes())
        .map(|b| format!("{b:02X}"))
        .collect();
    let recent = format!(
        "[\"Most Recently Used (MRU) Search v2\"]\r\t\"MRU Project Path ID # 0, File Path\" = {path}\r"
    );
    let main = "Adobe After Effects 26.2 设置.txt";
    std::fs::write(folder.join(main), recent).unwrap();
    // One record: "Review", half resolution.
    let mut list = vec![0_u8; 52 + 2182];
    (list[11], list[18], list[19]) = (1, 0x08, 0x86);
    let record = &mut list[52..];
    record[70..76].copy_from_slice(b"Review");
    (record[39], record[41], record[2129]) = (2, 2, 1);
    let list: String = list.iter().map(|b| format!("{b:02X}")).collect();
    let render = format!(
        "[\"Render Settings Preference Section v70 \"]\r\t\"Render Settings List\" = {list}\r"
    );
    let file = "Adobe After Effects 26.2 设置-indep-render.txt";
    std::fs::write(folder.join(file), render).unwrap();

    open(&mut h);
    h.state_mut().workspace.add_ae_folder(&folder);
    h.state_mut().workspace.ae_import().unwrap().wait();
    settle(&mut h);
    button(&mut h, "Render Templates");
    assert!(shows(&h, "Review"));
    // The projects are not chosen from the start.
    let name = bae_ui::tr("Import: {name}");
    let name = name.replace("{name}", bae_ui::tr("Recent Projects"));
    let at = h.get_by_label(&name).rect().center();
    click_at(&mut h, at);
    settle(&mut h);
    assert!(shows(&h, "shot.aep"));
    button(&mut h, "Import");
    let paths = || crate::recent::paths(&dirs);
    assert_eq!(paths(), [project]);
    // The list says what was added.
    assert!(shows(&h, "Review"));
    button(&mut h, "Put Back");
    assert!(paths().is_empty());
}

/// The settings on a disk of Windows come into the window when they are found, and the projects
/// they name are found on that disk.
#[cfg(target_os = "linux")]
#[test]
fn settings_on_a_disk_of_windows_come_by_themselves() {
    let root = tempfile::tempdir().unwrap();
    let mut gui = Gui::new();
    let dirs = bae_platform::AppDirs::under_root(root.path().join("bae"));
    gui.app.insert_resource(dirs.clone());
    let mut h = gui_with(gui);
    let user = root.path().join("disk/Users/Joe");
    let project = user.join("Film/Shot.aep");
    let folder = user.join("AppData/Roaming/Adobe/After Effects/26.2");
    for file in [&project, &folder.join("Adobe After Effects 26.2 Prefs.txt")] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let recent = r"C:\Users\Joe\film\Shot.aep".bytes();
        let recent: String = recent.map(|b| format!("{b:02X}")).collect();
        let recent = format!(
            "[\"Most Recently Used (MRU) Search v2\"]\r\t\"MRU Project Path ID # 0, File Path\" = {recent}\r"
        );
        std::fs::write(file, recent).unwrap();
    }
    open(&mut h);
    let disk = root.path().join("disk");
    let window = h.state_mut().workspace.ae_import().unwrap();
    window.look(move || bae_host::ae_prefs::in_folder(&disk));
    window.wait();
    settle(&mut h);
    assert!(shows(&h, "After Effects 2026 (26.2)"));
    // Chosen by hand, too, it is the same one.
    let chosen = root.path().join("disk/Users");
    h.state_mut().workspace.add_ae_folder(&chosen);
    h.state_mut().workspace.ae_import().unwrap().wait();
    settle(&mut h);
    assert!(h.state().workspace.current_alert().is_none());
    let name = bae_ui::tr("Import: {name}");
    let name = name.replace("{name}", bae_ui::tr("Recent Projects"));
    let at = h.get_by_label(&name).rect().center();
    click_at(&mut h, at);
    settle(&mut h);
    button(&mut h, "Import");
    assert_eq!(crate::recent::paths(&dirs), [project]);
}

/// Two imports are put back one after the other, the last first.
#[test]
fn imports_are_put_back_one_by_one() {
    let root = tempfile::tempdir().unwrap();
    let mut gui = Gui::new();
    let dirs = bae_platform::AppDirs::under_root(root.path().join("bae"));
    gui.app.insert_resource(dirs);
    let mut h = gui_with(gui);
    let folder = settings(root.path(), "One", &["One"]);
    let titles = |h: &Ui| h.state().workspace.workspace_titles();
    let first = titles(&h);
    for _ in 0..2 {
        open(&mut h);
        h.state_mut().workspace.add_ae_folder(&folder);
        h.state_mut().workspace.ae_import().unwrap().wait();
        settle(&mut h);
        button(&mut h, "Import");
        key(&mut h, Modifiers::NONE, Key::Escape);
    }
    let both = titles(&h);
    assert_eq!(both.len(), first.len() + 2);
    assert!(both.contains(&"One".to_owned()));
    assert!(
        both.contains(&"One (After Effects 2026 (26.2))".to_owned()),
        "{both:?}"
    );
    open(&mut h);
    button(&mut h, "Put Back");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(h.state().workspace.active_workspace_title(), "One");
    button(&mut h, "Put Back");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(titles(&h), first);
}

/// Workspaces that were changed since they were imported do not go without a word.
#[test]
fn put_back_asks_before_changed_workspaces_go() {
    let root = tempfile::tempdir().unwrap();
    let mut gui = Gui::new();
    let dirs = bae_platform::AppDirs::under_root(root.path().join("bae"));
    gui.app.insert_resource(dirs);
    let mut h = gui_with(gui);
    let folder = settings(root.path(), "One", &["One"]);
    let titles = |h: &Ui| h.state().workspace.workspace_titles();
    let first = titles(&h);
    open(&mut h);
    h.state_mut().workspace.add_ae_folder(&folder);
    h.state_mut().workspace.ae_import().unwrap().wait();
    settle(&mut h);
    button(&mut h, "Import");
    let workbench = h.state_mut().workspace.workbench();
    let id = workbench.active_workspace().to_owned();
    assert!(!workbench.is_workspace_changed(&id));
    workbench.take_out_panel(&bae_ui::PanelId::new("info"));
    assert!(workbench.is_workspace_changed(&id));

    button(&mut h, "Put Back");
    let asked = h.state().workspace.current_alert().unwrap();
    assert!(asked.message.contains("One"), "{}", asked.message);
    key(&mut h, Modifiers::NONE, Key::Escape);
    settle(&mut h);
    assert!(h.state().workspace.current_alert().is_none());
    assert_eq!(titles(&h).len(), first.len() + 1);

    button(&mut h, "Put Back");
    key(&mut h, Modifiers::NONE, Key::Enter);
    settle(&mut h);
    assert_eq!(titles(&h), first);
    let said = &h.state().workspace.current_alert().unwrap().message;
    assert_eq!(said, bae_ui::tr("BAE is as it was before the import."));
}

#[test]
fn home_offers_the_import_until_it_is_told_not_to() {
    let mut gui = Gui::new();
    gui.workspace.start_without_project();
    gui.workspace.offer_ae("After Effects 2026 (26.2)");
    let mut h = gui_with(gui);
    settle(&mut h);
    assert!(shows(&h, "After Effects 2026 (26.2)"));
    button(&mut h, "Do Not Offer This Again");
    assert!(!shows(&h, "After Effects 2026 (26.2)"));
    // Home is still there.
    assert!(find_text(&h, bae_ui::tr("Welcome to BAE")).is_some());

    let mut gui = Gui::new();
    gui.workspace.start_without_project();
    gui.workspace.offer_ae("After Effects 2026 (26.2)");
    let mut h = gui_with(gui);
    settle(&mut h);
    button(&mut h, "Import from After Effects...");
    assert!(find_text(&h, bae_ui::tr(TITLE)).is_some());
    assert!(find_text(&h, bae_ui::tr("Welcome to BAE")).is_none());
}
