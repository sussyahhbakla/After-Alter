//! Two people who make layers of the same name at once: each one's undo and
//! redo are of their own, and both see the same project.

use bae_model::{AuthorId, CommandRegistry, PrimPath, Stage, SublayerId, Value};
use bae_motion::query;
use serde_json::{Value as Json, json};

struct Person {
    stage: Stage,
    reg: CommandRegistry,
    author: AuthorId,
}

fn root() -> SublayerId {
    SublayerId::root()
}

impl Person {
    fn new(name: &str) -> Self {
        let mut reg = CommandRegistry::with_builtins();
        bae_motion::register_commands(&mut reg);
        Person {
            stage: Stage::new(),
            reg,
            author: AuthorId::new(&format!("user:{name}")).unwrap(),
        }
    }

    fn run(&mut self, id: &str, p: Json) -> Json {
        let out = self.reg.execute(&mut self.stage, &self.author, id, p);
        out.unwrap_or_else(|e| panic!("{id}: {e}")).output
    }

    fn takes(&mut self, other: &Person) {
        let has = self.stage.sublayer(&root()).unwrap().version();
        let layer = other.stage.sublayer(&root()).unwrap();
        let update = layer.export_updates(&has).unwrap();
        self.stage.import_updates(&root(), &update).unwrap();
    }

    fn text(&self) -> String {
        serde_json::to_string_pretty(&self.stage.flatten()).unwrap()
    }

    /// Each layer with whose it is (its `comment`).
    fn layers(&self, comp: &PrimPath) -> Vec<(String, String)> {
        bae_motion::query::comp_layers(&self.stage, comp)
            .iter()
            .map(|p| {
                let v = self.stage.prim(p).unwrap();
                let whose = v
                    .value("comment")
                    .and_then(|v| v.as_str().map(str::to_owned));
                (p.name().to_owned(), whose.unwrap_or_default())
            })
            .collect()
    }
}

fn exchange(a: &mut Person, b: &mut Person) {
    a.takes(b);
    b.takes(a);
}

#[test]
fn concurrent_puppet_pins_have_the_same_front_order_for_both_editors() {
    let (mut a, mut b) = (Person::new("a"), Person::new("b"));
    let comp = a.run(
        "comp.create",
        json!({"width": 320, "height": 240, "fps": 25}),
    )["path"]
        .clone();
    let layer = a.run(
        "layer.create",
        json!({"comp": comp, "kind": "solid", "name": "Card"}),
    )["path"]
        .clone();
    let add = |who: &mut Person, y: i32| {
        who.run("puppet.add_pin", json!({"layer": layer, "at": [40, y]}))
    };
    let effect: PrimPath = serde_json::from_value(add(&mut a, 20)["effect"].clone()).unwrap();
    exchange(&mut a, &mut b);
    add(&mut a, 80);
    add(&mut b, 160);
    exchange(&mut a, &mut b);
    let order = |who: &Person| {
        bae_motion::puppet::pins_of(&who.stage, &effect)
            .iter()
            .map(|p| {
                let v = who.stage.prim(p).unwrap();
                let Some(Value::Vec2([_, y])) = v.value("rest") else {
                    panic!("no pin location")
                };
                *y as i32
            })
            .collect::<Vec<_>>()
    };
    let first = order(&a);
    assert_eq!(first, order(&b));
    assert!(
        first == [80, 160, 20] || first == [160, 80, 20],
        "{first:?}"
    );
    assert_eq!(a.text(), b.text());
}

/// A null and a solid parented to it, called the same whoever makes them.
fn null_and_solid(who: &mut Person, comp: &PrimPath, whose: &str, red: f64) {
    let mut make = |kind: &str| {
        let made = who.run(
            "layer.create",
            json!({"comp": comp, "kind": kind, "name": kind, "color": [red, 0.0, 0.0, 1.0]}),
        );
        let path = made["path"].clone();
        let value = json!({"type": "string", "value": whose});
        who.run(
            "attr.set",
            json!({"path": path, "attr": "comment", "value": value}),
        );
        path
    };
    let (parent, child) = (make("null"), make("solid"));
    who.run(
        "layer.set_parent",
        json!({"layers": [child], "parent": parent}),
    );
}

