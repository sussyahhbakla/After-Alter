//! `text.create` (point and paragraph text in one step) and `text.set_text`
//! (characters replaced, style kept, keyframed when animated).

use bae_model::{
    AuthorId, CommandRegistry, PrimPath, Stage, SublayerId, TextDocument, Time, Value,
};
use bae_motion::query;
use serde_json::{Value as Json, json};

struct Fx {
    stage: Stage,
    reg: CommandRegistry,
    author: AuthorId,
}

fn p(v: &Json) -> PrimPath {
    PrimPath::new(v.as_str().unwrap()).unwrap()
}

impl Fx {
    fn new() -> Self {
        let mut reg = CommandRegistry::with_builtins();
        bae_motion::register_commands(&mut reg);
        Fx {
            stage: Stage::new(),
            reg,
            author: AuthorId::new("user:test").unwrap(),
        }
    }

    fn run(&mut self, id: &str, params: Json) -> Json {
        self.reg
            .execute(&mut self.stage, &self.author, id, params)
            .unwrap_or_else(|e| panic!("{id}: {e}"))
            .output
    }

    fn try_run(&mut self, id: &str, params: Json) -> Result<Json, String> {
        self.reg
            .execute(&mut self.stage, &self.author, id, params)
            .map(|o| o.output)
            .map_err(|e| e.to_string())
    }

    fn comp(&mut self) -> PrimPath {
        p(&self.run("comp.create", json!({"width": 640, "height": 360}))["path"])
    }

    fn doc(&self, layer: &PrimPath) -> TextDocument {
        match query::static_value(&self.stage.prim(layer).unwrap(), "text:source") {
            Some(Value::TextDocument(d)) => *d,
            other => panic!("{other:?}"),
        }
    }

    fn v3(&self, layer: &PrimPath, attr: &str) -> Option<Value> {
        query::static_value(&self.stage.prim(layer).unwrap(), attr)
    }
}

#[test]
fn point_and_paragraph_text_in_one_step() {
    let mut fx = Fx::new();
    let comp = fx.comp();
    let out = fx.run(
        "text.create",
        json!({"comp": comp, "text": "Hello\nWorld", "position": [100.0, 200.0]}),
    );
    let layer = p(&out["path"]);
    // Named after its first line.
    // (All of its text in one line: AE 26.2.1.)
    assert_eq!(query::display_name_of(&fx.stage, &layer), "Hello World");
    let d = fx.doc(&layer);
    assert_eq!(d.text, "Hello\nWorld");
    assert_eq!(d.style.font_size, bae_motion::text::DEFAULT_SIZE);
    assert_eq!(d.box_size, None);
    assert_eq!(
        fx.v3(&layer, "transform:position"),
        Some(Value::Vec3([100.0, 200.0, 0.0]))
    );
    assert_eq!(
        fx.v3(&layer, "transform:anchor_point"),
        Some(Value::Vec3([0.0, 0.0, 0.0]))
    );
    fx.stage.undo(&fx.author).unwrap();
    assert!(
        query::comp_layers(&fx.stage, &comp).is_empty(),
        "one undo step"
    );
    let out = fx.run(
        "text.create",
        json!({"comp": comp, "text": "Box", "position": [50.0, 60.0], "box_size": [200.0, -80.0],
               "font_size": 24.0, "name": "Title", "fill_color": [1.0, 0.0, 0.0, 1.0]}),
    );
    let layer = p(&out["path"]);
    assert_eq!(query::display_name_of(&fx.stage, &layer), "Title");
    let d = fx.doc(&layer);
    assert_eq!(d.box_size, Some([200.0, 80.0]));
    // AE 26: the layer sits at the box's center, the box offset by half.
    assert_eq!(d.box_position, Some([-100.0, -40.0]));
    assert_eq!(
        fx.v3(&layer, "transform:position"),
        Some(Value::Vec3([150.0, 100.0, 0.0]))
    );
    assert_eq!(d.style.font_size, 24.0);
    assert_eq!(d.style.fill_color, [1.0, 0.0, 0.0, 1.0]);
    // Empty text makes an empty text layer (AE keeps those).
    let out = fx.run(
        "text.create",
        json!({"comp": comp, "text": "", "position": [0.0, 0.0]}),
    );
    let empty = p(&out["path"]);
    assert_eq!(
        query::display_name_of(&fx.stage, &empty),
        "<empty text layer>"
    );
    assert_eq!(fx.doc(&empty).text, "");
}

