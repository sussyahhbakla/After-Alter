//! An agent that changes a part of what a person made (writes an expression, adds a keyframe)
//! leaves the rest as it is. What an agent writes is in its proposal, above the person's: a part
//! said there alone hid the whole of what is below, and a layer that got a `wiggle()` stood at 0, 0.
//!
//! Every command is run twice on the same project, by the person and by an agent: both see the same.

use bae_anim::Evaluator;
use bae_model::{AuthorId, CommandRegistry, PrimPath, Stage, SublayerId, Time, Value};
use bae_motion::query;
use serde_json::{Value as Json, json};

const S: i64 = Time::FLICKS_PER_SECOND;
const POS: &str = "transform:position";
const ROT: &str = "transform:rotation";
const OPACITY: &str = "transform:opacity";
const SCALE: &str = "transform:scale";

fn proposal() -> SublayerId {
    SublayerId::new("agent/claude").unwrap()
}

fn p(v: &Json) -> PrimPath {
    PrimPath::new(v.as_str().unwrap()).unwrap()
}

struct Fx {
    stage: Stage,
    reg: CommandRegistry,
    layer: PrimPath,
    fill: PrimPath,
    blur: PrimPath,
    mask: PrimPath,
}

impl Fx {
    /// What a person made: a still position, a keyed opacity, a rotation with an expression over
    /// keyframes, a scale with an expression over nothing, an effect, a mask and a shape's fill.
    fn new() -> Fx {
        let mut reg = CommandRegistry::with_builtins();
        bae_motion::register_commands(&mut reg);
        bae_motion::effect::register_effect_commands(&mut reg, Default::default());
        let none = PrimPath::root();
        let mut fx = Fx {
            stage: Stage::new(),
            reg,
            layer: none.clone(),
            fill: none.clone(),
            blur: none.clone(),
            mask: none,
        };
        let size = json!({"width": 640, "height": 360, "fps": 25});
        let comp = p(&fx.user("comp.create", size)["path"]);
        let solid = json!({"comp": comp, "kind": "solid"});
        fx.layer = p(&fx.user("layer.create", solid)["path"]);
        let layer = fx.layer.clone();
        fx.user(
            "attr.set",
            set(&layer, POS, "vec3", json!([40.0, 50.0, 0.0])),
        );
        for (attr, a, b) in [(OPACITY, 20.0, 80.0), (ROT, 0.0, 90.0)] {
            for (t, v) in [(0, a), (2 * S, b)] {
                fx.user("key.set", key(&layer, attr, t, v));
            }
        }
        for (attr, source) in [(ROT, "value + 1"), (SCALE, "[50, 60]")] {
            fx.user("attr.set_expression", expression(&layer, attr, source));
        }
        let rect = json!({"layer": layer, "kind": "rect", "position": [100.0, 100.0], "size": [80.0, 60.0]});
        fx.mask = p(&fx.user("mask.create", rect)["mask"]);
        let folder = layer.child("effects").unwrap();
        fx.blur = folder.child("Blur").unwrap();
        fx.fill = layer.child("contents").unwrap().child("fill").unwrap();
        let contents = layer.child("contents").unwrap();
        let (blur, fill) = (fx.blur.clone(), fx.fill.clone());
        for (path, ty) in [
            (&folder, "Folder"),
            (&blur, "Effect"),
            (&contents, "Folder"),
            (&fill, "Fill"),
        ] {
            fx.user("prim.create", json!({"path": path, "prim_type": ty}));
        }
        fx.user("attr.set", set(&blur, "param:0001", "float", json!(10.0)));
        fx.user("attr.set", set(&blur, "param:0002", "int", json!(3)));
        fx.user(
            "attr.set",
            set(&fill, "color", "color", json!([0.9, 0.4, 0.2, 1.0])),
        );
        fx.stage.create_sublayer(proposal(), 0).unwrap();
        fx
    }

