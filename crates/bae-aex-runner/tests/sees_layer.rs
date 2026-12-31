//! A plug-in sees its layer in what it does with the user, not only when it renders: when its own
//! control is clicked, which is how Mocha's window opens, and when a parameter changes. With one
//! of BAE's own (`examples/looks.rs`), through its process.

mod install;

use std::sync::Arc;

use bae_aex::effect::dialog;
use bae_aex::effect::drawn::{Interface, Modifiers, UiEvent};
use bae_aex_host::ipc::DialogAction;
use bae_aex_host::ui::UiEventKind;
use bae_model::{AuthorId, CommandRegistry, PrimPath, Stage, Time, Value};
use serde_json::json;

const FX: &str = "/comp/layers/solid/effects/fx";

#[test]
fn a_plug_in_sees_its_layer() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    install::install(folder.path(), "looks", false);
    let registries = bae_plugin::AppEffectRegistries {
        definitions: Arc::new(bae_app::Registry::default()),
        effects: Arc::new(bae_app::Registry::default()),
    };
    let done = bae_aex::catalog::register_installed(
        &registries,
        &bae_plugin::Notices::default(),
        install::RUNNER.as_ref(),
        &bae_aex::catalog::CacheFile::new(folder.path().join("cache.json")),
        &[folder.path().to_owned()],
        bae_app::PendingRegistrations::start().1,
        false,
    );
    assert_eq!(done.effects, 1, "{:?}", done.problems);
    let id = bae_render::effect::registry_id("BAE Looks");
    let params = registries.definitions.get(&id).unwrap().params.clone();
    let (seen, asks) = (params[0].id, params[1].id);

    let (mut stage, commands) = (Stage::new(), CommandRegistry::with_builtins());
    let user = AuthorId::new("user:test").unwrap();
    let mut run = |id: &str, params: serde_json::Value| {
        commands.execute(&mut stage, &user, id, params).unwrap();
    };
    for (path, kind) in [
        ("/comp", "Comp"),
        ("/comp/layers", "Folder"),
        ("/comp/layers/solid", "Layer"),
        ("/comp/layers/solid/effects", "Folder"),
        (FX, "Effect"),
        ("/red", "Asset"),
    ] {
        run("prim.create", json!({"path": path, "prim_type": kind}));
    }
    let (solid, second) = ("/comp/layers/solid", Time::from_seconds(1.0));
    for (path, attr, value) in [
        ("/comp", "duration", Value::Time(second)),
        ("/comp", "width", Value::Int(64)),
        ("/comp", "height", Value::Int(32)),
        ("/red", "kind", Value::Enum("solid".into())),
        ("/red", "width", Value::Int(64)),
        ("/red", "height", Value::Int(32)),
        ("/red", "solid_color", Value::Color([0.8, 0.1, 0.1, 1.0])),
        (solid, "kind", Value::Enum("solid".into())),
        (
            solid,
            "source",
            Value::PrimRef(PrimPath::new("/red").unwrap()),
        ),
        (solid, "out_point", Value::Time(second)),
        (FX, "match_name", Value::String("BAE Looks".into())),
    ] {
        let params = json!({"path": path, "attr": attr, "value": value});
        run("attr.set", params);
    }

    let mut renderer = bae_render::Renderer::new(gpu.clone());
    let sees = |action, renderer: Option<&mut bae_render::Renderer>| {
        let request = dialog::Request {
            effect: PrimPath::new(FX).unwrap(),
            time: Time::ZERO,
            action,
            step: None,
        };
        let stage = stage.reading_copy();
        let changes = dialog::run(&stage, request, 0, |_| {}, || renderer, None);
        let edits = changes.unwrap().prepare(&stage).unwrap().edits;
        let attr = bae_model::effect::param_attr(seen);
        let set = edits.iter().find(|e| e["attr"] == attr.as_str());
        let set = set.unwrap_or_else(|| panic!("{edits:?}"));
        set["value"].to_string()
    };
    let click = DialogAction::Event(UiEvent {
        param: seen,
        panel: 1,
        over: None,
        kind: UiEventKind::Click,
        frame: [0, 0, 160, 40],
        scale: 1.0,
        interface: Interface::DARK,
        point: [80, 20],
        clicks: 1,
        modifiers: Modifiers::default(),
    });
    let clicked = sees(click, Some(&mut renderer));
    assert!(clicked.contains("80"), "{clicked}");
    let changed = sees(DialogAction::Changed(asks), Some(&mut renderer));
    assert!(changed.contains("81"), "{changed}");
    // Nothing to draw it with: the plug-in is told so, and goes on.
    assert!(sees(click, None).contains("-1"));
}
