//! What could be better in a plug-in that loads: its author is told what it is, what comes of it and
//! what to write instead (`bae plugin check`). Some of it keeps a plug-in out of the market
//! (docs/spec/plugin-market.md).

use std::collections::BTreeSet;
use std::sync::Once;

use bae_i18n::{Lang, lang, tr};
use serde_json::Value;

use crate::contents;
use crate::manifest::EffectDecl;
use crate::package::{EffectPackage, Package};

/// The categories of the Effect menu that effects of plug-ins can be in. (Those of single makers and
/// that of what is out of date are not among them.)
pub const EFFECT_CATEGORIES: &[&str] = &[
    "3D Channel",
    "Audio",
    "Blur & Sharpen",
    "Channel",
    "Color Correction",
    "Distort",
    "Expression Controls",
    "Generate",
    "Immersive Video",
    "Keying",
    "Matte",
    "Noise & Grain",
    "Perspective",
    "Simulation",
    "Stylize",
    "Text",
    "Time",
    "Transition",
    "Utility",
];

/// Pictures of the market are looked at in a list of many.
pub const LARGEST_PICTURE: u64 = 400_000;
/// What an `.aep` file keeps of an effect's internal name, in bytes.
const KEPT: usize = 31;
/// The largest id of a parameter that comes back out of an `.aep` file.
const LARGEST_PARAM: u32 = 9_999_999;
/// A folder with more in it is no plug-in's.
const MOST_FILES: usize = 4096;

/// Above all of it.
pub(crate) const HEADING: &str = "It loads. This is to be mended, or could be better:";

/// Below all of it.
pub(crate) const MORE: &str = "All rules of the plug-in market: {guide}";

/// One thing, for the author.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Advice {
    /// What it is, and what to do about it. In the user's language.
    pub text: String,
    /// The market does not take the plug-in like that.
    pub for_market: bool,
}

/// All there is to say about `package`.
pub fn advise(package: &Package) -> Vec<Advice> {
    let of = [
        categories(package),
        chinese_names(package),
        english_names(package),
        languages(package),
        reserved(package),
        same_when_kept(package),
        too_long(package),
        param_ids(package),
        menus(package),
        for_the_market(package),
        others_effects(package),
    ];
    let of = of.into_iter().chain(files(package));
    of.into_iter().flatten().collect()
}

/// What to say about `package` where people have `before` of it: its number says that it draws
/// what the older one does, but it may not.
pub fn since(package: &Package, before: &Package) -> Option<Advice> {
    let (old, new) = (before.version(), package.version());
    if new <= old || !same_major(old, new) {
        return None;
    }
    let changed = before.effects.iter().filter(|old| {
        let new = (package.effects.iter()).find(|new| new.decl.id == old.decl.id);
        new.is_none_or(|new| what_draws(new) != what_draws(old))
    });
    let changed: Vec<String> = changed.map(|effect| effect.decl.name.clone()).collect();
    if changed.is_empty() {
        return None;
    }
    let next = match new.major {
        0 => format!("0.{}.0", new.minor + 1),
        major => format!("{}.0.0", major + 1),
    };
    said(
        "Since {old}, which is installed here, the shader or the parameters of {names} changed, or it is gone, but the version only went up a little. Draw the same frame with both and compare. If it is the same picture, leave the version. If it is another one, make it {next}: people are asked before they get it, and no old project looks different by itself.",
        &[
            ("{old}", &old.to_string()),
            ("{names}", &listed(&changed)),
            ("{next}", &next),
        ],
        false,
    )
}

/// Whether `new` draws what `old` did, by their numbers: the first one says so, and the second
/// while the first is 0.
pub fn same_major(old: &semver::Version, new: &semver::Version) -> bool {
    let first = |v: &semver::Version| match v.major {
        0 => (0, v.minor),
        major => (major, 0),
    };
    first(old) == first(new)
}

