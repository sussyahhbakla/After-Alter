//! A comp gets longer or shorter: what AE 26.2.1 says of every kind of layer in it, of the layers
//! that show it in another comp, and of the work areas.

use bae_model::{AuthorId, CommandRegistry, PrimPath, Stage, Time, Value};
use bae_motion::query;
use serde_json::{Value as Json, json};

const SEC: i64 = Time::FLICKS_PER_SECOND;

struct Fx {
    stage: Stage,
    reg: CommandRegistry,
    author: AuthorId,
    a: PrimPath,
    b: PrimPath,
    layers: Vec<(&'static str, PrimPath)>,
}

impl Fx {
    /// Comp A of 5 s with a layer of every kind, comp B of 8 s that shows it five times, as the
    /// script for AE made them. `written`: with the out points AE gives them all.
    fn new(written: bool) -> Self {
        let mut reg = CommandRegistry::with_builtins();
        bae_motion::register_commands(&mut reg);
        let mut fx = Fx {
            stage: Stage::new(),
            reg,
            author: AuthorId::new("user:test").unwrap(),
            a: PrimPath::root(),
            b: PrimPath::root(),
            layers: Vec::new(),
        };
        let comp = |fx: &mut Fx, seconds: i64| {
            let size = json!({"width": 100, "height": 100, "fps": 25, "duration": seconds * SEC});
            path(&fx.run("comp.create", size)["path"])
        };
        fx.a = comp(&mut fx, 5);
        fx.b = comp(&mut fx, 8);
        let (a, b) = (fx.a.clone(), fx.b.clone());
        for (name, kind) in [
            ("solid", "solid"),
            ("text", "text"),
            ("shape", "shape"),
            ("cam", "camera"),
            ("light", "light"),
            ("nul", "null"),
            ("trim", "solid"),
            ("late", "solid"),
            ("adj", "adjustment"),
        ] {
            fx.layer(&a, name, kind);
        }
        for name in ["nest", "nestTrim", "nestRemap", "nestLate", "nestSlow"] {
            fx.layer(&b, name, "pre_comp");
        }
        fx.layer(&b, "own", "solid");
        let whole = [
            ("own", 8),
            ("trim", 3),
            ("late", 7),
            ("nestTrim", 4),
            ("nestLate", 6),
            ("nestSlow", 10),
        ];
        for (name, path) in fx.layers.clone() {
            let end = whole.iter().find(|(n, _)| *n == name);
            // (These are not at the end of their comp, or of what they show.)
            let kept = ["trim", "late", "nestTrim", "nestRemap", "nestSlow"].contains(&name);
            if written || kept {
                let end = end.map_or(5, |(_, end)| *end);
                fx.set(&path, "out_point", Value::Time(Time(end * SEC)));
            } else {
                fx.run("attr.clear", json!({"path": path, "attr": "out_point"}));
            }
        }
        for (name, at) in [("late", 2), ("nestLate", 1)] {
            let layer = fx.path(name);
            for attr in ["start_time", "in_point"] {
                fx.set(&layer, attr, Value::Time(Time(at * SEC)));
            }
        }
        fx.set(&fx.path("nestSlow"), "stretch", Value::Float(200.0));
        fx.set(
            &fx.path("nestRemap"),
            "time_remap_enabled",
            Value::Bool(true),
        );
        fx.set(&fx.path("text"), "locked", Value::Bool(true));
        fx
    }

    fn run(&mut self, id: &str, params: Json) -> Json {
        self.reg
            .execute(&mut self.stage, &self.author, id, params)
            .unwrap_or_else(|e| panic!("{id}: {e}"))
            .output
    }

    fn layer(&mut self, comp: &PrimPath, name: &'static str, kind: &str) {
        let mut params = json!({"comp": comp, "kind": kind});
        if kind == "pre_comp" {
            params["source"] = json!(self.a);
        }
        let layer = path(&self.run("layer.create", params)["path"]);
        self.layers.push((name, layer));
    }

    fn path(&self, name: &str) -> PrimPath {
        let layer = self.layers.iter().find(|(n, _)| *n == name);
        layer.unwrap().1.clone()
    }

    fn set(&mut self, path: &PrimPath, attr: &str, value: Value) {
        self.run(
            "attr.set",
            json!({"path": path, "attr": attr, "value": value}),
        );
    }