/// Two people make layers of the same name at once: each one's undo and redo
/// are of their own layers, and after every exchange both see the same.
#[test]
fn undo_after_the_same_names_at_once_is_of_ones_own() {
    // Whose layers come first is up to their documents' numbers.
    for round in 0..8 {
        let (mut a, mut b) = (Person::new("a"), Person::new("b"));
        let film = json!({"width": 64, "height": 36, "fps": 30, "name": "Film"});
        let comp = a.run("comp.create", film)["path"].clone();
        let comp: PrimPath = serde_json::from_value(comp).unwrap();
        a.run(
            "layer.create",
            json!({"comp": comp, "kind": "solid", "name": "first"}),
        );
        exchange(&mut a, &mut b);
        null_and_solid(&mut a, &comp, "a", 1.0);
        null_and_solid(&mut b, &comp, "b", 0.0);
        let whose = |p: &Person| -> Vec<String> {
            let mut l: Vec<_> = p.layers(&comp).into_iter().map(|(_, w)| w).collect();
            l.sort();
            l
        };
        let same = |a: &Person, b: &Person, when: &str| {
            assert_eq!(a.text(), b.text(), "{when}, round {round}");
        };
        exchange(&mut a, &mut b);
        same(&a, &b, "both made");
        for _ in 0..5 {
            a.stage.undo(&a.author.clone()).unwrap();
        }
        assert_eq!(whose(&a), ["", "b", "b"], "round {round}");
        exchange(&mut a, &mut b);
        same(&a, &b, "a's undone");
        for _ in 0..5 {
            a.stage.redo(&a.author.clone()).unwrap();
        }
        assert_eq!(whose(&a), ["", "a", "a", "b", "b"], "round {round}");
        exchange(&mut a, &mut b);
        same(&a, &b, "a's redone");
        for _ in 0..5 {
            b.stage.undo(&b.author.clone()).unwrap();
        }
        assert_eq!(whose(&b), ["", "a", "a"], "round {round}");
        exchange(&mut a, &mut b);
        same(&a, &b, "b's undone");
        for _ in 0..5 {
            a.stage.undo(&a.author.clone()).unwrap();
        }
        assert_eq!(whose(&a), [""], "round {round}");
        exchange(&mut a, &mut b);
        same(&a, &b, "all undone");
    }
}

/// A film with one layer, open at two people's.
fn film() -> (Person, Person, Json, Json) {
    let (mut a, mut b) = (Person::new("a"), Person::new("b"));
    let film = json!({"width": 64, "height": 36, "fps": 30, "name": "Film"});
    let comp = a.run("comp.create", film)["path"].clone();
    let layer = json!({"comp": comp, "kind": "shape", "name": "L"});
    let layer = a.run("layer.create", layer)["path"].clone();
    exchange(&mut a, &mut b);
    (a, b, comp, layer)
}

/// Commands that put something into a folder made for the first of its kind.
fn firsts(comp: &Json, layer: &Json) -> Vec<(&'static str, Json, &'static str)> {
    let rect = [0.0, 0.0, 9.0, 9.0];
    vec![
        (
            "layer.create",
            json!({"comp": comp, "kind": "solid"}),
            bae_motion::query::SOLIDS_FOLDER,
        ),
        (
            "mask.create",
            json!({"layer": layer, "kind": "rect", "rect": rect}),
            "/comps/Film/layers/L/masks",
        ),
        (
            "marker.add",
            json!({"owner": layer, "time": 0}),
            "/comps/Film/layers/L/markers",
        ),
        (
            "marker.add",
            json!({"owner": comp, "time": 0}),
            "/comps/Film/markers",
        ),
    ]
}

