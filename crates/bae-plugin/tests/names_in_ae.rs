//! After Effects has room for 31 bytes of an effect's name, and `<plug-in>/<effect>` is often
//! longer: what an .aep has left of it finds the effect again. With the effects of all plug-ins
//! BAE comes with (`plugins/market`).

use std::path::Path;
use std::sync::Arc;

use bae_app::Registry;
use bae_interop_ae::{aep, export};
use bae_model::effect::{EffectParamDef, ParamKind, ae_name, param_attr};
use bae_model::{AuthorId, CommandRegistry, EffectDef, PrimPath, Stage, Time, Value};
use bae_plugin::{
    AppEffectRegistries, DeclarativeEffect, DirSource, EffectRegistrar as _, Package,
};
use bae_render::Effect;
use serde_json::{Value as Json, json};

/// Registers the effects of all our plug-ins; their definitions.
fn register(all: &mut AppEffectRegistries) -> Vec<EffectDef> {
    let market = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/market");
    let folders = std::fs::read_dir(market).unwrap();
    let mut folders: Vec<_> = folders.map(|f| f.unwrap().path()).collect();
    folders.sort();
    let mut defs = Vec::new();
    for folder in folders {
        if !folder.join("bae-plugin.toml").is_file() {
            continue;
        }
        let package = Package::load(&DirSource::new(&folder)).unwrap_or_else(|d| panic!("{d:#?}"));
        for effect in DeclarativeEffect::from_package(&package) {
            defs.push(effect.def().clone());
            let def = effect.def().clone();
            all.register(package.id(), def, effect as Arc<dyn Effect>);
        }
    }
    assert!(defs.len() >= 10, "{}", defs.len());
    let long = defs.iter().filter(|d| d.match_name.len() > 31).count();
    assert!(long >= 2, "{long}");
    defs
}

struct App {
    all: AppEffectRegistries,
    stage: Stage,
    commands: CommandRegistry,
    author: AuthorId,
}

fn p(s: &str) -> PrimPath {
    PrimPath::new(s).unwrap()
}

impl App {
    /// Without the plug-ins.
    fn new() -> Self {
        let all = AppEffectRegistries {
            definitions: Arc::new(Registry::<EffectDef>::new()),
            effects: Arc::new(Registry::<dyn Effect>::new()),
        };
        let mut commands = CommandRegistry::with_builtins();
        bae_motion::register_commands(&mut commands);
        bae_motion::effect::register_effect_commands(&mut commands, all.definitions.clone());
        App {
            all,
            stage: Stage::new(),
            commands,
            author: AuthorId::new("user:test").unwrap(),
        }
    }

    fn run(&mut self, id: &str, params: Json) -> Json {
        let out = (self.commands).execute(&mut self.stage, &self.author, id, params);
        out.unwrap_or_else(|e| panic!("{id}: {e}")).output
    }

    fn def(&self, match_name: &str) -> Option<EffectDef> {
        bae_motion::effect::find_def(&self.all.definitions, match_name).map(|d| (*d).clone())
    }

    /// A comp with one solid that has `def`, all it can have set to something else than it starts
    /// with, and a mask, whose edges show what moves the picture; the comp and the effect.
    fn scene(&mut self, def: &EffectDef) -> (PrimPath, PrimPath) {
        let comp = self.run(
            "comp.create",
            json!({"width": 64, "height": 36, "fps": 25, "name": "Main"}),
        );
        let comp = comp["path"].clone();
        let solid =
            json!({"comp": comp, "kind": "solid", "color": [0.2, 0.5, 0.8, 1.0], "size": [64, 36]});
        let layer = self.run("layer.create", solid)["path"].clone();
        let mask =
            json!({"layer": layer, "kind": "rect", "position": [16.0, 9.0], "size": [32.0, 18.0]});
        self.run("mask.create", mask);
        let applied = json!({"layers": [layer], "match_name": def.match_name});
        let effect = self.run("effect.apply", applied)["effects"][0].clone();
        for param in &def.params {
            if let Some(value) = other_value(param) {
                let set = json!({"path": effect, "attr": param_attr(param.id), "value": value});
                self.run("attr.set", set);
            }
        }
        (p(comp.as_str().unwrap()), p(effect.as_str().unwrap()))
    }

    fn aep(&self) -> Vec<u8> {
        let doc = aep::with_ids(export::export(&self.stage, &Default::default()), None);
        aep::encode(&doc, &|m: &str| self.def(m)).unwrap_or_else(|e| panic!("{e}"))
    }

