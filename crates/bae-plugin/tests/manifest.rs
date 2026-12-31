//! Manifest parsing and validation, and the official example packages.

use std::path::PathBuf;

use bae_model::{ParamKind, Value};
use bae_plugin::diag::has_errors;
use bae_plugin::manifest::ShaderStyle;
use bae_plugin::wgsl::{self, WorkingFormat};
use bae_plugin::{DirSource, MemorySource, Package, PluginManifest};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(dir: &str) -> Package {
    match Package::load(&DirSource::new(repo().join(dir))) {
        Ok(p) => p,
        Err(diags) => {
            let text: Vec<String> = diags.iter().map(ToString::to_string).collect();
            panic!("{dir} failed to load:\n{}", text.join("\n"));
        }
    }
}

#[test]
fn vignette_example() {
    let p = load("plugins/examples/vignette");
    assert_eq!(p.id(), "com.example.vignette");
    assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    let e = &p.effects[0];
    assert_eq!(e.def.match_name, "com.example.vignette/vignette");
    assert_eq!(e.def.plugin.as_ref().unwrap().version, "1.0.0");
    assert!(e.def.gpu && e.def.thread_safe);
    assert_eq!(e.decl.shader_style(), ShaderStyle::Pixel);
    let ids: Vec<u32> = e.def.params.iter().map(|p| p.id).collect();
    assert_eq!(ids, [1, 2, 3, 4, 5, 6]);
    let amount = e.def.param(1).unwrap();
    assert!(matches!(
        amount.kind,
        ParamKind::Slider { valid_min: 0.0, valid_max: 100.0, integer: false, ref display, .. } if display == "percent"
    ));
    assert_eq!(amount.default, Some(Value::Float(50.0)));
    // Relative point: the default is a fraction of the layer size.
    let center = e.def.param(2).unwrap();
    assert_eq!(center.kind, ParamKind::Point);
    assert!(center.flags.relative_default);
    assert_eq!(center.default, Some(Value::Vec2([0.5, 0.5])));
    let shape = e.def.param(5).unwrap();
    assert_eq!(
        shape.kind,
        ParamKind::Popup {
            options: vec!["Circle".into(), "Fit Layer".into()]
        }
    );
    assert_eq!(shape.default, Some(Value::Int(1)));
    assert_eq!(
        e.def.param(6).unwrap().default,
        Some(Value::Color([0.0, 0.0, 0.0, 1.0]))
    );
    // The definition round-trips through the model's JSON form (agents, UI).
    let json = serde_json::to_value(&e.def).unwrap();
    let back: bae_model::EffectDef = serde_json::from_value(json).unwrap();
    assert_eq!(back, e.def);
}

#[test]
fn box_blur_example() {
    let p = load("plugins/examples/box-blur");
    let e = &p.effects[0];
    assert_eq!(e.decl.shader_style(), ShaderStyle::Compute);
    let modules =
        wgsl::compile_effect(&e.decl, &e.shader_files, WorkingFormat::Rgba32Float).unwrap();
    assert_eq!(modules.len(), 2);
    assert!(modules[1].assembled.source.contains("rgba32float"));
}

#[test]
fn script_and_c_examples() {
    let p = load("plugins/examples/align-to-grid");
    assert_eq!(p.manifest.commands[0].id, "align-to-grid");
    assert_eq!(p.manifest.automations[0].id, "report-off-grid");
    let p = load("sdk/c/examples/invert");
    let e = &p.effects[0];
    assert_eq!(e.def.match_name, "com.example.invert-c/invert");
    assert!(!e.def.gpu && e.def.thread_safe);
    // Libraries are build outputs: warnings, not errors.
    assert!(
        p.warnings
            .iter()
            .all(|d| d.message.contains("has not been built"))
    );
}

const HEADER: &str = r#"schema_version = 1
[plugin]
id = "com.example.t"
version = "1.0.0"
api = "0.1"
name = "T"
"#;

fn effect_with(body: &str) -> String {
    format!(
        "{HEADER}\n[[effect]]\nid = \"fx\"\nname = \"Fx\"\nimplementation = \"wgsl\"\nshader = \"fx.wgsl\"\n{body}"
    )
}

