//! Quick Apply over the real effects, presets and menus, used with the keys.

use bae_app::{App, AppBuilder};
use bae_model::{AuthorId, CommandRegistry, PrimPath, Stage};
use bae_ui::{PanelId, PanelRequests};
use egui::{Event, Key, Modifiers, Pos2, RawInput, Rect, vec2};
use serde_json::json;

use super::*;
use crate::session::SharedSession;

struct Fx {
    app: App,
    reg: CommandRegistry,
    stage: Stage,
    author: AuthorId,
    ctx: egui::Context,
    comp: PrimPath,
    keymap: bae_ui::Keymap,
    /// The last pass ended what an input method was composing.
    interrupted: std::cell::Cell<bool>,
}

impl Fx {
    /// BAE with its effects, and a composition with two solids and a camera, `selected` of them
    /// (from the top) selected.
    fn new(selected: &[usize]) -> Self {
        let mut app = AppBuilder::new();
        app.add_module(bae_ui::UiModule)
            .add_module(bae_effects::EffectsModule)
            .add_module(crate::MotionUiModule);
        let mut app = app.build();
        let mut reg = CommandRegistry::with_builtins();
        bae_motion::register_commands(&mut reg);
        let defs = app.registry::<bae_model::EffectDef>();
        bae_motion::effect::register_effect_commands(&mut reg, defs);
        let mut fx = Fx {
            app,
            reg,
            stage: Stage::new(),
            author: AuthorId::new("user:test").unwrap(),
            ctx: bae_ui::testing::ctx_with_fonts(),
            comp: PrimPath::new("/none").unwrap(),
            keymap: bae_ui::Keymap::default(),
            interrupted: Default::default(),
        };
        let comp = fx.run(
            "comp.create",
            json!({"width": 640, "height": 360, "fps": 30}),
        );
        fx.comp = PrimPath::new(comp["path"].as_str().unwrap()).unwrap();
        for kind in ["camera", "solid", "solid"] {
            fx.run("layer.create", json!({"comp": fx.comp, "kind": kind}));
        }
        let layers = fx.layers();
        let session = fx.session();
        let mut s = session.lock();
        s.active_comp = Some(fx.comp.clone());
        s.selected_layers = selected.iter().map(|i| layers[*i].clone()).collect();
        drop(s);
        fx
    }

    fn session(&self) -> SharedSession {
        self.app.resource::<SharedSession>().unwrap().clone()
    }

    fn quick(&self) -> Arc<QuickApply> {
        self.app.resource::<Arc<QuickApply>>().unwrap().clone()
    }

    fn run(&mut self, id: &str, params: serde_json::Value) -> serde_json::Value {
        self.reg
            .execute(&mut self.stage, &self.author, id, params)
            .unwrap_or_else(|e| panic!("{id}: {e}"))
            .output
    }

    fn layers(&self) -> Vec<PrimPath> {
        bae_motion::query::comp_layers(&self.stage, &self.comp)
    }

    /// The match names of the effects on the `i`th layer.
    fn effects(&self, i: usize) -> Vec<String> {
        let effects = bae_motion::effect::effects_of(&self.stage, &self.layers()[i]);
        let name = |e: &PrimPath| {
            let prim = self.stage.prim(e).unwrap();
            let name = bae_motion::query::static_value(&prim, "match_name").unwrap();
            name.as_str().unwrap().to_owned()
        };
        effects.iter().map(name).collect()
    }

    fn with<R>(&self, f: impl FnOnce(&mut PanelContext<'_>) -> R) -> (R, Vec<Invocation>) {
        let mut requests = PanelRequests::default();
        let id = PanelId::new("timeline");
        let mut cx = PanelContext::new(
            &id,
            "Timeline",
            &self.stage,
            &self.author,
            self.app.resources(),
            &mut requests,
        );
        cx.keymap = Some(&self.keymap);
        let out = f(&mut cx);
        (out, requests.invocations)
    }

    fn open(&self) {
        self.open_with(serde_json::Value::Null);
    }

    /// As Ctrl+Space does.
    fn console(&self) {
        self.open_with(json!({"console": true}));
    }

    fn open_with(&self, params: serde_json::Value) {
        let quick = self.quick();
        let inv = Invocation::with_params(OPEN, params);
        self.with(|cx| assert!(quick.handle(&inv, cx)));
        self.frame(vec![]);
        self.frame(vec![]);
    }

    /// Everything there is to find.
    fn all(&self) -> Vec<String> {
        let quick = self.quick();
        let open = quick.open.lock().unwrap();
        let entries = open.as_ref().expect("it is open").entries.iter();
        entries.map(|e| e.title.clone()).collect()
    }

    /// Changes the settings as the window's OK does.
    fn set(&self, change: impl FnOnce(&mut Settings)) {
        self.quick().keep(|kept| change(&mut kept.settings));
    }

    fn select_all(&self) {
        self.frame(vec![Event::Key {
            key: Key::A,
            physical_key: Some(Key::A),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }]);
    }

    fn is_open(&self) -> bool {
        self.quick().is_open(self.app.resources())
    }

    /// One pass with `events`; what was asked to run.
    fn frame(&self, mut events: Vec<Event>) -> Vec<Invocation> {
        let modifiers = events.iter().rev().find_map(|e| match e {
            Event::Key { modifiers, .. } => Some(*modifiers),
            _ => None,
        });
        let modifiers = modifiers.unwrap_or_default();
        events.insert(0, Event::ModifiersChanged(modifiers));
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
            events,
            ..Default::default()
        };
        let quick = self.quick();
        let mut asked = Vec::new();
        let mut out = self.ctx.run_ui(raw, |ui| {
            asked.extend(self.with(|cx| quick.ui(ui.ctx(), cx)).1);
        });
        out.textures_delta.clear();
        let ime = out.platform_output.ime;
        self.interrupted
            .set(ime.is_none_or(|ime| ime.should_interrupt_composition));
        asked
    }

    fn write(&self, text: &str) {
        self.frame(vec![Event::Text(text.to_owned())]);
    }

    /// Types `title` and goes down to it: an earlier version can be before it.
    fn look_for(&self, title: &str) {
        self.write(&title.to_lowercase());
        for _ in 0..3 {
            if self.chosen() == title {
                return;
            }
            self.press(Key::ArrowDown, Modifiers::NONE);
        }
        panic!("{title}: {:?}", self.titles());
    }

