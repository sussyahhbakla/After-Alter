//! Expressions that do not come to an end, or want more memory than there is:
//! an error, and the app goes on.

use std::time::{Duration, Instant};

use bae_anim::{evaluate_comp, set_compiled_expressions};
use bae_model::{
    AttrSpec, AuthorId, Expression, Op, PrimPath, PrimType, Stage, Time, Transaction, Value,
};

fn set(tx: &mut Transaction<'_>, path: &str, attr: &str, spec: AttrSpec) {
    tx.apply(Op::SetAttr {
        path: PrimPath::new(path).unwrap(),
        attr: attr.into(),
        spec: Some(spec),
    })
    .unwrap();
}

fn prim(tx: &mut Transaction<'_>, path: &str, kind: PrimType) {
    tx.apply(Op::CreatePrim {
        path: PrimPath::new(path).unwrap(),
        specifier: Default::default(),
        prim_type: Some(kind),
        index: None,
    })
    .unwrap();
}

/// A comp with a layer for each expression, on its rotation (7 without it).
fn stage(expressions: &[&str]) -> Stage {
    let mut stage = Stage::new();
    let author = AuthorId::new("user:test").unwrap();
    stage
        .transact(&author, "build", |tx| {
            prim(tx, "/comps", PrimType::FOLDER);
            prim(tx, "/comps/main", PrimType::COMP);
            let duration = Value::Time(Time::from_seconds(10.0));
            set(
                tx,
                "/comps/main",
                "duration",
                AttrSpec::with_value(duration),
            );
            prim(tx, "/comps/main/layers", PrimType::FOLDER);
            for (i, source) in expressions.iter().enumerate() {
                let layer = format!("/comps/main/layers/l{}", i + 1);
                prim(tx, &layer, PrimType::LAYER);
                let kind = AttrSpec::with_value(Value::Enum("null".into()));
                set(tx, &layer, "kind", kind);
                let rotation = AttrSpec {
                    value: Some(Value::Float(7.0)),
                    expression: Some(Expression::new(*source)),
                    ..Default::default()
                };
                set(tx, &layer, "transform:rotation", rotation);
            }
            Ok::<_, bae_model::ModelError>(())
        })
        .unwrap();
    stage
}

/// Rotation of each layer, with its error.
fn evaluate(stage: &Stage) -> Vec<(f64, Option<String>)> {
    let comp = PrimPath::new("/comps/main").unwrap();
    let comp = evaluate_comp(stage, &comp, Time::ZERO).unwrap();
    let error = |path: &PrimPath| {
        let e = comp.errors.iter().find(|e| e.prim == *path)?;
        Some(e.message.clone())
    };
    let layers = comp.layers.iter();
    layers
        .map(|l| (l.transform.rotation.z, error(&l.path)))
        .collect()
}

const ENDLESS: &str = "The expression does not come to an end (an endless loop?)";

#[test]
fn an_endless_loop_is_an_error() {
    let endless = "while (true) { value; }";
    let stage = stage(&[
        endless,
        // One that reads it, as AE does, gets the value without it.
        "thisComp.layer(1).transform.rotation + 1",
        "value + 2",
    ]);
    for compiled in [true, false] {
        set_compiled_expressions(compiled);
        let from = Instant::now();
        let values = evaluate(&stage);
        assert!(from.elapsed() < Duration::from_secs(30));
        assert_eq!(values[0], (7.0, Some(ENDLESS.into())));
        assert_eq!(values[1], (8.0, None));
        assert_eq!(values[2], (9.0, None));
        // From now on it is found out at once.
        let from = Instant::now();
        assert_eq!(evaluate(&stage), values);
        assert!(from.elapsed() < Duration::from_secs(2));
    }
    set_compiled_expressions(true);
}

/// What it loops over is changed: the same expression is fine again.
#[test]
fn one_that_comes_to_an_end_again_is_run_again() {
    let source = "var i = 0; while (i < thisComp.layer(2).transform.rotation) i += 1; i";
    assert_eq!(
        evaluate(&stage(&[source, "1e12"]))[0],
        (7.0, Some(ENDLESS.into()))
    );
    assert_eq!(evaluate(&stage(&[source, "12"]))[0], (12.0, None));
}

/// None of these may take the memory of the computer, or panic.
#[test]
fn memory_is_limited() {
    let greedy = [
        "var s = 'ab'; for (var i = 0; i < 60; i++) s += s; s.length",
        "var s = 'ab'; for (var i = 0; i < 60; i++) s = s.concat(s); s.length",
        "var a = [1, 2]; for (var i = 0; i < 60; i++) a = a.concat(a); a.length",
        "var a = [1, 2]; for (var i = 0; i < 60; i++) a.push(...a); a.length",
        "var a = [1, 2]; for (var i = 0; i < 60; i++) a = [...a, ...a]; a.length",
        "var a = ['x'.repeat(16000000)]; for (var i = 0; i < 20; i++) a.push(...a); a.join('').length",
        "var a = []; for (var i = 0; i < 1e9; i++) a.push('x'.repeat(100000) + i); a.length",
        "var a = []; for (var i = 0; i < 1e9; i++) a.push({x: i, y: [i]}); a.length",
        "'x'.repeat(16000000).split('').length",
        "new Array(4294967295).fill(1).length",
    ];
    for source in greedy {
        let stage = stage(&[source]);
        for compiled in [true, false] {
            set_compiled_expressions(compiled);
            let from = Instant::now();
            let (value, error) = evaluate(&stage)[0].clone();
            assert!(
                value == 7.0 && error.is_some(),
                "{source}: {value} {error:?}"
            );
            assert!(from.elapsed() < Duration::from_secs(40), "{source}");
        }
    }
    set_compiled_expressions(true);
}

/// Maps and sets that are emptied and filled again, generators, long texts as keys: what a script
/// of some length does, on every frame.
#[test]
fn collections_and_generators_work() {
    let stage = stage(&[
        "const m = new Map(); for (let i = 0; i < 50; i++) m.set('k' + i, i); m.clear(); m.set('a', 4); m.size * 10 + m.get('a')",
        "const s = new Set([1, 2, 2, 3]); const n = s.size; s.clear(); s.add(5); n * 10 + s.size",
        "function* upTo(n) { for (let i = 1; i <= n; i++) yield i; } let sum = 0; for (const i of upTo(10)) sum += i; sum",
        "const long = 'x'.repeat(5000); const o = {}; o[long] = 1; o[long.substring(0, 4000)] = 2; o[long] + o['x'.repeat(4000)]",
        "[3, 1, 2].sort((a, b) => a - b).map(n => n * 2).reduce((a, b) => a * 10 + b, 0)",
    ]);
    for _ in 0..3 {
        let found = evaluate(&stage);
        let numbers: Vec<_> = found.iter().map(|(n, _)| *n).collect();
        assert_eq!(numbers, [14.0, 31.0, 55.0, 3.0, 246.0], "{found:?}");
    }
}
