//! A change of an item of the project (a solid's color, how footage is interpreted) changes
//! every frame a layer shows the item in, whatever kind of item it is, and no other frame.

use bae_model::{
    AuthorId, CommandRegistry, FrameRate, PrimPath, PrimType, Stage, StageEvent, Time, Value,
    schema,
};
use bae_render::fixture::SceneBuilder;
use bae_render::{AnimEvaluator, CompEvaluator, FrameCache, FrameKey, MockEvaluator};
use serde_json::json;

fn evaluators() -> Vec<(&'static str, Box<dyn CompEvaluator>)> {
    vec![
        ("mock", Box::new(MockEvaluator::new(None))),
        ("bae-anim", Box::new(AnimEvaluator::new(None))),
    ]
}

/// Every kind of item there is, and what layers show it: also those that are drawn from
/// more than their item. A new kind is here by itself.
fn shown() -> Vec<(&'static str, &'static str)> {
    let kinds = schema::attr_def(&PrimType::ASSET, "kind").unwrap().options;
    assert!(kinds.contains(&"solid") && kinds.contains(&"vector"));
    let own = kinds.iter().map(|kind| match *kind {
        "solid" => ("solid", "solid"),
        kind => (kind, "footage"),
    });
    own.chain([("solid", "adjustment"), ("footage", "text")])
        .collect()
}

/// What `change` does to the project, as the preview hears of it.
fn changes(stage: &mut Stage, change: &mut dyn FnMut(&mut Stage)) -> Vec<StageEvent> {
    let before = stage.revision();
    // (They are kept from the first time somebody asks.)
    let _ = stage.changes_since(before);
    change(stage);
    stage.changes_since(before).unwrap().cloned().collect()
}

/// `main` has `inner` in it, and that a layer with `/assets/item`; `/assets/other` is in the
/// comp `apart` alone.
fn scene(item: &str, layer: &str) -> (Stage, PrimPath) {
    let mut b = SceneBuilder::new();
    let (rate, long) = (FrameRate::FPS_30, Time::from_seconds(2.0));
    let assets = ["item", "other"].map(|name| {
        let asset = b.prim(&format!("/assets/{name}"), "Asset").unwrap();
        b.set(&asset, "kind", Value::Enum(item.into())).unwrap();
        for side in ["width", "height"] {
            b.set(&asset, side, Value::Int(40)).unwrap();
        }
        asset
    });
    let inner = b.comp("inner", 100, 100, rate, long).unwrap();
    b.layer(&inner, "shows", layer, Some(&assets[0])).unwrap();
    let apart = b.comp("apart", 100, 100, rate, long).unwrap();
    b.layer(&apart, "shows", layer, Some(&assets[1])).unwrap();
    let main = b.comp("main", 100, 100, rate, long).unwrap();
    b.layer(&main, "nested", "pre_comp", Some(&inner)).unwrap();
    (b.into_stage(), main)
}

#[test]
fn a_change_of_an_item_reaches_the_frames_it_is_in_and_no_others() {
    let commands = CommandRegistry::with_builtins();
    let author = AuthorId::system();
    for (item, layer) in shown() {
        for (name, mut evaluator) in evaluators() {
            let what = format!("{item} on a {layer} layer, {name}");
            let (mut stage, main) = scene(item, layer);
            // How many of the frame of `main` go with what `change` does.
            let mut dropped = |stage: &mut Stage, change: &mut dyn FnMut(&mut Stage)| {
                let frame = evaluator.evaluate(stage, &main, Time::ZERO).unwrap();
                let mut cache = FrameCache::new(1 << 20);
                let key = FrameKey {
                    comp: main.clone(),
                    time: Time::ZERO,
                    request: 0,
                };
                cache.insert(key, (), 1, frame.dependencies(), 0);
                let events = changes(stage, change);
                assert!(!events.is_empty(), "{what}: nothing changed");
                for event in &events {
                    evaluator.invalidate(event);
                }
                events.iter().map(|e| cache.invalidate(e)).sum::<usize>()
            };
            let set = |stage: &mut Stage, item: &str, attr: &str, value: Value| {
                let edit = json!({ "path": item, "attr": attr, "value": value });
                commands.execute(stage, &author, "attr.set", edit).unwrap();
            };
            let (item, other) = ("/assets/item", "/assets/other");
            let color = Value::Color([0.0, 1.0, 0.0, 1.0]);
            for (attr, value) in [("solid_color", color), ("pixel_aspect", Value::Float(2.0))] {
                let n = dropped(&mut stage, &mut |s| set(s, other, attr, value.clone()));
                assert_eq!(n, 0, "{what}: {attr} of an item of another comp");
                let n = dropped(&mut stage, &mut |s| set(s, item, attr, value.clone()));
                assert_eq!(n, 1, "{what}: {attr}");
                let n = dropped(&mut stage, &mut |s| {
                    s.undo(&author).unwrap();
                });
                assert_eq!(n, 1, "{what}: {attr} taken back");
            }
        }
    }
}

/// What frames are kept by on the disk: one of a solid's old color is not taken for one of
/// the new.
#[test]
fn a_solid_in_another_color_is_another_picture() {
    let commands = CommandRegistry::with_builtins();
    let author = AuthorId::system();
    for (name, mut evaluator) in evaluators() {
        let (mut stage, main) = scene("solid", "solid");
        let mut painted = |color: [f64; 4]| {
            let value = Value::Color(color);
            let edit = json!({ "path": "/assets/item", "attr": "solid_color", "value": value });
            let paint = &mut |stage: &mut Stage| {
                let edit = edit.clone();
                commands.execute(stage, &author, "attr.set", edit).unwrap();
            };
            for event in changes(&mut stage, paint) {
                evaluator.invalidate(&event);
            }
            let frame = evaluator.evaluate(&stage, &main, Time::ZERO).unwrap();
            frame.content_hash()
        };
        let red = painted([1.0, 0.0, 0.0, 1.0]);
        assert_ne!(painted([0.0, 0.0, 1.0, 1.0]), red, "{name}");
        assert_eq!(painted([1.0, 0.0, 0.0, 1.0]), red, "{name}");
    }
}
