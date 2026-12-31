//! A project an agent began: the folder its comps are in is the agent's. A person then adds a comp
//! of their own, footage, a layer in the agent's comp. The agent's proposal rejected, what the
//! person made is still there, with what it is in.

use bae_agent::Workspace;
use bae_model::{AuthorId, EditNote, PrimPath, Project, Specifier, SublayerId, Value};
use serde_json::{Value as Json, json};

const AGENTS: [(&str, &str); 7] = [
    ("/comps", "Folder"),
    ("/comps/made", "Comp"),
    ("/comps/made/layers", "Folder"),
    ("/comps/made/layers/title", "Layer"),
    ("/comps/empty", "Comp"),
    ("/assets", "Folder"),
    ("/assets/solid", "Asset"),
];
const PERSONS: [(&str, &str); 7] = [
    ("/comps/mine", "Comp"),
    ("/comps/mine/layers", "Folder"),
    ("/comps/mine/layers/box", "Layer"),
    ("/comps/made/layers/over", "Layer"),
    ("/comps/made/layers/title/effects", "Folder"),
    ("/comps/made/layers/title/effects/Blur", "Effect"),
    ("/assets/footage", "Asset"),
];

fn agent() -> SublayerId {
    SublayerId::new("agent/claude").unwrap()
}

fn at(path: &str) -> PrimPath {
    PrimPath::new(path).unwrap()
}

fn run(ws: &mut Workspace, who: &str, id: &str, params: Json) -> Vec<EditNote> {
    let target = match who {
        "agent:claude" => agent(),
        _ => SublayerId::root(),
    };
    let author = AuthorId::new(who).unwrap();
    ws.project.stage.set_edit_target(&target).unwrap();
    let done = ws
        .registry
        .execute(&mut ws.project.stage, &author, id, params);
    let done = done.unwrap_or_else(|e| panic!("{who} {id}: {e}"));
    done.event.notes
}

fn make(ws: &mut Workspace, who: &str, prims: &[(&str, &str)]) {
    for (path, ty) in prims {
        run(
            ws,
            who,
            "prim.create",
            json!({"path": path, "prim_type": ty}),
        );
    }
}

fn set(ws: &mut Workspace, who: &str, path: &str, attr: &str, kind: &str, value: Json) {
    let value = json!({"type": kind, "value": value});
    let params = json!({"path": path, "attr": attr, "value": value});
    run(ws, who, "attr.set", params);
}

fn value(ws: &Workspace, path: &str, attr: &str) -> Option<Value> {
    let prim = ws.project.stage.prim(&at(path))?;
    prim.value(attr).cloned()
}

fn undo(ws: &mut Workspace) {
    let user = AuthorId::new("user:test").unwrap();
    ws.project.stage.undo(&user).unwrap();
}

/// The comps, layers and footage a step said it left.
fn stayed(notes: &[EditNote]) -> (Vec<&str>, Vec<&str>) {
    let said = notes.iter().find_map(|n| match n {
        EditNote::Stayed { holds, used, .. } => Some((holds, used)),
        _ => None,
    });
    let Some((holds, used)) = said else {
        return Default::default();
    };
    let holds = holds.iter().map(PrimPath::as_str).collect();
    (holds, used.iter().map(PrimPath::as_str).collect())
}

fn project() -> Workspace {
    let mut ws = Workspace::new(Project::new());
    ws.project.stage.create_sublayer(agent(), 0).unwrap();
    make(&mut ws, "agent:claude", &AGENTS);
    make(&mut ws, "user:test", &PERSONS);
    set(
        &mut ws,
        "agent:claude",
        "/comps/made",
        "width",
        "int",
        json!(640),
    );
    ws
}

fn has(ws: &Workspace, path: &str) -> bool {
    ws.project.stage.has_prim(&at(path))
}