/// All of an effect that its picture depends on, without the words and what only the panel shows.
fn what_draws(effect: &EffectPackage) -> String {
    let mut decl = EffectDecl {
        name: String::new(),
        category: String::new(),
        description: String::new(),
        keywords: Vec::new(),
        ae_match_names: Vec::new(),
        cost: None,
        ..effect.decl.clone()
    };
    for param in &mut decl.params {
        param.name = String::new();
        (param.group, param.label) = (None, None);
        (param.slider, param.precision, param.display) = (None, None, None);
        (param.collapsed, param.multiline) = (None, None);
        param.choices.iter_mut().flatten().for_each(String::clear);
    }
    let shaders = effect.shader_files.iter().map(|file| code(&file.text));
    format!("{decl:?}{}", shaders.collect::<String>())
}

/// WGSL without its comments and spaces.
fn code(text: &str) -> String {
    let mut code = String::with_capacity(text.len());
    let (mut rest, mut depth) = (text, 0_usize);
    while let Some(c) = rest.chars().next() {
        let read = match rest.get(..2) {
            Some("//") if depth == 0 => rest.find('\n').unwrap_or(rest.len()),
            Some("/*") => {
                depth += 1;
                2
            }
            Some("*/") if depth > 0 => {
                depth -= 1;
                2
            }
            _ => {
                if depth == 0 && !c.is_whitespace() {
                    code.push(c);
                }
                c.len_utf8()
            }
        };
        rest = &rest[read..];
    }
    code
}

fn said(text: &'static str, with: &[(&str, &str)], for_market: bool) -> Option<Advice> {
    static WORDS: Once = Once::new();
    WORDS.call_once(|| bae_i18n::register_base(ZH.iter().copied()));
    let mut text = tr(text).to_owned();
    for (name, value) in with {
        text = text.replace(name, value);
    }
    Some(Advice { text, for_market })
}

/// `“Glow”, “Blur”`: the first few, and how many more there are. (A plug-in and its one effect are
/// often called the same: once is enough.)
fn listed(names: &[String]) -> String {
    const MOST: usize = 5;
    let mut seen = BTreeSet::new();
    let names: Vec<&String> = names.iter().filter(|name| seen.insert(*name)).collect();
    let comma = if lang() == Lang::Zh { "、" } else { ", " };
    let shown: Vec<String> = names.iter().take(MOST).map(|n| format!("“{n}”")).collect();
    let shown = shown.join(comma);
    match names.len().saturating_sub(MOST) {
        0 => shown,
        more => shown + &tr(" and {n} more").replace("{n}", &more.to_string()),
    }
}

fn categories(package: &Package) -> Option<Advice> {
    let effects = package.manifest.effects.iter();
    // (As it is written: the menu takes it like that, and " Stylize" is another one there.)
    let wrong = effects.filter(|e| !EFFECT_CATEGORIES.contains(&e.category.as_str()));
    let wrong: Vec<String> = wrong
        .map(|e| match e.category.trim() {
            "" => e.name.clone(),
            _ => format!("{} (`{}`)", e.name, e.category),
        })
        .collect();
    if wrong.is_empty() {
        return None;
    }
    let (chinese, comma) = match lang() {
        Lang::Zh => (true, "、"),
        Lang::En => (false, ", "),
    };
    let all = EFFECT_CATEGORIES.iter().map(|category| {
        let zh = bae_i18n::translation(category).filter(|_| chinese);
        zh.map_or((*category).to_owned(), |zh| format!("{category}（{zh}）"))
    });
    let all: Vec<String> = all.collect();
    said(
        "The Effect menu has no such category, or none is given: {names}. They end up in one of their own, where nobody looks. Set `category` in [[effect]] to one of these: {all}.",
        &[("{names}", &listed(&wrong)), ("{all}", &all.join(comma))],
        true,
    )
}

/// What the user reads as a name: how it is called, and where its Chinese is (`effect.glow`).
fn names(package: &Package) -> Vec<(&str, String)> {
    let m = &package.manifest;
    let mut names = vec![(m.plugin.name.as_str(), "plugin".to_owned())];
    names.extend((m.effects.iter()).map(|e| (e.name.as_str(), format!("effect.{}", e.id))));
    names.extend((m.presets.iter()).map(|f| (f.name.as_str(), format!("preset.{}", f.id))));
    names.extend((m.templates.iter()).map(|f| (f.name.as_str(), format!("template.{}", f.id))));
    names.extend((m.commands.iter()).map(|c| (c.name.as_str(), format!("command.{}", c.id))));
    let automations = m.automations.iter();
    names.extend(automations.map(|a| (a.name.as_str(), format!("automation.{}", a.id))));
    names
}