/// `style` takes any of the style's fields: the font and size need not be
/// repeated there (the promo team's MCP calls sent `font` and `font_size`
/// beside `style: {"tracking": 40}` and were refused). Left out, they are
/// the defaults; given beside `style`, they win.
#[test]
fn a_style_needs_no_font_or_size() {
    let mut fx = Fx::new();
    let comp = fx.comp();
    let layer = p(&fx.run(
        "text.create",
        json!({"comp": comp, "text": "Wide", "position": [0.0, 100.0],
               "font": "Helvetica", "font_size": 48.0, "style": {"tracking": 40.0}}),
    )["path"]);
    let d = fx.doc(&layer);
    assert_eq!(
        (d.style.font.as_str(), d.style.font_size, d.style.tracking),
        ("Helvetica", 48.0, 40.0)
    );
    let layer = p(&fx.run(
        "text.create",
        json!({"comp": comp, "text": "Plain", "position": [0.0, 200.0],
               "style": {"tracking": 25.0, "fill_color": [1.0, 0.0, 0.0, 1.0]}}),
    )["path"]);
    let d = fx.doc(&layer);
    // (One that is there: a Linux without Arial has Liberation Sans, and both have a name for each style.)
    assert_eq!(d.style.font, bae_motion::text::default_font());
    let arial_is_there = bae_text::FontSystem::new()
        .postscript_name(bae_motion::text::DEFAULT_FONT)
        .is_some();
    let is_arial = d.style.font == bae_motion::text::DEFAULT_FONT;
    assert!(is_arial || !arial_is_there && cfg!(target_os = "linux"));
    // A family's name is stored as its PostScript name, where it is installed.
    fx.run(
        "text.set_style",
        json!({"layers": [layer], "style": {"font": "Arial"}}),
    );
    assert!(["ArialMT", "Arial"].contains(&fx.doc(&layer).style.font.as_str()));
    if bae_text::FontSystem::new()
        .postscript_name("Arial")
        .is_some()
    {
        assert_eq!(fx.doc(&layer).style.font, "ArialMT");
    }
    let d = fx.doc(&layer);
    assert_eq!(d.style.font_size, bae_motion::text::DEFAULT_SIZE);
    assert_eq!(
        (d.style.tracking, d.style.fill_color),
        (25.0, [1.0, 0.0, 0.0, 1.0])
    );
    // A style that sets them is used when nothing beside it does.
    let layer = p(&fx.run(
        "text.create",
        json!({"comp": comp, "text": "Set", "position": [0.0, 300.0],
               "style": {"font": "Courier", "font_size": 20.0}}),
    )["path"]);
    let d = fx.doc(&layer);
    assert_eq!(
        (d.style.font.as_str(), d.style.font_size),
        ("Courier", 20.0)
    );
    // A field of the wrong type is still refused.
    let err = fx
        .try_run(
            "text.create",
            json!({"comp": comp, "text": "Bad", "position": [0.0, 0.0],
                   "style": {"tracking": "wide"}}),
        )
        .unwrap_err();
    assert!(err.contains("style"), "{err}");
    // The tool's schema says so: nothing in `style` is required.
    let info = fx.reg.infos().find(|i| i.id == "text.create").unwrap();
    let schema = info.params_schema.to_string();
    assert!(schema.contains("tracking"), "{schema}");
    let style = &info.params_schema["properties"]["style"];
    let resolved = style
        .get("$ref")
        .or_else(|| {
            style["anyOf"]
                .as_array()
                .and_then(|a| a.iter().find_map(|s| s.get("$ref")))
        })
        .and_then(|r| r.as_str())
        .and_then(|r| r.rsplit('/').next())
        .map(|name| &info.params_schema["$defs"][name])
        .unwrap_or(style);
    assert!(resolved.get("required").is_none(), "{resolved}");
}