/// Two people each put the first of something into the same place at once:
/// both things are there for both, and undo takes only one's own away.
#[test]
fn the_first_of_something_at_once_is_in_one_folder() {
    let (_, _, comp, layer) = film();
    for (id, params, folder) in firsts(&comp, &layer) {
        let folder = PrimPath::new(folder).unwrap();
        // Whose folder it becomes is up to their documents' numbers.
        for round in 0..6 {
            let (mut a, mut b, ..) = film();
            a.run(id, params.clone());
            b.run(id, params.clone());
            for _ in 0..3 {
                exchange(&mut a, &mut b);
            }
            let what = format!("{id} in {folder}, round {round}");
            assert_eq!(a.stage.children(&folder).len(), 2, "{what}");
            assert_eq!(a.text(), b.text(), "{what}");
            let beside = a.stage.children(&folder.parent().unwrap());
            let like_it = |p: &&PrimPath| p.name().starts_with(folder.name());
            assert_eq!(beside.iter().filter(like_it).count(), 1, "{what}");
            a.stage.undo(&a.author.clone()).unwrap();
            for _ in 0..3 {
                exchange(&mut a, &mut b);
            }
            assert_eq!(a.stage.children(&folder).len(), 1, "{what}, undone");
            assert_eq!(a.text(), b.text(), "{what}, undone");
            a.stage.redo(&a.author.clone()).unwrap();
            for _ in 0..3 {
                exchange(&mut a, &mut b);
            }
            assert_eq!(a.stage.children(&folder).len(), 2, "{what}, redone");
            assert_eq!(a.text(), b.text(), "{what}, redone");
        }
    }
}

/// Both have closed the project before they saw the other's: whoever opens it
/// next puts the two folders into one. Two people may do that at once.
#[test]
fn folders_left_by_people_who_are_gone_are_joined() {
    let (_, _, comp, layer) = film();
    for (id, params, folder) in firsts(&comp, &layer) {
        let folder = PrimPath::new(folder).unwrap();
        for round in 0..6 {
            let (mut a, mut b, ..) = film();
            a.run(id, params.clone());
            b.run(id, params.clone());
            let what = format!("{id} in {folder}, round {round}");
            let mut later = [Person::new("c"), Person::new("d")];
            for who in &mut later {
                who.takes(&a);
                who.takes(&b);
                assert!(who.stage.has_twins(), "{what}");
                assert_eq!(who.stage.children(&folder).len(), 1, "{what}");
                assert!(who.stage.join_left_twins().is_some(), "{what}");
                assert_eq!(who.stage.children(&folder).len(), 2, "{what}");
                assert!(!who.stage.has_twins(), "{what}");
                assert!(who.stage.join_left_twins().is_none(), "{what}");
            }
            let [c, d] = &mut later;
            exchange(c, d);
            exchange(c, d);
            assert_eq!(c.text(), d.text(), "{what}");
            assert_eq!(c.stage.children(&folder).len(), 2, "{what}");
            let beside = c.stage.children(&folder.parent().unwrap());
            let like_it = |p: &&PrimPath| p.name().starts_with(folder.name());
            assert_eq!(beside.iter().filter(like_it).count(), 1, "{what}");
            // One of the two is back.
            for _ in 0..3 {
                exchange(&mut a, c);
            }
            assert_eq!(a.text(), c.text(), "{what}, back");
            assert_eq!(a.stage.children(&folder).len(), 2, "{what}, back");
        }
    }
}

/// Undoing the step that made a folder leaves what somebody else has put in.
#[test]
fn undoing_the_first_of_something_leaves_the_others() {
    let (mut a, mut b, comp, layer) = film();
    for (id, params, folder) in firsts(&comp, &layer) {
        let folder = PrimPath::new(folder).unwrap();
        a.run(id, params.clone());
        exchange(&mut a, &mut b);
        b.run(id, params);
        exchange(&mut a, &mut b);
        a.stage.undo(&a.author.clone()).unwrap();
        exchange(&mut a, &mut b);
        assert_eq!(b.stage.children(&folder).len(), 1, "{id} in {folder}");
        assert_eq!(a.text(), b.text(), "{id} in {folder}");
    }
}