fn chinese_names(package: &Package) -> Option<Advice> {
    let names = names(package);
    let without = names.iter().filter(|(_, at)| {
        let path: Vec<&str> = at.split('.').chain(["name"]).collect();
        (package.locale.of(crate::locale::ZH, &path)).is_none_or(|name| name.trim().is_empty())
    });
    let without: Vec<_> = without.collect();
    let (_, at) = without.first()?;
    let shown: Vec<String> = without.iter().map(|(name, _)| (*name).to_owned()).collect();
    said(
        "There is no Chinese name for {names}: in the Chinese interface the English one is shown. Write it into locales/zh-CN.toml, the first of them as `[{at}]` and below it `name = \"...\"`. The market takes it without, too: we can add the Chinese when it is listed.",
        &[("{names}", &listed(&shown)), ("{at}", at)],
        false,
    )
}

fn english_names(package: &Package) -> Option<Advice> {
    let chinese = |c: char| matches!(c, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}');
    let names = names(package);
    let wrong = names.iter().filter(|(name, _)| name.contains(chinese));
    let wrong: Vec<String> = wrong.map(|(name, _)| (*name).to_owned()).collect();
    if wrong.is_empty() {
        return None;
    }
    said(
        "The English name is a Chinese one: {names}. In the English interface nobody can read it. Write the English name into bae-plugin.toml, and the Chinese one into locales/zh-CN.toml.",
        &[("{names}", &listed(&wrong))],
        true,
    )
}

/// A translation whose file nobody can tell the language of is read by nobody.
fn languages(package: &Package) -> Option<Advice> {
    let files = package.locale.misnamed();
    if files.is_empty() {
        return None;
    }
    said(
        "These are named after no language, so they are not read: {files}. Name them by the code of the language: zh-CN.toml, ja.toml, de.toml.",
        &[("{files}", &listed(files))],
        false,
    )
}

fn menus(package: &Package) -> Option<Advice> {
    let m = &package.manifest;
    let commands = m.commands.iter().map(|c| (&c.name, &c.menu));
    let all = commands.chain(m.automations.iter().map(|a| (&a.name, &a.menu)));
    let elsewhere =
        all.filter(|(_, menu)| (menu.as_deref()).is_some_and(|menu| menu != crate::scripts::MENU));
    let elsewhere: Vec<String> = elsewhere.map(|(name, _)| name.clone()).collect();
    if elsewhere.is_empty() {
        return None;
    }
    let menu = crate::scripts::MENU.split('/').map(tr);
    let menu = menu.collect::<Vec<_>>().join(" > ");
    said(
        "The menu given for {names} does not matter any more: all scripts are in {menu}. The line `menu` can stay; a [[command]] without one is in no menu.",
        &[("{names}", &listed(&elsewhere)), ("{menu}", &menu)],
        false,
    )
}

/// `bae.` is ours.
fn reserved(package: &Package) -> Option<Advice> {
    let id = package.id();
    if !crate::id::is_first_party(id) {
        return None;
    }
    said(
        "The id `{id}` begins with `bae.`: those are BAE's own, and such a plug-in is not installed. Take another `id` in [plugin].",
        &[("{id}", id)],
        true,
    )
}

/// The internal names of its effects, `<plug-in>/<effect>`, and what an `.aep` file keeps of them.
fn internal_names(package: &Package) -> Vec<(String, String)> {
    let effects = package.manifest.effects.iter();
    let names = effects.map(|e| format!("{}/{}", package.id(), e.id));
    // (An id is ASCII.)
    let names = names.map(|name| (name.get(..KEPT).unwrap_or(&name).to_owned(), name));
    names.map(|(kept, name)| (name, kept)).collect()
}

/// Two of its effects that are one and the same in an `.aep` file.
fn same_when_kept(package: &Package) -> Option<Advice> {
    let names = internal_names(package);
    let twice = |kept: &str| names.iter().filter(|(_, k)| k == kept).count() > 1;
    let same: Vec<String> = names
        .iter()
        .filter(|(_, kept)| twice(kept))
        .map(|(name, _)| name.clone())
        .collect();
    let (_, kept) = names.iter().find(|(_, kept)| twice(kept))?;
    said(
        "The first 31 bytes of these are the same, `{kept}`: {names}. An .aep file keeps no more of an effect's name, so there they are one effect. Make the `id` in [[effect]] shorter, or let it begin differently.",
        &[("{kept}", kept), ("{names}", &listed(&same))],
        true,
    )
}