#[test]
fn set_text_keeps_the_style_and_keys_animated_text() {
    let mut fx = Fx::new();
    let comp = fx.comp();
    let layer = p(&fx.run(
        "text.create",
        json!({"comp": comp, "text": "One", "position": [0.0, 100.0], "font_size": 30.0}),
    )["path"]);
    let out = fx.run("text.set_text", json!({"layer": layer, "text": "Two"}));
    assert_eq!(out["changed"], true);
    let d = fx.doc(&layer);
    assert_eq!((d.text.as_str(), d.style.font_size), ("Two", 30.0));
    // Unchanged text is a no-op.
    assert_eq!(
        fx.run("text.set_text", json!({"layer": layer, "text": "Two"}))["changed"],
        false
    );
    fx.stage.undo(&fx.author).unwrap();
    assert_eq!(fx.doc(&layer).text, "One");
    // Animated Source Text: a keyframe at the time, the earlier one kept.
    fx.run(
        "attr.set_animated",
        json!({"path": layer, "attr": "text:source", "animated": true, "time": 0}),
    );
    let t = Time::from_seconds(1.0);
    fx.run(
        "text.set_text",
        json!({"layer": layer, "text": "Later", "time": t}),
    );
    let spec = query::attr_spec(&fx.stage, &layer, "text:source").unwrap();
    let texts: Vec<String> = spec
        .keyframes
        .values()
        .map(|k| match &k.value {
            Value::TextDocument(d) => d.text.clone(),
            _ => String::new(),
        })
        .collect();
    assert_eq!(texts, ["One", "Later"]);
    // Only text layers.
    let solid = p(&fx.run("layer.create", json!({"comp": comp, "kind": "solid"}))["path"]);
    assert!(
        fx.try_run("text.set_text", json!({"layer": solid, "text": "x"}))
            .is_err()
    );
}

#[test]
fn text_follows_a_mask_path() {
    let mut fx = Fx::new();
    let comp = fx.comp();
    let layer = p(&fx.run(
        "text.create",
        json!({"comp": comp, "text": "Hi", "position": [10.0, 10.0]}),
    )["path"]);
    let mask = fx.run(
        "mask.create",
        json!({"layer": layer, "kind": "ellipse", "position": [0.0, 0.0], "size": [100.0, 100.0]}),
    )["mask"]
        .clone();
    fx.run("text.set_path", json!({"layer": layer, "mask": mask}));
    assert_eq!(fx.v3(&layer, "text:path"), Some(Value::PrimRef(p(&mask))));
    // Its mode is None from then on, also once the text is off the path (AE 26.2.1).
    let none = Some(Value::Enum("none".into()));
    assert_eq!(fx.v3(&p(&mask), "mode"), none);
    // Another mask keeps the other Path Options; off its path the text has none
    // (AE 26.2.1).
    let margin = json!({"path": layer, "attr": "text:first_margin", "value": Value::Float(9.0)});
    fx.run("attr.set", margin);
    fx.run("text.set_path", json!({"layer": layer, "mask": mask}));
    assert_eq!(fx.v3(&layer, "text:first_margin"), Some(Value::Float(9.0)));
    fx.run("text.set_path", json!({"layer": layer, "mask": null}));
    assert_eq!(fx.v3(&layer, "text:path"), None);
    assert_eq!(fx.v3(&p(&mask), "mode"), none);
    let left = query::attr_spec(&fx.stage, &layer, "text:first_margin");
    assert!(left.is_none());
    // Only the layer's own masks.
    let other = p(&fx.run(
        "text.create",
        json!({"comp": comp, "text": "x", "position": [0.0, 0.0]}),
    )["path"]);
    assert!(
        fx.try_run("text.set_path", json!({"layer": other, "mask": mask}))
            .is_err()
    );
}