/// Neither does it take away what somebody else puts in meanwhile, which has
/// not arrived yet.
#[test]
fn undoing_the_first_of_something_leaves_what_is_on_its_way() {
    let (_, _, comp, layer) = film();
    for (id, params, folder) in firsts(&comp, &layer) {
        let folder = PrimPath::new(folder).unwrap();
        let (mut a, mut b, ..) = film();
        a.stage.set_names_apart(true);
        b.stage.set_names_apart(true);
        a.run(id, params.clone());
        exchange(&mut a, &mut b);
        b.run(id, params);
        a.stage.undo(&a.author.clone()).unwrap();
        assert!(a.stage.children(&folder).is_empty(), "{id} in {folder}");
        exchange(&mut a, &mut b);
        assert_eq!(b.stage.children(&folder).len(), 1, "{id} in {folder}");
        assert_eq!(a.text(), b.text(), "{id} in {folder}");
        a.stage.redo(&a.author.clone()).unwrap();
        exchange(&mut a, &mut b);
        assert_eq!(b.stage.children(&folder).len(), 2, "{id} in {folder}");
        assert_eq!(a.text(), b.text(), "{id} in {folder}");
    }
}

/// Layers made at once under one name keep to their own: what a layer refers
/// to by path (its solid, its parent, its matte) is what its maker chose. The
/// names people see are the same as ever.
#[test]
fn what_is_made_at_once_refers_to_its_own() {
    for round in 0..6 {
        let (mut a, mut b, comp, _) = film();
        let comp = PrimPath::new(comp.as_str().unwrap()).unwrap();
        for (who, whose, red) in [(&mut a, "a", 1.0), (&mut b, "b", 0.0)] {
            who.stage.set_names_apart(true);
            null_and_solid(who, &comp, whose, red);
        }
        for _ in 0..3 {
            exchange(&mut a, &mut b);
        }
        assert_eq!(a.text(), b.text(), "round {round}");
        let layers = a.layers(&comp);
        assert_eq!(layers.len(), 5, "{layers:?}");
        for (whose, red) in [("a", 1.0), ("b", 0.0)] {
            let own = |path: &PrimPath| {
                let v = a.stage.prim(path).unwrap();
                v.value("comment")
                    .and_then(|v| v.as_str().map(str::to_owned))
            };
            let solids: Vec<_> = bae_motion::query::comp_layers(&a.stage, &comp)
                .into_iter()
                .filter(|l| own(l).as_deref() == Some(whose))
                .filter(|l| bae_motion::query::display_name_of(&a.stage, l) == "solid")
                .collect();
            let [solid] = &solids[..] else {
                panic!("{solids:?}");
            };
            let v = a.stage.prim(solid).unwrap();
            let to = |attr: &str| v.value(attr).and_then(Value::as_prim_ref).cloned();
            assert_eq!(
                own(&to("parent").unwrap()).as_deref(),
                Some(whose),
                "round {round}"
            );
            let color = a.stage.prim(&to("source").unwrap()).unwrap();
            let color = color.value("solid_color").cloned();
            assert_eq!(
                color,
                Some(Value::Color([red, 0.0, 0.0, 1.0])),
                "round {round}"
            );
        }
    }
}