fn too_long(package: &Package) -> Option<Advice> {
    let names = internal_names(package);
    let long = names.iter().filter(|(name, kept)| name != kept);
    let long: Vec<String> = long.map(|(name, _)| name.clone()).collect();
    if long.is_empty() {
        return None;
    }
    said(
        "Longer than 31 bytes: {names}. An .aep file keeps only the first 31. It works, but a shorter `id` in [[effect]] is better. Is the plug-in out already, leave it: projects have the id in them.",
        &[("{names}", &listed(&long))],
        false,
    )
}

fn param_ids(package: &Package) -> Option<Advice> {
    let params = (package.manifest.effects.iter()).flat_map(|e| &e.params);
    let large = params.filter(|p| p.id.max(p.end_id.unwrap_or(0)) > LARGEST_PARAM);
    let large: Vec<String> = large.map(|p| p.key.clone()).collect();
    if large.is_empty() {
        return None;
    }
    said(
        "The `id` of these parameters has more than 7 digits: {names}. After an .aep file is saved and opened again, they have their first values. 9999999 is the largest.",
        &[("{names}", &listed(&large))],
        true,
    )
}

/// All files of the folder, without what is passed over. (Those of a program are another matter:
/// nobody installs one from the market.)
fn all_files(package: &Package) -> Option<Vec<(String, u64)>> {
    let root = package.root.as_ref()?;
    if package.manifest.native.is_some() {
        return None;
    }
    let (mut found, mut folders) = (Vec::new(), vec![(String::new(), root.clone())]);
    while let Some((below, folder)) = folders.pop() {
        for entry in std::fs::read_dir(folder).ok()?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if contents::is_litter(&name) {
                continue;
            }
            let name = format!("{below}{name}");
            match entry.metadata() {
                Ok(m) if m.is_dir() => folders.push((format!("{name}/"), entry.path())),
                Ok(m) => found.push((name, m.len())),
                Err(_) => {}
            }
            if found.len() + folders.len() > MOST_FILES {
                return None;
            }
        }
    }
    found.sort_unstable();
    Some(found)
}

/// What is wrong with the files, before `bae plugin pack` or the market says so.
fn files(package: &Package) -> Vec<Option<Advice>> {
    let Some(all) = all_files(package) else {
        return Vec::new();
    };
    let of = |wrong: &dyn Fn(&str, u64) -> bool| -> Vec<String> {
        let wrong = all.iter().filter(|(name, size)| wrong(name, *size));
        wrong.map(|(name, _)| name.clone()).collect()
    };
    let say = |names: Vec<String>, text: &'static str| {
        (!names.is_empty()).then(|| said(text, &[("{names}", &listed(&names))], true))?
    };
    let mut advice = vec![
        say(
            of(&|name, _| !contents::has_a_use(name)),
            "A plug-in may not have files of this kind, and is not packed with them: {names}. Take them out of the folder.",
        ),
        say(
            of(&|name, _| contents::has_a_use(name) && !contents::is_plain(name)),
            "Not every system can have a file of this name: {names}. Name it differently.",
        ),
    ];
    if let Some(market) = &package.manifest.market {
        let pictures: Vec<&String> = market.cover.iter().chain(&market.screenshots).collect();
        advice.push(say(
            of(&|name, size| {
                size > LARGEST_PICTURE && pictures.iter().any(|picture| *picture == name)
            }),
            "The market takes pictures of up to 400 KB. Make these smaller: {names}.",
        ));
        if !all.iter().any(|(name, _)| contents::is_license(name)) {
            advice.push(said(
                "The market still needs the text of the licence: put it beside bae-plugin.toml, as a file named LICENSE.",
                &[],
                true,
            ));
        }
    }
    advice
}