/// Validation errors (not parse errors) of a manifest.
fn errors(toml: &str) -> Vec<String> {
    let m = PluginManifest::parse(toml).unwrap_or_else(|e| panic!("parse: {e}"));
    m.validate()
        .into_iter()
        .filter(|d| d.is_error())
        .map(|d| d.to_string())
        .collect()
}

fn assert_error(toml: &str, needle: &str) {
    let errs = errors(toml);
    assert!(
        errs.iter().any(|e| e.contains(needle)),
        "expected an error containing {needle:?}, got {errs:#?}"
    );
}

#[test]
fn panel_pages_are_local_and_network_sites_are_exact() {
    let panel = "[[panel]]\nid = 'graph'\nname = 'Graph'\npage = 'panel/index.html'\n";
    assert_error(&format!("{HEADER}{panel}"), "1.1");
    let header = HEADER.replace("\"0.1\"", "\"1.1\"") + "host = '>=0.2.14'\n";
    let good = format!("{header}[permissions]\nnetwork = ['https://example.com:8443']\n{panel}");
    assert!(errors(&good).is_empty());
    let manifest = PluginManifest::parse(&good).unwrap();
    assert_eq!(manifest.referenced_files(), ["panel/index.html"]);
    assert_error(&format!("{good}{panel}"), "duplicate panel");
    for path in [
        "../other.html",
        "file:///a.html",
        "host.js",
        "a?b.html",
        "a%2fb.html",
    ] {
        assert_error(&good.replace("panel/index.html", path), "page");
    }
    for origin in [
        "http://example.com",
        "https://*.example.com",
        "https://example.com/foo",
        "https://a@b",
        "https://a; script-src *",
        "https://example.com:0",
        "https://example.com:65536",
        "https://example.com?next",
        "https://example.com#fragment",
    ] {
        assert_error(&good.replace("https://example.com:8443", origin), "network");
    }
}

#[test]
fn panel_kind_uses_the_market_1_1_rules() {
    let panel = "[[panel]]\nid='graph'\nname='Graph'\npage='index.html'\n";
    let host = "host='>=0.2.14'\n";
    let header = HEADER.replace("\"0.1\"", "\"1.1\"");
    let good = format!("{header}{host}{panel}");
    let manifest = PluginManifest::parse(&good).unwrap();
    assert_eq!(manifest.kinds(), ["panel"]);
    assert_eq!(manifest.shelves(), [("panel", None)]);
    let listed = format!("{good}[market]\nkind='panel'\ncategory='node'\n");
    assert!(errors(&listed).is_empty());
    let listed = PluginManifest::parse(&listed).unwrap();
    assert_eq!(listed.shelves(), [("panel", Some("node".into()))]);
    assert_error(&good.replace(host, ""), "host");
    assert_error(&format!("{HEADER}{host}{panel}"), "1.1");
}

#[test]
fn parse_errors_have_locations() {
    let bad = format!("{HEADER}colour = 1\n");
    let e = PluginManifest::parse(&bad).unwrap_err().0;
    assert_eq!(e.line, Some(7));
    assert!(e.message.contains("colour"), "{e}");

    let bad = HEADER.replace("1.0.0", "1.0");
    let e = PluginManifest::parse(&bad).unwrap_err().0;
    assert!(e.message.contains("invalid version"), "{e}");
    assert_eq!(e.line, Some(4));

    let bad =
        effect_with("[[effect.param]]\nid = 1\nkey = \"a\"\ntype = \"slider\"\nname = \"A\"\n");
    let e = PluginManifest::parse(&bad).unwrap_err().0;
    assert!(e.message.contains("slider"), "{e}");
}

