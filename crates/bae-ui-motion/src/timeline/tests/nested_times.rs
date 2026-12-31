//! Comps that show each other are at the same moment. The numbers are those of AE 26.2.1
//! (docs/reference/ae/interaction/nested-comp-times.md).

use super::*;
use bae_model::FrameRate;

const ONE: i64 = Time::FLICKS_PER_SECOND;

/// Comps of 10 seconds that show each other.
struct Nest {
    h: H,
}

impl Nest {
    fn new() -> Self {
        Nest { h: H::new() }
    }

    fn comp(&mut self, fps: u32) -> PrimPath {
        path(
            &self.h.run(
                "comp.create",
                json!({"width": 64, "height": 64, "fps": fps}),
            )["path"],
        )
    }

    /// `inner` on top of what is in `outer`, from `start` seconds on.
    fn show(&mut self, outer: &PrimPath, inner: &PrimPath, start: i64) -> PrimPath {
        let params = json!({"comp": outer, "kind": "pre_comp", "source": inner});
        let layer = path(&self.h.run("layer.create", params)["path"]);
        self.set(&layer, "start_time", Value::Time(Time(start * ONE)));
        layer
    }

    fn set(&mut self, prim: &PrimPath, attr: &str, value: Value) {
        self.h.run(
            "attr.set",
            json!({"path": prim, "attr": attr, "value": value}),
        );
    }

    fn rate(&self, comp: &PrimPath) -> FrameRate {
        query::comp_info(&self.h.stage, comp).unwrap().frame_rate
    }

    /// Somebody goes to `frame` in `comp`.
    fn go(&self, comp: &PrimPath, frame: i64) {
        let info = query::comp_info(&self.h.stage, comp).unwrap();
        let session = self.h.session();
        let mut s = session.lock();
        s.set_time(&info, info.frame_rate.frame_to_time(frame));
        s.sync(&self.h.stage);
    }

    /// The frame `comp` is at.
    fn at(&self, comp: &PrimPath) -> i64 {
        let time = self.h.session().lock().time(comp);
        self.rate(comp).time_to_frame(time)
    }

    fn enter(&self, layer: &PrimPath) {
        let inner = query::precomp_source(&self.h.stage, layer).unwrap();
        let info = query::comp_info(&self.h.stage, &inner).unwrap();
        let session = self.h.session();
        session.lock().enter(&self.h.stage, layer, &info);
    }
}

#[test]
fn a_precomp_and_the_comp_around_it_go_together() {
    // (Its frame rate, where it starts in seconds, its stretch; then frames of the comp around
    // it with those of the pre-comp, and the other way round.)
    type Pairs = &'static [(i64, i64)];
    let cases: [(u32, i64, f64, Pairs, Pairs); 5] = [
        (
            25,
            2,
            100.0,
            &[(150, 100), (249, 199)],
            &[(100, 150), (0, 50)],
        ),
        (25, 0, 200.0, &[(100, 50), (101, 51)], &[(30, 60), (31, 62)]),
        (25, 8, -100.0, &[(50, 150), (199, 1)], &[(30, 170)]),
        (
            24,
            2,
            100.0,
            &[(61, 11), (62, 12), (63, 12)],
            &[(10, 60), (11, 61), (12, 63)],
        ),
        (
            30,
            2,
            100.0,
            &[(61, 13), (62, 14), (63, 16)],
            &[(10, 58), (13, 61), (15, 63)],
        ),
    ];
    for (fps, start, stretch, inward, outward) in cases {
        let mut n = Nest::new();
        let (outer, inner) = (n.comp(25), n.comp(fps));
        let layer = n.show(&outer, &inner, start);
        n.set(&layer, "stretch", Value::Float(stretch));
        // Where the layer begins and ends does not count.
        n.set(&layer, "in_point", Value::Time(Time(3 * ONE)));
        for &(there, here) in inward {
            n.go(&outer, there);
            assert_eq!(
                n.at(&inner),
                here,
                "{fps} {start} {stretch}: in from {there}"
            );
            assert_eq!(n.at(&outer), there);
        }
        for &(here, there) in outward {
            n.go(&inner, here);
            assert_eq!(
                n.at(&outer),
                there,
                "{fps} {start} {stretch}: out from {here}"
            );
            assert_eq!(n.at(&inner), here);
        }
    }
}

