//! Generate the packed control tables for the shipped simulation effects, and pack the
//! effect packages and the shaders (`src/packed.rs`).
use serde_json::Value;
use std::{collections::HashMap, fmt::Write as _, fs};

fn checkbox(effect: &str, id: u32) -> bool {
    matches!(
        (effect, id),
        ("CC Particle World", 49 | 51 | 52 | 53 | 55 | 60 | 61 | 92)
            | ("CC Particle Systems II", 29)
            | ("CSRainfall", 16)
            | ("CSSnowfall", 15 | 26)
            | ("APC Shatter", 22 | 96 | 144)
            | ("APC CardDanceCam", 90)
            | ("CC Hair", 4)
            | ("APC Foam", 12)
            | ("APC Wave World", 92)
    )
}

/// AE's English names and popup options of every Effect menu parameter, by
/// effect matchName and parameter id (English AE 26.2).
type English = HashMap<(String, u32), (String, Vec<String>)>;

fn english_reference(path: &str) -> English {
    let mut out = English::new();
    for line in fs::read_to_string(path).unwrap().lines() {
        let effect: Value = serde_json::from_str(line).unwrap();
        let name = effect["matchName"].as_str().unwrap();
        for p in effect["properties"].as_array().unwrap() {
            let Some(id) = p["matchName"]
                .as_str()
                .and_then(|m| m.strip_prefix(name)?.strip_prefix('-')?.parse::<u32>().ok())
            else {
                continue;
            };
            let options = p["dropdownOptions"]
                .as_array()
                .map(|o| o.iter().map(|v| v.as_str().unwrap().to_owned()).collect())
                .unwrap_or_default();
            out.insert(
                (name.to_owned(), id),
                (p["name"].as_str().unwrap().to_owned(), options),
            );
        }
    }
    out
}

fn control(
    effect: &str,
    id: u32,
    p: &Value,
    english: &HashMap<&str, &str>,
    english_options: &[String],
) -> (String, String, String) {
    let v = &p["defaultValue"];
    let n = v.as_f64().unwrap_or_default();
    let mut localized = String::new();
    let (kind, default) = match p["propertyValueType"].as_str().unwrap() {
        "NO_VALUE" if p["name"] == "" => ("group_end".into(), "-".into()),
        "NO_VALUE" => ("group_start".into(), "-".into()),
        "MASK_INDEX" => ("path".into(), "-".into()),
        "LAYER_INDEX" => ("layer".into(), "-".into()),
        "COLOR" => {
            let [r, g, b, a] = serde_json::from_value::<[f64; 4]>(v.clone()).unwrap();
            ("color".into(), format!("color {r} {g} {b} {a}"))
        }
        "TwoD_SPATIAL" => {
            let [x, y] = serde_json::from_value::<[f64; 2]>(v.clone()).unwrap();
            ("point".into(), format!("vec2 {x} {y}"))
        }
        _ if p["dropdownOptions"].is_array() => {
            let (options, labels): (Vec<_>, Vec<_>) = p["dropdownOptions"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    let zh = item.as_str().unwrap();
                    let en = english_options
                        .get(i)
                        .map(String::as_str)
                        .or_else(|| english.get(zh).copied())
                        .unwrap_or(zh);
                    assert!(!en.contains('|') && !zh.contains('|'));
                    (en, zh)
                })
                .unzip();
            localized = labels.join("|");
            (
                format!("popup {}", options.join("|")),
                format!("int {}", n as i64),
            )
        }
        _ if checkbox(effect, id) => ("checkbox".into(), format!("bool {}", n != 0.)),
        _ if p["unitsText"] == "度" && p["minValue"].is_null() => {
            ("angle".into(), format!("float {n}"))
        }
        _ => {
            let min = p["minValue"].as_f64().unwrap_or(-1_000_000.);
            let max = p["maxValue"].as_f64().unwrap_or(1_000_000.);
            let unit = match p["unitsText"].as_str() {
                Some("度") => "degrees",
                Some("像素") => "pixels",
                Some("百分比") if matches!(effect, "CC PS Classic" | "CC PS LE Classic") => {
                    "percent"
                }
                _ => "none",
            };
            (
                format!("slider {min} {max} {min} {max} 3 false {unit}"),
                format!("float {n}"),
            )
        }
    };
    (kind, default, localized)
}

#[allow(dead_code, unused_macros)]
#[path = "../bae-gpu/build_pack.rs"]
mod build_pack;