/// Of a plug-in that says it is for the market.
fn for_the_market(package: &Package) -> Option<Advice> {
    let (m, market) = (&package.manifest, package.manifest.market.as_ref()?);
    let none = |text: &str| text.trim().is_empty();
    let missing = [
        ("license", m.plugin.license.as_deref().is_none_or(none)),
        ("description", none(&m.plugin.description)),
        ("authors", m.plugin.authors.iter().all(|a| none(a))),
        ("cover", market.cover.is_none()),
        ("repository", market.repository.is_none()),
    ];
    let missing = missing.iter().filter(|(_, missing)| *missing);
    let missing: Vec<String> = missing.map(|(key, _)| format!("`{key}`")).collect();
    if missing.is_empty() {
        return None;
    }
    said(
        "The market still needs {keys}. `cover` and `repository` belong into [market], the others into [plugin].",
        &[("{keys}", &missing.join(", "))],
        true,
    )
}

/// Every `match_name` in a preset.
fn match_names(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => {
            if let Some(name) = fields.get("match_name").and_then(Value::as_str) {
                found.insert(name.to_owned());
            }
            fields.values().for_each(|v| match_names(v, found));
        }
        Value::Array(all) => all.iter().for_each(|v| match_names(v, found)),
        _ => {}
    }
}

/// Presets with an effect of another plug-in: whoever does not have that one sees nothing of it.
/// (After Effects' own presets are not looked into.)
fn others_effects(package: &Package) -> Option<Advice> {
    let (m, root) = (&package.manifest, package.root.as_ref()?);
    let mut others = BTreeSet::new();
    let mut names = Vec::new();
    for preset in m.presets.iter().filter(|p| p.file.ends_with(".baepreset")) {
        let path = (preset.file.split('/')).fold(root.clone(), |path, part| path.join(part));
        let read = std::fs::read(path).ok();
        let read = read.and_then(|text| bae_model::read_json::<Value>(&text).ok());
        let mut found = BTreeSet::new();
        match_names(&read.unwrap_or_default(), &mut found);
        let ids = found
            .iter()
            .filter_map(|name| Some(name.split_once('/')?.0));
        let ids: BTreeSet<_> = ids
            .filter(|id| crate::id::check_plugin_id(id).is_ok())
            .filter(|id| *id != m.plugin.id && !m.dependencies.contains_key(*id))
            .map(str::to_owned)
            .collect();
        if !ids.is_empty() {
            names.push(preset.name.clone());
            others.extend(ids);
        }
    }
    let first = others.first()?.clone();
    let others: Vec<String> = others.into_iter().collect();
    said(
        "These presets use an effect of another plug-in ({others}): {names}. Whoever does not have it sees nothing of them. Name it in bae-plugin.toml: below `[dependencies]` the line `\"{first}\" = \"^1.0\"`.",
        &[
            ("{others}", &others.join(", ")),
            ("{names}", &listed(&names)),
            ("{first}", &first),
        ],
        true,
    )
}