#[test]
fn a_time_outside_of_a_comp_is_at_its_end_and_does_not_come_back() {
    let mut n = Nest::new();
    let (outer, inner) = (n.comp(25), n.comp(25));
    let layer = n.show(&outer, &inner, 2);
    n.go(&outer, 25);
    assert_eq!(
        (n.at(&outer), n.at(&inner)),
        (25, 0),
        "a second before it begins"
    );
    n.enter(&layer);
    n.h.session().lock().sync(&n.h.stage);
    assert_eq!((n.at(&outer), n.at(&inner)), (25, 0), "in, and out again");
    n.go(&inner, 249);
    assert_eq!(n.at(&outer), 249, "its last frame");
}

#[test]
fn a_time_remapping_counts_on_the_way_in_alone() {
    let mut n = Nest::new();
    let (outer, inner) = (n.comp(25), n.comp(25));
    let layer = n.show(&outer, &inner, 2);
    for (attr, value) in [
        ("time_remap_enabled", Value::Bool(true)),
        ("time_remap", Value::Time(Time(ONE))),
    ] {
        n.set(&layer, attr, value);
    }
    n.go(&outer, 100);
    assert_eq!(n.at(&inner), 25);
    n.go(&inner, 50);
    assert_eq!(n.at(&outer), 100);
}

#[test]
fn three_levels_go_together_and_siblings_do_not() {
    let mut n = Nest::new();
    let (middle, deep, top) = (n.comp(25), n.comp(25), n.comp(25));
    n.show(&middle, &deep, 1);
    n.show(&top, &middle, 2);
    n.go(&top, 125);
    assert_eq!([&top, &middle, &deep].map(|c| n.at(c)), [125, 75, 50]);
    n.go(&deep, 100);
    assert_eq!([&top, &middle, &deep].map(|c| n.at(c)), [175, 125, 100]);
    // Another comp beside the deep one, and another one around it.
    let (beside, around) = (n.comp(25), n.comp(25));
    n.show(&middle, &beside, 0);
    n.show(&around, &deep, 0);
    n.go(&around, 10);
    assert_eq!(
        [&around, &deep, &middle, &beside].map(|c| n.at(c)),
        [10, 10, 125, 0]
    );
    n.go(&deep, 20);
    assert_eq!(
        [&around, &middle, &top, &beside].map(|c| n.at(c)),
        [20, 45, 95, 0]
    );
}

#[test]
fn of_two_layers_with_the_same_comp_the_one_it_was_opened_by_counts() {
    let mut n = Nest::new();
    let (outer, inner) = (n.comp(25), n.comp(25));
    let first = n.show(&outer, &inner, 1);
    let top = n.show(&outer, &inner, 3);
    n.go(&outer, 100);
    assert_eq!(n.at(&inner), 25, "the topmost, unless one was opened");
    n.enter(&first);
    assert_eq!((n.at(&outer), n.at(&inner)), (100, 75));
    n.go(&inner, 76);
    assert_eq!(n.at(&outer), 101);
    n.enter(&top);
    assert_eq!((n.at(&outer), n.at(&inner)), (101, 26));
    n.go(&inner, 27);
    assert_eq!(n.at(&outer), 102);
}

#[test]
fn with_the_preference_off_only_an_opened_comp_goes_along() {
    let mut n = Nest::new();
    let (outer, inner) = (n.comp(25), n.comp(25));
    let layer = n.show(&outer, &inner, 2);
    n.h.session().lock().go_together(false);
    n.go(&outer, 150);
    assert_eq!(n.at(&inner), 0);
    n.enter(&layer);
    assert_eq!(n.at(&inner), 100);
    n.go(&inner, 75);
    assert_eq!(n.at(&outer), 150);
    // What was moved before does not follow later.
    n.h.session().lock().go_together(true);
    n.h.session().lock().sync(&n.h.stage);
    assert_eq!(n.at(&outer), 150);
}

#[test]
fn the_times_a_project_was_left_with_stay() {
    let mut n = Nest::new();
    let (outer, inner) = (n.comp(25), n.comp(25));
    n.show(&outer, &inner, 2);
    let info = |c: &PrimPath| query::comp_info(&n.h.stage, c).unwrap();
    let session = n.h.session();
    let mut s = session.lock();
    s.set_time(&info(&outer), Time(6 * ONE));
    s.set_time(&info(&inner), Time(ONE));
    s.times_restored();
    s.sync(&n.h.stage);
    assert_eq!((s.time(&outer), s.time(&inner)), (Time(6 * ONE), Time(ONE)));
}