/// What the agent made and nobody touched goes; where the person has something in it, it stays.
#[test]
fn rejecting_keeps_what_a_person_made() {
    let mut ws = project();
    let all: Vec<&str> = (AGENTS.iter().chain(&PERSONS)).map(|(p, _)| *p).collect();
    assert!(all.iter().all(|path| has(&ws, path)), "to begin with");
    let reject = json!({"sublayer": agent()});
    let notes = run(&mut ws, "user:test", "proposal.reject", reject);
    let gone = ["/comps/empty", "/assets/solid"];
    for path in &all {
        assert_eq!(has(&ws, path), !gone.contains(path), "{path}");
    }
    let (holds, used) = stayed(&notes);
    assert_eq!(holds, ["/comps/made", "/comps/made/layers/title"]);
    assert!(used.is_empty(), "{used:?}");
    // The comp the person has a layer in is as it was, and now theirs.
    let width = value(&ws, "/comps/made", "width");
    assert_eq!(width, Some(Value::Int(640)));
    let layer = ws.project.stage.sublayer(&agent()).unwrap();
    assert!(layer.ordered_paths(None).is_empty());
    let root = ws.project.stage.sublayer(&SublayerId::root()).unwrap();
    let comp = root.spec(&at("/comps/made")).unwrap();
    assert_eq!(comp.specifier, Specifier::Def);
    undo(&mut ws);
    assert!(all.iter().all(|path| has(&ws, path)), "undone");
    let layer = ws.project.stage.sublayer(&agent()).unwrap();
    assert!(layer.has_spec(&at("/comps/made/layers/title")));
}

/// A comp of the agent's with three layers: the person changed one, uses another as the parent of
/// a layer of their own, and nobody touched the third.
#[test]
fn a_layer_somebody_changed_or_uses_stays_as_it_is() {
    let mut ws = project();
    let layers = "/comps/made/layers";
    let on = |name: &str| format!("{layers}/{name}");
    make(
        &mut ws,
        "agent:claude",
        &[(&on("null"), "Layer"), (&on("spare"), "Layer")],
    );
    let solid = json!("/assets/solid");
    for (attr, v) in [("opacity", 40.0), ("transform:rotation", 5.0)] {
        set(
            &mut ws,
            "agent:claude",
            &on("null"),
            attr,
            "float",
            json!(v),
        );
    }
    set(
        &mut ws,
        "agent:claude",
        &on("null"),
        "source",
        "prim_ref",
        solid,
    );
    set(
        &mut ws,
        "user:test",
        &on("null"),
        "opacity",
        "float",
        json!(70.0),
    );
    // The agent changes it once more, over what the person set.
    set(
        &mut ws,
        "agent:claude",
        &on("null"),
        "opacity",
        "float",
        json!(10.0),
    );
    let parent = json!(on("title"));
    set(
        &mut ws,
        "user:test",
        &on("over"),
        "parent",
        "prim_ref",
        parent,
    );
    let reject = json!({"sublayer": agent()});
    run(&mut ws, "user:test", "proposal.reject", reject);
    assert!(has(&ws, &on("null")) && has(&ws, &on("title")) && !has(&ws, &on("spare")));
    let opacity = value(&ws, &on("null"), "opacity");
    assert_eq!(opacity, Some(Value::Float(70.0)), "the person's");
    let rotation = value(&ws, &on("null"), "transform:rotation");
    assert_eq!(rotation, Some(Value::Float(5.0)), "the rest of it");
    assert!(has(&ws, "/assets/solid"), "what the layer shows");
    assert!(!has(&ws, "/comps/empty"));
}

