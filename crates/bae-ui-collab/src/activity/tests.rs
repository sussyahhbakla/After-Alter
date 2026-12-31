use bae_model::{AuthorId, Op, PrimPath, PrimType, Specifier, Stage, Value};
use bae_sync::activity::Activity;

use super::{ActivityLog, Show, sentence, target_of};

fn p(path: &str) -> PrimPath {
    path.parse().unwrap()
}

fn create(path: &str, kind: Option<&'static str>) -> Op {
    Op::CreatePrim {
        path: p(path),
        specifier: Specifier::Def,
        prim_type: kind.map(PrimType::new),
        index: None,
    }
}

fn edit(stage: &mut Stage, author: &str, ops: Vec<Op>) {
    stage
        .transact(&AuthorId::new(author).unwrap(), "edit", |tx| {
            for op in ops {
                tx.apply(op)?;
            }
            Ok::<_, bae_model::ModelError>(())
        })
        .unwrap();
}

fn stage() -> Stage {
    let mut stage = Stage::new();
    edit(
        &mut stage,
        "user:alice",
        vec![
            create("/Intro", Some("Comp")),
            create("/Intro/layers", None),
            create("/Intro/layers/Title", Some("Layer")),
            create("/Intro/layers/Background", Some("Layer")),
        ],
    );
    edit(
        &mut stage,
        "user:bob",
        vec![Op::SetValue {
            path: p("/Intro/layers/Title"),
            attr: "opacity".into(),
            value: Some(Value::Float(50.0)),
        }],
    );
    edit(
        &mut stage,
        "agent:claude",
        vec![Op::DeletePrim {
            path: p("/Intro/layers/Background"),
        }],
    );
    stage
}

/// Each entry in a sentence: a property changed on `Comp ▸ Layer`, a layer
/// deleted (by the name it had), a comp made. Clicking the property's entry
/// shows that layer and property; a deleted layer's goes nowhere.
#[test]
fn entries_say_what_was_done_where() {
    let stage = stage();
    let mut activity = Activity::new();
    activity.update(&stage);
    let entries = activity.entries();
    let said: Vec<String> = entries.iter().map(|e| sentence(&stage, e)).collect();
    assert_eq!(
        said,
        [
            "Deleted layer Background",
            "Changed Opacity on Intro ▸ Title",
            "Created composition Intro",
        ]
    );
    assert_eq!(target_of(&stage, &entries[0]), None);
    assert_eq!(
        target_of(&stage, &entries[1]),
        Some((p("/Intro/layers/Title"), Some("opacity".into())))
    );
}

/// By the names given in the window, never as they are stored: a layer made
/// and one deleted, a marker (it has none), several settings that go by one
/// name; and an entry's label in the words of Edit ▸ Undo.
#[test]
fn entries_go_by_the_names_people_gave() {
    let mut stage = stage();
    let named = |path: &str, name: &str| Op::SetValue {
        path: p(path),
        attr: "name".into(),
        value: Some(Value::String(name.into())),
    };
    let layer = "/Intro/layers/Text_1";
    let new = vec![create(layer, Some("Layer")), named(layer, "mountain tea")];
    edit(&mut stage, "user:alice", new);
    let marker = "/Intro/layers/Text_1/markers";
    let one = format!("{marker}/marker_1");
    let new = vec![create(marker, None), create(&one, Some("Marker"))];
    edit(&mut stage, "user:alice", new);
    let both = ["transform:opacity", "opacity"].map(|attr| Op::SetValue {
        path: p(layer),
        attr: attr.into(),
        value: Some(Value::Float(5.0)),
    });
    edit(&mut stage, "user:alice", both.into());
    let gone = vec![Op::DeletePrim { path: p(layer) }];
    edit(&mut stage, "user:alice", gone);
    let mut activity = Activity::new();
    activity.update(&stage);
    let entries = activity.entries();
    let said: Vec<String> = (entries.iter().take(4))
        .map(|e| sentence(&stage, e))
        .collect();
    assert_eq!(
        said,
        [
            "Deleted layer mountain tea",
            "Changed Opacity on mountain tea",
            "Added Marker",
            "Added layer mountain tea",
        ]
    );
    for (label, shown) in [
        ("claude-code: Create Layer", "claude-code: Create Layer"),
        ("merge “Cut 2”", "Merge “Cut 2”"),
        ("revert to Cut 2", "Restore “Cut 2”"),
        ("My script: step 1", "My script: step 1"),
    ] {
        assert_eq!(crate::shown_label(label), shown);
    }
}