    fn press(&self, key: Key, modifiers: Modifiers) -> Vec<Invocation> {
        let event = |pressed| Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        };
        self.frame(vec![event(true), event(false)])
    }

    /// Clicks at a place of the settings window.
    fn click(&self, x: f32, y: f32) -> Vec<Invocation> {
        self.click_at(Pos2::new(100.0 + x, 116.0 + y))
    }

    fn click_at(&self, pos: Pos2) -> Vec<Invocation> {
        let button = |pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![button(true)]);
        let asked = self.frame(vec![button(false)]);
        // (A window that opened has its place one pass later.)
        self.frame(vec![]);
        asked
    }

    /// Opens the settings window; what is set in it.
    fn edit(&self) {
        let quick = self.quick();
        let open = self.with(|cx| quick.edit(cx)).0;
        *quick.settings.lock().unwrap() = Some(open);
        self.frame(vec![]);
        self.frame(vec![]);
    }

    fn edited(&self) -> Settings {
        let quick = self.quick();
        let open = quick.settings.lock().unwrap();
        open.as_ref().expect("they are open").settings.clone()
    }

    /// Presses Enter with `modifiers` and runs what it asks of the model as the shell does; how
    /// many commands (undo steps) that were.
    fn enter(&mut self, modifiers: Modifiers) -> usize {
        let asked = self.press(Key::Enter, modifiers);
        let commands = asked.into_iter().filter(|i| self.reg.get(&i.id).is_some());
        let commands: Vec<Invocation> = commands.collect();
        for inv in &commands {
            self.run(&inv.id, inv.params.clone());
        }
        commands.len()
    }

    /// The titles found, the likeliest first.
    fn titles(&self) -> Vec<String> {
        let quick = self.quick();
        let open = quick.open.lock().unwrap();
        let open = open.as_ref().expect("it is open");
        let hits = open.hits.iter().map(|i| open.entries[*i].title.clone());
        hits.collect()
    }

    fn chosen(&self) -> String {
        let quick = self.quick();
        let open = quick.open.lock().unwrap();
        open.as_ref().unwrap().chosen().unwrap().title.clone()
    }
}

/// Dismiss by clicking outside, then open the console at the same place.
/// Clicking the decorative mark must leave the buttons usable.
#[test]
fn the_console_remains_clickable_after_reopening() {
    let fx = Fx::new(&[0]);
    let open = || {
        fx.frame(vec![Event::PointerMoved(Pos2::new(600.0, 400.0))]);
        fx.console();
    };
    open();
    fx.click_at(Pos2::new(20.0, 20.0));
    assert!(!fx.is_open());
    open();
    // With no shortcuts the 397 × 45 bar ends just above the pointer.
    let at = |back: f32| Pos2::new(799.0 - back, 377.0);
    assert!(fx.click_at(at(23.0)).is_empty());
    assert!(fx.is_open());
    let camera = fx.click_at(at(195.0));
    assert!(camera.iter().any(|inv| inv.id == crate::frames::KEEP));
    assert!(fx.is_open());
    fx.click_at(at(66.0));
    assert!(fx.quick().settings.lock().unwrap().is_some());
    fx.press(Key::Escape, Modifiers::NONE);
    assert!(!fx.is_open());
}

const BLUR: &str = "ADBE Gaussian Blur 2";

#[test]
fn enter_puts_an_effect_on_every_selected_layer_as_one_step() {
    let mut fx = Fx::new(&[0, 1]);
    fx.open();
    fx.look_for("Gaussian Blur");
    assert_eq!(fx.enter(Modifiers::NONE), 1);
    assert!(!fx.is_open());
    assert_eq!(
        (fx.effects(0), fx.effects(1)),
        (vec![BLUR.into()], vec![BLUR.into()])
    );
    assert_eq!(fx.layers().len(), 3);
    // With nothing typed there is no list; what was used is not remembered.
    fx.open();
    assert!(fx.titles().is_empty());
    fx.write("blur");
    assert_ne!(fx.chosen(), "Gaussian Blur");
}

#[test]
fn with_nothing_selected_it_goes_on_a_new_solid() {
    let mut fx = Fx::new(&[]);
    fx.open();
    fx.look_for("Gaussian Blur");
    assert_eq!(fx.enter(Modifiers::NONE), 1);
    assert_eq!(fx.layers().len(), 4);
    assert_eq!(fx.effects(0), [BLUR]);
    let kind = bae_motion::query::layer_kind(&fx.stage, &fx.layers()[0]);
    assert_eq!(kind.as_deref(), Some("solid"));
    let name = bae_motion::query::display_name_of(&fx.stage, &fx.layers()[0]);
    assert_eq!(name, "Gaussian Blur");
}

/// AE 26.2: Cmd/Ctrl+Enter a new solid at the top; with Alt an adjustment layer right above the
/// selected ones.
#[test]
fn with_modifiers_it_goes_on_a_new_layer_although_some_are_selected() {
    let mut fx = Fx::new(&[1]);
    fx.open();
    fx.look_for("Gaussian Blur");
    assert_eq!(fx.enter(Modifiers::COMMAND), 1);
    assert_eq!(
        (fx.layers().len(), fx.effects(0)),
        (4, vec![BLUR.to_owned()])
    );
    // (The selected one is the third now.)
    fx.open();
    fx.look_for("Gaussian Blur");
    assert_eq!(fx.enter(Modifiers::COMMAND | Modifiers::ALT), 1);
    assert_eq!(
        (fx.layers().len(), fx.effects(2)),
        (5, vec![BLUR.to_owned()])
    );
    let made = &fx.layers()[2];
    let kind = bae_motion::query::layer_kind(&fx.stage, made);
    assert_eq!(kind.as_deref(), Some("adjustment"));
    let name = bae_motion::query::display_name_of(&fx.stage, made);
    assert_eq!(name, "Gaussian Blur Adjustment");
}

