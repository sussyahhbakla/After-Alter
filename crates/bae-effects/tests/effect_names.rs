//! An effect nobody renamed has its English name in BAE's projects and shows the one of the
//! user's language; After Effects knows it by the latter only. Both find it here. Its own test
//! binary: the effects are published process-wide.

use std::sync::Arc;

use bae_anim::evaluate_attribute;
use bae_model::{
    AttrSpec, AuthorId, CommandRegistry, Expression, Op, PrimPath, Stage, Time, Value,
};
use bae_motion::query;
use serde_json::{Value as Json, json};

const SLIDER: &str = "ADBE Slider Control";
const TURN: &str = "transform:rotation";

struct App {
    stage: Stage,
    commands: CommandRegistry,
    author: AuthorId,
    layer: PrimPath,
}

fn p(s: &str) -> PrimPath {
    PrimPath::new(s).unwrap()
}

impl App {
    fn new() -> Self {
        let mut app = bae_app::AppBuilder::new();
        app.add_module(bae_effects::EffectsModule);
        app.build();
        let mut commands = CommandRegistry::with_builtins();
        bae_motion::register_commands(&mut commands);
        let defs = bae_effects::registries::global().unwrap().defs;
        bae_motion::effect::register_effect_commands(&mut commands, defs);
        let mut app = App {
            stage: Stage::new(),
            commands,
            author: AuthorId::new("user:test").unwrap(),
            layer: p("/"),
        };
        let comp = app.run(
            "comp.create",
            json!({"width": 1920, "height": 1080, "fps": 25}),
        );
        app.solid(&p(comp["path"].as_str().unwrap()));
        app
    }

    fn run(&mut self, id: &str, params: Json) -> Json {
        let out = (self.commands).execute(&mut self.stage, &self.author, id, params);
        out.unwrap_or_else(|e| panic!("{id}: {e}")).output
    }

    /// Goes on with a new solid of `comp`.
    fn solid(&mut self, comp: &PrimPath) {
        let made = self.run("layer.create", json!({"comp": comp, "kind": "solid"}));
        self.layer = p(made["path"].as_str().unwrap());
    }

    fn effects(&self) -> Vec<PrimPath> {
        bae_motion::effect::effects_of(&self.stage, &self.layer)
    }

    fn names(&self) -> Vec<String> {
        let name = |e| query::display_name_of(&self.stage, e);
        self.effects().iter().map(name).collect()
    }

    /// Adds a Slider Control, called `name` if it is renamed, with `value`.
    fn slider(&mut self, name: Option<&str>, value: f64) -> PrimPath {
        let params = json!({"layers": [self.layer], "match_name": SLIDER});
        self.run("effect.apply", params);
        let effect = self.effects().pop().unwrap();
        if let Some(name) = name {
            self.rename(&effect, name);
        }
        self.set(&effect, "param:0001", Value::Float(value));
        effect
    }

    fn set(&mut self, path: &PrimPath, attr: &str, value: Value) {
        self.run(
            "attr.set",
            json!({"path": path, "attr": attr, "value": value}),
        );
    }

    fn rename(&mut self, effect: &PrimPath, name: &str) {
        self.set(effect, "name", Value::String(name.into()));
    }

    /// What Rotation is with `source` as its expression; `None`: it fails.
    fn turned(&mut self, source: &str) -> Option<Value> {
        let spec = AttrSpec {
            value: Some(Value::Float(0.0)),
            expression: Some(Expression::new(source)),
            ..Default::default()
        };
        let op = Op::SetAttr {
            path: self.layer.clone(),
            attr: TURN.into(),
            spec: Some(spec),
        };
        let done = (self.stage).transact(&self.author, "expression", |tx| tx.apply(op));
        done.unwrap();
        if bae_anim::expression_fails(&self.stage, &self.layer, TURN) {
            return None;
        }
        evaluate_attribute(&self.stage, &self.layer, TURN, Time::ZERO).ok()
    }

    fn expression(&self) -> String {
        let spec = query::attr_spec(&self.stage, &self.layer, TURN).unwrap();
        spec.expression.as_ref().unwrap().source.clone()
    }

    fn apply(&mut self, preset: &str) {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../bae-interop-ae/tests/ffx");
        let bytes = std::fs::read(format!("{folder}/{preset}.ffx")).unwrap();
        let defs = bae_effects::registries::global().unwrap();
        let preset = bae_motion::preset::read_preset(&bytes, &|m| defs.def(m)).unwrap();
        let mut params = serde_json::to_value(&preset).unwrap();
        params["layers"] = json!([self.layer]);
        params["time"] = json!(Time::ZERO);
        self.run("effect.apply_preset", params);
    }
}

fn number(value: f64) -> Option<Value> {
    Some(Value::Float(value))
}