const ZH: &[(&str, &str)] = &[
    (HEADING, "能装上。下面这些要改，或者可以更好："),
    (MORE, "插件市场的全部规定：{guide}"),
    (" and {n} more", " 等，另外还有 {n} 个"),
    (
        "The Effect menu has no such category, or none is given: {names}. They end up in one of their own, where nobody looks. Set `category` in [[effect]] to one of these: {all}.",
        "分类不对，或者没写分类：{names}。“效果”菜单里会单独多出一个分类，用户找不到。把 [[effect]] 里的 `category` 改成下面的一个（写英文）：{all}。",
    ),
    (
        "There is no Chinese name for {names}: in the Chinese interface the English one is shown. Write it into locales/zh-CN.toml, the first of them as `[{at}]` and below it `name = \"...\"`. The market takes it without, too: we can add the Chinese when it is listed.",
        "没有中文名：{names}。中文界面里只能显示英文。写进 locales/zh-CN.toml，比如第一个：先写一行 `[{at}]`，下面写 `name = \"中文名\"`。不写也能上架，上架时我们可以帮你补。",
    ),
    (
        "The English name is a Chinese one: {names}. In the English interface nobody can read it. Write the English name into bae-plugin.toml, and the Chinese one into locales/zh-CN.toml.",
        "该写英文名的地方写了中文：{names}。英文界面里看不懂。bae-plugin.toml 里写英文名，中文名写进 locales/zh-CN.toml。",
    ),
    (
        "The menu given for {names} does not matter any more: all scripts are in {menu}. The line `menu` can stay; a [[command]] without one is in no menu.",
        "{names} 写的菜单位置不起作用了：脚本都在“{menu}”里。`menu` 那一行可以留着；[[command]] 不写它，就不出现在菜单里。",
    ),
    (
        "The market still needs {keys}. `cover` and `repository` belong into [market], the others into [plugin].",
        "要上架还缺：{keys}。`cover` 和 `repository` 写在 [market] 里，别的写在 [plugin] 里。",
    ),
    (
        "These are named after no language, so they are not read: {files}. Name them by the code of the language: zh-CN.toml, ja.toml, de.toml.",
        "这些译文的文件名不是语言代号，BAE 不会读：{files}。改成语言的代号，例如 zh-CN.toml、ja.toml、de.toml。",
    ),
    (
        "The id `{id}` begins with `bae.`: those are BAE's own, and such a plug-in is not installed. Take another `id` in [plugin].",
        "编号 `{id}` 用了 `bae.` 开头：那是 BAE 自己用的，这样的插件装不上。[plugin] 里的 `id` 换一个。",
    ),
    (
        "The first 31 bytes of these are the same, `{kept}`: {names}. An .aep file keeps no more of an effect's name, so there they are one effect. Make the `id` in [[effect]] shorter, or let it begin differently.",
        "这几个的前 31 个字节一样，都是 `{kept}`：{names}。工程存成 .aep 时，效果的内部名只留这么长，它们就分不开了。把 [[effect]] 里的 `id` 改短，或者让开头不一样。",
    ),
    (
        "Longer than 31 bytes: {names}. An .aep file keeps only the first 31. It works, but a shorter `id` in [[effect]] is better. Is the plug-in out already, leave it: projects have the id in them.",
        "超过 31 个字节：{names}。工程存成 .aep 时只留前 31 个。能用，不过 [[effect]] 里的 `id` 短一点更好。已经发布过的不要改，用户的工程里存着它。",
    ),
    (
        "The `id` of these parameters has more than 7 digits: {names}. After an .aep file is saved and opened again, they have their first values. 9999999 is the largest.",
        "这些参数的 `id` 超过 7 位数：{names}。工程存成 .aep 再打开，它们会变回默认值。最大用 9999999。",
    ),
    (
        "A plug-in may not have files of this kind, and is not packed with them: {names}. Take them out of the folder.",
        "插件里不能有这种文件，有它就不能打包：{names}。从文件夹里拿走。",
    ),
    (
        "Not every system can have a file of this name: {names}. Name it differently.",
        "这样的文件名在有的系统上不能用：{names}。换一个名字。",
    ),
    (
        "The market takes pictures of up to 400 KB. Make these smaller: {names}.",
        "市场里的图每张最多 400 KB，把这几张缩小：{names}。",
    ),
    (
        "The market still needs the text of the licence: put it beside bae-plugin.toml, as a file named LICENSE.",
        "要上架还缺许可证全文：存成文件 LICENSE，和 bae-plugin.toml 放在一起。",
    ),
    (
        "These presets use an effect of another plug-in ({others}): {names}. Whoever does not have it sees nothing of them. Name it in bae-plugin.toml: below `[dependencies]` the line `\"{first}\" = \"^1.0\"`.",
        "这些预设用到了别的插件的效果（{others}）：{names}。没装那个插件的人，用了没有画面。在 bae-plugin.toml 里写明：`[dependencies]` 下面加一行 `\"{first}\" = \"^1.0\"`。",
    ),
    (
        "Since {old}, which is installed here, the shader or the parameters of {names} changed, or it is gone, but the version only went up a little. Draw the same frame with both and compare. If it is the same picture, leave the version. If it is another one, make it {next}: people are asked before they get it, and no old project looks different by itself.",
        "和这台电脑上装着的 {old} 比，{names} 的着色器或参数改过（或者没有了），版本却只升了小号。用两版画同一帧比一下：画面一样，版本不用改；不一样，就把版本写成 {next}，这样用户点了才换，旧工程的画面不会自己变。",
    ),
];