    fn long(&mut self, comp: &PrimPath, seconds: i64) {
        let params = json!({"comp": comp, "duration": seconds * SEC});
        self.run("comp.set_settings", params);
    }

    fn work_area(&mut self, start: i64, end: i64) {
        let params = json!({"comp": self.a, "start": start * SEC, "end": end * SEC});
        self.run("comp.set_work_area", params);
    }

    /// As the script told it in AE.
    fn told(&self) -> String {
        let at = |t: Time| (t.as_seconds() * 100.0).round() / 100.0;
        let mut all: Vec<String> = (self.layers.iter())
            .map(|(name, layer)| {
                let t = query::layer_timing(&self.stage, layer);
                format!("{name} {}-{}", at(t.in_point), at(t.out_point))
            })
            .collect();
        for (name, comp) in [("A", &self.a), ("B", &self.b)] {
            let info = query::comp_info(&self.stage, comp).unwrap();
            let area = info.work_area;
            all.push(format!(
                "{name} {} wa {}+{}",
                at(info.duration),
                at(area.start),
                at(area.duration())
            ));
        }
        all.join(", ")
    }
}

fn path(v: &Json) -> PrimPath {
    PrimPath::new(v.as_str().unwrap()).unwrap()
}

/// What AE says, after what was done to the comp.
fn told_by_ae(line: usize) -> &'static str {
    let line = include_str!("ae/comp-length.txt")
        .lines()
        .nth(line)
        .unwrap();
    line.split_once(": ").unwrap().1
}

#[test]
fn every_layer_ends_where_it_did_as_in_after_effects() {
    for written in [true, false] {
        let new = || Fx::new(written);
        let same = |fx: &Fx, line: usize| {
            assert_eq!(
                fx.told(),
                told_by_ae(line),
                "line {line}, written: {written}"
            );
        };
        let mut fx = new();
        same(&fx, 0);
        let (a, b) = (fx.a.clone(), fx.b.clone());
        fx.long(&a, 10);
        same(&fx, 1);
        fx.long(&a, 5);
        same(&fx, 2);
        let mut fx = new();
        fx.long(&a, 2);
        same(&fx, 3);
        fx.long(&a, 5);
        same(&fx, 4);
        let mut fx = new();
        fx.long(&b, 3);
        same(&fx, 5);
        fx.long(&b, 12);
        same(&fx, 6);
        let mut fx = new();
        fx.work_area(1, 3);
        fx.long(&a, 2);
        same(&fx, 7);
        fx.long(&a, 6);
        same(&fx, 8);
        let mut fx = new();
        fx.work_area(1, 5);
        fx.long(&a, 9);
        same(&fx, 9);
        let mut fx = new();
        fx.work_area(0, 2);
        fx.long(&a, 9);
        same(&fx, 10);
    }
}

/// One Undo brings back all of it, also that nothing was written down before.
#[test]
fn one_undo_brings_the_length_and_all_ends_back() {
    let mut fx = Fx::new(false);
    fx.work_area(1, 3);
    let kept = |fx: &Fx| -> Vec<Option<Value>> {
        let of = |path: &PrimPath, attr: &str| fx.stage.prim(path)?.value(attr).cloned();
        let layers = fx.layers.iter().map(|(_, l)| of(l, "out_point"));
        let area = ["duration", "work_area_start", "work_area_duration"];
        layers.chain(area.iter().map(|a| of(&fx.a, a))).collect()
    };
    let before = (fx.told(), kept(&fx));
    let a = fx.a.clone();
    fx.long(&a, 2);
    assert_ne!(kept(&fx), before.1);
    fx.stage.undo(&fx.author).unwrap();
    assert_eq!((fx.told(), kept(&fx)), before);
}

/// The last frame stays in the work area when that began after the new end (AE).
#[test]
fn a_work_area_after_the_new_end_keeps_the_last_frame() {
    let mut fx = Fx::new(true);
    fx.work_area(3, 5);
    let a = fx.a.clone();
    fx.long(&a, 1);
    let area = query::comp_info(&fx.stage, &a).unwrap().work_area;
    assert_eq!(area.end, Time(SEC));
    assert_eq!(area.start, Time(SEC / 25 * 24));
}
