//! What prims and properties are called where people read of them away from the
//! Timeline (the activity log, the history, versions, proposals): by the names
//! they see there, never by a path or an attribute's own name.

use std::sync::OnceLock;

use bae_model::{PrimPath, PrimType, Stage, Value};

use crate::i18n::tr;

/// The name of an attribute as the Timeline shows it, of a prim of this type
/// (an effect: with this match name).
pub type PropertyName = fn(Option<&PrimType>, Option<&str>, &str) -> String;

static PROPERTY: OnceLock<PropertyName> = OnceLock::new();

/// Properties are called what `name` says: the crate with the Timeline knows
/// their names and those of the effects' parameters.
pub fn set_property_names(name: PropertyName) {
    let _ = PROPERTY.set(name);
}

/// The name of an applied effect as Effect Controls shows it, by its match name and the
/// name it is stored with.
pub type EffectName = fn(&str, &str) -> String;

static EFFECT: OnceLock<EffectName> = OnceLock::new();

/// Effects are called what `name` says: in the UI's language, while they have the name they
/// were applied with.
pub fn set_effect_names(name: EffectName) {
    let _ = EFFECT.set(name);
}

/// What attribute `attr` is called on a prim of type `kind`, which may be gone
/// (`match_name`: an effect's).
pub fn property_of(kind: Option<&str>, match_name: Option<&str>, attr: &str) -> String {
    if let Some(name) = PROPERTY.get() {
        return name(kind.map(PrimType::parse).as_ref(), match_name, attr);
    }
    // `transform:anchor_point`: "Anchor Point".
    let last = attr.rsplit(':').next().unwrap_or(attr);
    let words: Vec<String> = (last.split('_'))
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
        })
        .collect();
    tr(&words.join(" ")).to_owned()
}

/// What attribute `attr` of the prim at `path` is called.
pub fn property(stage: &Stage, path: &PrimPath, attr: &str) -> String {
    let prim = stage.prim(path);
    let said = |attr: &str| prim.as_ref()?.value(attr)?.as_str();
    let kind = prim.as_ref().and_then(|p| p.prim_type());
    property_of(kind.map(PrimType::as_str), said("match_name"), attr)
}

/// What a prim is called: `title`, the name given to it; else what it is, for
/// what has no name of its own; else the last part of its path, as the
/// Timeline does. `match_name`: an effect's.
pub fn called(
    title: Option<&str>,
    kind: Option<&str>,
    match_name: Option<&str>,
    name: &str,
) -> String {
    if let Some(title) = title.filter(|t| !t.is_empty()) {
        return match (match_name, EFFECT.get()) {
            (Some(effect), Some(shown)) => shown(effect, title),
            _ => title.to_owned(),
        };
    }
    // `range_2`: Range Selector 2.
    if kind == Some("TextSelector")
        && let Some((which, n)) = name.rsplit_once('_')
    {
        let what = match which {
            "wiggly" => "Wiggly Selector",
            "expression" => "Expression Selector",
            _ => "Range Selector",
        };
        return format!("{} {n}", tr(what));
    }
    // (What holds a layer's effects is a folder without a name.)
    let kind = kind.filter(|k| *k != "Folder");
    let what = match (kind, name) {
        (Some("Marker"), _) => "Marker",
        (Some("Project"), _) => "Project",
        (_, "layer_styles") => "Layer Styles",
        (None, "effects") => "Effects",
        (None, "masks") => "Masks",
        (None, "layers") => "Layers",
        (None, "contents") => "Contents",
        (None, "markers") => "Markers",
        _ => return name.to_owned(),
    };
    tr(what).to_owned()
}

/// What the prim at `path` is called; `None`: there is none.
pub fn prim(stage: &Stage, path: &PrimPath) -> Option<String> {
    let view = stage.prim(path)?;
    let title = match view.value("name") {
        Some(Value::String(s)) => Some(s.as_str()),
        _ => None,
    };
    let kind = view.prim_type().map(PrimType::as_str);
    let effect = view.value("match_name").and_then(|v| v.as_str());
    Some(called(title, kind, effect, path.name()))
}

/// Where the prim at `path` is: `Comp ▸ Layer ▸ Effect`; `None`: there is none.
pub fn place(stage: &Stage, path: &PrimPath) -> Option<String> {
    let mut parts = vec![prim(stage, path)?];
    let is = |p: &PrimPath, kind: &PrimType| stage.prim(p).is_some_and(|v| v.is_a(kind));
    for kind in [PrimType::LAYER, PrimType::COMP] {
        if let Some(p) = path.ancestors().find(|p| is(p, &kind)) {
            parts.extend(prim(stage, &p));
        }
    }
    parts.reverse();
    Some(parts.join(" ▸ "))
}
