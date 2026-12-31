//! Window ▸ Activity Log and Version History say what was done with the names
//! people see: no stored values (`{"type":"string",…}`), paths or names only the
//! program uses, in Chinese and in English.

use std::cell::RefCell;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;

/// One after the other, each an edit of its own: what a day's work has in it.
const EDITS: &[&str] = &[
    "c.layers.addText('T1')",
    "c.layers.addSolid([1, 0, 0], 'S1', 100, 100, 1)",
    "c.layers.addNull(); c.layer(1).name = 'N1'",
    "c.layers.addCamera('K1', [100, 100])",
    "c.layers.addLight('L1', [100, 100])",
    "c.layers.addShape().name = 'P1'",
    "c.layer('S1').adjustmentLayer = true",
    "at('T1').position.setValue([30, 40])",
    "at('T1').opacity.setValueAtTime(0, 10)",
    "at('T1').opacity.setValueAtTime(1, 90)",
    "at('T1').rotation.expression = 'time * 10'",
    "c.layer('T1').property('ADBE Text Properties').property('ADBE Text Document').setValue('T2')",
    "c.layer('T2').name = 'T1'",
    "fx('ADBE Gaussian Blur 2')",
    "fx('ADBE Fill')",
    "c.layer('S1').property('ADBE Effect Parade').property(1).property(1).setValue(12)",
    "c.layer('S1').property('ADBE Effect Parade').property(2).enabled = false",
    "c.layer('S1').property('ADBE Mask Parade').addProperty('ADBE Mask Atom')",
    "mask().property('ADBE Mask Feather').setValue([5, 5])",
    "mask().inverted = true",
    "mask().maskMode = MaskMode.SUBTRACT",
    "c.markerProperty.setValueAtTime(1, new MarkerValue('M1'))",
    "c.layer('S1').property('Marker').setValueAtTime(1, new MarkerValue('M2'))",
    "c.layer('S1').solo = true",
    "c.layer('S1').enabled = false",
    "c.layer('S1').shy = true",
    "c.layer('S1').motionBlur = true",
    "c.layer('S1').blendingMode = BlendingMode.ADD",
    "c.layer('S1').quality = LayerQuality.DRAFT",
    "c.layer('S1').label = 5",
    "c.layer('S1').comment = 'C1'",
    "c.layer('S1').parent = c.layer('N1')",
    "c.layer('S1').inPoint = 0.5",
    "c.layer('S1').outPoint = 2",
    "c.layer('S1').startTime = 0.2",
    "c.layer('S1').stretch = 150",
    "c.layer('S1').threeDLayer = true",
    "c.layer('S1').guideLayer = true",
    "c.layer('S1').locked = true",
    "c.layer('S1').locked = false",
    "c.width = 900",
    "c.bgColor = [0, 0, 1]",
    "c.frameRate = 24",
    "c.duration = 8",
    "c.workAreaStart = 1",
    "c.shutterAngle = 90",
    "c.motionBlur = true",
    "c.resolutionFactor = [2, 2]",
    "c.displayStartTime = 1",
    "app.project.bitsPerChannel = 16",
    "app.project.linearBlending = true",
    "app.project.items.addFolder('F1')",
    "c.parentFolder = item('F1')",
    "shape().addProperty('ADBE Vector Group').name = 'G1'",
    "shape().property(1).property('ADBE Vectors Group').addProperty('ADBE Vector Shape - Rect')",
    "shape().property(1).property('ADBE Vectors Group').addProperty('ADBE Vector Graphic - Fill')",
    "shape().property(1).property('ADBE Vectors Group').property(1).property(2).setValue([80, 60])",
    "shape().addProperty('ADBE Vector Filter - Trim').property(1).setValue(20)",
    "animator()",
    "animator().property('ADBE Text Selectors').addProperty('ADBE Text Selector')",
    "animator().property('ADBE Text Animator Properties').addProperty('ADBE Text Opacity').setValue(3)",
    "c.layer('N1').duplicate()",
    "c.layer('T1').moveToBeginning()",
    "c.layers.precompose([c.layer('K1').index, c.layer('L1').index], 'Q1', true)",
    "c.motionGraphicsTemplateName = 'E1'",
    "c.layer('S1').property('ADBE Effect Parade').property(1).remove()",
    "c.layer('S1').property('ADBE Effect Parade').property(1).remove()",
    "mask().remove()",
    "c.markerProperty.removeKey(1)",
    "c.layer('S1').remove()",
    "c.duplicate()",
    "item('F1').remove()",
];

