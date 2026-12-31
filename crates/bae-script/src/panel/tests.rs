use super::*;
use crate::{
    ProjectAccess::{None as NoAccess, Read, Write},
    RunScript,
};
use bae_model::{AuthorId, CommandRegistry, Stage};
use serde_json::json;

struct Document {
    registry: CommandRegistry,
    stage: Stage,
}

impl Document {
    fn new() -> Self {
        let mut registry = crate::standard_commands(Arc::default());
        registry
            .register(RunScript::standalone(Arc::default()))
            .unwrap();
        Self {
            registry,
            stage: Stage::new(),
        }
    }

    fn call(&mut self, access: ProjectAccess, request: Json) -> Result<Json, String> {
        dispatch(
            self,
            access,
            false,
            "Stagger",
            request,
            || json!({"layers": []}),
        )
    }
}

impl Host for Document {
    fn command(&self, id: &str) -> Option<Arc<dyn DynCommand>> {
        self.registry.get(id).cloned()
    }
    fn stage(&self) -> &Stage {
        &self.stage
    }
    fn prim(&self, params: Json) -> Result<Json, String> {
        Ok(params)
    }
    fn apply(&mut self, label: &str, batch: Batch) -> Result<Json, String> {
        let author = AuthorId::new("user:test").unwrap();
        self.stage
            .transact(&author, label, |tx| batch.run(tx))
            .map(|(value, _)| value)
            .map_err(|e| e.to_string())
    }
}

#[test]
fn prim_get_shares_filenames_without_local_directories() {
    let file = |name: &str| json!(bae_model::AttrSpec::with_value(name));
    let text = bae_model::TextDocument::new("one/two", r"C:\private\fonts\a.otf", 24.0);
    let prim = json!({
        "path":"/assets/clip",
        "attributes":{
            "file:original":file("/private/shots/take.mov"),
            "file:relative":file("../private/shots/take.mov"),
            "file:other":file("local:private/name.wav"),
            "file:size":{"value":{"type":"int","value":42}},
            "proxy":file(r"\\private\share\proxy.mp4"),
            "text:source":{"keyframes":{"0":{"value":bae_model::Value::TextDocument(Box::new(text))}}},
            "param:1":file("C:/private/film.cube"),
            "param:2":{"value":{"type":"prim_ref","value":"/comps/one/layers/one"}}
        },
        "defaults":{"font_file":{"default":{"type":"string","value":"private/fonts/b.ttf"}}}
    });
    let result = Document::new()
        .call(
            Read,
            json!({
                "op":"query","name":"prim.get","params":prim
            }),
        )
        .unwrap();
    assert!(!result.to_string().contains("private"));
    let attrs = &result["attributes"];
    for (attr, name) in [
        ("file:original", "take.mov"),
        ("file:relative", "take.mov"),
        ("file:other", "name.wav"),
        ("proxy", "proxy.mp4"),
        ("param:1", "film.cube"),
    ] {
        assert_eq!(attrs[attr], file(name));
    }
    let doc = &attrs["text:source"]["keyframes"]["0"]["value"]["value"];
    assert_eq!(doc["font"], "a.otf");
    assert_eq!(doc["text"], "one/two");
    assert_eq!(result["defaults"]["font_file"]["default"]["value"], "b.ttf");
    assert_eq!(result["path"], prim["path"]);
    assert_eq!(attrs["file:size"], prim["attributes"]["file:size"]);
    assert_eq!(attrs["param:2"], prim["attributes"]["param:2"]);
}

fn rejected(id: &str, params: Json) {
    let doc = Document::new();
    let command = doc.command(id).unwrap();
    // Check admission only. A regression must never actually touch a file or run a script.
    assert!(check(id, &*command, &params).is_err(), "{id}: {params}");
}

#[test]
fn no_script_even_with_write() {
    rejected("script.run", json!({"source": "1"}));
}

#[test]
fn no_file_commands_even_with_write() {
    for name in [
        "asset.set_file",
        "item.import",
        "item.set_proxy",
        "item.replace_file",
        "item.reload_files",
        "effect.apply_preset",
        "item.import_replace_usage",
        "ae.import",
    ] {
        rejected(name, json!({"file": "not-a-file"}));
    }
}

#[test]
fn no_file_references_even_in_a_list() {
    let file =
        json!({"path":"/assets/a","attr":"file:original","value":{"type":"string","value":"a"}});
    rejected("attr.set", file.clone());
    rejected("attr.set_many", json!({"edits":[file]}));
    rejected(
        "attr.set_many",
        json!({"edits":[["/assets/a","file:original",0,{}]]}),
    );
    rejected(
        "layer.set_attr",
        json!({"attr":"file:proxy","value":{"type":"int","value":2}}),
    );
}

#[test]
fn paths_in_effects_fonts_and_proxies() {
    for path in [
        r"\\example.invalid\a",
        "smb://example.invalid/a",
        "a.cube",
        "/a.ttf",
        "C:/a.otf",
    ] {
        for attr in ["param:1", "font", "proxy", "transform:opacity"] {
            let edit = json!({"attr":attr,"value":{"type":"string","value":path}});
            rejected("attr.set_at", edit.clone());
            rejected("attr.set_many", json!({"edits":[edit]}));
            rejected("key.set", json!({"attr": attr, "keyframe":edit}));
        }
        rejected("text.set_style", json!({"font":path}));
        rejected("item.set_proxy", json!({"file":path}));
    }
}

#[test]
fn read_only_queries_are_not_commands() {
    let mut doc = Document::new();
    let query = json!({"op":"query","name":"selection.get"});
    assert!(doc.call(NoAccess, query.clone()).is_err());
    assert_eq!(doc.call(Read, query).unwrap()["layers"], json!([]));
    let frame = json!({"op":"query","name":"render.frame"});
    assert!(
        doc.call(Write, frame.clone())
            .unwrap_err()
            .contains("permission")
    );
    assert!(dispatch(&mut doc, Write, true, "Stagger", frame, || Json::Null).is_err());
    assert!(
        doc.call(Write, json!({"op":"query","name":"script.run"}))
            .is_err()
    );
    let run = json!({"op":"run","steps":[{"id":"comp.create","params":{}}]});
    assert!(doc.call(Read, run).is_err());
    rejected("comp.create", json!({"by_itself":true}));
}

#[test]
fn a_batch_is_one_named_undo_and_nothing_on_failure() {
    let mut doc = Document::new();
    let first = json!({"id":"comp.create","params":{"name":"A"}});
    for second in [
        json!({"id":"item.import","params":{}}),
        json!({"id":"comp.create","params":{"width":0}}),
    ] {
        assert!(
            doc.call(Write, json!({"op":"run","steps":[first, second]}))
                .is_err()
        );
        assert!(bae_motion::query::comps(&doc.stage).is_empty());
    }
    let second = json!({"id":"comp.create","params":{"name":"B"}});
    let results = doc
        .call(Write, json!({"op":"run","steps":[first, second]}))
        .unwrap();
    assert_eq!(results.as_array().unwrap().len(), 2);
    let list = doc
        .call(Read, json!({"op":"query","name":"comp.list"}))
        .unwrap();
    assert_eq!(list.as_array().unwrap().len(), 2);
    let author = AuthorId::new("user:test").unwrap();
    assert_eq!(doc.stage.undo_label(&author), Some("Stagger"));
    doc.stage.undo(&author).unwrap();
    assert!(bae_motion::query::comps(&doc.stage).is_empty());
}