/// A text on `mask` as projects from before 0.2.9 have it: nothing says that the mode counts.
fn on_a_path_as_before(fx: &mut Fx) -> (PrimPath, PrimPath) {
    let comp = fx.comp();
    let text = json!({"comp": comp, "text": "Hi", "position": [10.0, 10.0]});
    let layer = p(&fx.run("text.create", text)["path"]);
    let mask =
        json!({"layer": layer, "kind": "ellipse", "position": [0.0, 0.0], "size": [100.0, 100.0]});
    let mask = p(&fx.run("mask.create", mask)["mask"]);
    let author = fx.author.clone();
    let on = [("text:path", Value::PrimRef(mask.clone()))];
    fx.stage
        .transact(&author, "as before", |tx| {
            for (attr, value) in on {
                tx.apply(bae_model::Op::SetValue {
                    path: layer.clone(),
                    attr: attr.into(),
                    value: Some(value),
                })?;
            }
            Ok::<_, bae_model::ModelError>(())
        })
        .unwrap();
    (layer, mask)
}

/// In a project from before 0.2.9 the mask a text goes along is None, whatever its mode says,
/// and is said to be. Whoever changes that mode, by whatever command, makes it count, in the
/// one step that undo takes back. (To what is written there already, too.)
#[test]
fn the_mode_of_a_texts_path_counts_from_its_next_change_on() {
    use bae_motion::text_path::{MASK_MODE, mask_mode};
    let add = Value::Enum("add".into());
    let set = json!({"attr": "mode", "value": add});
    let changes: [(&str, &str); 3] = [
        ("attr.set", ""),
        ("attr.set_at", "time"),
        ("attr.set_many", "edits"),
    ];
    for (command, kind) in changes {
        let mut fx = Fx::new();
        let (layer, mask) = on_a_path_as_before(&mut fx);
        assert_eq!(fx.v3(&mask, "mode"), Some(add.clone()));
        assert_eq!(mask_mode(&fx.stage, &mask), "none", "{command}");
        let mut params = set.clone();
        params["path"] = json!(mask);
        if !kind.is_empty() {
            params["time"] = json!(0);
        }
        if kind == "edits" {
            params = json!({"edits": [params]});
        }
        fx.run(command, params);
        assert_eq!(mask_mode(&fx.stage, &mask), "add", "{command}");
        let author = fx.author.clone();
        fx.stage.undo(&author).unwrap();
        assert_eq!(mask_mode(&fx.stage, &mask), "none", "{command}");
        let off = Some(Value::Bool(false));
        assert_eq!(fx.v3(&layer, MASK_MODE), off, "{command}");
    }
}

/// The same on a layer somebody else made (an agent proposes it), where one's first edit begins
/// with an entry of one's own: that is no new layer.
#[test]
fn a_texts_path_on_somebody_elses_layer() {
    use bae_motion::text_path::mask_mode;
    let theirs = |as_before: bool| {
        let mut fx = Fx::new();
        let proposal = SublayerId::new("agent/w").unwrap();
        fx.stage.create_sublayer(proposal.clone(), 0).unwrap();
        fx.stage.set_edit_target(&proposal).unwrap();
        fx.author = AuthorId::new("agent:w").unwrap();
        let (layer, mask) = on_a_path_as_before(&mut fx);
        if !as_before {
            fx.run("text.set_path", json!({"layer": layer, "mask": null}));
            let add = json!({"path": mask, "attr": "mode", "value": Value::Enum("add".into())});
            fx.run("attr.set", add);
        }
        fx.stage.set_edit_target(&SublayerId::root()).unwrap();
        fx.author = AuthorId::new("user:test").unwrap();
        (fx, layer, mask)
    };
    // Its mode, chosen as it is written there already, counts at once.
    let (mut fx, _, mask) = theirs(true);
    assert_eq!(mask_mode(&fx.stage, &mask), "none");
    let add = json!({"path": mask, "attr": "mode", "time": 0, "value": Value::Enum("add".into())});
    fx.run("attr.set_many", json!({"edits": [add]}));
    assert_eq!(mask_mode(&fx.stage, &mask), "add");
    // And their mask goes to None when the text is put on it.
    let (mut fx, layer, mask) = theirs(false);
    assert_eq!(mask_mode(&fx.stage, &mask), "add");
    fx.run("text.set_path", json!({"layer": layer, "mask": mask}));
    assert_eq!(fx.v3(&mask, "mode"), Some(Value::Enum("none".into())));
}

