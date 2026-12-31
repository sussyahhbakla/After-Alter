//! A project stays readable, whatever version made it and whatever version it goes through
//! (docs/spec/project-format.md). `versions/` has a small project of every version that was
//! released since 0.2.0, made by the released program, with what that program itself said is in it
//! (`tools/versions/versions.py keep`): this one has to open each, change it, save it, and have
//! lost nothing. A project of a version that does not exist yet is made here: what this version
//! does not know of it has to stay as well.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use bae_model::loro::{LoroMap, LoroValue};
use bae_model::project::export_flattened_json;
use bae_model::{AuthorId, CommandRegistry, PrimPath, Project, SublayerId};
use serde_json::{Value as Json, json};

fn versions() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/versions")
}

/// Every value in `json` by where it is; prims go by their name, not by their place among others.
fn leaves(json: &Json) -> BTreeMap<String, Json> {
    fn walk(json: &Json, at: &str, out: &mut BTreeMap<String, Json>) {
        match json {
            Json::Object(map) if !map.is_empty() => {
                for (key, value) in map {
                    walk(value, &format!("{at}/{key}"), out);
                }
            }
            Json::Array(list) if !list.is_empty() => {
                for (i, value) in list.iter().enumerate() {
                    match value.get("name").and_then(Json::as_str) {
                        Some(name) => walk(value, &format!("{at}/{name}"), out),
                        None => walk(value, &format!("{at}/{i}"), out),
                    }
                }
            }
            leaf => {
                out.insert(at.to_owned(), leaf.clone());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(json, "", &mut out);
    out
}

/// What of `said` is not in `project` any more, or is something else.
fn missing(said: &Json, project: &Project) -> Vec<String> {
    let has = leaves(&export_flattened_json(&project.stage));
    let same = |a: &Json, b: &Json| match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => (a - b).abs() <= 1e-9 * a.abs().max(1.0),
        _ => a == b,
    };
    let said = leaves(said).into_iter();
    said.filter(|(at, value)| !has.get(at).is_some_and(|now| same(value, now)))
        .map(|(at, value)| format!("{at} was {value}, is {:?}", has.get(&at)))
        .collect()
}

fn run(project: &mut Project, command: &str, params: Json) {
    let user = AuthorId::new("user:test").unwrap();
    project.stage.set_edit_target(&SublayerId::root()).unwrap();
    CommandRegistry::with_builtins()
        .execute(&mut project.stage, &user, command, params)
        .unwrap_or_else(|e| panic!("{command}: {e}"));
}

/// What a person does with it: a new comp, and a value on something that is there.
fn edit(project: &mut Project) {
    let comp = json!({"path": "/comps/Added", "prim_type": "Comp"});
    run(project, "prim.create", comp);
    let value = json!({"type": "float", "value": 15.0});
    let set =
        json!({"path": "/comps/MAIN/layers/box", "attr": "transform:rotation", "value": value});
    run(project, "attr.set", set);
}

fn is_edited(project: &Project) -> bool {
    let box_layer = PrimPath::new("/comps/MAIN/layers/box").unwrap();
    let turned = project.stage.prim(&box_layer).unwrap();
    let turned = turned.value("transform:rotation").and_then(|v| v.as_f64());
    let added = PrimPath::new("/comps/Added").unwrap();
    project.stage.has_prim(&added) && turned == Some(15.0)
}

#[test]
fn projects_of_every_released_version_open_and_lose_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut found = Vec::new();
    let mut wrong = Vec::new();
    for entry in fs::read_dir(versions()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let version = path.file_stem().unwrap().to_str().unwrap().to_owned();
        let said: Json = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let file = dir.path().join(format!("{version}.bae"));
        fs::copy(path.with_extension("bae"), &file).unwrap();
        let mut project = Project::open(&file).unwrap_or_else(|e| panic!("{version}: {e}"));
        for what in missing(&said, &project) {
            wrong.push(format!("{version}, opened: {what}"));
        }
        edit(&mut project);
        project.save().unwrap_or_else(|e| panic!("{version}: {e}"));
        let again = Project::open(&file).unwrap_or_else(|e| panic!("{version}, saved: {e}"));
        assert!(is_edited(&again), "{version}");
        for what in missing(&said, &again) {
            wrong.push(format!("{version}, saved: {what}"));
        }
        found.push(version);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    found.sort();
    // (One more with every release.)
    for version in [
        "0.2.0", "0.2.6", "0.2.7", "0.2.8", "0.2.9", "0.2.10", "0.2.11", "0.2.12", "0.2.13",
    ] {
        assert!(found.iter().any(|v| v == version), "{version}: {found:?}");
    }
}

fn text(map: &LoroMap, key: &str) -> Option<String> {
    match map.get(key)?.into_value().ok()? {
        LoroValue::String(s) => Some(s.to_string()),
        _ => None,
    }
}

fn node(project: &Project, name: &str) -> Option<LoroMap> {
    let layer = project.stage.sublayer(&SublayerId::root()).unwrap();
    let tree = layer.doc().get_tree("prims");
    let metas = tree.nodes().into_iter();
    let mut metas = metas.filter_map(|id| tree.get_meta(id).ok());
    metas.find(|meta| text(meta, "name").as_deref() == Some(name))
}

/// The value of `attr` of the prim called `name`, as the document has it.
fn in_document(project: &Project, name: &str, attr: &str) -> Option<String> {
    let meta = node(project, name)?;
    let attrs = meta.ensure_mergeable_map("attrs").unwrap();
    text(&attrs.ensure_mergeable_map(attr).unwrap(), "value")
}

/// A later version may have kinds of values and attributes that this one has never heard of. It
/// opens the project without them, and they are still in it after it saved it.
#[test]
fn what_a_later_version_put_in_stays() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("later.bae");
    fs::copy(versions().join("0.2.7.bae"), &file).unwrap();
    let mut project = Project::open(&file).unwrap();
    // (In the person's sublayer.)
    let comp = json!({"path": "/comps/Later", "prim_type": "Comp"});
    run(&mut project, "prim.create", comp);
    let hologram = r#"{"type":"hologram","value":{"depth":[1,2,3]}}"#;
    let meta = node(&project, "Later").unwrap();
    let attrs = meta.ensure_mergeable_map("attrs").unwrap();
    let later = attrs.ensure_mergeable_map("later:shape").unwrap();
    later.insert("value", hologram).unwrap();
    let layer = project.stage.sublayer(&SublayerId::root()).unwrap();
    layer.doc().commit();
    project.save().unwrap();

    let mut project = Project::open(&file).unwrap();
    assert_eq!(
        in_document(&project, "Later", "later:shape").as_deref(),
        Some(hologram)
    );
    edit(&mut project);
    project.save().unwrap();
    let again = Project::open(&file).unwrap();
    assert!(is_edited(&again));
    assert_eq!(
        in_document(&again, "Later", "later:shape").as_deref(),
        Some(hologram)
    );
}