/// A comp the person only uses in a comp of their own stays with all its layers and what those show.
#[test]
fn a_comp_somebody_uses_stays_whole() {
    let mut ws = Workspace::new(Project::new());
    ws.project.stage.create_sublayer(agent(), 0).unwrap();
    let mine = [
        ("/comps", "Folder"),
        ("/comps/mine", "Comp"),
        ("/comps/mine/layers", "Folder"),
        ("/comps/mine/layers/shot", "Layer"),
    ];
    make(&mut ws, "user:test", &mine);
    let theirs = [
        ("/comps/shot", "Comp"),
        ("/comps/shot/layers", "Folder"),
        ("/comps/shot/layers/picture", "Layer"),
        ("/comps/inside", "Comp"),
        ("/comps/inside/layers", "Folder"),
        ("/comps/inside/layers/text", "Layer"),
        ("/comps/other", "Comp"),
    ];
    make(&mut ws, "agent:claude", &theirs);
    let inside = json!("/comps/inside");
    set(
        &mut ws,
        "agent:claude",
        "/comps/shot/layers/picture",
        "source",
        "prim_ref",
        inside,
    );
    let shot = json!("/comps/shot");
    set(
        &mut ws,
        "user:test",
        "/comps/mine/layers/shot",
        "source",
        "prim_ref",
        shot,
    );
    let reject = json!({"sublayer": agent()});
    let notes = run(&mut ws, "user:test", "proposal.reject", reject);
    for (path, _) in mine.iter().chain(&theirs) {
        assert_eq!(has(&ws, path), *path != "/comps/other", "{path}");
    }
    let (holds, used) = stayed(&notes);
    assert!(holds.is_empty(), "{holds:?}");
    assert_eq!(used, ["/comps/shot"]);
    undo(&mut ws);
    assert!(has(&ws, "/comps/other"));
    // Accepted, all of it is there.
    let accept = json!({"sublayer": agent()});
    run(&mut ws, "user:test", "proposal.accept", accept);
    assert!(mine.iter().chain(&theirs).all(|(path, _)| has(&ws, path)));
}

/// Nobody touched it: nothing stays, and nothing is said.
#[test]
fn what_nobody_touched_is_rejected() {
    let mut ws = Workspace::new(Project::new());
    ws.project.stage.create_sublayer(agent(), 0).unwrap();
    make(&mut ws, "agent:claude", &AGENTS);
    make(&mut ws, "user:test", &[("/own", "Folder")]);
    let reject = json!({"sublayer": agent()});
    let notes = run(&mut ws, "user:test", "proposal.reject", reject);
    assert!(notes.is_empty(), "{notes:?}");
    assert!(AGENTS.iter().all(|(path, _)| !has(&ws, path)));
    assert!(has(&ws, "/own"));
}

/// Only the agent's comp rejected: the person's layer in it stays, with the comp. A layer the
/// person changed, rejected by itself, stays too.
#[test]
fn rejecting_one_comp_keeps_it_for_the_layer_in_it() {
    let mut ws = project();
    let title = "/comps/made/layers/title";
    let reject = |path: &str| json!({"sublayer": agent(), "path": path});
    run(&mut ws, "user:test", "proposal.reject", reject(title));
    assert!(has(&ws, title), "the person put an effect on it");
    undo(&mut ws);
    let comp = "/comps/made";
    run(&mut ws, "user:test", "proposal.reject", reject(comp));
    assert!(has(&ws, "/comps/made/layers/over") && has(&ws, title));
    assert!(has(&ws, "/comps/empty"), "still proposed");
}

/// An agent that sets a still value under keyframes is told that nothing changed.
#[test]
fn an_agent_is_told_that_keyframes_are_still_there() {
    let mut ws = project();
    let layer = "/comps/mine/layers/box";
    let value = |v: f64| json!({"type": "float", "value": v});
    let set = json!({"path": layer, "attr": "opacity", "value": value(5.0)});
    assert!(run(&mut ws, "agent:claude", "attr.set", set.clone()).is_empty());
    for time in [0, 100] {
        let keyframe = json!({"value": value(1.0)});
        let key = json!({"path": layer, "attr": "opacity", "time": time, "keyframe": keyframe});
        run(&mut ws, "agent:claude", "key.set", key);
    }
    let notes = run(&mut ws, "agent:claude", "attr.set", set);
    let told: Vec<String> = notes.iter().filter_map(EditNote::told).collect();
    let [told] = &told[..] else {
        panic!("{told:?}");
    };
    assert!(
        told.contains("2 keyframe(s)") && told.contains("key.set"),
        "{told}"
    );
}