/// In one of several tables: the line of a key only it has, else the name of the key.
#[test]
fn parse_errors_in_lists_name_the_key() {
    let param = |id: &str, more: &str| {
        format!("[[effect.param]]\nid = {id}\nkey = \"a\"\ntype = \"float\"\nname = \"A\"\n{more}")
    };
    let bad = effect_with(&[param("1", ""), param("2", "colour = 1\n")].concat());
    let line = bad.lines().position(|l| l.starts_with("colour")).unwrap() + 1;
    let e = PluginManifest::parse(&bad).unwrap_err().0;
    assert_eq!(e.line, Some(line as u32), "{e}");
    assert!(e.message.contains("colour"), "{e}");

    let bad = effect_with(&[param("1", ""), param("\"two\"", "")].concat());
    let e = PluginManifest::parse(&bad).unwrap_err().0;
    assert_eq!(e.line, None, "{e}");
    assert!(e.message.starts_with("effect.param.id: "), "{e}");
}

#[test]
fn pixel_roi_names_the_conflicting_settings() {
    let pixel = |roi: &str| effect_with(&format!("[effect.roi]\n{roi}\n"));
    assert!(errors(&pixel("whole_input = false")).is_empty());
    for (roi, remove) in [
        ("whole_input = true", "whole_input"),
        ("read_left = \"1\"", "the read margins"),
        (
            "whole_input = true\nread = \"4\"",
            "whole_input and the read margins",
        ),
    ] {
        assert_error(&pixel(roi), &format!("remove {remove} or use"));
    }
    let crt = load("plugins/market/crt-screen");
    let effect = &crt.effects[0].decl;
    assert_eq!(effect.shader_style(), ShaderStyle::Compute);
    assert!(effect.roi.as_ref().unwrap().whole_input);
}

#[test]
fn validation_errors() {
    assert_error(&HEADER.replace("com.example.t", "Example"), "plugin id");
    // (One for a later BAE says so before anything else in it is looked at.)
    let later = HEADER.replace("\"0.1\"", "\"1.9\"") + "[[of_a_later_bae]]\n";
    let problem = PluginManifest::parse(&later).unwrap_err().0;
    assert_eq!(problem.newer.as_deref(), Some(""), "{problem}");
    assert_error(&HEADER.replace("\"0.1\"", "\"0.2\""), "no longer supports");
    assert!(PluginManifest::parse(&HEADER.replace("\"0.1\"", "\"1.0\"")).is_ok());
    assert_error(
        &effect_with("").replace("\"fx\"", "\"Fx\""),
        "must start with a lowercase",
    );
    assert_error(
        &effect_with("").replace("fx.wgsl", "../fx.wgsl"),
        "relative to the package root",
    );
    let param = |extra: &str| {
        effect_with(&format!(
            "[[effect.param]]\nid = 1\nkey = \"a\"\ntype = \"float\"\nname = \"A\"\n{extra}"
        ))
    };
    assert_error(
        &param("default = 5.0\nrange = [0.0, 1.0]\n"),
        "outside range",
    );
    assert_error(
        &param("slider = [0.0, 10.0]\nrange = [0.0, 1.0]\n"),
        "slider must lie within range",
    );
    assert_error(
        &param("choices = [\"x\"]\n"),
        "`choices` is not valid for float params",
    );
    assert_error(
        &(param("") + "[[effect.param]]\nid = 1\nkey = \"b\"\ntype = \"checkbox\"\nname = \"B\"\n"),
        "duplicate param id 1",
    );
    assert_error(
        &effect_with(
            "[[effect.param]]\nid = 1\nkey = \"m\"\ntype = \"popup\"\nname = \"M\"\nchoices = [\"a\"]\ndefault = 2\n",
        ),
        "1-based choice index",
    );
    assert_error(
        &effect_with("[[effect.param]]\nid = 1\nkey = \"s\"\ntype = \"string\"\nname = \"S\"\n"),
        "reserved",
    );
    assert_error(
        &effect_with("[[effect.param]]\nid = 1\nkey = \"g\"\ntype = \"group\"\nname = \"G\"\n"),
        "end_id",
    );
    assert_error(
        &effect_with("identity_when = \"params.nope == 0\"\n"),
        "unknown param `nope`",
    );
    assert_error(
        &effect_with("[effect.roi]\nread = \"4\"\n"),
        "pixel-style effects read only their own pixel",
    );
    assert_error(
        &effect_with("[[effect.pass]]\nentry = \"a\"\nreads = [\"tmp\"]\nwrites = \"output\"\n"),
        "unknown source `tmp`",
    );
    assert_error(
        &effect_with(
            "[[effect.texture]]\nname = \"tmp\"\n[[effect.pass]]\nentry = \"a\"\nreads = [\"tmp\"]\nwrites = \"tmp\"\n",
        ),
        "before a pass writes it",
    );
    assert_error(
        &effect_with(
            "[[effect.texture]]\nname = \"tmp\"\n[[effect.pass]]\nentry = \"a\"\nwrites = \"tmp\"\n",
        ),
        "last pass must write `output`",
    );
    assert_error(
        &effect_with(
            "[[effect.texture]]\nname = \"tmp\"\n[[effect.pass]]\nentry = \"a\"\nwrites = \"tmp\"\nwhen = \"true\"\n[[effect.pass]]\nentry = \"b\"\nreads = [\"tmp\"]\nwrites = \"output\"\n",
        ),
        "the passes that read `tmp` need the same `when`",
    );
    assert_error(
        &format!(
            "{HEADER}[[effect]]\nid = \"n\"\nname = \"N\"\nimplementation = \"native\"\ndevices = [\"cpu\"]\n"
        ),
        "need a [native] table",
    );
    assert_error(
        &format!("{HEADER}[[automation]]\nid = \"a\"\nname = \"A\"\nentry = \"run\"\n"),
        "[script] table",
    );
}