    /// The .aep as this app opens it; the comp, the effect, and the effects it did not know.
    fn open(&mut self, bytes: &[u8]) -> (PrimPath, PrimPath, Vec<String>) {
        let doc = aep::read_aep(bytes, "test.aep").unwrap();
        self.stage = Stage::new();
        let all = self.all.definitions.clone();
        let lookup = |m: &str| bae_motion::effect::find_def(&all, m).map(|d| (*d).clone());
        let path = Path::new("test.aep");
        let report =
            bae_interop_ae::open_document_into(&doc, path, &mut self.stage, &lookup).unwrap();
        let unknown = report.of(bae_interop_ae::EntryKind::Effect);
        let unknown = unknown.map(|e| e.what.clone()).collect();
        let mut prims = self.stage.traverse().into_iter();
        let is = |v: &bae_model::PrimView<'_>| v.is_a(&bae_model::PrimType::EFFECT);
        let effect = prims.find(|p| self.stage.prim(p).is_some_and(|v| is(&v)));
        (report.comps[0].clone(), effect.unwrap(), unknown)
    }

    fn value(&self, effect: &PrimPath, attr: &str) -> Option<Value> {
        self.stage.prim(effect)?.value(attr).cloned()
    }

    fn match_name(&self, effect: &PrimPath) -> String {
        let name = self.value(effect, "match_name").unwrap();
        name.as_str().unwrap().to_owned()
    }
}

/// A value that is not what the parameter starts with.
fn other_value(param: &EffectParamDef) -> Option<Value> {
    Some(match &param.kind {
        ParamKind::Slider {
            slider_min,
            slider_max,
            integer,
            ..
        } => {
            let value = |part: f64| slider_min + (slider_max - slider_min) * part;
            let typed = |part| match integer {
                true => Value::Int(value(part).round() as i64),
                false => Value::Float(value(part)),
            };
            if param.default == Some(typed(0.625)) {
                typed(0.25)
            } else {
                typed(0.625)
            }
        }
        ParamKind::Angle => Value::Float(33.0),
        ParamKind::Checkbox => Value::Bool(param.default != Some(Value::Bool(true))),
        ParamKind::Color => Value::Color([0.2, 0.6, 1.0, 1.0]),
        ParamKind::Point => Value::Vec2([48.0, 9.0]),
        ParamKind::Popup { options } if options.len() > 1 => {
            Value::Int(if param.default == Some(Value::Int(2)) {
                1
            } else {
                2
            })
        }
        _ => return None,
    })
}

fn near(a: &Value, b: &Value) -> bool {
    let close = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 2e-3);
    match (a, b) {
        (Value::Float(a), Value::Float(b)) => close(&[*a], &[*b]),
        (Value::Vec2(a), Value::Vec2(b)) => close(a, b),
        (Value::Color(a), Value::Color(b)) => close(a, b),
        (a, b) => a == b,
    }
}

