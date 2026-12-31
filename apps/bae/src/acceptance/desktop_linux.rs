//! What a Linux desktop does with BAE: files that are opened from outside.

use std::fs;
use std::os::unix::ffi::OsStrExt as _;

use super::*;

fn no_surprises(h: &Ui) {
    let said = &h.state().dialogs;
    assert!(said.unexpected.is_empty(), "{:?}", said.unexpected);
    assert!(said.errors.is_empty(), "{:?}", said.errors);
}

/// What is given from outside (a double click, the command line) comes in as what it is: a preset
/// goes onto the selected layer, or onto a new one, a plug-in's package is installed, and only
/// the rest is footage. With a project among them that opens, and nothing else.
#[test]
fn files_from_outside_are_taken_for_what_they_are() {
    use crate::shell::open_paths_invocations;
    use bae_ui_motion::actions::ids::{APPLY_PRESET, IMPORT_FILE};

    let tmp = tempfile::tempdir().unwrap();
    let dir = tricky_dir(tmp.path());
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bae-interop-ae/tests/ffx");
    let preset = dir.join("模糊 预设.FFX");
    fs::copy(samples.join("effects.ffx"), &preset).unwrap();
    let (picture, package) = (dir.join("图片 1.png"), dir.join("Not one.baeplugin"));
    fs::write(&package, "no plug-in").unwrap();
    let ids = |h: &Ui, paths: &[&PathBuf]| -> Vec<String> {
        let paths: Vec<_> = paths.iter().map(|p| (*p).clone()).collect();
        let all = open_paths_invocations(&paths, h.state().app.resources());
        all.into_iter().map(|inv| inv.id).collect()
    };
    let give = |h: &mut Ui, path: &PathBuf| {
        let all = open_paths_invocations(std::slice::from_ref(path), h.state().app.resources());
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
    let dirs = bae_platform::AppDirs::under_root(&tmp.path().join("home"));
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
    let all = ids(&h, &[&picture, &preset, &package]);
    assert_eq!(all, [market.as_str(), APPLY_PRESET, IMPORT_FILE]);
    let project = dir.join("Film.bae");
    let all = ids(&h, &[&picture, &preset, &project, &package]);
    assert_eq!(all, [ids::OPEN_PROJECT]);

    // A name that is no text (an old archive's) does no harm: it is reported as not found.
    let odd = dir.join(std::ffi::OsStr::from_bytes(b"\xcd\xbc.png"));
    assert_eq!(ids(&h, &[&odd]), [IMPORT_FILE]);
    let odd = dir.join(std::ffi::OsStr::from_bytes(b"\xcd\xbc.ffx"));
    assert_eq!(ids(&h, &[&odd]), [APPLY_PRESET]);
}