#[test]
fn wgsl_arbitrary_parameters_must_be_ui_only() {
    let histogram = r#"
[[effect.param]]
id = 2
key = "histogram"
type = "arbitrary"
name = "Histogram"
"#;
    assert_error(&effect_with(histogram), "only available to native effects");
    let declared = effect_with(&format!("{histogram}flags = [\"ui-only\"]"));
    assert!(errors(&declared).is_empty());
}

#[test]
fn groups_map_to_group_start_and_end() {
    let toml = effect_with(
        "[[effect.param]]\nid = 1\nkey = \"g\"\ntype = \"group\"\nname = \"G\"\nend_id = 4\n\
         [[effect.param]]\nid = 2\nkey = \"a\"\ntype = \"float\"\nname = \"A\"\ngroup = \"g\"\n\
         [[effect.param]]\nid = 3\nkey = \"b\"\ntype = \"checkbox\"\nname = \"B\"\ngroup = \"g\"\n\
         [[effect.param]]\nid = 5\nkey = \"c\"\ntype = \"angle\"\nname = \"C\"\n",
    );
    assert!(errors(&toml).is_empty(), "{:?}", errors(&toml));
    let pkg = Package::load(
        &MemorySource::new("test")
            .with_file("bae-plugin.toml", toml)
            .with_file(
                "fx.wgsl",
                "fn fx(c: vec4<f32>, px: BaePixel) -> vec4<f32> { return c * params.a; }",
            ),
    )
    .unwrap();
    let kinds: Vec<(u32, &ParamKind)> = pkg.effects[0]
        .def
        .params
        .iter()
        .map(|p| (p.id, &p.kind))
        .collect();
    assert!(matches!(kinds[0], (1, ParamKind::GroupStart)));
    assert!(matches!(kinds[3], (4, ParamKind::GroupEnd)));
    assert!(matches!(kinds[4], (5, ParamKind::Angle)));

    let split = effect_with(
        "[[effect.param]]\nid = 1\nkey = \"g\"\ntype = \"group\"\nname = \"G\"\nend_id = 4\n\
         [[effect.param]]\nid = 2\nkey = \"a\"\ntype = \"float\"\nname = \"A\"\n\
         [[effect.param]]\nid = 3\nkey = \"b\"\ntype = \"checkbox\"\nname = \"B\"\ngroup = \"g\"\n",
    );
    assert_error(&split, "contiguously");
}