/// Chosen now, by `text.set_path` or by writing the attribute, the mask goes to None and its
/// mode counts; another one chosen, the one before stays None. All in one step.
#[test]
fn a_mask_chosen_as_a_texts_path_goes_to_none() {
    use bae_motion::text_path::{MASK_MODE, mask_mode};
    let mut fx = Fx::new();
    let (layer, first) = on_a_path_as_before(&mut fx);
    let mask =
        json!({"layer": layer, "kind": "rect", "position": [0.0, 0.0], "size": [50.0, 50.0]});
    let second = p(&fx.run("mask.create", mask)["mask"]);
    fx.run("text.set_path", json!({"layer": layer, "mask": second}));
    let none = Some(Value::Enum("none".into()));
    assert_eq!(fx.v3(&first, "mode"), none, "as it was drawn all the time");
    assert_eq!(fx.v3(&second, "mode"), none);
    assert_eq!(fx.v3(&layer, MASK_MODE), Some(Value::Bool(true)));
    let to = |fx: &mut Fx, path: &PrimPath, attr: &str, value: Value| {
        fx.run(
            "attr.set",
            json!({"path": path, "attr": attr, "value": value}),
        );
    };
    to(&mut fx, &second, "mode", Value::Enum("subtract".into()));
    assert_eq!(mask_mode(&fx.stage, &second), "subtract");
    // An agent writes the attribute itself.
    to(&mut fx, &first, "mode", Value::Enum("add".into()));
    to(&mut fx, &layer, "text:path", Value::PrimRef(first.clone()));
    assert_eq!(fx.v3(&first, "mode"), none);
    let author = fx.author.clone();
    fx.stage.undo(&author).unwrap();
    assert_eq!(mask_mode(&fx.stage, &first), "add");
    assert_eq!(fx.v3(&layer, "text:path"), Some(Value::PrimRef(second)));
}

#[test]
fn convert_orientation_preserves_source_text_keys_and_undo() {
    let mut fx = Fx::new();
    let comp = fx.comp();
    // (Less than half a frame away, it would be the same keyframe.)
    let later = bae_model::Time::ONE_SECOND;
    let layer = p(&fx.run(
        "text.create",
        json!({"comp":comp,"text":"中12","position":[0,0]}),
    )["path"]);
    fx.run(
        "attr.set_animated",
        json!({"path":layer,"attr":"text:source","animated":true,"time":0}),
    );
    fx.run(
        "text.set_text",
        json!({"layer":layer,"text":"日12","time":later}),
    );
    fx.run("text.set_style",json!({"layers":[layer],"time":later,"range":{"start":1,"end":3},"style":{"baseline_direction":"tate_chu_yoko"}}));
    let before = query::attr_spec(&fx.stage, &layer, "text:source")
        .unwrap()
        .clone();
    fx.run(
        "text.convert_orientation",
        json!({"layers":[layer],"orientation":"vertical"}),
    );
    let after = query::attr_spec(&fx.stage, &layer, "text:source").unwrap();
    assert_eq!(before.keyframes.len(), 2);
    for (time, key) in &before.keyframes {
        let Value::TextDocument(mut expected) = key.value.clone() else {
            panic!("text key")
        };
        expected.line_orientation = bae_model::LineOrientation::Vertical;
        assert_eq!(after.keyframes[time].value, Value::TextDocument(expected));
    }
    fx.stage.undo(&fx.author).unwrap();
    assert_eq!(
        query::attr_spec(&fx.stage, &layer, "text:source"),
        Some(&before)
    );
}