#[test]
fn both_names_of_an_effect_find_it() {
    let mut app = App::new();
    let first = app.slider(None, 11.0);
    app.slider(None, 22.0);
    app.slider(Some("速度"), 33.0);
    assert_eq!(app.names(), ["Slider Control", "Slider Control 2", "速度"]);
    for (source, want) in [
        (r#"effect("Slider Control")("Slider")"#, 11.0),
        (r#"effect("滑块控制")("滑块")"#, 11.0),
        (r#"effect("滑块控制")(1)"#, 11.0),
        (r#"effect("滑块控制 2")("Slider")"#, 22.0),
        (r#"effect("速度")("滑块")"#, 33.0),
        (r#"thisComp.layer(1).effect("滑块控制 2")("滑块")"#, 22.0),
    ] {
        assert_eq!(app.turned(source), number(want), "{source}");
    }
    for source in [
        r#"effect("滑块控制 3")(1)"#,
        r#"effect("滑块")(1)"#,
        r#"effect("颜色控制")(1)"#,
        r#"effect("滑块控制2")(1)"#,
    ] {
        assert_eq!(app.turned(source), None, "{source}");
    }
    // BAE's own name of this one is not written as AE's ("Change to Color").
    let params = json!({"layers": [app.layer], "match_name": "ADBE Change To Color"});
    app.run("effect.apply", params);
    let last = app.effects().pop().unwrap();
    for name in ["更改为颜色", "Change to Color", "Change To Color"] {
        let source = format!("effect(\"{name}\").propertyIndex");
        assert_eq!(app.turned(&source), number(4.0), "{name}");
    }
    app.run("effect.remove", json!({"effects": [last]}));
    // What is really called so comes first, wherever it is.
    let last = app.slider(None, 44.0);
    app.rename(&last, "滑块控制");
    let chinese = r#"effect("滑块控制")(1)"#;
    assert_eq!(app.turned(chinese), number(44.0));
    app.run("effect.remove", json!({"effects": [last]}));
    assert_eq!(app.turned(chinese), number(11.0));

    // A renamed effect takes along the expressions that had either name.
    app.rename(&first, "Gain");
    assert_eq!(app.expression(), r#"effect("Gain")(1)"#);
    app.rename(&first, "滑块控制");
    assert_eq!(app.expression(), chinese);
    // Now it is found by its English name.
    assert_eq!(app.turned(r#"effect("Slider Control")(1)"#), number(11.0));
}

/// The names of new ones, copies and presets are those AE 26.2.1 gives them, where it has the
/// same names.
#[test]
fn names_are_numbered_in_both_languages_at_once() {
    let mut app = App::new();
    let first = app.slider(Some("滑块控制"), 1.0);
    app.slider(None, 2.0);
    app.slider(None, 3.0);
    let new = ["滑块控制", "Slider Control 2", "Slider Control 3"];
    assert_eq!(app.names(), new);
    let effects = app.effects();
    app.run("effect.remove", json!({"effects": &effects[1..]}));
    for (name, copy) in [
        ("滑块控制", "滑块控制 2"),
        ("Fade 5", "Fade 6"),
        ("Fade2", "Fade3"),
        ("Fade 09", "Fade 10"),
        ("Fade 02", "Fade 03"),
        ("Fade 0", "Fade 2"),
        ("Fade ", "Fade 2"),
        ("Fade (2)", "Fade (2) 2"),
        ("Fade 2147483647", "Fade 2147483647 2"),
        ("Look 2024", "Look 2025"),
        ("CC Light Burst 2.5", "CC Light Burst 2.6"),
        ("v1.9", "v1.10"),
        ("2", "3"),
    ] {
        app.rename(&first, name);
        app.run("effect.duplicate", json!({"effects": [first]}));
        assert_eq!(app.names(), [name, copy]);
        let copied = app.effects().pop();
        app.run("effect.remove", json!({"effects": [copied]}));
    }
}

/// A preset's effects keep the names they were given in After Effects; what is not renamed goes
/// by the app's language, except where the preset's expressions have its name.
#[test]
fn a_preset_brings_the_names_of_its_effects() {
    let mut app = App::new();
    let comp = p("/comps").child("Comp_1").unwrap();
    let comp = query::owning_comp(&app.stage, &app.layer).unwrap_or(comp);
    for (preset, own) in [("renamed-en", "Slider Control"), ("renamed-zh", "滑块控制")] {
        app.solid(&comp);
        app.apply(preset);
        assert_eq!(app.names(), ["速度", "Amount of it", own], "{preset}");
        let opacity = "transform:opacity";
        let fails = bae_anim::expression_fails(&app.stage, &app.layer, opacity);
        assert!(!fails, "{preset}");
        let value = evaluate_attribute(&app.stage, &app.layer, opacity, Time::ZERO);
        assert_eq!(value.unwrap(), Value::Float(40.0), "{preset}");

        // On a layer that has some of these (AE 26.2.1).
        app.solid(&comp);
        app.slider(Some("速度"), 0.0);
        app.slider(None, 0.0);
        app.apply(preset);
        let numbered = format!("{own} 2");
        let want = [
            "速度",
            "Slider Control",
            "速度 2",
            "Amount of it",
            &numbered,
        ];
        assert_eq!(app.names(), want, "{preset}");
    }
}

/// Presets of BAE before 0.2.7 had no names and no expressions: with a control among their
/// effects that is worth telling, with a blur alone it is not.
#[test]
fn a_preset_without_names_is_recognized() {
    let app = App::new();
    let defs = bae_effects::registries::global().unwrap();
    let without = |effects: Json| {
        let file = json!({"format": "bae-animation-preset", "version": 1, "effects": effects});
        let read = bae_motion::preset::read_preset(file.to_string().as_bytes(), &|m| {
            defs.def(m).map(|d| Arc::new((*d).clone()))
        });
        read.unwrap().without_names
    };
    let slider = json!({"match_name": SLIDER, "values": {}});
    let blur = json!({"match_name": "ADBE Gaussian Blur 2", "values": {}});
    assert!(without(json!([blur, slider])));
    assert!(!without(json!([blur])));
    let mut named = slider.clone();
    named["name"] = json!("Speed");
    assert!(!without(json!([named, slider])));
    let mut driven = blur.clone();
    driven["expressions"] = json!({"param:0001": "effect(2)(1)"});
    assert!(!without(json!([driven, slider])));
    drop(app);
}