/// Both people's agents propose something for the first time at once: each
/// makes the way to it in the one layer their proposals are in, and both change
/// one layer. All of it is where it belongs, for both, and one agent's step is
/// taken back without the other's.
#[test]
fn first_proposals_at_once_are_all_there() {
    let proposal = SublayerId::new("agent/claude").unwrap();
    let agent = AuthorId::new("agent:claude").unwrap();
    // Whose way it becomes is up to their documents' numbers.
    for round in 0..8 {
        let (mut a, mut b, comp, layer) = film();
        for who in [&mut a, &mut b] {
            who.stage.create_sublayer(proposal.clone(), 0).unwrap();
            who.stage.set_names_apart(true);
        }
        let propose = |who: &mut Person, id: &str, p: Json| {
            who.stage.set_edit_target(&proposal).unwrap();
            who.reg.execute(&mut who.stage, &agent, id, p).unwrap();
            who.stage.set_edit_target(&root()).unwrap();
        };
        let float = |attr: &str, value: f64| json!({"path": layer, "attr": attr, "value": {"type": "float", "value": value}});
        let share = |a: &mut Person, b: &mut Person| {
            let take = |to: &mut Person, from: &Person| {
                let has = to.stage.sublayer(&proposal).unwrap().version();
                let from = from.stage.sublayer(&proposal).unwrap();
                let update = from.export_updates(&has).unwrap();
                to.stage.import_updates(&proposal, &update).unwrap();
            };
            for _ in 0..3 {
                exchange(a, b);
                take(a, b);
                take(b, a);
            }
            assert_eq!(a.text(), b.text(), "round {round}");
        };
        let new = |name: &str| json!({"comp": comp, "kind": "solid", "name": name});
        propose(&mut a, "attr.set", float("transform:opacity", 40.0));
        propose(&mut a, "layer.create", new("from a"));
        propose(&mut b, "attr.set", float("transform:rotation", 9.0));
        propose(&mut b, "attr.set", float("transform:opacity", 60.0));
        propose(&mut b, "layer.create", new("from b"));
        share(&mut a, &mut b);
        let comp: PrimPath = serde_json::from_value(comp).unwrap();
        let layer: PrimPath = serde_json::from_value(layer.clone()).unwrap();
        let names = |who: &Person| {
            let layers = bae_motion::query::comp_layers(&who.stage, &comp);
            let mut names: Vec<_> = (layers.iter())
                .map(|l| bae_motion::query::display_name_of(&who.stage, l))
                .filter(|name| name.starts_with("from"))
                .collect();
            names.sort();
            names
        };
        assert_eq!(names(&a), ["from a", "from b"], "round {round}");
        let view = a.stage.prim(&layer).unwrap();
        let value = |attr: &str| view.value(attr).and_then(Value::as_f64);
        assert_eq!(value("transform:rotation"), Some(9.0), "round {round}");
        let opacity = value("transform:opacity").unwrap();
        assert!([40.0, 60.0].contains(&opacity), "round {round}: {opacity}");
        let solids = PrimPath::new(bae_motion::query::SOLIDS_FOLDER).unwrap();
        assert!(a.stage.children(&solids).len() >= 2, "round {round}");
        assert_eq!(
            a.stage.children(&PrimPath::root()).len(),
            2,
            "round {round}"
        );

        a.stage.undo(&agent).unwrap();
        share(&mut a, &mut b);
        assert_eq!(names(&b), ["from b"], "round {round}, undone");
    }
}

const OPACITY: &str = "transform:opacity";
const ROTATION: &str = "transform:rotation";
const HALF: &str = "thisComp.layer(\"Old\").transform.opacity/2";
const THIRD: &str = "thisComp.layer(\"Old\").transform.opacity/3";

/// A comp with a layer called “Old” and one, “Reader”, whose opacity reads the other's, open at
/// two people's.
struct Named {
    a: Person,
    b: Person,
    comp: Json,
    old: Json,
    reader: Json,
}

impl Named {
    fn new() -> Self {
        let (mut a, mut b) = (Person::new("a"), Person::new("b"));
        let film = json!({"width": 64, "height": 36, "fps": 30, "name": "Film"});
        let comp = a.run("comp.create", film)["path"].clone();
        let [old, reader] = ["Old", "Reader"].map(|name| {
            let layer = json!({"comp": comp, "kind": "solid", "name": name});
            a.run("layer.create", layer)["path"].clone()
        });
        a.says(&reader, OPACITY, Some(HALF));
        exchange(&mut a, &mut b);
        for who in [&mut a, &mut b] {
            who.stage.set_names_apart(true);
        }
        Named {
            a,
            b,
            comp,
            old,
            reader,
        }
    }

    /// Everything that was said comes to both, and what they make of it.
    fn exchange(&mut self) {
        for _ in 0..3 {
            exchange(&mut self.a, &mut self.b);
        }
        assert_eq!(self.a.text(), self.b.text());
    }

    /// Both see these expressions, and none has an error.
    fn both_see(&self, when: &str, expected: &[(&Json, &str, Option<&str>)]) {
        for (who, name) in [(&self.a, "a"), (&self.b, "b")] {
            for (layer, attr, source) in expected {
                assert_eq!(who.said(layer, attr).as_deref(), *source, "{when}, {name}");
                let path = path(layer);
                let fails = bae_anim::expression_fails(&who.stage, &path, attr);
                assert!(!fails, "{when}, {name}: {source:?} has an error");
            }
            assert!(!who.stage.has_twins(), "{when}, {name}: something is left");
        }
    }
}