/// What the scripts above call.
const HELP: &str = "
    function item(n) { for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name == n) return app.project.item(i); }
    var c = null; for (var i = 1; i <= app.project.numItems; i++) { var one = app.project.item(i); if (one instanceof CompItem && (!c || one.id < c.id)) c = one; } // (the first that was made: they come by name)
    function at(n) { return c.layer(n).property('ADBE Transform Group'); }
    function fx(n) { c.layer('S1').property('ADBE Effect Parade').addProperty(n); }
    function mask() { return c.layer('S1').property('ADBE Mask Parade').property(1); }
    function shape() { return c.layer('P1').property('ADBE Root Vectors Group'); }
    function animator() { var a = c.layer('T1').property('ADBE Text Properties').property('ADBE Text Animators'); return a.numProperties ? a.property(1) : a.addProperty('ADBE Text Animator'); }
";

/// The log's rows as they are shown, without the time.
fn rows(h: &Ui) -> Vec<String> {
    let you = format!(" {} ", bae_ui::tr("You"));
    h.query_all_by_role(Role::Button)
        .filter_map(|n| n.accesskit_node().label())
        .filter_map(|l| l.split_once(&you).map(|(_, what)| what.to_owned()))
        .collect()
}

/// Every text on the screen.
fn painted(h: &Ui) -> Vec<String> {
    let all = RefCell::new(Vec::new());
    find_texts(h, |t| {
        all.borrow_mut().push(t.to_owned());
        false
    });
    all.into_inner()
}

/// What in `text` nobody but the program calls so. (The names given here are a
/// letter and a number.)
fn raw(text: &str, zh: bool) -> Option<String> {
    let odd = ['{', '}', '"', '_', '/', '\\'];
    if let Some(c) = text.chars().find(|c| odd.contains(c)) {
        return Some(format!("“{c}”"));
    }
    // (The script names its animators itself: the Timeline has the same.)
    let known = ["RotoBezier", "Alpha", "bpc", "Agent", "Feather", "Animator"];
    let word = |w: &&str| {
        let w = w.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        w.len() > 2 && w.chars().all(|c| c.is_ascii_alphabetic()) && !known.contains(&w)
    };
    // English in the Chinese window; in the English one, a name with a capital
    // inside (`isNameSet`).
    if zh {
        return text.split_whitespace().find(word).map(str::to_owned);
    }
    let inside = |w: &str| w.chars().skip(1).any(|c| c.is_ascii_uppercase());
    let shown = |w: &&str| word(w) && inside(w) && !w.chars().all(|c| c.is_ascii_uppercase());
    text.split_whitespace().find(shown).map(str::to_owned)
}

fn the_log_names_everything(zh: bool) {
    crate::i18n::init_from_env();
    let mut h = gui();
    new_comp(&mut h);
    let author = h.state().doc.author().clone();
    let state = h.state();
    let history = state.doc.versions();
    let line = bae_sync::Line::Main;
    (history.lock().history)
        .create_checkpoint(&line, state.doc.stage(), &author, "V1", "")
        .unwrap();
    assert!(h.state_mut().menu("shell.window.activity_log"));
    settle(&mut h);
    to_front(&mut h, "activity_log");
    let mut problems = Vec::new();
    let mut said = rows(&h);
    println!("a new composition: {said:?}");
    assert_eq!(said.len(), 1, "{said:?}");
    for edit in EDITS {
        let before = h.state().stage().revision();
        let source = format!("{HELP}{edit}; 1");
        let run = Invocation::with_params(
            bae_script::RUN_SCRIPT,
            serde_json::json!({ "source": source }),
        );
        let (outcome, out) = h.state_mut().doc.run_with_output(&run);
        if h.state().stage().revision() == before {
            problems.push(format!("{edit} changed nothing: {outcome:?} {out}"));
            continue;
        }
        settle(&mut h);
        let now = rows(&h);
        let new = now.first().cloned().unwrap_or_default();
        println!("{edit:90} {new}");
        said.push(new);
    }
    for text in &said {
        if let Some(what) = raw(text, zh) {
            problems.push(format!("activity log: {text}: {what}"));
        }
    }

    assert!(h.state_mut().menu("shell.window.version_history"));
    settle(&mut h);
    to_front(&mut h, "version_history");
    let row = find_text(&h, "V1").expect("the version in the panel");
    click_at(&mut h, row.center());
    settle(&mut h);
    let changes = painted(&h);
    assert!(
        (changes.iter()).any(|t| t == bae_ui::tr("Changes since this version:")),
        "{changes:?}"
    );
    for text in changes.iter().filter(|t| t.starts_with("    ")) {
        println!("since V1: {text}");
        if let Some(what) = raw(text, zh) {
            problems.push(format!("versions: {text}: {what}"));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn the_log_names_everything_in_chinese() {
    let test = "acceptance::activity_log::the_log_names_everything_in_chinese";
    if in_child(test, &[("BAE_LANG", "zh")]) {
        the_log_names_everything(true);
    }
}

#[test]
fn the_log_names_everything_in_english() {
    let test = "acceptance::activity_log::the_log_names_everything_in_english";
    if in_child(test, &[("BAE_LANG", "en")]) {
        the_log_names_everything(false);
    }
}
