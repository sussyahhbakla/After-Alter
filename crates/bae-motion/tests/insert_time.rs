//! `comp.insert_time`, what AE's Ripple Insert Edit does to the layers that are there (AE 26.2.1).

use bae_model::{AuthorId, CommandRegistry, PrimPath, Stage, Time};
use bae_motion::query;
use serde_json::{Value as Json, json};

struct Fx {
    stage: Stage,
    reg: CommandRegistry,
    author: AuthorId,
}

impl Fx {
    fn run(&mut self, id: &str, params: Json) -> Json {
        let out = self
            .reg
            .execute(&mut self.stage, &self.author, id, params)
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        out.output
    }

    /// Each layer from the top: its name, in and out point, start time, markers.
    fn layers(&self, comp: &PrimPath) -> Vec<(String, [f64; 3], Vec<f64>)> {
        let seconds = |t: Time| (t.as_seconds() * 1000.0).round() / 1000.0;
        let layers = query::comp_layers(&self.stage, comp);
        let layer = |l: &PrimPath| {
            let t = query::layer_timing(&self.stage, l);
            let markers = bae_motion::markers::markers_of(&self.stage, l);
            let markers = markers.iter();
            let markers = markers.map(|(m, t)| query::to_comp_time(&self.stage, m, *t));
            (
                query::display_name_of(&self.stage, l),
                [t.in_point, t.out_point, t.start_time].map(seconds),
                markers.map(seconds).collect(),
            )
        };
        layers.iter().map(layer).collect()
    }
}

fn secs(s: f64) -> Time {
    Time::from_seconds(s)
}

/// Three seconds at 2 s: what is across it is split there, what begins there or later moves on,
/// what ended before stays, and so does a locked layer; one step.
#[test]
fn what_is_there_makes_room() {
    let mut reg = CommandRegistry::with_builtins();
    bae_motion::register_commands(&mut reg);
    let mut fx = Fx {
        stage: Stage::new(),
        reg,
        author: AuthorId::new("user:test").unwrap(),
    };
    let film = json!({"width": 64, "height": 36, "fps": 25, "duration": secs(10.0)});
    let comp = fx.run("comp.create", film)["path"].clone();
    let comp: PrimPath = serde_json::from_value(comp).unwrap();
    for (name, from, to) in [
        ("Before", 0.0, 1.6),
        ("Locked", 0.0, 10.0),
        ("From", 2.0, 6.0),
        ("After", 5.0, 8.0),
        ("Across", 0.0, 10.0),
    ] {
        let layer = json!({"comp": comp, "kind": "null", "name": name});
        let layer = fx.run("layer.create", layer)["path"].clone();
        let trim = json!({"layers": [layer], "in_point": secs(from), "out_point": secs(to)});
        fx.run("layer.trim", trim);
        if name == "Locked" {
            let locked = json!({"type": "bool", "value": true});
            fx.run(
                "attr.set",
                json!({"path": layer, "attr": "locked", "value": locked}),
            );
        }
        if name == "Across" {
            for at in [1.0, 7.0] {
                fx.run("marker.add", json!({"owner": layer, "time": secs(at)}));
            }
        }
    }
    let had = fx.layers(&comp);
    let out = fx.run(
        "comp.insert_time",
        json!({"comp": comp, "time": secs(2.0), "duration": secs(3.0)}),
    );
    assert_eq!(out["paths"].as_array().map(Vec::len), Some(1));
    let layers = fx.layers(&comp);
    let times: Vec<_> = layers.iter().map(|(_, times, _)| *times).collect();
    let expected = [
        [5.0, 13.0, 3.0],
        [0.0, 2.0, 0.0],
        [8.0, 11.0, 3.0],
        [5.0, 9.0, 3.0],
        [0.0, 10.0, 0.0],
        [0.0, 1.6, 0.0],
    ];
    assert_eq!(times, expected, "{layers:?}");
    // Each piece has the markers in it, moved with it.
    assert_eq!(layers[0].2, [10.0]);
    assert_eq!(layers[1].2, [1.0]);
    let duration = query::comp_info(&fx.stage, &comp).unwrap().duration;
    assert_eq!(duration, secs(10.0));
    fx.stage.undo(&fx.author).unwrap();
    assert_eq!(fx.layers(&comp), had, "one step");
    let nothing = json!({"comp": comp, "time": secs(2.0), "duration": 0});
    let refused = fx
        .reg
        .execute(&mut fx.stage, &fx.author, "comp.insert_time", nothing);
    assert!(refused.is_err());
}