/// Show: one person's entries, or the agents'.
#[test]
fn the_list_shows_one_person_or_the_agents() {
    let stage = stage();
    let mut log = ActivityLog::new();
    log.refresh(&stage);
    assert_eq!(log.shown().len(), 3);
    log.show = Show::Person(AuthorId::new("user:bob").unwrap());
    let bob: Vec<String> = log.shown().iter().map(|e| sentence(&stage, e)).collect();
    assert_eq!(bob, ["Changed Opacity on Intro ▸ Title"]);
    log.show = Show::Agents;
    let agents: Vec<String> = log.shown().iter().map(|e| sentence(&stage, e)).collect();
    assert_eq!(agents, ["Deleted layer Background"]);
}

/// Going back and taking one entry back: the questions say how much goes
/// and whose edits are among it; afterwards the step is an entry of its
/// own, said as such.
#[test]
fn going_back_asks_first_and_is_listed() {
    let mut stage = stage();
    let me = AuthorId::new("user:alice").unwrap();
    let names = bae_ui::history::AuthorNames::default();
    let mut log = ActivityLog::new();
    log.refresh(&stage);
    let opacity = log.entries[1].clone();
    let back = log.take_back(&stage, &opacity, false, &me, &names);
    assert!(
        back.question
            .starts_with("Go back to before “Changed Opacity on Intro ▸ Title”? This edit and the 1 after it are taken back."),
        "{}",
        back.question
    );
    assert!(
        back.question.contains("Among them are edits by "),
        "{}",
        back.question
    );
    assert_eq!(back.params()["what"], "“Changed Opacity on Intro ▸ Title”");

    let one = log.take_back(&stage, &opacity, true, &me, &names);
    assert!(
        one.question
            .starts_with("Undo only “Changed Opacity on Intro ▸ Title”?")
    );
    assert!(!one.question.contains("overwrites"), "{}", one.question);

    let label = format!(
        "{}{}",
        bae_sync::activity::GO_BACK_LABEL,
        back.params()["what"].as_str().unwrap()
    );
    let mut activity = Activity::new();
    activity.update(&stage);
    let entries = activity.entries();
    bae_sync::activity::go_back(&mut stage, &me, &label, &activity, &entries[1]).unwrap();
    activity.update(&stage);
    let newest = &activity.entries()[0];
    assert_eq!(
        sentence(&stage, newest),
        "Went back to before “Changed Opacity on Intro ▸ Title”"
    );
}

#[test]
fn incremental_activity_matches_a_fresh_read_after_each_group() {
    let mut stage = stage();
    let mut log = Activity::new();
    let mut shown = Vec::new();
    for i in 0..36 {
        edit(
            &mut stage,
            if i % 7 < 3 { "user:alice" } else { "user:bob" },
            vec![Op::SetValue {
                path: p("/Intro/layers/Title"),
                attr: "opacity".into(),
                value: Some(Value::Float(i as f64)),
            }],
        );
        log.refresh(&stage, &mut shown);
        let mut full = Activity::new();
        full.update(&stage);
        let expected = full.entries();
        assert_eq!(shown.len(), expected.len());
        for (a, b) in shown.iter().zip(expected) {
            assert_eq!((&a.spans, &a.what, &a.label), (&b.spans, &b.what, &b.label));
        }
    }
}