/// New text takes the Character and Paragraph panels' settings; Reset
/// Character keeps the paragraph settings (AE).
#[test]
fn new_text_takes_the_panel_settings_and_reset_character_keeps_paragraphs() {
    let mut fx = Fx::new();
    let comp = fx.comp();
    let mut defaults = TextDocument::new("", "Arial", 48.0);
    defaults.style.hindi_digits = true;
    defaults.style.baseline_direction = bae_model::BaselineDirection::TateChuYoko;
    defaults.paragraph.every_line = true;
    defaults.paragraph.justification = "right".into();
    let layer = p(&fx.run(
        "text.create",
        json!({"comp":comp,"text":"12","position":[0.,0.],
            "style":defaults.style,"paragraph":defaults.paragraph}),
    )["path"]);
    let doc = fx.doc(&layer);
    assert!(doc.style.hindi_digits && doc.paragraph.every_line);
    assert_eq!(
        doc.style.baseline_direction,
        bae_model::BaselineDirection::TateChuYoko
    );
    assert_eq!((doc.text.as_str(), doc.style.font_size), ("12", 48.));
    fx.run(
        "text.set_style",
        json!({"layers":[layer],"style":{"reset_character":true}}),
    );
    let doc = fx.doc(&layer);
    assert!(!doc.style.hindi_digits);
    assert!(doc.paragraph.every_line);
    assert_eq!(doc.paragraph.justification, "right");
    assert_eq!(doc.text, "12");
}

/// AE's Convert to Point Text / Convert to Paragraph Text: one step each;
/// to point text the box goes, the replacements apply and the Anchor Point
/// moves; to paragraph text the box comes back, nothing else changes.
#[test]
fn converting_between_point_and_paragraph_text() {
    let mut fx = Fx::new();
    let comp = fx.comp();
    let out = fx.run(
        "text.create",
        json!({"comp": comp, "text": "aa bb cc", "position": [100.0, 100.0], "box_size": [200.0, 100.0]}),
    );
    let layer = p(&out["path"]);
    fx.run(
        "text.convert_kind",
        json!({"layer": layer, "anchor_point": [100.0, 40.0, 0.0],
               "edits": [{"range": {"start": 5, "end": 8}, "text": "\r"}, {"range": {"start": 2, "end": 3}, "text": "\r"}]}),
    );
    let d = fx.doc(&layer);
    assert_eq!(d.text, "aa\rbb\r");
    assert_eq!((d.box_position, d.box_size), (None, None));
    assert_eq!(
        fx.v3(&layer, "transform:anchor_point"),
        Some(Value::Vec3([100.0, 40.0, 0.0]))
    );
    fx.run(
        "text.convert_kind",
        json!({"layer": layer, "text_box": [[0.0, -50.0], [120.0, 140.0]]}),
    );
    let d = fx.doc(&layer);
    assert_eq!(d.text, "aa\rbb\r");
    assert_eq!(
        (d.box_position, d.box_size),
        (Some([0.0, -50.0]), Some([120.0, 140.0]))
    );
    fx.stage.undo(&fx.author).unwrap();
    fx.stage.undo(&fx.author).unwrap();
    assert_eq!(fx.doc(&layer).text, "aa bb cc");
    assert_eq!(fx.doc(&layer).box_size, Some([200.0, 100.0]));
}

/// A layer goes by all of its text, as in AE (26.2.1 cuts nothing), but the paths in the project
/// do not repeat it; a second layer with the same text is another one.
#[test]
fn a_long_text_makes_a_long_name_and_a_short_path() {
    let mut fx = Fx::new();
    let comp = fx.comp();
    let text = "很长的一段字".repeat(334);
    assert!(text.chars().count() > 2000);
    let mut made = Vec::new();
    for _ in 0..2 {
        let layer = fx.run(
            "text.create",
            json!({"comp": comp, "text": text, "position": [0, 0]}),
        );
        made.push(p(&layer["path"]));
    }
    assert_ne!(made[0], made[1]);
    for (layer, more) in made.iter().zip(["", " 2"]) {
        let name = query::display_name_of(&fx.stage, layer);
        assert_eq!(name, format!("{text}{more}"), "{layer}");
        let length = layer.name().chars().count();
        assert!((60..=70).contains(&length), "{length}: {layer}");
        assert_eq!(fx.doc(layer).text, text, "{layer}");
    }
}