/// `src/packed.rs` reads it.
fn main() {
    let mut shaders = build_pack::Files::default();
    shaders.add_texts("src", build_pack::is_wgsl);
    shaders.write("shaders.deflate");
    let mut all = build_pack::Files::default();
    all.add_texts("packages", |_| true);
    // (Any package may include these two.)
    all.add_texts("src/shaders", |path| {
        path.ends_with("channel_math.wgsl") || path.ends_with("generated_blend.wgsl")
    });
    for table in ["secondary.bin", "vibrance.bin"] {
        let path = format!("src/effects/color/lumetri/{table}");
        println!("cargo:rerun-if-changed={path}");
        all.add(table, &fs::read(path).unwrap());
    }
    // Rust effects share the first-use inflation of the declarative packages.
    // Store each section by match name, in the same order as the editable table.
    println!("cargo:rerun-if-changed=definitions.tsv");
    let text = fs::read_to_string("definitions.tsv")
        .unwrap()
        .replace('\r', "");
    let mut names = std::collections::HashSet::new();
    for section in text.split("\n@").skip(1) {
        let (name, body) = section.split_once('\t').expect("effect name");
        assert!(names.insert(name), "duplicate effect {name}");
        let mut lines = body.lines();
        assert_eq!(lines.next().unwrap().split('\t').count(), 2, "{name}");
        let mut ids = std::collections::HashSet::new();
        for line in lines {
            assert_eq!(line.split('\t').count(), 7, "{name}: {line}");
            let id: u32 = line.split_once('\t').unwrap().0.parse().unwrap();
            assert!(ids.insert(id), "duplicate parameter {name}-{id}");
        }
        all.add(name, body.as_bytes());
    }
    assert!(!names.is_empty());
    simulation(&mut all);
    all.write("packages.deflate");
}

fn simulation(all: &mut build_pack::Files) {
    let paths = [
        "../../docs/reference/ae/effects/simulation.json",
        "../../docs/reference/ae/effects/obsolete-hidden.json",
    ];
    let references = paths.map(|path| {
        println!("cargo:rerun-if-changed={path}");
        serde_json::from_slice::<Value>(&fs::read(path).unwrap()).unwrap()
    });
    let english_path = "../../docs/reference/ae/effects-26.2-mac.jsonl";
    println!("cargo:rerun-if-changed={english_path}");
    let english = english_reference(english_path);
    // Chinese to English for what the English export lacks (the hidden
    // obsolete CC PS effects).
    let names = ["names.tsv", "options.tsv"].map(|file| {
        let path = format!("src/categories/simulation/particles/{file}");
        println!("cargo:rerun-if-changed={path}");
        fs::read_to_string(path).unwrap()
    });
    let [control_names, option_names] = names.each_ref().map(|table| {
        table
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .collect::<HashMap<_, _>>()
    });
    for effect in references
        .iter()
        .flat_map(|r| r["effects"].as_array().unwrap())
    {
        let name = effect["matchName"].as_str().unwrap();
        if !matches!(
            name,
            "CC PS Classic"
                | "CC PS LE Classic"
                | "CC Particle World"
                | "CC Particle Systems II"
                | "CSRainfall"
                | "CSSnowfall"
                | "CC Bubbles"
                | "CC Drizzle"
                | "CC Star Burst"
                | "CC Scatterize"
                | "CC Pixel Polly"
                | "APC Shatter"
                | "APC CardDanceCam"
                | "ADBE Playgnd"
                | "CC Ball Action"
                | "CC Mr. Mercury"
                | "CC Hair"
                | "APC Foam"
                | "APC Wave World"
                | "APC Caustics"
        ) {
            continue;
        }
        let mut rows = String::new();
        for p in effect["properties"].as_array().unwrap() {
            let Some(id) = p["matchName"]
                .as_str()
                .and_then(|m| m.strip_prefix(name))
                .and_then(|m| m.strip_prefix('-'))
                .and_then(|m| m.parse::<u32>().ok())
            else {
                continue;
            };
            let zh = p["name"].as_str().unwrap();
            let ae = english.get(&(name.to_owned(), id));
            let en = ae
                .map(|(en, _)| en.as_str())
                .or_else(|| control_names.get(zh).copied())
                .unwrap_or(zh);
            let (kind, value, options) =
                control(name, id, p, &option_names, ae.map_or(&[], |(_, o)| o));
            let flags = if p["canVaryOverTime"].as_bool().unwrap() {
                "-"
            } else {
                r#"{"cannot_animate":true,"cannot_time_vary":true}"#
            };
            for field in [en, zh, &kind, &options] {
                assert!(!field.contains(['\t', '\n', '\r']), "{name}-{id}");
            }
            // Same seven columns as definitions.tsv, then the translated popup labels.
            writeln!(
                rows,
                "{id}\t{en}\t{zh}\t{kind}\t{value}\t+\t{flags}\t{options}"
            )
            .unwrap();
        }
        all.add(name, rows.as_bytes());
    }
}