/// Every effect of ours is itself again, with its values, from an .aep and from one made of that;
/// a preset of it, a copy and a script that names it by what AE has left find it too.
#[test]
fn our_effects_come_back_from_an_ae_project() {
    let mut app = App::new();
    let defs = register(&mut app.all);
    for def in &defs {
        let name = def.match_name.as_str();
        app.stage = Stage::new();
        let (_, effect) = app.scene(def);
        let attrs = def.params.iter().map(|p| param_attr(p.id));
        let set: Vec<_> = attrs
            .filter_map(|a| Some((a.clone(), app.value(&effect, &a)?)))
            .collect();
        assert!(set.len() > 1, "{name}");
        let check = |app: &App, effect: &PrimPath, from: &str| {
            for (attr, value) in &set {
                let now = app.value(effect, attr);
                let same = now.as_ref().is_some_and(|now| near(now, value));
                assert!(same, "{name} {attr} {from}: {value:?}, now {now:?}");
            }
        };

        // An animation preset has the short name too.
        let layer = bae_motion::effect::layer_of_effect(&effect).unwrap();
        let selected = bae_motion::preset_save::Selected {
            what: bae_motion::preset_save::What::Item(effect.clone()),
            name: def.name.clone(),
        };
        let saved = bae_motion::preset_save::to_write(&app.stage, &layer, &[selected]).unwrap();
        let place = (saved.comp.as_str(), saved.layer.as_str());
        let lookup = |m: &str| app.def(m);
        let bytes = aep::write_ffx(&saved.doc, place, &saved.parts, &lookup).unwrap();
        let lookup = |m: &str| app.def(m).map(Arc::new);
        let preset = bae_motion::preset::read_preset(&bytes, &lookup).unwrap();
        assert!(preset.skipped.is_empty(), "{:?}", preset.skipped);
        let mut params = serde_json::to_value(&preset).unwrap();
        params["layers"] = json!([layer]);
        params["time"] = json!(Time::ZERO);
        let applied = app.run("effect.apply_preset", params);
        let applied = p(applied["effects"][0].as_str().unwrap());
        assert_eq!(app.match_name(&applied), name);
        check(&app, &applied, "from a preset");
        app.run("effect.remove", json!({"effects": [applied]}));

        let first = app.aep();
        let (_, effect, unknown) = app.open(&first);
        assert!(unknown.is_empty(), "{unknown:?}");
        assert_eq!(app.match_name(&effect), ae_name(name));
        check(&app, &effect, "from an .aep");
        let copy = app.run("effect.duplicate", json!({"effects": [effect]}));
        check(&app, &p(copy["effects"][0].as_str().unwrap()), "copied");
        app.run("effect.remove", json!({"effects": copy["effects"]}));
        app.run("effect.reset", json!({"effects": [effect]}));
        for (attr, value) in &set {
            let param = |p: &&EffectParamDef| param_attr(p.id) == *attr;
            let param = def.params.iter().find(param).unwrap();
            if other_value(param).is_some() {
                assert!(!near(&app.value(&effect, attr).unwrap(), value), "{attr}");
            }
        }

        // Saved as an .aep once more: AE has the same name.
        app.open(&first);
        let (_, effect, unknown) = app.open(&app.aep());
        assert!(unknown.is_empty(), "{unknown:?}");
        assert_eq!(app.match_name(&effect), ae_name(name));
        check(&app, &effect, "from the second .aep");
        let mut drawn_with = bae_render::EffectLibrary::new();
        drawn_with.sync(&app.all.effects);
        let found = drawn_with.get(ae_name(name));
        assert_eq!(found.map(|e| e.def().match_name.as_str()), Some(name));
    }
}

/// Numbers of ten digits, which tools that make plug-ins work out of the parameters' names, come
/// back whole. An .aep of BAE up to 0.2.11 has only their beginning: what can be told apart by it
/// comes back too, the rest is said.
#[test]
fn long_parameter_numbers_come_back_from_an_ae_project() {
    let numbers = [
        7,
        1_073_741_835,
        2_000_000_001,
        2_000_000_002,
        4_294_000_000,
    ];
    let param = |id: u32| EffectParamDef {
        id,
        name: format!("Input {id}"),
        match_name: None,
        kind: ParamKind::Slider {
            valid_min: 0.0,
            valid_max: 1.0,
            slider_min: 0.0,
            slider_max: 1.0,
            precision: 2,
            integer: false,
            display: "none".into(),
        },
        default: Some(Value::Float(0.125)),
        flags: Default::default(),
    };
    let def = EffectDef {
        match_name: "local.example.pulse-ports/graph-of-mine".into(),
        name: "Graph".into(),
        category: String::new(),
        plugin: None,
        params: numbers.map(param).to_vec(),
        thread_safe: true,
        gpu: false,
    };
    let mut app = App::new();
    let owner = bae_app::Owner::plugin("local.example.pulse-ports");
    let id = def.match_name.clone();
    (app.all.definitions)
        .register(owner, id, def.clone())
        .unwrap();
    // What AE has of this one's name ends with a hyphen.
    let hyphen = EffectDef {
        match_name: "org.example.light/soft-glow-in-dark".into(),
        ..def.clone()
    };
    assert!(ae_name(&hyphen.match_name).ends_with('-'));
    let owner = bae_app::Owner::plugin("org.example.light");
    let id = hyphen.match_name.clone();
    (app.all.definitions)
        .register(owner, id, hyphen.clone())
        .unwrap();
    let mut bytes = Vec::new();
    for def in [&hyphen, &def] {
        app.stage = Stage::new();
        app.scene(def);
        bytes = app.aep();
        let (_, effect, unknown) = app.open(&bytes);
        assert!(unknown.is_empty(), "{unknown:?}");
        for id in numbers {
            let value = app.value(&effect, &param_attr(id));
            assert_eq!(value, Some(Value::Float(0.625)), "{} {id}", def.match_name);
        }
    }

    // The same as BAE wrote it before.
    let field = |name: &str| {
        let mut bytes = name.as_bytes().to_vec();
        bytes.resize(40, 0);
        bytes
    };
    let ae = ae_name(&def.match_name);
    let mut before = bytes.clone();
    for id in &numbers[1..] {
        let (now, then) = (format!("{}-{id}", &ae[..28]), format!("{ae}-{id}"));
        let (now, then) = (field(&now), field(&then[..39]));
        let mut found = 0;
        for at in 0..before.len() - 40 {
            if before[at..at + 40] == now {
                before[at..at + 40].copy_from_slice(&then);
                found += 1;
            }
        }
        assert!(found >= 2, "{id}: {found}");
    }
    let doc = aep::read_aep(&before, "before.aep").unwrap();
    let (_, effect, _) = app.open(&before);
    for id in [7, 1_073_741_835, 4_294_000_000] {
        let value = app.value(&effect, &param_attr(id));
        assert_eq!(value, Some(Value::Float(0.625)), "{id}");
    }
    let mut stage = Stage::new();
    let lookup = |m: &str| (m == ae).then(|| def.clone());
    let report =
        bae_interop_ae::open_document_into(&doc, Path::new("before.aep"), &mut stage, &lookup);
    let report = report.unwrap();
    let said = report.of(bae_interop_ae::EntryKind::Property);
    let said: Vec<_> = said.map(|e| e.what.clone()).collect();
    assert!(!said.is_empty());
    let both = "Graph ▸ Input 2000000001, Input 2000000002";
    assert!(said.iter().all(|what| what == both), "{said:?}");
}

