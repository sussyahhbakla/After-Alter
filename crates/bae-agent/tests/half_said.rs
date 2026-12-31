//! What BAE 0.2.6 and before left in projects: an agent wrote an expression into its proposal and
//! nothing else, which hid the value and the keyframes a person had given the property. Such a
//! project is right once it is open, and accepting the proposal keeps what the person made.

use bae_agent::Workspace;
use bae_model::{
    AttrSpec, AuthorId, Expression, Op, PrimPath, Project, SublayerId, Value, proposal_meta,
};
use serde_json::{Value as Json, json};

fn agent() -> SublayerId {
    SublayerId::new("agent/claude").unwrap()
}

fn at(path: &str) -> PrimPath {
    PrimPath::new(path).unwrap()
}

/// A person's comp with a value and keyframes, and over both an old agent's expression.
fn old() -> Workspace {
    let mut ws = Workspace::new(Project::new());
    run(
        &mut ws,
        "prim.create",
        json!({"path": "/comp", "prim_type": "Comp"}),
    );
    value(&mut ws, 50.0);
    for (time, v) in [(0, 10.0), (100, 20.0)] {
        let keyframe = json!({"value": {"type": "float", "value": v}});
        let key = json!({"path": "/comp", "attr": "rotation", "time": time, "keyframe": keyframe});
        run(&mut ws, "key.set", key);
    }
    let stage = &mut ws.project.stage;
    stage.create_sublayer(agent(), 0).unwrap();
    let author = AuthorId::new("agent:claude").unwrap();
    let (path, id) = (at("/comp"), agent());
    let step = stage.transact(&author, "Expressions", |tx| {
        tx.ensure_spec_in(&id, &path)?;
        for attr in ["opacity", "rotation"] {
            let covered = proposal_meta::covered(tx.stage(), &id, &path, attr);
            let cover = proposal_meta::fingerprint(covered);
            let key = proposal_meta::key(proposal_meta::COVER, &path, attr);
            let value = Some(cover);
            tx.apply_to(&id, Op::SetMeta { key, value })?;
            let expression = Some(half());
            let (path, attr) = (path.clone(), attr.to_owned());
            let op = Op::SetExpression {
                path,
                attr,
                expression,
            };
            tx.apply_to(&id, op)?;
        }
        Ok::<_, bae_model::ModelError>(())
    });
    step.unwrap();
    assert_eq!(shown(&ws, "opacity").value, None, "hidden");
    ws
}

fn half() -> Expression {
    Expression {
        source: "value / 2".into(),
        enabled: true,
    }
}

fn run(ws: &mut Workspace, id: &str, params: Json) -> Json {
    let user = AuthorId::new("user:test").unwrap();
    let done = ws
        .registry
        .execute(&mut ws.project.stage, &user, id, params);
    done.unwrap_or_else(|e| panic!("{id}: {e}")).output
}

fn value(ws: &mut Workspace, v: f64) {
    let value = json!({"type": "float", "value": v});
    let set = json!({"path": "/comp", "attr": "opacity", "value": value});
    run(ws, "attr.set", set);
}

fn shown(ws: &Workspace, attr: &str) -> AttrSpec {
    let comp = ws.project.stage.prim(&at("/comp")).unwrap();
    comp.attr(attr).unwrap().clone()
}

/// The person's value or keyframes, with the agent's expression.
fn is_whole(ws: &Workspace, opacity: f64) {
    value_is_whole(ws, opacity);
    let spec = shown(ws, "rotation");
    assert_eq!(spec.keyframes.len(), 2);
    assert_eq!(spec.expression, Some(half()));
}

fn value_is_whole(ws: &Workspace, opacity: f64) {
    let spec = shown(ws, "opacity");
    assert_eq!(spec.value, Some(Value::Float(opacity)));
    assert_eq!(spec.expression, Some(half()));
}

#[test]
fn an_old_proposal_is_whole_once_the_project_is_open() {
    let mut ws = old();
    assert!(ws.project.stage.has_twins(), "something is left to do");
    assert!(ws.project.stage.join_left_twins().is_some());
    is_whole(&ws, 50.0);
    assert!(!ws.project.stage.has_twins());
    assert!(ws.project.stage.join_left_twins().is_none(), "only once");
    // The next save has it.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("old.bae");
    ws.project.save_as(&file).unwrap();
    let mut ws = Workspace::new(Project::open(&file).unwrap());
    is_whole(&ws, 50.0);
    // It is still the agent's proposal: rejected, there is what the person had.
    run(&mut ws, "proposal.reject", json!({"sublayer": agent()}));
    let spec = shown(&ws, "opacity");
    assert_eq!(
        (spec.value, spec.expression),
        (Some(Value::Float(50.0)), None)
    );
    assert_eq!(shown(&ws, "rotation").expression, None);
}

#[test]
fn accepting_an_old_proposal_keeps_the_value_and_the_keyframes() {
    // All of it, or one property; completed on opening before, or not.
    for one in [false, true] {
        for opened in [false, true] {
            let mut ws = old();
            if opened {
                ws.project.stage.join_left_twins();
            }
            if one {
                for attr in ["opacity", "rotation"] {
                    let of = json!({"sublayer": agent(), "path": "/comp", "attr": attr});
                    run(&mut ws, "proposal.accept", of);
                }
            } else {
                run(&mut ws, "proposal.accept", json!({"sublayer": agent()}));
            }
            is_whole(&ws, 50.0);
            let stage = &ws.project.stage;
            let left = stage.sublayer(&agent()).unwrap();
            assert!(left.attr(&at("/comp"), "opacity").is_none());
        }
    }
}

#[test]
fn a_value_changed_since_an_old_proposal_goes_with_its_expression() {
    let mut ws = old();
    // On a computer that does not take over what an agent proposes.
    let author = AuthorId::system();
    let step = ws.project.stage.transact(&author, "Set", |tx| {
        let (path, attr) = (at("/comp"), "opacity".to_owned());
        let value = Some(Value::Float(80.0));
        tx.apply_to(&SublayerId::root(), Op::SetValue { path, attr, value })
    });
    step.unwrap();
    let out = run(&mut ws, "proposal.accept", json!({"sublayer": agent()}));
    assert_eq!(out["kept"][0]["attr"], "opacity");
    assert_eq!(shown(&ws, "opacity").value, Some(Value::Float(80.0)));
    let kept = json!({"sublayer": agent(), "path": "/comp", "attr": "opacity"});
    run(&mut ws, "proposal.use_proposed", kept);
    is_whole(&ws, 80.0);
}

/// A person, or the agent, goes on with it before it is complete.
#[test]
fn an_old_proposal_is_edited() {
    let mut ws = old();
    value(&mut ws, 60.0);
    value_is_whole(&ws, 60.0);
    let mut ws = old();
    let author = AuthorId::new("agent:claude").unwrap();
    ws.project.stage.set_edit_target(&agent()).unwrap();
    let keyframe = json!({"value": {"type": "float", "value": 15.0}});
    let key = json!({"path": "/comp", "attr": "rotation", "time": 50, "keyframe": keyframe});
    let stage = &mut ws.project.stage;
    ws.registry.execute(stage, &author, "key.set", key).unwrap();
    assert_eq!(shown(&ws, "rotation").keyframes.len(), 3);
}
