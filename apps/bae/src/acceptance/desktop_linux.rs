//! What a Linux desktop does with BAE: files that are opened from outside, a report of a problem.

use std::fs;
use std::os::unix::ffi::OsStrExt as _;

use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;

fn no_surprises(h: &Ui) {
    let said = &h.state().dialogs;
    assert!(said.unexpected.is_empty(), "{:?}", said.unexpected);
    assert!(said.errors.is_empty(), "{:?}", said.errors);
}

/// What is given from outside (a double click, the command line) comes in as what it is: a preset
/// goes onto the selected layer, or onto a new one, a plug-in's package is installed, and only
/// the rest is footage. With a project among them that opens, and nothing else. What does not come
/// in is named, with the reason.
#[test]
fn files_from_outside_are_taken_for_what_they_are() {
    use crate::shell::given::sorted;
    use bae_ui_motion::actions::ids::{APPLY_PRESET, IMPORT_FILE};

    let tmp = tempfile::tempdir().unwrap();
    let dir = tricky_dir(tmp.path());
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bae-interop-ae/tests/ffx");
    let preset = dir.join("模糊 预设.FFX");
    fs::copy(samples.join("effects.ffx"), &preset).unwrap();
    let (picture, package) = (dir.join("图片 1.png"), dir.join("Not one.baeplugin"));
    fs::write(&picture, "no picture").unwrap();
    fs::write(&package, "no plug-in").unwrap();
    let becomes = |h: &Ui, paths: &[&PathBuf]| -> (Vec<String>, Option<String>) {
        let paths: Vec<_> = paths.iter().map(|p| (*p).clone()).collect();
        let (all, told) = sorted(&paths, h.state().app.resources());
        (all.into_iter().map(|inv| inv.id).collect(), told)
    };
    let give = |h: &mut Ui, path: &PathBuf| {
        let (all, told) = sorted(std::slice::from_ref(path), h.state().app.resources());
        assert_eq!(told, None);
        for inv in all {
            h.state_mut().invoke(inv);
        }
        settle(h);
    };
    let effects = |h: &Ui| -> Vec<usize> {
        let of = |l| bae_motion::effect::effects_of(h.state().stage(), l).len();
        h.state().layers().iter().map(of).collect()
    };

    let mut h = gui();
    let dirs = bae_platform::AppDirs::under_root(tmp.path().join("home"));
    let source = bae_market::Source::bae();
    let market = bae_ui_market::Service::start(&dirs, source, None, |_| {});
    h.state_mut().app.insert_resource(market.clone());

    // Nothing is open: it says so, and nothing is made.
    give(&mut h, &preset);
    assert!(h.state().active_comp().is_none());
    no_surprises(&h);

    // Onto a new layer, then onto the one that is selected.
    new_comp(&mut h);
    give(&mut h, &preset);
    let first = effects(&h);
    assert!(first.len() == 1 && first[0] > 0, "{first:?}");
    new_solid(&mut h);
    assert_eq!(effects(&h), [0, first[0]]);
    give(&mut h, &preset);
    assert_eq!(effects(&h), [first[0], first[0]]);

    // The package is the market's: this one is no plug-in, and that is said there.
    give(&mut h, &package);
    let began = std::time::Instant::now();
    while market.state().notice.is_none() {
        assert!(began.elapsed().as_secs() < 20, "nobody installs it");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let said = market.state().notice.take().unwrap();
    assert!(said.contains("Not one.baeplugin"), "{said}");
    let panels = h.state().workspace.open_panels();
    assert!(panels.iter().any(|p| p.as_str() == bae_ui_market::PANEL));
    no_surprises(&h);

    let market = bae_ui::Invocation::plugin_market().id;
    let all = becomes(&h, &[&picture, &preset, &package]);
    let commands = [market, APPLY_PRESET.into(), IMPORT_FILE.into()].to_vec();
    assert_eq!(all, (commands, None));

    // One project opens, there or not: a message of its own says that it is not.
    let project = dir.join("Film.bae");
    let open = vec![ids::OPEN_PROJECT.to_owned()];
    let alone = becomes(&h, &[&project]);
    assert_eq!(alone, (open.clone(), None));
    let (gone, second) = (dir.join("Gone.ffx"), dir.join("Film 2.aep"));
    fs::write(&second, "").unwrap();
    let paths = [&picture, &gone, &project, &package, &second];
    let (commands, told) = becomes(&h, &paths);
    assert_eq!(commands, open);
    let bullets = |files: &[&PathBuf]| -> String {
        let lines = files.iter().map(|file| format!("\n• {}", file.display()));
        lines.collect()
    };
    let told = told.unwrap();
    let (missing, left_out) = told.split_once("\n\n").unwrap();
    assert!(missing.ends_with(&bullets(&[&gone])), "{told}");
    assert!(
        left_out.ends_with(&bullets(&[&picture, &package, &second])),
        "{told}"
    );

    // What is not there is no wrong format, and the rest comes in.
    let (commands, told) = becomes(&h, &[&gone, &preset]);
    assert_eq!(commands, [APPLY_PRESET]);
    assert_eq!(told.unwrap(), missing);
    // Nor is one whose name is no text (an old archive's): no command can take that.
    for (name, comes_in) in [
        (&b"\xcd\xbc.png"[..], false),
        (b"\xcd\xbc.ffx", false),
        (b"\xcd\xbc.aep", false),
        (b"\xcd\xbc.baeplugin", true),
    ] {
        let odd = dir.join(std::ffi::OsStr::from_bytes(name));
        fs::write(&odd, "").unwrap();
        let (commands, told) = becomes(&h, &[&odd]);
        assert_eq!(!commands.is_empty(), comes_in, "{odd:?}: {commands:?}");
        let named = told.is_some_and(|told| told.ends_with(&bullets(&[&odd])));
        assert_eq!(named, !comes_in, "{odd:?}");
    }
}

/// BAE's project takes no reports of this build. So one is shown to be copied, from the menu and
/// from the page About, and the browser stays shut.
#[test]
fn a_problem_is_reported_in_a_window() {
    let mut h = gui();
    let _ = bae_platform::take_launches();
    let shown = |h: &Ui| h.query_by_label(bae_ui::tr("Copy All")).is_some();
    let feedback = bae_ui_motion::actions::ids::FEEDBACK;
    h.state_mut().invoke(Invocation::new(feedback));
    settle(&mut h);
    assert!(shown(&h), "nothing came of the menu's");
    assert!(h.state().workspace.modal_open(h.state().app.resources()));
    // What is written into it is there again after Esc.
    use egui::accesskit::Role::MultilineTextInput;
    let says = |h: &Ui| -> String {
        let text = h.get_by_role(MultilineTextInput);
        text.accesskit_node().value().unwrap_or_default()
    };
    let began = std::time::Instant::now();
    while says(&h).is_empty() {
        assert!(began.elapsed().as_secs() < 60, "nothing is in it");
        std::thread::sleep(std::time::Duration::from_millis(20));
        settle(&mut h);
    }
    let text = h.get_by_role(MultilineTextInput).rect();
    click_at(&mut h, text.left_top() + egui::vec2(20.0, 8.0));
    h.event(egui::Event::Text("It fell over.".into()));
    settle(&mut h);
    assert!(says(&h).contains("It fell over."), "{}", says(&h));
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!shown(&h));

    h.state_mut().invoke(Invocation::new(ids::ABOUT));
    settle(&mut h);
    let report = h.get_by_label(bae_ui::tr("Report a Problem...")).rect();
    click_at(&mut h, report.center());
    let _ = h.state_mut().workspace.take_settings_requests();
    settle(&mut h);
    assert!(shown(&h), "nothing came of the page's");
    let began = std::time::Instant::now();
    while !says(&h).contains("It fell over.") {
        assert!(began.elapsed().as_secs() < 60, "{}", says(&h));
        std::thread::sleep(std::time::Duration::from_millis(20));
        settle(&mut h);
    }
    // (The page has one as well, under it: this is in one row with the other button.)
    let copy = h.get_by_label(bae_ui::tr("Copy All")).rect().center();
    let logs = h
        .get_all_by_label(bae_ui::tr("Open Log Folder"))
        .map(|button| button.rect().center())
        .find(|at| (at.y - copy.y).abs() < 4.0);
    click_at(&mut h, logs.unwrap());
    let asked = h.state_mut().workspace.take_settings_requests();
    assert_eq!(asked, [crate::ui::about::LOGS]);
    // Esc is for the window in front.
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!shown(&h) && h.state().workspace.preferences_open());
    assert_eq!(bae_platform::take_launches(), []);
}