#[test]
fn a_preset_and_a_command_are_used_the_same_way() {
    let mut fx = Fx::new(&[0]);
    fx.open();
    fx.write("p:fine grain");
    assert_eq!(fx.titles(), ["Fine Grain"]);
    assert_eq!(fx.enter(Modifiers::NONE), 1);
    assert_eq!(fx.effects(0), ["ADBE Noise2"]);
    fx.open();
    fx.write("new adjustment");
    assert_eq!(fx.chosen(), "Adjustment Layer");
    let asked = fx.press(Key::Enter, Modifiers::NONE);
    let ids: Vec<&str> = asked.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, [crate::actions::ids::NEW_LAYER]);
    assert_eq!(asked[0].params["kind"], "adjustment");
}

#[test]
fn recent_script_is_found_by_either_action_name_and_still_runs_the_named_file() {
    let fx = Fx::new(&[0]);
    let dir = tempfile::tempdir().unwrap();
    let list = dir.path().join("recent.json");
    std::fs::write(&list, r#"["example.jsx"]"#).unwrap();
    let menu = fx.app.get_registry::<bae_ui::MenuItemSpec>().unwrap();
    crate::scripts::RecentScripts::load(Some(list)).publish(&menu, &bae_app::Owner::Core);
    fx.open();
    for query in ["运行最近的脚本", "Run Most Recent Script", "example.jsx"] {
        fx.select_all();
        fx.write(query);
        assert_eq!(fx.chosen(), "Run Most Recent Script — example.jsx");
    }
    let asked = fx.press(Key::Enter, Modifiers::NONE);
    assert_eq!(asked[0].id, crate::scripts::RUN_INSTALLED);
    assert_eq!(asked[0].params["path"], "example.jsx");
}

/// What there is: effects, presets and the commands that can be clicked, panels and scripts among
/// them, each once.
#[test]
fn effects_presets_and_the_menus_are_found() {
    let fx = Fx::new(&[0]);
    fx.open();
    let all = fx.all();
    for title in [
        "Gaussian Blur",
        "Fine Grain",
        "Solid...",
        "Null Object",
        "Adjustment Layer",
        "Composition Settings...",
        "Character",
        "Run Script File...",
        "Pre-compose...",
        "Multiply",
    ] {
        assert!(all.iter().any(|t| t == title), "{title} is not there");
    }
    // Not what is greyed (nothing is on the clipboard), nor itself; an effect is no command too.
    for title in ["Paste", "Quick Apply..."] {
        assert!(!all.iter().any(|t| t == title), "{title} is there");
    }
    assert_eq!(all.iter().filter(|t| *t == "Gaussian Blur").count(), 1);
    // Effects are first, commands last, however well they fit.
    fx.write("blur");
    let titles = fx.titles();
    let at = |title: &str| titles.iter().position(|t| t == title);
    assert!(at("Gaussian Blur") < at("Blur"), "{titles:?}");
    fx.select_all();
    fx.write("m:blur");
    assert!(!fx.titles().iter().any(|t| t == "Gaussian Blur"));
}

#[test]
fn the_keys_move_the_choice_and_escape_closes() {
    let fx = Fx::new(&[0]);
    fx.open();
    fx.write("blur");
    let titles = fx.titles();
    assert!(titles.len() > 3, "{titles:?}");
    fx.press(Key::ArrowDown, Modifiers::NONE);
    fx.press(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(fx.chosen(), titles[2]);
    for _ in 0..4 {
        fx.press(Key::ArrowUp, Modifiers::NONE);
    }
    assert_eq!(fx.chosen(), titles[0]);
    // Typing goes on in the field.
    fx.write(" gauss");
    assert_eq!(fx.chosen(), "Gaussian Blur");
    assert!(fx.press(Key::Escape, Modifiers::NONE).is_empty());
    assert!(!fx.is_open());
}

/// Tab goes from the effects on to the presets, and back.
#[test]
fn tab_goes_to_the_presets() {
    let fx = Fx::new(&[0]);
    fx.console();
    fx.write("grain");
    let kind = || {
        let quick = fx.quick();
        let open = quick.open.lock().unwrap();
        open.as_ref().unwrap().chosen().unwrap().kind()
    };
    assert_eq!(kind(), Kind::Effect);
    fx.press(Key::Tab, Modifiers::NONE);
    assert_eq!(kind(), Kind::Preset);
    fx.press(Key::Tab, Modifiers::NONE);
    assert_eq!(kind(), Kind::Effect);
}

/// The console is for selected layers: effects and presets only, and the panels stay as they are.
#[test]
fn the_console_puts_an_effect_on_the_selected_layers_and_nothing_else() {
    let mut fx = Fx::new(&[0, 1]);
    fx.console();
    assert!(!fx.all().iter().any(|t| t == "Pre-compose..."));
    fx.look_for("Gaussian Blur");
    let asked = fx.press(Key::Enter, Modifiers::NONE);
    let ids: Vec<&str> = asked.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["effect.apply"]);
    fx.run("effect.apply", asked[0].params.clone());
    assert_eq!((fx.effects(0).len(), fx.effects(1).len()), (1, 1));
}

#[test]
fn without_a_selected_layer_the_console_has_no_search() {
    let fx = Fx::new(&[]);
    fx.console();
    fx.write("gaussian blur");
    assert!(fx.press(Key::Enter, Modifiers::NONE).is_empty() && fx.is_open());
    assert!(fx.titles().is_empty());
    fx.press(Key::Escape, Modifiers::NONE);
    assert!(!fx.is_open());
}

/// The numbers apply what is on them while nothing is typed, and are letters after that.
#[test]
fn a_number_applies_what_is_on_it() {
    let fx = Fx::new(&[0]);
    fx.console();
    fx.look_for("Gaussian Blur");
    let item = fx
        .quick()
        .open
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .chosen()
        .unwrap()
        .item();
    fx.press(Key::Escape, Modifiers::NONE);
    let label = short(&item.name);
    assert_eq!(label, "Gau");
    fx.set(|s| s.shortcuts[1] = Some(Shortcut { item, label }));
    let text = |t: &str| vec![Event::Text(t.to_owned())];
    fx.console();
    assert!(fx.frame(text("1")).is_empty() && fx.is_open());
    let asked = fx.frame(text("2"));
    assert_eq!(asked[0].params["match_name"], BLUR);
    assert!(!fx.is_open());
    fx.console();
    fx.write("cc");
    assert!(fx.frame(text("2")).is_empty() && fx.is_open());
    // With a Chinese input method on they come from it, and may be wide.
    fx.press(Key::Escape, Modifiers::NONE);
    for digit in ["2", "\u{ff12}"] {
        fx.console();
        let commit = Event::Ime(egui::ImeEvent::Commit(digit.to_owned()));
        assert_eq!(fx.frame(vec![commit])[0].params["match_name"], BLUR);
        assert!(!fx.is_open());
    }
    fx.console();
    // With no layer selected they do nothing: there is only the note.
    fx.press(Key::Escape, Modifiers::NONE);
    fx.session().lock().selected_layers.clear();
    fx.console();
    assert!(fx.frame(text("2")).is_empty() && fx.is_open());
}

/// A favorite is first, one with an alias by that alone, and can apply something else; what is on
/// the blacklist is not listed.
#[test]
fn favorites_and_the_blacklist() {
    let fx = Fx::new(&[0]);
    let item = |title: &str| {
        let quick = fx.quick();
        let open = quick.open.lock().unwrap();
        let entries = &open.as_ref().unwrap().entries;
        entries.iter().find(|e| e.title == title).unwrap().item()
    };
    fx.console();
    fx.write("blur");
    let first = fx.chosen();
    assert_ne!(first, "CC Vector Blur");
    let (vector, invert) = (item("CC Vector Blur"), item("Invert"));
    let smart = item("Smart Blur");
    let gone = item(&first);
    fx.press(Key::Escape, Modifiers::NONE);
    fx.set(|s| {
        s.favorites.push(Favorite {
            item: vector,
            alias: "streaks".into(),
            instead: Some(invert),
        });
        s.favorites.push(Favorite {
            item: smart,
            ..Default::default()
        });
        s.blacklist.push(gone);
    });
    fx.console();
    fx.write("blur");
    let titles = fx.titles();
    assert_eq!(titles[0], "Smart Blur");
    assert_ne!(titles[1], "CC Vector Blur");
    assert!(titles.contains(&"CC Vector Blur".to_owned()) && !titles.contains(&first));
    fx.select_all();
    fx.write("streaks");
    assert_eq!(fx.titles(), ["CC Vector Blur"]);
    let asked = fx.press(Key::Enter, Modifiers::NONE);
    assert_eq!(asked[0].params["match_name"], "ADBE Invert");
}

/// What was set in FX Console is found by match name and by the preset's file, beside what is set
/// here.
#[test]
fn what_was_set_in_fx_console_is_taken_over() {
    let fx = Fx::new(&[0]);
    fx.console();
    let quick = fx.quick();
    let open = quick.open.lock().unwrap();
    let entries = &open.as_ref().unwrap().entries;
    let of = |name: &str, preset, match_name: Option<&str>| ConsoleItem {
        name: name.into(),
        preset,
        match_name: match_name.map(Into::into),
    };
    let theirs = ConsoleSettings {
        shortcuts: vec![
            bae_aex::stay::ConsoleShortcut {
                label: "GLO".into(),
                item: of("发光", false, Some("ADBE Glo2")),
            },
            bae_aex::stay::ConsoleShortcut {
                label: "BLR".into(),
                item: of("Gaussian Blur", false, Some(BLUR)),
            },
        ],
        favorites: vec![bae_aex::stay::ConsoleFavorite {
            item: of("Gaussian Blur", false, Some(BLUR)),
            alias: Some("soft".into()),
            instead: Some(of("Fine Grain", true, None)),
        }],
        blacklist: vec![
            of("Gone", false, None),
            of("Invert", false, Some("ADBE Invert")),
        ],
        light: true,
    };
    let mut settings = Settings::default();
    let own = Shortcut {
        label: "own".into(),
        ..Default::default()
    };
    settings.shortcuts[0] = Some(own.clone());
    settings.add(&theirs, entries);
    settings.add(&theirs, entries);
    assert_eq!(settings.shortcuts[0], Some(own));
    let second = settings.shortcuts[1].as_ref().unwrap();
    assert_eq!(
        (second.label.as_str(), second.item.key.as_str()),
        ("BLR", "e:ADBE Gaussian Blur 2")
    );
    assert_eq!((settings.favorites.len(), settings.blacklist.len()), (1, 1));
    assert!(settings.light);
    let favorite = &settings.favorites[0];
    assert_eq!(favorite.alias, "soft");
    assert_eq!(favorite.instead.as_ref().unwrap().name, "Fine Grain");
}

/// The gear opens the settings, OK keeps them, Esc does not.
#[test]
fn the_settings_count_after_ok() {
    let fx = Fx::new(&[0]);
    let change = || {
        let quick = fx.quick();
        let open = fx.with(|cx| quick.edit(cx)).0;
        *quick.settings.lock().unwrap() = Some(open);
        fx.frame(vec![]);
        let mut open = quick.settings.lock().unwrap();
        open.as_mut().unwrap().settings.light = true;
    };
    change();
    assert!(fx.is_open());
    fx.press(Key::Escape, Modifiers::NONE);
    assert!(!fx.is_open() && !light(fx.app.resources()));
    change();
    fx.press(Key::Enter, Modifiers::NONE);
    assert!(!fx.is_open() && light(fx.app.resources()));
}

/// A click on a row opens a small window for what it says; the signs take it away.
#[test]
fn the_rows_of_the_settings_are_changed_in_small_windows() {
    let fx = Fx::new(&[0]);
    fx.set(|s| {
        let item = Item {
            key: format!("e:{BLUR}"),
            name: "Gaussian Blur".into(),
        };
        s.favorites.push(Favorite {
            item: item.clone(),
            ..Default::default()
        });
        s.blacklist.push(item);
    });
    fx.edit();
    let enter = || fx.press(Key::Enter, Modifiers::NONE);

    // What goes on the first number is looked for, then its button gets other letters.
    fx.click(100.0, 303.0);
    fx.write("invert");
    enter();
    let first = fx.edited().shortcuts[0].clone().expect("it is set");
    assert_eq!((&*first.item.key, &*first.label), ("e:ADBE Invert", "Inv"));
    fx.click(260.0, 303.0);
    fx.write("NEG");
    enter();
    assert_eq!(fx.edited().shortcuts[0].clone().unwrap().label, "NEG");
    // Esc changes nothing and closes only the small one.
    fx.click(260.0, 303.0);
    fx.write("no");
    fx.press(Key::Escape, Modifiers::NONE);
    assert_eq!(fx.edited().shortcuts[0].clone().unwrap().label, "NEG");
    fx.click(194.0, 303.0);
    assert_eq!(fx.edited().shortcuts[0], None);

    // Another name for the favorite; a preset in its place.
    fx.click(760.0, 77.0);
    fx.write("soft");
    enter();
    assert_eq!(fx.edited().favorites[0].alias, "soft");
    fx.click(890.0, 77.0);
    fx.write("gaussian blur");
    enter();
    fx.press(Key::Escape, Modifiers::NONE);
    assert_eq!(fx.edited().favorites[0].instead, None, "only presets");
    let preset = tr(builtins::LIBRARY[0].name);
    fx.click(890.0, 77.0);
    fx.write(preset);
    enter();
    assert_eq!(
        fx.edited().favorites[0].instead.clone().unwrap().name,
        preset
    );
    fx.click(803.0, 77.0);
    fx.click(955.0, 77.0);
    let left = fx.edited().favorites[0].clone();
    assert_eq!((&*left.alias, left.instead), ("", None));
    fx.click(700.0, 77.0);
    fx.click(455.0, 272.0);
    assert!(fx.edited().favorites.is_empty() && fx.edited().blacklist.is_empty());
    assert!(
        fx.quick().kept.lock().unwrap().settings.favorites.len() == 1,
        "not before OK"
    );
    enter();
    assert!(!fx.is_open());
    assert!(
        fx.quick()
            .kept
            .lock()
            .unwrap()
            .settings
            .favorites
            .is_empty()
    );
}

/// Any keys can open the console: what is held is marked, what is pressed with it is the key.
#[test]
fn another_key_is_asked_for() {
    let fx = Fx::new(&[0]);
    fx.edit();
    let quick = fx.quick();
    let ask = |open: &mut Option<settings::Open>| open.as_mut().unwrap().ask_for_a_key();
    ask(&mut quick.settings.lock().unwrap());
    fx.frame(vec![]);
    let asks = || quick_apply_asks_for_a_key(fx.app.resources());
    assert!(asks());
    // (Enter alone is the button once there is a key.)
    fx.press(Key::K, Modifiers::ALT);
    assert!(asks());
    fx.press(Key::Enter, Modifiers::NONE);
    assert!(!asks() && fx.is_open());
    let asked = fx.press(Key::Enter, Modifiers::NONE);
    assert_eq!(asked[0].id, bae_ui::action::ids::BIND_KEY);
    assert_eq!(asked[0].params["key"], "Alt+K");
}

/// The letters and the Enter can come in one pass: what is typed is found first. The Enter that
/// opened it, still held, uses nothing.
#[test]
fn enter_waits_for_what_was_typed_and_for_its_own_release() {
    let fx = Fx::new(&[0]);
    let enter = |pressed, repeat| Event::Key {
        key: Key::Enter,
        physical_key: Some(Key::Enter),
        pressed,
        repeat,
        modifiers: Modifiers::COMMAND,
    };
    let quick = fx.quick();
    fx.with(|cx| quick.handle(&Invocation::new(OPEN), cx));
    fx.frame(vec![enter(true, false)]);
    fx.frame(vec![enter(true, true)]);
    assert!(fx.is_open());
    fx.frame(vec![enter(false, false)]);
    let asked = fx.frame(vec![
        Event::Text("invert".into()),
        Event::Key {
            key: Key::Enter,
            physical_key: Some(Key::Enter),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
    ]);
    assert_eq!(asked[0].params["match_name"], "ADBE Invert");
}

/// The order FX Console has, as it is seen in After Effects and in BAE: what begins as typed,
/// then what has it anywhere (`Timewarp` between two of which it is a word), each in the order the
/// host has the effects in. All else that is meant comes after them.
#[test]
fn what_is_found_is_in_fx_consoles_order() {
    let fx = Fx::new(&[0]);
    let found = |typed: &str| {
        fx.console();
        fx.write(typed);
        fx.titles()
    };
    let in_order = |typed: &str, order: &[&str]| {
        let all = found(typed);
        let there: Vec<&str> = (all.iter().map(String::as_str))
            .filter(|t| order.contains(t))
            .collect();
        assert_eq!(there, order, "{typed}: {all:?}");
        all
    };
    let warp = ["Warp", "Warp Stabilizer", "CC WarpoMatic", "Bezier Warp"];
    in_order(
        "warp",
        &[&warp[..], &["Mesh Warp", "Timewarp", "Wave Warp"]].concat(),
    );
    let blur = ["CC Cross Blur", "CC Vector Blur", "Bilateral Blur"];
    let later = ["Channel Blur", "Radial Blur", "Smart Blur", "VR Blur"];
    in_order("blur", &[&blur[..], &later].concat());
    let a = in_order(
        "a",
        &["Add Grain", "Arithmetic", "Audio Spectrum", "Auto Levels"],
    );
    let begins = a.iter().take_while(|t| t.starts_with('A')).count();
    assert!(begins > 5 && !a[begins..begins + 5].iter().any(|t| t.starts_with('A')));
    // `gb` is in no name: the words it begins are meant.
    assert!(found("gb").contains(&"Gaussian Blur".to_owned()));
    let motion = found("motion");
    let has_it = motion
        .iter()
        .take_while(|t| t.to_lowercase().contains("motion"));
    assert!(
        has_it.count() > 3 && motion[0] == "Motion Tile",
        "{motion:?}"
    );
}

/// Every effect BAE has is found by its Chinese name, its English one and what programs call it,
/// and comes first by the whole of each, but for those that have it in their name. (No two of them are called the same: the earlier version
/// of one, which AE hides too, is not listed.)
#[test]
fn every_effect_is_found_by_all_its_names() {
    let fx = Fx::new(&[0]);
    fx.console();
    let quick = fx.quick();
    let kept = Kept::default();
    let mut open = quick.open.lock().unwrap().take().unwrap();
    let mut all: Vec<(String, String, String)> = (bae_catalog::ae_effects().iter())
        .map(|e| (e.match_name.into(), e.name.into(), e.name_zh.into()))
        .collect();
    let (of_ae, mut missing, mut later) = (all.len(), Vec::new(), Vec::new());
    for entry in &open.entries {
        if let What::Effect(m) = &entry.what
            && !all.iter().any(|(own, ..)| own == m)
        {
            all.push((m.clone(), entry.title.clone(), zh(&entry.title).to_owned()));
        }
    }
    let has = |m: &str| {
        effects::registries(fx.app.resources())
            .unwrap()
            .def(m)
            .is_some()
    };
    let absent: Vec<_> = all.iter().filter(|(m, ..)| !has(m)).cloned().collect();
    all.retain(|(m, ..)| has(m));
    for (match_name, en, zh) in &all {
        for typed in [zh, en, match_name] {
            open.text.clone_from(typed);
            open.find(&kept);
            let is_it =
                |i: &usize| matches!(&open.entries[*i].what, What::Effect(m) if m == match_name);
            match open.hits.iter().position(is_it) {
                Some(0) => {}
                None => missing.push(format!("{typed} ({match_name})")),
                Some(at) => {
                    let first = &open.entries[open.hits[0]];
                    if first.title.to_lowercase().contains(&typed.to_lowercase()) {
                        continue;
                    }
                    later.push(format!("{typed} ({match_name}): {at}, after {}", first.key));
                }
            }
        }
    }
    println!(
        "{of_ae} of AE, {} looked for by three names each",
        all.len()
    );
    println!("not in BAE: {absent:?}");
    println!("not first ({}):\n{}", later.len(), later.join("\n"));
    assert!(missing.is_empty(), "not found: {missing:?}");
    assert!(later.is_empty(), "not first: {later:?}");
    assert!(absent.len() <= 4, "{absent:?}");
    // What BAE does not have is not listed: Enter would do nothing.
    let listed = |m: &str| {
        let is_it = |e: &Entry| matches!(&e.what, What::Effect(own) if own == m);
        open.entries.iter().any(is_it)
    };
    assert!(!absent.iter().any(|(m, ..)| listed(m)));
}

/// A preset that comes with a plug-in has a name in each language, as the plug-in has.
#[test]
fn the_preset_of_a_plug_in_is_found_by_both_names() {
    let dir = tempfile::tempdir().unwrap();
    let preset = presets::PluggedPreset {
        plugin: "弹性动作".into(),
        name: "滑入".into(),
        also: "Slide In\nSpringy Moves".into(),
        path: dir.path().join("slide.ffx"),
    };
    let index = PresetIndex::with_plugged(
        dir.path().join("mine"),
        Box::new(Vec::new),
        Box::new(move || vec![preset.clone()]),
    );
    index.scan();
    let mut resources = Resources::new();
    resources.insert(Arc::new(index));
    let entries = preset_entries(&resources);
    let is_it = |e: &&Entry| e.title == "滑入" && e.key.contains("slide.ffx");
    let slide = entries.iter().find(is_it).unwrap();
    for typed in ["滑入", "huaru", "slide in", "springy moves slide"] {
        assert!(Query::new(typed).score(&slide.names).is_some(), "{typed}");
    }
}

/// A typing error or two, and it is still found.
#[test]
fn mistyped_names_are_found_when_nothing_else_is() {
    let fx = Fx::new(&[0]);
    for typed in ["guassian blur", "gausian", "gaussain blr"] {
        fx.console();
        fx.write(typed);
        assert!(
            fx.titles().iter().any(|t| t == "Gaussian Blur"),
            "{typed}: {:?}",
            fx.titles()
        );
    }
}

/// Without a composition effects have nowhere to go: it stays open; commands run.
#[test]
fn without_a_composition_only_commands_run() {
    let fx = Fx::new(&[]);
    fx.session().lock().active_comp = None;
    fx.open();
    fx.write("gaussian blur");
    assert!(fx.press(Key::Enter, Modifiers::NONE).is_empty() && fx.is_open());
    fx.select_all();
    fx.write("new composition");
    assert_eq!(fx.chosen(), "New Composition...");
    assert_eq!(fx.press(Key::Enter, Modifiers::NONE).len(), 1);
}

#[test]
fn what_is_kept_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("state/quick-apply.json");
    let mut fx = Fx::new(&[0]);
    register_quick_apply(&mut fx.app, file.clone());
    let item = Item {
        key: format!("e:{BLUR}"),
        name: "Gaussian Blur".into(),
    };
    fx.set(|s| {
        s.favorites.push(Favorite {
            item,
            ..Default::default()
        })
    });
    let mut next = Fx::new(&[0]);
    register_quick_apply(&mut next.app, file);
    next.open();
    next.write("blur");
    assert_eq!(next.chosen(), "Gaussian Blur");
}

#[test]
fn a_letter_and_a_colon_ask_for_one_kind() {
    assert_eq!(only(" E: blur"), (Some(Kind::Effect), " blur"));
    assert_eq!(only("p：淡"), (Some(Kind::Preset), "淡"));
    assert_eq!(only("m:"), (Some(Kind::Command), ""));
    assert_eq!(only("emboss"), (None, "emboss"));
}

/// Every string of the window has its Chinese.
#[test]
fn chinese_for_quick_apply() {
    let _ = Fx::new(&[]);
    let ours = ZH.iter().chain(settings::ZH).chain(crate::frames::ZH);
    for text in ours.map(|(en, _)| *en).chain([
        "Quick Apply...",
        "Settings",
        "OK",
        "Cancel",
        "Name",
        "Remove",
        "None",
        "Copy",
        "Delete",
        "Close",
        crate::frames::KEEP_TITLE,
    ]) {
        assert!(i18n::has_translation(text), "{text}");
    }
}

/// Plug-ins that are read only when a test says so, each with one effect.
struct Unread {
    go_on: std::sync::mpsc::Sender<()>,
    scan: std::thread::JoinHandle<()>,
}

impl Unread {
    /// `starts`: whether it turns out to be an effect.
    fn new(fx: &mut Fx, names: &[&str], starts: bool) -> Self {
        let defs = fx.app.registry::<bae_model::EffectDef>();
        let (pending, scanner) = bae_app::PendingRegistrations::start();
        let all = fx.app.resource::<bae_app::InstalledEffects>().unwrap();
        all.read_by(pending.clone());
        let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
        scanner.tells(names.iter().map(|name| bae_app::InstalledEffect {
            match_name: format!("Vendor {name}"),
            name: name.clone(),
            category: "Vendor".into(),
        }));
        let (go_on, wait) = std::sync::mpsc::channel::<()>();
        let wait = Arc::new(Mutex::new(wait));
        let scan = std::thread::spawn(move || {
            scanner.run(names.into_iter().map(|name| {
                let of = format!("Vendor {name}");
                let (defs, wait, match_name) =
                    (defs.clone(), wait.clone(), format!("Vendor {name}"));
                let load = move || {
                    let _ = wait.lock().unwrap().recv();
                    if starts {
                        let id = bae_render::effect::registry_id(&match_name).into_owned();
                        let def = vendor(&match_name, &name);
                        defs.register(bae_app::Owner::plugin("vendor"), id, def)
                            .unwrap();
                    }
                };
                (vec![of], load)
            }));
        });
        assert!(pending.wait_until_known(std::time::Duration::from_secs(5)));
        Unread { go_on, scan }
    }

    fn read(self) {
        drop(self.go_on);
        self.scan.join().unwrap();
    }
}

fn vendor(match_name: &str, name: &str) -> bae_model::EffectDef {
    bae_model::EffectDef {
        match_name: match_name.to_owned(),
        name: name.to_owned(),
        category: "Vendor".into(),
        plugin: Some(bae_model::PluginRef {
            id: "vendor".into(),
            version: "1".into(),
        }),
        params: Vec::new(),
        thread_safe: true,
        gpu: false,
    }
}

impl Fx {
    /// Goes on for as long as a slow computer may need until something is asked for or `until`.
    fn wait(&self, until: impl Fn(&Self) -> bool) -> Vec<Invocation> {
        for _ in 0..200 {
            let asked = self.frame(vec![]);
            if !asked.is_empty() || until(self) {
                return asked;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        panic!("nothing has come");
    }
}

/// While plug-ins are read their effects are found all the same, once each, and the same ones are
/// there when all are read. One that is used is read then, and goes where it was meant to go.
#[test]
fn effects_that_are_not_read_yet_are_found_and_put_on() {
    let mut fx = Fx::new(&[0, 1]);
    let layers = fx.layers();
    let unread = Unread::new(&mut fx, &["Starglint", "Moonshine"], true);
    fx.console();
    let before = fx.all();
    for name in ["Starglint", "Moonshine"] {
        assert_eq!(before.iter().filter(|e| *e == name).count(), 1, "{name}");
    }
    fx.write("starg");
    assert_eq!(fx.titles(), ["Starglint"]);
    let asked = fx.press(Key::Enter, Modifiers::NONE);
    assert!(
        asked.is_empty() && !fx.is_open(),
        "it is not there yet: {asked:?}"
    );
    // The user goes on meanwhile.
    fx.session().lock().selected_layers = vec![layers[2].clone()];
    unread.read();
    let asked = fx.wait(|_| false);
    assert_eq!(asked[0].id, "effect.apply");
    assert_eq!(asked[0].params["match_name"], "Vendor Starglint");
    assert_eq!(asked[0].params["layers"], json!(layers[..2]));
    assert!(fx.frame(vec![]).is_empty(), "once");
    fx.console();
    assert_eq!(fx.all(), before);
}

/// One that turns out not to start is put nowhere and is no more in the list.
#[test]
fn an_effect_that_does_not_start_is_put_nowhere() {
    let mut fx = Fx::new(&[0]);
    let unread = Unread::new(&mut fx, &["Starglint"], false);
    fx.console();
    fx.write("starg");
    fx.press(Key::Enter, Modifiers::NONE);
    let quick = fx.quick();
    let waits = || quick.readings.is_waited_for("Vendor Starglint");
    assert!(waits());
    unread.read();
    assert!(fx.wait(|_| !waits()).is_empty());
    fx.console();
    assert!(!fx.all().contains(&"Starglint".to_owned()));
}

/// What is found while it is open comes into the list; what is typed and what is chosen stay.
#[test]
fn an_open_list_gets_what_is_new() {
    let fx = Fx::new(&[0]);
    fx.console();
    fx.write("blur");
    for _ in 0..12 {
        fx.press(Key::ArrowDown, Modifiers::NONE);
    }
    let (titles, chosen) = (fx.titles(), fx.chosen());
    let seen_at = || {
        let quick = fx.quick();
        let open = quick.open.lock().unwrap();
        let open = open.as_ref().unwrap();
        window::row_top(open, open.chosen) - open.offset
    };
    let before = seen_at();
    let defs = fx
        .app
        .resource::<effects::EffectRegistries>()
        .unwrap()
        .defs
        .clone();
    let new = vendor("A Vendor", "Blur of a Vendor");
    defs.register(bae_app::Owner::plugin("vendor"), "A%20Vendor", new)
        .unwrap();
    fx.wait(|fx| fx.titles().len() > titles.len());
    assert_eq!(fx.titles().len(), titles.len() + 1);
    let new = |title: &String| title == "Blur of a Vendor";
    let at = fx.titles().iter().position(new).unwrap();
    assert!(at < titles.iter().position(|t| *t == chosen).unwrap());
    assert_eq!((fx.chosen(), seen_at()), (chosen, before));
    let quick = fx.quick();
    assert_eq!(quick.open.lock().unwrap().as_ref().unwrap().text, "blur");
}

/// With a Chinese input method: what it composes is looked for letter by letter, and nothing here
/// ends it before the user does.
#[test]
fn an_input_method_composes_undisturbed() {
    use egui::ImeEvent;
    let fx = Fx::new(&[0]);
    fx.console();
    for text in ["g", "gs", "gsm", "gsmh"] {
        fx.frame(vec![Event::Ime(ImeEvent::Preedit {
            text: text.into(),
            active_range_chars: None,
        })]);
        assert!(!fx.interrupted.get(), "{text}");
    }
    assert_eq!(fx.chosen(), "Gaussian Blur");
    let commit = ImeEvent::Commit("\u{9ad8}\u{65af}\u{6a21}\u{7cca}".into());
    fx.frame(vec![Event::Ime(commit)]);
    assert!(!fx.interrupted.get());
    assert_eq!(fx.chosen(), "Gaussian Blur");
    let asked = fx.press(Key::Enter, Modifiers::NONE);
    assert_eq!(asked[0].params["match_name"], BLUR);
    assert!(!fx.is_open());
}

/// An Enter that an input method took goes up unseen, and egui believes it held from then on. The
/// next one counts all the same.
#[test]
fn an_enter_that_went_up_unseen_does_not_cost_the_next_one() {
    let fx = Fx::new(&[0]);
    let enter = |pressed| Event::Key {
        key: Key::Enter,
        physical_key: Some(Key::Enter),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    // (As the window says it before each pass.)
    let said = |events: Vec<Event>| {
        let input = RawInput {
            events,
            ..Default::default()
        };
        bae_ui::keymap::note_presses(&fx.ctx, &input);
        input.events
    };
    for open in [Fx::console, Fx::open] {
        fx.frame(vec![enter(true)]);
        open(&fx);
        fx.write("gaussian");
        let asked = fx.frame(said(vec![enter(true)]));
        assert_eq!(asked[0].id, "effect.apply");
        assert!(!fx.is_open());
        // One that is only held comes again and does nothing.
        open(&fx);
        fx.write("gaussian");
        said(Vec::new());
        assert!(fx.frame(vec![enter(true)]).is_empty() && fx.is_open());
        fx.frame(vec![enter(false)]);
        fx.press(Key::Escape, Modifiers::NONE);
        fx.ctx.data_mut(|d| d.clear());
    }
}

/// The keys that open it close it again, once they are pressed anew; held down they do not.
#[test]
fn its_keys_close_it_again() {
    let mut fx = Fx::new(&[0]);
    let key = |pressed| Event::Key {
        key: Key::Tab,
        physical_key: Some(Key::Tab),
        pressed,
        repeat: false,
        modifiers: Modifiers::SHIFT,
    };
    let own = bae_ui::Binding::new("Shift+Tab", OPEN).params(console().params);
    fx.keymap.bindings = vec![own];
    let quick = fx.quick();
    // (As the window has it: the press that opens it is still there when it is drawn first.)
    fx.with(|cx| assert!(quick.handle(&console(), cx)));
    fx.frame(vec![key(true)]);
    assert!(fx.is_open());
    // (One that has not gone up comes again.)
    fx.frame(vec![key(true)]);
    fx.write("blur");
    fx.frame(vec![key(true)]);
    assert!(fx.is_open());
    fx.frame(vec![key(false)]);
    fx.frame(vec![key(true)]);
    assert!(!fx.is_open());
    fx.frame(vec![key(false)]);
    // The whole of Quick Apply has other keys, and keeps to them.
    fx.open();
    fx.frame(vec![key(true)]);
    assert!(fx.is_open());
}

/// The keys the user chose in FX Console open it, unless the user chose here already.
#[test]
fn the_keys_of_fx_console_are_taken_over() {
    let key = |key: &str, shift: bool| Keys {
        ctrl: !shift,
        shift,
        key: key.into(),
        ..Keys::default()
    };
    let has = |keys: &[&str]| {
        let bind = |k: &&str| bae_ui::Binding::new(k, OPEN).params(console().params);
        let mut bindings: Vec<_> = keys.iter().map(bind).collect();
        bindings.push(bae_ui::Binding::new("Cmd+Enter", OPEN));
        bae_ui::Keymap {
            bindings,
            ..Default::default()
        }
    };
    let bound = |theirs: &Keys, keys: &[&str]| {
        let bind = bind_theirs(theirs, &has(keys))?;
        assert_eq!(bind.id, bae_ui::action::ids::BIND_KEY);
        assert_eq!(bind.params["params"], json!({"console": true}));
        Some(Chord::parse(bind.params["key"].as_str().unwrap()).unwrap())
    };
    let is = |key: &str| Some(Chord::parse(key).unwrap());
    assert_eq!(bound(&key("Space", true), &[BESIDE]), is("Shift+Space"));
    assert_eq!(bound(&key("Tab", false), &[BESIDE]), is("Ctrl+Tab"));
    // As they come, chosen here, taken away here, unknown.
    assert_eq!(bound(&key("Space", false), &[BESIDE]), None);
    assert_eq!(bound(&key("Space", true), &["Shift+Tab"]), None);
    assert_eq!(bound(&key("Space", true), &[]), None);
    assert_eq!(bound(&key("No Key", true), &[BESIDE]), None);
}

/// With 1500 plug-in effects it opens and finds in little time. (The limits are for a program
/// that is not optimized, on a slow computer.)
#[test]
fn many_plug_ins_do_not_make_it_slow() {
    let mut fx = Fx::new(&[0]);
    let defs = fx.app.registry::<bae_model::EffectDef>();
    let owner = bae_app::Owner::plugin("vendor");
    defs.batch(|tx| {
        for i in 0..1500 {
            let name = format!("Vendor{} Effect {i}", i % 30);
            let def = bae_model::EffectDef {
                match_name: name.clone(),
                name: name.clone(),
                category: format!("Vendor {}", i % 30),
                plugin: Some(bae_model::PluginRef {
                    id: "vendor".into(),
                    version: "1".into(),
                }),
                params: Vec::new(),
                thread_safe: true,
                gpu: false,
            };
            let id = bae_render::effect::registry_id(&name).into_owned();
            let _ = tx.register(owner.clone(), id, def);
        }
    });
    let start = std::time::Instant::now();
    fx.open();
    let opened = start.elapsed();
    let start = std::time::Instant::now();
    for letter in ["v", "e", "n", "d", "o", "r", "2", " ", "4"] {
        fx.write(letter);
    }
    let typed = start.elapsed() / 9;
    let count = fx
        .quick()
        .open
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .entries
        .len();
    println!("quick apply: {count} entries, open {opened:?}, a letter {typed:?}");
    assert!(count > 2000);
    assert!(
        opened.as_millis() < 2000 && typed.as_millis() < 500,
        "{opened:?} {typed:?}"
    );
}
