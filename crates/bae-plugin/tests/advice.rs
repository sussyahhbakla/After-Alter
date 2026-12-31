//! What an author is told about a plug-in that loads, and what the market does not take.

use std::fs;
use std::path::Path;

use bae_plugin::advice::{Advice, EFFECT_CATEGORIES, advise, since};
use bae_plugin::package::MemorySource;
use bae_plugin::{DirSource, Package};

const PLUGIN: &str = "schema_version = 1\n[plugin]\nid = \"com.example.dots\"\nversion = \"1.0.0\"\napi = \"1.0\"\nname = \"Dots\"\n";
const EFFECT: &str = "[[effect]]\nid = \"dots\"\nname = \"Dots\"\nimplementation = \"wgsl\"\nshader = \"dots.wgsl\"\n";
const CHINESE: &str = "[plugin]\nname = \"网点\"\n[effect.dots]\nname = \"网点\"\n[preset.soft]\nname = \"柔\"\n[automation.go]\nname = \"走\"\n";

fn advice(manifest: &str, chinese: &str, preset: &str) -> Vec<Advice> {
    let folder = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| {
        let path = folder.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write("bae-plugin.toml", manifest);
    write("locales/zh-CN.toml", chinese);
    let shader = "fn dots(c: vec4<f32>, px: BaePixel) -> vec4<f32> { return c; }\n";
    write("dots.wgsl", shader);
    write("soft.baepreset", preset);
    write("main.js", "export function go() {}");
    write("cover.png", "a picture");
    write("LICENSE", "MIT License");
    let package = Package::load(&DirSource::new(folder.path()));
    advise(&package.unwrap_or_else(|d| panic!("{d:?}")))
}

/// The only one there is, which has each of `words` in it.
fn one(advice: &[Advice], for_market: bool, words: &[&str]) {
    let [advice] = advice else {
        panic!("one of {words:?}: {advice:#?}");
    };
    assert_eq!(advice.for_market, for_market, "{advice:?}");
    for word in words {
        assert!(advice.text.contains(word), "{word}: {}", advice.text);
    }
}

/// `com.example.dots` with this number, more in its effect, and this shader.
fn version(number: &str, effect: &str, shader: &str) -> Package {
    let plugin = PLUGIN.replace("1.0.0", number);
    let files = MemorySource::new("dots")
        .with_file("bae-plugin.toml", format!("{plugin}{EFFECT}{effect}"))
        .with_file("dots.wgsl", shader);
    Package::load(&files).unwrap_or_else(|d| panic!("{d:?}"))
}

#[test]
fn another_picture_needs_another_big_number() {
    let param = |default: &str, slider: &str| {
        format!(
            "[[effect.param]]\nid = 1\nkey = \"size\"\ntype = \"float\"\nname = \"Size\"\ndefault = {default}\nslider = [0, {slider}]\n"
        )
    };
    let shader = "fn dots(c: vec4<f32>, px: BaePixel) -> vec4<f32> { return c * params.size; }\n";
    let halved = shader.replace("c *", "c * 0.5 *");
    let first = version("1.0.0", &param("1.0", "9"), shader);
    let small = |params: &str, shader: &str| since(&version("1.0.1", params, shader), &first);

    // Other words, another slider, other spaces and comments: the same picture.
    let words = format!("description = \"Round.\"\n{}", param("1.0", "5"));
    let spaced = shader.replace(
        "{ return",
        "{\n  /* a /* round */ one */ return // “圆”\n  ",
    );
    assert_eq!(small(&words, &spaced), None);

    let says = ["1.0.0", "“Dots”", "2.0.0"];
    one(
        &Vec::from_iter(small(&param("1.0", "9"), &halved)),
        false,
        &says,
    );
    one(
        &Vec::from_iter(small(&param("0.5", "9"), shader)),
        false,
        &says,
    );
    let gone = Package {
        effects: Vec::new(),
        ..version("1.1.0", &param("1.0", "9"), shader)
    };
    one(&Vec::from_iter(since(&gone, &first)), false, &says);

    // Its author says so. (While the first number is 0, the second one does.)
    let of = |number: &str, shader: &str| version(number, &param("1.0", "9"), shader);
    assert_eq!(since(&of("2.0.0", &halved), &first), None);
    let early = of("0.2.0", shader);
    assert_eq!(since(&of("0.3.0", &halved), &early), None);
    one(
        &Vec::from_iter(since(&of("0.2.1", &halved), &early)),
        false,
        &["0.2.0", "0.3.0"],
    );
    // Nothing to say of the same one, or of an older one.
    assert_eq!(since(&of("1.0.0", &halved), &first), None);
    assert_eq!(since(&of("0.9.0", &halved), &first), None);
}

#[test]
fn an_effect_belongs_where_people_look() {
    let of = |category: &str| advice(&format!("{PLUGIN}{EFFECT}{category}"), CHINESE, "{}");
    assert_eq!(of("category = \"Stylize\"\n"), []);
    // (All of them can be chosen, and are in the answer to one that is none.)
    let wrong = of("category = \"My Studio\"\n");
    one(
        &wrong,
        true,
        &["“Dots (`My Studio`)”", "`category`", "[[effect]]"],
    );
    one(&wrong, true, EFFECT_CATEGORIES);
    one(&of(""), true, &["“Dots”", "Stylize"]);
    // The menu does not take the space away either: it would be a category of its own.
    let spaced = of("category = \" Stylize\"\n");
    one(&spaced, true, &["“Dots (` Stylize`)”"]);
}

#[test]
fn both_languages_have_their_names() {
    let manifest = format!("{PLUGIN}{EFFECT}category = \"Stylize\"\n");
    // (Who writes no Chinese is not kept out of the market.)
    let none = advice(&manifest, "", "{}");
    one(
        &none,
        false,
        &["“Dots”", "locales/zh-CN.toml", "`[plugin]`"],
    );
    // (The plug-in and its effect are called the same.)
    assert_eq!(none[0].text.matches("“Dots”").count(), 1);
    let half = advice(&manifest, "[plugin]\nname = \"网点\"\n", "{}");
    one(&half, false, &["`[effect.dots]`", "name = \"...\""]);
    let chinese = manifest.replacen("name = \"Dots\"", "name = \"网点\"", 1);
    one(
        &advice(&chinese, CHINESE, "{}"),
        true,
        &["“网点”", "English"],
    );
}

#[test]
fn a_menu_of_its_own_is_no_fault() {
    let script = "[script]\nentry = \"main.js\"\n[[automation]]\nid = \"go\"\nname = \"Go\"\nentry = \"go\"\n";
    let of = |menu: &str| advice(&format!("{PLUGIN}{script}{menu}"), CHINESE, "{}");
    assert_eq!(of(""), []);
    let menu = of("menu = \"File/Scripts\"\n");
    one(&menu, false, &["“Go”", "Animation > Script Tools"]);
}

#[test]
fn the_market_wants_to_know_more() {
    let market = "[market]\ncategory = \"stylize\"\n";
    let of = |plugin: &str, market: &str| {
        let effect = format!("{EFFECT}category = \"Stylize\"\n");
        advice(&format!("{PLUGIN}{plugin}{market}{effect}"), CHINESE, "{}")
    };
    let missing = ["`license`", "`description`", "`authors`", "`cover`"];
    one(&of("", market), true, &missing);
    let plugin = "license = \"MIT\"\ndescription = \"Prints dots.\"\nauthors = [\"Me\"]\n";
    let source = "repository = \"https://github.com/example/dots\"\n";
    let sourced = format!("{market}{source}");
    one(&of(plugin, &sourced), true, &["`cover`. "]);
    let whole = format!("{market}cover = \"cover.png\"\n");
    one(&of(plugin, &whole), true, &["`repository`. "]);
    assert_eq!(of(plugin, &format!("{whole}{source}")), []);
}

#[test]
fn a_preset_says_whose_effects_it_needs() {
    let preset = "[[preset]]\nid = \"soft\"\nname = \"Soft\"\nfile = \"soft.baepreset\"\n";
    let of = |more: &str, effect: &str| {
        let text = format!("{{\"effects\":[{{\"match_name\":\"{effect}\"}}]}}");
        advice(&format!("{PLUGIN}{more}{preset}"), CHINESE, &text)
    };
    assert_eq!(of("", "ADBE Gaussian Blur 2"), []);
    assert_eq!(of("", "com.example.dots/dots"), []);
    let others = of("", "com.example.glow/glow");
    let words = [
        "“Soft”",
        "[dependencies]",
        "\"com.example.glow\" = \"^1.0\"",
    ];
    one(&others, true, &words);
    let named = "[dependencies]\n\"com.example.glow\" = \"^1.0\"\n";
    assert_eq!(of(named, "com.example.glow/glow"), []);
}

/// An `.aep` file keeps 31 bytes of an effect's internal name, and ids of parameters of 7 digits.
#[test]
fn ids_are_as_long_as_after_effects_keeps_them() {
    let of = |id: &str, effects: &[&str], param: u32| {
        let mut manifest = PLUGIN.replace("com.example.dots", id);
        for effect in effects {
            let effect = EFFECT.replace("id = \"dots\"", &format!("id = \"{effect}\""));
            let param = format!(
                "[[effect.param]]\nid = {param}\nkey = \"size\"\ntype = \"float\"\nname = \"Size\"\n"
            );
            manifest += &format!("{effect}category = \"Stylize\"\nentry = \"dots\"\n{param}");
        }
        let words = |text: &str| !text.contains("Chinese name");
        let mut advice = advice(&manifest, CHINESE, "{}");
        advice.retain(|advice| words(&advice.text));
        advice
    };
    // (31 bytes, and the largest number.)
    assert_eq!(of("com.example.soft-tint", &["soft-tint"], 9_999_999), []);
    let long = of("com.example.soft-tints", &["soft-tint"], 1);
    let name = "“com.example.soft-tints/soft-tint”";
    one(&long, false, &["31 bytes", name]);
    let films = ["film-grain-soft", "film-grain-hard"];
    let same = of("com.example.film-looks", &films, 1);
    let [same, long] = &same[..] else {
        panic!("{same:#?}");
    };
    let kept = "`com.example.film-looks/film-gra`";
    one(
        std::slice::from_ref(same),
        true,
        &[kept, films[0], films[1]],
    );
    one(std::slice::from_ref(long), false, &films);
    // (The same beginning is no matter where they differ within the 31.)
    assert_eq!(of("com.example.film", &["grain-soft", "grain-hard"], 1), []);
    let large = of("com.example.dots", &["dots"], 10_000_000);
    one(&large, true, &["“size”", "7 digits", "9999999"]);
    let ours = of("bae.dots", &["dots"], 1);
    one(&ours, true, &["`bae.dots`", "[plugin]"]);
}

/// What only packing it or the market said, the check says before.
#[test]
fn its_files_are_looked_at() {
    let market = "license = \"MIT\"\ndescription = \"Prints dots.\"\nauthors = [\"Me\"]\n[market]\ncategory = \"stylize\"\ncover = \"cover.png\"\nrepository = \"https://github.com/example/dots\"\n";
    let folder = tempfile::tempdir().unwrap();
    let write = |name: &str, bytes: &[u8]| fs::write(folder.path().join(name), bytes).unwrap();
    let look = || advise(&Package::load(&DirSource::new(folder.path())).unwrap());
    let manifest = format!("{PLUGIN}{market}{EFFECT}category = \"Stylize\"\n");
    write("bae-plugin.toml", manifest.as_bytes());
    write(
        "dots.wgsl",
        b"fn dots(c: vec4<f32>, px: BaePixel) -> vec4<f32> { return c; }\n",
    );
    fs::create_dir(folder.path().join("locales")).unwrap();
    write("locales/zh-CN.toml", CHINESE.as_bytes());
    write("cover.png", &vec![0; 400_000]);
    one(&look(), true, &["LICENSE"]);
    write("license.txt", b"MIT License");
    // (What the system or `pack` put there is no fault.)
    write(".DS_Store", b"");
    write("bae-plugin.json", b"{}");
    write("com.example.dots-1.0.0.baeplugin", b"");
    assert_eq!(look(), []);
    write("cover.png", &vec![0; 400_001]);
    one(&look(), true, &["“cover.png”", "400 KB"]);
    write("cover.png", b"");
    write("source.psd", b"");
    write("setup.exe", b"");
    one(&look(), true, &["“setup.exe”, “source.psd”"]);
}

/// What we publish ourselves is as we want it of others.
#[test]
fn our_own_ones_are_by_the_rules() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/market");
    let mut seen = 0;
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.join("bae-plugin.toml").is_file() {
            let package = Package::load(&DirSource::new(&path)).unwrap();
            // (Both names among it, though others are let in without the Chinese one. The menu that
            // some give is for BAE 0.2.7, and the ids are in projects already.)
            let wrong = advise(&package).into_iter();
            let known = |text: &str| text.contains("`menu`") || text.contains("31 bytes");
            let wrong = wrong.filter(|a| a.for_market || !known(&a.text));
            assert_eq!(wrong.collect::<Vec<_>>(), [], "{}", path.display());
            seen += 1;
        }
    }
    assert!(seen >= 19, "{seen}");
}
