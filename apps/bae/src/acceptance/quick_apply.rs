//! Edit ▸ Quick Apply in the whole interface: the keys that open it, what they leave alone, and the
//! keys effects have of their own.

use egui::{Key, Modifiers};

use super::*;

/// Control and Space: the same keys on both systems.
const CONTROL: Modifiers = Modifiers {
    ctrl: true,
    command: !cfg!(target_os = "macos"),
    ..Modifiers::NONE
};
const BLUR: &str = "ADBE Gaussian Blur 2";

fn is_open(h: &Ui) -> bool {
    use bae_ui::DialogHost as _;
    let resources = h.state().app.resources();
    let quick = resources.get::<std::sync::Arc<bae_ui_motion::QuickApply>>();
    quick.expect("it is registered").is_open(resources)
}

/// How many effects each layer has, from the top.
fn effects(h: &Ui) -> Vec<Vec<String>> {
    let stage = h.state().stage();
    let name = |e: &PrimPath| {
        let value = bae_motion::query::static_value(&stage.prim(e)?, "match_name")?;
        value.as_str().map(str::to_owned)
    };
    let of = |l: &PrimPath| {
        let all = bae_motion::effect::effects_of(stage, l);
        all.iter().filter_map(name).collect()
    };
    h.state().layers().iter().map(of).collect()
}

fn select_all(h: &mut Ui) {
    let layers = h.state().layers();
    h.state().session().lock().selected_layers = layers;
    settle(h);
}

#[test]
fn both_keys_open_it_and_one_undo_takes_back_what_enter_did() {
    let mut h = gui();
    comp_with(&mut h, &["shape:rect", "shape:ellipse"]);
    let blurred = vec![vec![BLUR.to_owned()]; 2];
    for (modifiers, open) in [(CONTROL, Key::Space), (Modifiers::COMMAND, Key::Enter)] {
        select_all(&mut h);
        key(&mut h, modifiers, open);
        assert!(is_open(&h), "{open:?} opened nothing");
        assert!(!h.state().is_playing(), "Space played");
        type_text(&mut h, "gsmh");
        key(&mut h, Modifiers::NONE, Key::Enter);
        assert!(!is_open(&h));
        assert_eq!(effects(&h), blurred);
        let (m, k) = cmd(Key::Z);
        key(&mut h, m, k);
        assert_eq!(effects(&h), vec![Vec::<String>::new(); 2]);
    }
    // Space alone still plays.
    key(&mut h, Modifiers::NONE, Key::Space);
    assert!(!is_open(&h) && h.state().is_playing());
}

/// The key its settings give it is the one the shortcut editor has.
#[test]
fn its_key_can_be_another_one() {
    let mut h = gui();
    comp_with(&mut h, &["shape:rect"]);
    let params = serde_json::json!({
        "action": bae_ui_motion::QUICK_APPLY,
        "params": {"console": true},
        "key": "Shift+Tab",
    });
    let bind = bae_ui::action::ids::BIND_KEY;
    h.state_mut()
        .dispatch(Invocation::with_params(bind, params));
    settle(&mut h);
    key(&mut h, CONTROL, Key::Space);
    assert!(!is_open(&h));
    key(&mut h, Modifiers::SHIFT, Key::Tab);
    assert!(is_open(&h));
    key(&mut h, Modifiers::NONE, Key::Escape);
    // AE's own stays.
    key(&mut h, Modifiers::COMMAND, Key::Enter);
    assert!(is_open(&h));
}

/// The keys that open it close it, with whatever is typed; the next time it is empty again.
#[test]
fn the_keys_that_open_it_close_it() {
    let mut h = gui();
    comp_with(&mut h, &["shape:rect"]);
    key(&mut h, CONTROL, Key::Space);
    type_text(&mut h, "gl");
    assert!(is_open(&h));
    key(&mut h, CONTROL, Key::Space);
    assert!(!is_open(&h) && !h.state().is_playing());
    assert_eq!(effects(&h), [Vec::<String>::new()]);
    key(&mut h, CONTROL, Key::Space);
    type_text(&mut h, "gsmh");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(effects(&h), [vec![BLUR.to_owned()]]);
}

/// Switched off in the preferences it leaves its keys to others at once (FX Console, a plug-in of
/// that kind), whatever keys they are, and has them again when it is switched on. AE's own Quick
/// Apply stays.
#[test]
fn switched_off_it_leaves_its_keys_to_others() {
    let mut h = gui();
    comp_with(&mut h, &["shape:rect"]);
    let switch = |h: &mut Ui, on: bool| {
        let prefs = h.state().prefs.clone();
        let mut changed = (*prefs.current()).clone();
        assert!(changed.set(bae_prefs::keys::QUICK_SEARCH_BY_BAE, on));
        prefs.set(changed).unwrap();
        settle(h);
    };
    let bound = |h: &mut Ui| {
        let console = bae_ui_motion::quick_apply_console();
        let keymap = h.state_mut().workspace.keymap();
        let its = keymap.bindings.iter().filter(|b| b.invocation() == console);
        its.map(|b| b.chord.to_string()).collect::<Vec<_>>()
    };
    let as_it_came = bound(&mut h);
    assert_eq!(as_it_came.len(), 1);
    switch(&mut h, false);
    assert!(bound(&mut h).is_empty());
    key(&mut h, CONTROL, Key::Space);
    assert!(!is_open(&h) && !h.state().is_playing());
    key(&mut h, Modifiers::COMMAND, Key::Enter);
    assert!(is_open(&h));
    key(&mut h, Modifiers::NONE, Key::Escape);
    switch(&mut h, true);
    assert_eq!(bound(&mut h), as_it_came);
    key(&mut h, CONTROL, Key::Space);
    assert!(is_open(&h));
}