fn path(json: &Json) -> PrimPath {
    serde_json::from_value(json.clone()).unwrap()
}

impl Person {
    fn says(&mut self, layer: &Json, attr: &str, source: Option<&str>) {
        self.run(
            "attr.set_expression",
            json!({"path": layer, "attr": attr, "source": source}),
        );
    }

    fn said(&self, layer: &Json, attr: &str) -> Option<String> {
        let view = self.stage.prim(&path(layer)).expect("it is there");
        let spec = view.attr(attr)?;
        Some(spec.expression.as_ref()?.source.clone())
    }

    fn names(&mut self, layer: &Json, name: &str) {
        self.run("layer.set_name", json!({"layer": layer, "name": name}));
    }

    fn undo(&mut self) {
        self.stage.undo(&self.author.clone()).expect("a step");
    }

    fn redo(&mut self) {
        self.stage.redo(&self.author.clone()).expect("a step");
    }

    /// Edits that make this one's next ones the later ones, whatever the clock says.
    fn is_later(&mut self, comp: &Json) {
        for n in 0..400 {
            // (The same again would be no edit.)
            let value = json!({"type": "int", "value": n % 2});
            self.run(
                "attr.set",
                json!({"path": comp, "attr": "label", "value": value}),
            );
        }
    }
}

fn new_name(source: &str) -> String {
    source.replace("\"Old\"", "\"New\"")
}

/// One renames a layer while the other writes in an expression that names it, and in others:
/// whoever's edit is the later one, all that was written stays and nothing has an error. So it
/// is when either takes theirs back.
#[test]
fn a_rename_and_an_edit_of_the_expression_that_names_it_at_once() {
    for a_is_later in [true, false] {
        let mut n = Named::new();
        let when = |what: &str| format!("{what}, the rename is the later one: {a_is_later}");
        match a_is_later {
            true => n.a.is_later(&n.comp),
            false => n.b.is_later(&n.comp),
        }
        n.a.names(&n.old, "New");
        assert_eq!(n.a.said(&n.reader, OPACITY), Some(new_name(HALF)));
        // Another of the layer's, one of a new layer's, and that very one.
        n.b.says(&n.reader, ROTATION, Some(HALF));
        let more = json!({"comp": n.comp, "kind": "null", "name": "More"});
        let more = n.b.run("layer.create", more)["path"].clone();
        n.b.says(&more, OPACITY, Some(THIRD));
        n.b.says(&n.reader, OPACITY, Some(THIRD));
        let (half, third) = (new_name(HALF), new_name(THIRD));
        n.a.takes(&n.b);
        let stays = if a_is_later { &half } else { THIRD };
        assert_eq!(n.a.said(&n.reader, OPACITY).as_deref(), Some(stays));
        n.exchange();
        let reader = n.reader.clone();
        let all = [
            (&reader, OPACITY, Some(third.as_str())),
            (&reader, ROTATION, Some(half.as_str())),
            (&more, OPACITY, Some(third.as_str())),
        ];
        n.both_see(&when("both did it"), &all);

        // b takes the last back: what it was, with the name of now.
        n.b.undo();
        n.exchange();
        let before = [(&reader, OPACITY, Some(half.as_str())), all[1], all[2]];
        n.both_see(&when("b's undone"), &before);
        n.b.redo();
        n.exchange();
        n.both_see(&when("b's redone"), &all);

        // a takes the rename back: b's expressions stay b's.
        n.a.undo();
        n.exchange();
        let old = [
            (&reader, OPACITY, Some(THIRD)),
            (&reader, ROTATION, Some(HALF)),
            (&more, OPACITY, Some(THIRD)),
        ];
        n.both_see(&when("a's undone"), &old);
        n.a.redo();
        n.exchange();
        n.both_see(&when("a's redone"), &all);
    }
}

