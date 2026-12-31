//! A plug-in of BAE's own (`examples/asks_first.rs`) in the mix of a comp: what one hears in the
//! preview and in files, through the plug-in's process.

mod install;

use std::sync::Arc;

use bae_media::mix::AudioMix;
use bae_model::{AuthorId, CommandRegistry, PrimPath, Stage, Time, Value};
use bae_plugin::Notices;
use serde_json::json;

const RATE: u32 = 48_000;

struct Scene {
    stage: Stage,
    commands: CommandRegistry,
}

impl Scene {
    fn run(&mut self, id: &str, params: serde_json::Value) {
        let user = AuthorId::new("user:test").unwrap();
        self.commands
            .execute(&mut self.stage, &user, id, params)
            .unwrap();
    }

    fn set(&mut self, path: &str, attr: &str, value: Value) {
        self.run(
            "attr.set",
            json!({"path": path, "attr": attr, "value": value}),
        );
    }
}

#[test]
fn a_plug_in_is_heard_in_the_mix() {
    let folder = tempfile::tempdir().unwrap();
    install::install(folder.path(), "asks_first", false);
    let registries = bae_plugin::AppEffectRegistries {
        definitions: Arc::new(bae_app::Registry::default()),
        effects: Arc::new(bae_app::Registry::default()),
    };
    let done = bae_aex::catalog::register_installed(
        &registries,
        &Notices::default(),
        install::RUNNER.as_ref(),
        &bae_aex::catalog::CacheFile::new(folder.path().join("cache.json")),
        &[folder.path().to_owned()],
        bae_app::PendingRegistrations::start().1,
        false,
    );
    assert_eq!(done.effects, 1, "{:?}", done.problems);
    bae_aex::effect::hear();
    let id = bae_render::effect::registry_id("BAE Asks First");
    let bar = registries.definitions.get(&id).unwrap().params[0].id;

    let mut s = Scene {
        stage: Stage::new(),
        commands: CommandRegistry::with_builtins(),
    };
    for (path, kind) in [
        ("/comp", "Comp"),
        ("/comp/layers", "Folder"),
        ("/comp/layers/solid", "Layer"),
        ("/comp/layers/solid/effects", "Folder"),
        ("/comp/layers/solid/effects/fx", "Effect"),
    ] {
        s.run("prim.create", json!({"path": path, "prim_type": kind}));
    }
    let seconds = |v| Value::Time(Time::from_seconds(v));
    s.set("/comp", "duration", seconds(3.0));
    for (attr, value) in [("width", 64), ("height", 32)] {
        s.set("/comp", attr, Value::Int(value));
    }
    s.set("/comp/layers/solid", "kind", Value::Enum("solid".into()));
    s.set("/comp/layers/solid", "out_point", seconds(3.0));
    let fx = "/comp/layers/solid/effects/fx";
    s.set(fx, "match_name", Value::String("BAE Asks First".into()));

    // Nothing to halve on a solid: only what it makes itself, once a second, by its bar.
    let comp = PrimPath::new("/comp").unwrap();
    assert!(bae_motion::query::has_sound(
        &s.stage,
        &PrimPath::new("/comp/layers/solid").unwrap()
    ));
    let heard = |s: &Scene| {
        let mut mix = AudioMix::from_stage(&s.stage, &comp);
        let mut out = vec![[0.0f32; 2]; 100_000];
        for (i, part) in out.chunks_mut(1000).enumerate() {
            mix.render(i as i64 * 1000, RATE, part).unwrap();
        }
        let loud = out.iter().enumerate().filter(|(_, s)| s[0] != 0.0);
        loud.map(|(i, s)| (i, (s[0] * 100.0).round()))
            .collect::<Vec<_>>()
    };
    assert_eq!(heard(&s), [(0, 10.0), (48_000, 10.0), (96_000, 10.0)]);
    // An edit of the plug-in's is one that is heard.
    let before = s.stage.revision();
    let _ = s.stage.changes_since(before);
    s.set(fx, &bae_model::effect::param_attr(bar), Value::Float(40.0));
    assert!(bae_media::mix::may_differ(&s.stage, before));
    assert_eq!(heard(&s)[0], (0, 40.0));
}