/// Ten pre-comp layers whose time remapping loops by an expression, in a comp of 300 layers.
fn looping() -> (Nest, PrimPath, Vec<PrimPath>) {
    let mut n = Nest::new();
    let outer = n.comp(25);
    let mut layers = Vec::new();
    for _ in 0..10 {
        let inner = n.comp(25);
        let layer = n.show(&outer, &inner, 0);
        // From 0 to 1 s in the first two seconds; no key at the end.
        let on = json!({"layers": [layer], "enabled": true});
        n.h.run("layer.time_remap", on);
        let value = json!({"type": "time", "value": ONE});
        let key = json!({"path": layer, "attr": "time_remap", "time": 2 * ONE, "value": value});
        n.h.run("attr.set_at", key);
        let end = query::comp_info(&n.h.stage, &inner).unwrap().duration;
        let last = json!({"path": layer, "attr": "time_remap", "time": end});
        n.h.run("key.delete", json!({"keys": [last]}));
        n.h.run(
            "attr.set_expression",
            json!({"path": layer, "attr": "time_remap", "source": "loopOut()"}),
        );
        layers.push(layer);
    }
    for _ in 0..290 {
        n.h.run("layer.create", json!({"comp": outer, "kind": "solid"}));
    }
    (n, outer, layers)
}

#[test]
fn a_time_remapping_with_an_expression_is_worked_out() {
    let (n, outer, layers) = looping();
    let inner = query::precomp_source(&n.h.stage, &layers[3]).unwrap();
    // Two seconds that show one, again and again: at 2.4 s as at 0.4 s, frame 5.
    for (there, here) in [(10, 5), (60, 5), (110, 5), (30, 15)] {
        n.go(&outer, there);
        assert_eq!(n.at(&inner), here, "{there}");
    }
}

/// What the ten of [`looping`] cost at every frame the time is dragged over:
/// `cargo test --release -p bae-ui-motion --lib -- --ignored --nocapture moving_the_time`.
#[test]
#[ignore = "benchmark"]
fn moving_the_time_over_looping_precomps() {
    let (n, outer, layers) = looping();
    let time = |mut go: Box<dyn FnMut(i64) + '_>| {
        let mut all: Vec<f64> = (0..200)
            .map(|frame| {
                let start = std::time::Instant::now();
                go(frame);
                start.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        let first = all[0];
        all.sort_by(f64::total_cmp);
        format!(
            "{:.3} ms, the first {first:.3} ms, at most {:.3} ms",
            all[100], all[199]
        )
    };
    println!(
        "looping, kept: {}",
        time(Box::new(|frame| n.go(&outer, frame)))
    );
    // An evaluator of its own for each layer and frame.
    let anew = |frame: i64| {
        for layer in &layers {
            let at = FrameRate::FPS_25.frame_to_time(frame);
            let mut eval = bae_anim::Evaluator::new();
            let value = eval.evaluate_attribute(&n.h.stage, layer, "time_remap", at);
            std::hint::black_box(value.unwrap());
        }
    };
    println!("looping, anew: {}", time(Box::new(anew)));
}

/// What it costs to move the time in a project of 401 comps in three levels, each with 30 more
/// layers: `cargo test --release -p bae-ui-motion --lib -- --ignored --nocapture moving_the_time`.
#[test]
#[ignore = "benchmark"]
fn moving_the_time_in_four_hundred_nested_comps() {
    let mut n = Nest::new();
    let top = n.comp(25);
    let mut leaf = top.clone();
    for start in 0..20 {
        let middle = n.comp(30);
        n.show(&top, &middle, start % 5);
        for start in 0..19 {
            leaf = n.comp(24);
            n.show(&middle, &leaf, start % 5);
        }
    }
    let comps = query::comps(&n.h.stage);
    for comp in &comps {
        for _ in 0..30 {
            let params = json!({"comp": comp, "kind": "solid"});
            n.h.run("layer.create", params);
        }
    }
    let ms = |n: &Nest, comp: &PrimPath, frame: i64| {
        let start = std::time::Instant::now();
        n.go(comp, frame);
        start.elapsed().as_secs_f64() * 1e3
    };
    println!("{} comps", comps.len());
    println!("the first after an edit: {:.2} ms", ms(&n, &top, 1));
    for (name, comp) in [
        ("in the comp around all", &top),
        ("in one deep inside", &leaf),
    ] {
        let mut all: Vec<f64> = (0..100).map(|f| ms(&n, comp, f)).collect();
        all.sort_by(f64::total_cmp);
        println!("{name}: {:.3} ms, at most {:.3} ms", all[50], all[99]);
    }
}