#[test]
fn missing_files_and_shader_errors_fail_the_load() {
    let toml = effect_with("");
    let errs = Package::load(&MemorySource::new("t").with_file("bae-plugin.toml", toml.clone()))
        .unwrap_err();
    assert!(
        errs.iter()
            .any(|d| d.message.contains("`fx.wgsl` does not exist"))
    );

    let errs = Package::load(
        &MemorySource::new("t")
            .with_file("bae-plugin.toml", toml)
            .with_file(
                "fx.wgsl",
                "fn fx(c: vec4<f32>, px: BaePixel) -> vec4<f32> {\n  return c +;\n}\n",
            ),
    )
    .unwrap_err();
    assert!(has_errors(&errs));
    assert_eq!(errs[0].file, "fx.wgsl");
    assert_eq!(errs[0].line, Some(2));
    assert_eq!(errs[0].context, "effect \"fx\"");
}

/// Kinds, their categories and where the market lists a plug-in: with API 1.1, and what it says of
/// one from before.
#[test]
fn a_later_manifest_says_where_it_is_listed() {
    let plugin = |api: &str, host: &str| {
        format!(
            "schema_version = 1\n[plugin]\nid = \"com.example.t\"\nversion = \"1.0.0\"\napi = \"{api}\"\nname = \"T\"\n{host}"
        )
    };
    // (Nobody can say 0.2.14 before this is it.)
    let host = format!("host = \">={}\"\n", bae_platform::VERSION);
    let effect = |id: &str, category: &str| {
        format!(
            "[[effect]]\nid = \"{id}\"\nname = \"X\"\ncategory = \"{category}\"\nimplementation = \"wgsl\"\nshader = \"a.wgsl\"\n"
        )
    };
    let preset =
        |more: &str| format!("[[preset]]\nid = \"p\"\nname = \"P\"\nfile = \"p.ffx\"\n{more}");
    let market = |more: &str| format!("[market]\n{more}\n");
    let shelves = |text: &str| -> Vec<String> {
        let manifest = PluginManifest::parse(text).unwrap();
        let problems = manifest.validate();
        assert!(!has_errors(&problems), "{problems:?}");
        let places = manifest.shelves().into_iter();
        let shown = places.map(|(kind, c)| c.map_or(kind.to_owned(), |c| format!("{kind}/{c}")));
        shown.collect()
    };
    let old = plugin("1.0", "") + &market("category = \"color\"");
    assert_eq!(
        shelves(&(old.clone() + &effect("a", "Blur & Sharpen"))),
        ["effect/blur-sharpen"]
    );
    let mixed = old.clone() + &effect("a", "3D Channel") + &effect("b", "Transition") + &preset("");
    assert_eq!(
        shelves(&mixed),
        ["effect/3d-channel", "transition", "preset"]
    );
    let new = plugin("1.1", &host);
    let given = new.clone() + &market("kind = \"preset\"\ncategory = \"in\"");
    let given = given + &effect("a", "Stylize") + &preset("category = \"out\"\n");
    assert_eq!(
        shelves(&given),
        ["preset/in", "preset/out", "effect/stylize"]
    );
    let transition = new.clone() + &market("category = \"wipe\"") + &effect("a", "Transition");
    assert_eq!(shelves(&transition), ["transition/wipe"]);

    // What is new is not for an older BAE, and says so.
    assert_error(
        &(old.clone() + &preset("category = \"in\"\n")),
        "needs api = \"1.1\"",
    );
    let kind = plugin("1.0", "") + &market("kind = \"preset\"\ncategory = \"motion\"");
    assert_error(&(kind + &preset("")), "`kind` needs api = \"1.1\"");
    assert_error(&(plugin("1.1", "") + &preset("")), "needs `host = ");
    assert_error(
        &(new.clone() + &effect("a", "My Studio")),
        "unknown category `My Studio`",
    );
    let other = market("kind = \"font\"\ncategory = \"sans\"");
    assert_error(
        &(new.clone() + &other + &preset("")),
        "kind `font`: there is nothing of it",
    );
    let words = market("category = \"Fade In\"");
    assert_error(
        &(new + &words + &preset("")),
        "docs/plugins/market-kinds.md",
    );
}