    fn run(&mut self, who: &str, id: &str, params: Json) -> Json {
        let target = match who {
            "user:test" => SublayerId::root(),
            _ => proposal(),
        };
        self.stage.set_edit_target(&target).unwrap();
        let author = AuthorId::new(who).unwrap();
        let done = self.reg.execute(&mut self.stage, &author, id, params);
        self.stage.set_edit_target(&SublayerId::root()).unwrap();
        done.unwrap_or_else(|e| panic!("{who} {id}: {e}")).output
    }

    fn user(&mut self, id: &str, params: Json) -> Json {
        self.run("user:test", id, params)
    }

    fn agent(&mut self, id: &str, params: Json) -> Json {
        self.run("agent:claude", id, params)
    }

    fn undo(&mut self, who: &str) {
        self.stage.undo(&AuthorId::new(who).unwrap()).unwrap();
    }

    /// Everything anybody sees of the layer and what is in it.
    fn seen(&self) -> String {
        let mut out = String::new();
        for path in self.stage.traverse() {
            let view = self.stage.prim(&path).unwrap();
            let mut names = view.attr_names();
            names.sort_unstable();
            for name in names {
                let spec = serde_json::to_string(view.attr(name).unwrap()).unwrap();
                out += &format!("{path} {name} {spec}\n");
            }
        }
        out
    }

    fn at(&self, attr: &str, seconds: f64) -> Value {
        let time = Time::from_seconds(seconds);
        let mut eval = Evaluator::new();
        let layer = &self.layer;
        eval.evaluate_attribute(&self.stage, layer, attr, time)
            .unwrap()
    }
}

fn set(path: &PrimPath, attr: &str, kind: &str, value: Json) -> Json {
    json!({"path": path, "attr": attr, "value": {"type": kind, "value": value}})
}

fn key(path: &PrimPath, attr: &str, time: i64, v: f64) -> Json {
    let value = json!({"type": "float", "value": v});
    json!({"path": path, "attr": attr, "time": time, "keyframe": {"value": value}})
}

fn expression(path: &PrimPath, attr: &str, source: &str) -> Json {
    json!({"path": path, "attr": attr, "source": source})
}

#[test]
fn an_agents_expression_has_the_value_below_it() {
    let mut fx = Fx::new();
    let layer = fx.layer.clone();
    fx.agent("attr.set_expression", expression(&layer, POS, "value"));
    assert_eq!(fx.at(POS, 1.0), Value::Vec3([40.0, 50.0, 0.0]));
    // Over keyframes.
    fx.agent(
        "attr.set_expression",
        expression(&layer, OPACITY, "value / 2"),
    );
    assert_eq!(fx.at(OPACITY, 1.0), Value::Float(25.0));
    // Of an effect.
    let blur = fx.blur.clone();
    fx.agent(
        "attr.set_expression",
        expression(&blur, "param:0001", "value * 2"),
    );
    let spec = query::attr_spec(&fx.stage, &blur, "param:0001").unwrap();
    assert_eq!(spec.value, Some(Value::Float(10.0)));
}