/// They draw what they drew before, and also where the plug-in comes only after the project was
/// opened: until then the layer is as without the effect.
#[test]
fn our_effects_draw_the_same_after_an_ae_project() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let draw = |app: &App, comp: &PrimPath| {
        use bae_render::CompEvaluator as _;
        let mut renderer = bae_render::Renderer::new(gpu.clone());
        renderer.sync_effects(&app.all.effects);
        let mut eval = bae_render::AnimEvaluator::new(None);
        let scene = eval.evaluate(&app.stage, comp, Time::ZERO).unwrap();
        let mut frames = bae_render::eval::EvaluatorFrames {
            stage: &app.stage,
            evaluator: &mut eval,
        };
        let request = bae_render::RenderRequest::full();
        let frame = renderer
            .render_frame_with(&scene, &request, Some(&mut frames))
            .unwrap();
        let alpha = bae_render::OutputAlpha::Straight;
        renderer.read_rgba8(&frame, alpha).unwrap().data
    };
    let apart = |a: &[u8], b: &[u8]| {
        assert_eq!(a.len(), b.len());
        a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
    };
    let mut app = App::new();
    let mut without = App::new();
    let mut unseen = Vec::new();
    for def in register(&mut app.all) {
        let name = &def.match_name;
        app.stage = Stage::new();
        let (comp, effect) = app.scene(&def);
        let drawn = draw(&app, &comp);
        app.run(
            "attr.set",
            json!({"path": effect, "attr": "enabled", "value": {"type": "bool", "value": false}}),
        );
        let plain = draw(&app, &comp);
        if apart(&drawn, &plain) <= 8 {
            unseen.push(name.clone());
        }
        app.run(
            "attr.set",
            json!({"path": effect, "attr": "enabled", "value": {"type": "bool", "value": true}}),
        );
        let bytes = app.aep();
        let (comp, ..) = app.open(&bytes);
        let far = apart(&draw(&app, &comp), &drawn);
        assert!(far <= 2, "{name}: {far} of 255");

        without.all = App::new().all;
        let (comp, _, unknown) = without.open(&bytes);
        assert_eq!(unknown, [ae_name(name)]);
        assert!(apart(&draw(&without, &comp), &plain) <= 1, "{name}");
        register(&mut without.all);
        let far = apart(&draw(&without, &comp), &drawn);
        assert!(far <= 2, "{name}, installed later: {far} of 255");
    }
    // (One that moves with the time may show nothing at its start.)
    assert!(unseen.iter().all(|name| name.len() <= 31), "{unseen:?}");
    assert!(unseen.len() <= 2, "{unseen:?}");
}