/// The same when a text layer takes its name from what is typed, letter after letter, and the
/// other one goes on writing meanwhile.
#[test]
fn typing_and_an_expression_that_names_the_text_at_once() {
    for a_is_later in [true, false] {
        let mut n = Named::new();
        let text = json!({"comp": n.comp, "text": "H", "position": [0, 0]});
        let text = n.a.run("text.create", text)["path"].clone();
        let says =
            |name: &str, by: u32| format!("thisComp.layer(\"{name}\").transform.opacity/{by}");
        n.a.says(&n.reader, OPACITY, Some(&says("H", 2)));
        n.exchange();
        if a_is_later {
            n.a.is_later(&n.comp);
        }
        for (i, typed) in ["He", "Hel", "Hell", "Hello"].into_iter().enumerate() {
            n.a.run("text.set_text", json!({"layer": text, "text": typed}));
            // (What b sees named so is what came last.)
            let shown = query::display_name_of(&n.b.stage, &path(&text));
            let by = 3 + u32::try_from(i).unwrap();
            n.b.says(&n.reader, OPACITY, Some(&says(&shown, by)));
            // Theirs cross: each has the other's from before this.
            match i % 2 {
                0 => n.b.takes(&n.a),
                _ => n.a.takes(&n.b),
            }
        }
        n.exchange();
        let last = says("Hello", 6);
        let when = format!("a is the later one: {a_is_later}");
        n.both_see(&when, &[(&n.reader, OPACITY, Some(last.as_str()))]);
    }
}

/// Whoever wrote the expression is gone before the rename comes to them: the one who is still
/// there puts it right, a while later, and so does somebody else who has both.
#[test]
fn a_rename_that_crossed_the_edit_of_somebody_who_is_gone() {
    for a_is_later in [true, false] {
        let mut n = Named::new();
        let mut c = Person::new("c");
        c.takes(&n.a);
        c.stage.set_names_apart(true);
        match a_is_later {
            true => n.a.is_later(&n.comp),
            false => n.b.is_later(&n.comp),
        }
        n.a.names(&n.old, "New");
        n.b.says(&n.reader, OPACITY, Some(THIRD));
        n.b.says(&n.reader, ROTATION, Some(HALF));
        c.takes(&n.b);
        c.takes(&n.a);
        n.a.takes(&n.b);
        assert!(n.a.stage.has_twins());
        assert!(n.a.stage.join_left_twins().is_some());
        assert_eq!(n.a.said(&n.reader, OPACITY), Some(new_name(THIRD)));
        assert_eq!(n.a.said(&n.reader, ROTATION), Some(new_name(HALF)));
        assert!(!n.a.stage.has_twins(), "only once");
        // Somebody who sees both only knows of the one that has an error.
        assert!(c.stage.has_twins());
        c.stage.join_left_twins();
        assert_eq!(c.said(&n.reader, ROTATION), Some(new_name(HALF)));
        for _ in 0..3 {
            exchange(&mut n.a, &mut c);
        }
        assert_eq!(n.a.text(), c.text());
        assert_eq!(c.said(&n.reader, OPACITY), Some(new_name(THIRD)));
    }
}

/// What a rename leaves on purpose stays when it comes to the others: a script's `layer.name`
/// changes no expressions (AE 26.2.1), and one that names another comp's layer is not meant.
#[test]
fn what_a_rename_leaves_is_left_by_the_others_too() {
    let mut n = Named::new();
    let quiet = json!({"layer": n.old, "name": "New", "expressions": false});
    n.a.run("layer.set_name", quiet);
    n.exchange();
    for who in [&n.a, &n.b] {
        assert_eq!(who.said(&n.reader, OPACITY).as_deref(), Some(HALF));
        assert!(!who.stage.has_twins());
    }

    let mut n = Named::new();
    let other = json!({"width": 64, "height": 36, "fps": 30, "name": "Other"});
    let other = n.a.run("comp.create", other)["path"].clone();
    let [_, reader] = ["Old", "Reader"].map(|name| {
        let layer = json!({"comp": other, "kind": "solid", "name": name});
        n.a.run("layer.create", layer)["path"].clone()
    });
    n.exchange();
    n.a.names(&n.old, "New");
    n.b.says(&reader, OPACITY, Some(THIRD));
    n.exchange();
    let half = new_name(HALF);
    let both = [
        (&reader, OPACITY, Some(THIRD)),
        (&n.reader, OPACITY, Some(half.as_str())),
    ];
    n.both_see("another comp's", &both);
}