#[test]
fn an_agent_and_a_person_see_the_same_after_the_same_command() {
    let made = Fx::new();
    let (layer, mask, blur, fill) = (&made.layer, &made.mask, &made.blur, &made.fill);
    let one = |attr: &str, time: i64| json!([{"path": layer, "attr": attr, "time": time}]);
    let shape = query::static_value(&made.stage.prim(mask).unwrap(), "path").unwrap();
    let Value::Bezier(mut moved) = shape else {
        panic!("{shape:?}");
    };
    std::sync::Arc::make_mut(&mut moved).vertices[0][0] += 7.0;
    let moved = Value::Bezier(moved);
    let at = |attr: &str, time: i64, kind: &str, v: Json| json!({"path": layer, "attr": attr, "time": time, "value": {"type": kind, "value": v}});
    let commands: Vec<(&str, &str, Json)> = vec![
        (
            "an expression over a value",
            "attr.set_expression",
            expression(layer, POS, "wiggle(2, 9)"),
        ),
        (
            "over keyframes",
            "attr.set_expression",
            expression(layer, OPACITY, "value"),
        ),
        (
            "another expression",
            "attr.set_expression",
            expression(layer, ROT, "time"),
        ),
        (
            "several expressions at once",
            "attr.set_expressions",
            json!({"items": [
                expression(layer, POS, "value"),
                expression(layer, OPACITY, "value / 2"),
                expression(blur, "param:0001", "value * 3"),
            ]}),
        ),
        (
            "an expression turned off",
            "attr.set_expression",
            json!({"path": layer, "attr": ROT, "source": "value + 1", "enabled": false}),
        ),
        (
            "taken away over keyframes",
            "attr.set_expression",
            json!({"path": layer, "attr": ROT}),
        ),
        (
            "taken away over nothing",
            "attr.set_expression",
            json!({"path": layer, "attr": SCALE}),
        ),
        ("a keyframe more", "key.set", key(layer, OPACITY, S, 33.0)),
        (
            "a keyframe changed",
            "key.set",
            key(layer, OPACITY, 2 * S, 33.0),
        ),
        (
            "a keyframe less",
            "key.remove",
            json!({"path": layer, "attr": OPACITY, "time": 0}),
        ),
        (
            "a keyframe deleted",
            "key.delete",
            json!({"keys": one(ROT, 0)}),
        ),
        (
            "an ease",
            "key.ease",
            json!({"keys": one(OPACITY, 0), "mode": "easy_ease"}),
        ),
        (
            "an interpolation",
            "key.set_interpolation",
            json!({"keys": one(OPACITY, 0), "interp_out": "hold"}),
        ),
        (
            "a keyframe moved",
            "key.move",
            json!({"keys": one(OPACITY, 0), "delta": S / 5}),
        ),
        (
            "a keyframe edited",
            "key.edit",
            json!({"edits": [{"key": one(OPACITY, 0)[0], "value": {"type": "float", "value": 9.0}}]}),
        ),
        (
            "the value under an expression",
            "attr.set",
            set(layer, ROT, "float", json!(5.0)),
        ),
        (
            "a value",
            "attr.set",
            set(layer, POS, "vec3", json!([99.0, 50.0, 0.0])),
        ),
        (
            "a value at a time",
            "attr.set_at",
            at(OPACITY, S, "float", json!(12.0)),
        ),
        (
            "one number of a point",
            "attr.set_at",
            at(POS, 0, "vec3", json!([99.0, 50.0, 0.0])),
        ),
        (
            "animated",
            "attr.set_animated",
            json!({"path": layer, "attr": POS, "animated": true, "time": 0}),
        ),
        (
            "not animated any more",
            "attr.set_animated",
            json!({"path": layer, "attr": OPACITY, "animated": false, "time": S}),
        ),
        (
            "an effect's parameter",
            "attr.set",
            set(blur, "param:0001", "float", json!(4.0)),
        ),
        (
            "its expression",
            "attr.set_expression",
            expression(blur, "param:0002", "value + 1"),
        ),
        (
            "a point of a mask",
            "attr.set",
            json!({"path": mask, "attr": "path", "value": moved}),
        ),
        (
            "a mask's expression",
            "attr.set_expression",
            expression(mask, "path", "value"),
        ),
        (
            "a shape's color",
            "attr.set_expression",
            expression(fill, "color", "value * 0.5"),
        ),
    ];
    let mut wrong = Vec::new();
    for (what, id, params) in commands {
        let (mut by_user, mut by_agent) = (Fx::new(), Fx::new());
        let before = by_agent.seen();
        assert_eq!(before, by_user.seen(), "the same to begin with");
        by_user.user(id, params.clone());
        by_agent.agent(id, params);
        let (user, agent) = (by_user.seen(), by_agent.seen());
        if user != agent {
            let differ = user.lines().zip(agent.lines()).find(|(a, b)| a != b);
            wrong.push(format!("{what}: {differ:?}"));
        }
        // The agent's step alone taken back: what the person had.
        by_agent.undo("agent:claude");
        if by_agent.seen() != before {
            wrong.push(format!("{what}: undone, it is not as it was"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A person goes on with what an agent changed a part of: what they do shows, and their undo
/// brings the agent's back.
#[test]
fn a_person_goes_on_after_an_agent() {
    let mut fx = Fx::new();
    let layer = fx.layer.clone();
    fx.agent(
        "attr.set_expression",
        expression(&layer, POS, "value + [1, 2]"),
    );
    fx.agent("key.set", key(&layer, OPACITY, S, 33.0));
    let after_agent = fx.seen();
    // Drags the layer.
    let value = json!({"type": "vec3", "value": [200.0, 100.0, 0.0]});
    fx.user(
        "attr.set_at",
        json!({"path": layer, "attr": POS, "time": 0, "value": value}),
    );
    assert_eq!(fx.at(POS, 0.0), Value::Vec3([201.0, 102.0, 0.0]));
    // Takes the expression away.
    fx.user("attr.set_expression", json!({"path": layer, "attr": POS}));
    assert_eq!(fx.at(POS, 0.0), Value::Vec3([200.0, 100.0, 0.0]));
    // Moves the agent's keyframe.
    let keys = json!([{"path": layer, "attr": OPACITY, "time": S}]);
    fx.user("key.move", json!({"keys": keys, "delta": S / 5}));
    let times = |fx: &Fx| -> Vec<i64> {
        let spec = query::attr_spec(&fx.stage, &layer, OPACITY).unwrap();
        spec.keyframes.keys().map(|t| t.0).collect()
    };
    assert_eq!(times(&fx), [0, S + S / 5, 2 * S]);
    for _ in 0..3 {
        fx.undo("user:test");
    }
    assert_eq!(fx.seen(), after_agent);
}

/// On two machines: what the agent of one writes over a property, the other person sees and
/// edits on, and both see the same after it.
#[test]
fn another_person_goes_on_after_an_agent() {
    let mut a = Fx::new();
    let layer = a.layer.clone();
    let mut b = Fx::new();
    b.stage = Stage::new();
    let layers = [SublayerId::root(), proposal()];
    b.stage.create_sublayer(proposal(), 0).unwrap();
    let send = |from: &Fx, to: &mut Fx| {
        for id in &layers {
            let has = to.stage.sublayer(id).unwrap().version();
            let news = from.stage.sublayer(id).unwrap().export_updates(&has);
            to.stage.import_updates(id, &news.unwrap()).unwrap();
        }
    };
    send(&a, &mut b);
    assert_eq!(a.seen(), b.seen());
    a.agent(
        "attr.set_expression",
        expression(&layer, POS, "value + [1, 2]"),
    );
    a.agent("key.set", key(&layer, OPACITY, S, 33.0));
    send(&a, &mut b);
    assert_eq!(b.at(POS, 0.0), Value::Vec3([41.0, 52.0, 0.0]));
    // The other one drags the layer and adds a keyframe; the first one a keyframe elsewhere.
    let value = json!({"type": "vec3", "value": [200.0, 100.0, 0.0]});
    b.user(
        "attr.set_at",
        json!({"path": layer, "attr": POS, "time": 0, "value": value}),
    );
    b.user("key.set", key(&layer, OPACITY, S / 2, 44.0));
    send(&b, &mut a);
    a.user("key.set", key(&layer, OPACITY, 3 * S, 55.0));
    send(&a, &mut b);
    assert_eq!(a.seen(), b.seen());
    for who in [&a, &b] {
        assert_eq!(who.at(POS, 0.0), Value::Vec3([201.0, 102.0, 0.0]));
        let spec = query::attr_spec(&who.stage, &layer, OPACITY).unwrap();
        let times: Vec<i64> = spec.keyframes.keys().map(|t| t.0).collect();
        assert_eq!(times, [0, S / 2, S, 2 * S, 3 * S]);
    }
}
