//! The parameters expressions name in English or Chinese, by number.
//!
//! After Effects looks a parameter up by the name it shows, in the language it
//! runs in: `effect("Drift Over Time")("Direction")`, as its own presets have
//! it, fails in a Chinese AE and turns the expression off (AE 26.2.1; applying
//! the preset there translates it), and `effect("Speed")("滑块")` in an English
//! one. `effect("Drift Over Time")(1)` works in all of them.
//!
//! An effect nobody renamed is written with the name its expressions have
//! ([`super::definitions::Definitions::quoted_name`]). Where some have its
//! English name and others its Chinese one, all get the one it has in BAE.

use super::definitions::quotes;
use super::effects::{self, EffectDefs};
use super::*;
use bae_model::effect::EffectParamDef;
use std::borrow::Cow;
use std::collections::HashSet;

/// `doc` with the names of built-in effects' parameters in its expressions as
/// numbers, where the effect's name tells which effect it is.
pub(super) fn numbered<'a>(doc: &'a Interchange, defs: &dyn EffectDefs) -> Cow<'a, Interchange> {
    let mut names = Names {
        defs,
        quoted: HashSet::new(),
        effects: HashMap::new(),
        own: Vec::new(),
        shown: HashMap::new(),
        places: HashMap::new(),
    };
    doc.prims.iter().for_each(|t| quotes(t, &mut names.quoted));
    doc.prims.iter().for_each(|t| names.collect(t));
    if !doc.prims.iter().any(|t| names.has(t)) {
        return Cow::Borrowed(doc);
    }
    let mut doc = doc.clone();
    doc.prims.iter_mut().for_each(|t| names.number(t));
    Cow::Owned(doc)
}

struct Names<'d, 'a> {
    defs: &'d dyn EffectDefs,
    /// What the expressions have between quotes.
    quoted: HashSet<&'a str>,
    /// The effects there are of each name: those called so, then those shown so
    /// in another language.
    effects: HashMap<String, [Vec<Named>; 2]>,
    /// Those on the layer an expression is on, with their other names.
    own: Vec<(Named, Vec<String>)>,
    /// What each effect is called while nobody renames it, once asked for.
    shown: HashMap<String, Vec<String>>,
    /// Where each effect's parameters are, once asked for.
    places: HashMap<String, Places>,
}

/// An effect's name and matchName.
type Named = (String, String);

/// AE's effects whose parameters keep their names: Puppet's and Paint's are in
/// groups BAE does not list, and the others open a dialog when a script adds
/// them, so that nobody has compared their numbers. All others' are AE's:
/// `property(n).matchName` in AE 26.2.1, 293 effects with 3707 parameters of the
/// table and 74 more, group ends and hidden parameters counted, Compositing
/// Options after them.
const NOT_NUMBERED: &[&str] = &[
    "ADBE Apply Color LUT",
    "ADBE Apply Color LUT2",
    "ADBE FreePin3",
    "ADBE Numbers2",
    "ADBE Paint",
    "ADBE RefineMatte",
    "ADBE Samurai",
];

/// An effect's parameters by their English and Chinese names: the number AE
/// gives each, or `None` where that would not be the same one everywhere.
type Places = HashMap<String, Option<usize>>;

impl<'a> Names<'_, 'a> {
    fn collect(&mut self, tree: &'a PrimTree) {
        if let Some((effect, others)) = self.named(tree) {
            let names = others.into_iter().map(|n| (n, 1));
            for (name, other) in names.chain([(effect.0.clone(), 0)]) {
                let all = &mut self.effects.entry(name).or_default()[other];
                if !all.contains(&effect) {
                    all.push(effect.clone());
                }
            }
        }
        tree.children.iter().for_each(|c| self.collect(c));
    }

    /// The effect `tree` is, and what else it is called while nobody renames it.
    fn named(&mut self, tree: &PrimTree) -> Option<(Named, Vec<String>)> {
        let (name, mn) = (string(tree, "name")?, string(tree, "match_name")?);
        let defs = self.defs;
        let shown = self.shown.entry(mn.to_owned());
        let shown = shown.or_insert_with(|| defs.shown_names(mn));
        let others = bae_model::effect::names_elsewhere(shown, name);
        Some(((name.to_owned(), mn.to_owned()), others))
    }

    fn has(&mut self, tree: &PrimTree) -> bool {
        let outer = self.enter(tree);
        let mut sources = tree
            .spec
            .attrs
            .values()
            .filter_map(|a| a.expression.as_ref());
        let has = sources.any(|x| self.rewrite(&x.source).is_some())
            || tree.children.iter().any(|c| self.has(c));
        self.leave(outer);
        has
    }

    fn number(&mut self, tree: &mut PrimTree) {
        let outer = self.enter(tree);
        for x in tree
            .spec
            .attrs
            .values_mut()
            .filter_map(|a| a.expression.as_mut())
        {
            if let Some(source) = self.rewrite(&x.source) {
                x.source = source;
            }
        }
        tree.children.iter_mut().for_each(|c| self.number(c));
        self.leave(outer);
    }

    /// The effects of the outer layer, when `tree` is one with its own.
    fn enter(&mut self, tree: &PrimTree) -> Option<Vec<(Named, Vec<String>)>> {
        let effects = tree.children.iter().find(|c| c.name == "effects")?;
        let own = effects.children.iter();
        let own = own.filter_map(|t| self.named(t)).collect();
        Some(std::mem::replace(&mut self.own, own))
    }

    fn leave(&mut self, outer: Option<Vec<(Named, Vec<String>)>>) {
        if let Some(outer) = outer {
            self.own = outer;
        }
    }

    /// `source` with its names as numbers, and effects by one name; `None`: it
    /// stays as it is.
    fn rewrite(&mut self, source: &str) -> Option<String> {
        let mut out = String::new();
        let mut done = 0;
        // (`text`: a literal in `source`, without its quotes.)
        let mut put = |text: &str, new: &str| {
            let from = text.as_ptr() as usize - source.as_ptr() as usize - 1;
            out.push_str(&source[done..from]);
            out.push_str(new);
            done = from + text.len() + 2;
        };
        for (at, _) in source.match_indices("effect") {
            let before = source[..at].trim_end();
            if before.len() == at
                && before.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '$'))
            {
                continue;
            }
            let Some((effect, rest)) = called(&source[at + "effect".len()..]) else {
                continue;
            };
            let effects = self.called_so(effect, !before.ends_with('.'));
            if let Some((name, _)) = effects.first()
                && name != effect
                && self.quoted.contains(name.as_str())
                && effects.iter().all(|(n, _)| n == name)
            {
                put(effect, &format!("\"{name}\""));
            }
            let rest = rest.trim_start();
            let rest = rest.strip_prefix(".param").unwrap_or(rest);
            if let Some((param, _)) = called(rest)
                && let Some(place) = self.place(effects, param)
            {
                put(param, &place.to_string());
            }
        }
        (done > 0).then(|| out + &source[done..])
    }

    /// The effects an expression means by `effect`: the layer's own, or any.
    fn called_so(&self, effect: &str, own: bool) -> Vec<Named> {
        let mut here = self.own.iter().filter(|_| own);
        let here = (here.clone().find(|((name, _), _)| name == effect))
            .or_else(|| here.find(|(_, others)| others.iter().any(|n| n == effect)));
        if let Some((here, _)) = here {
            return vec![here.clone()];
        }
        let mut any = self.effects.get(effect).into_iter().flatten();
        any.find(|e| !e.is_empty()).cloned().unwrap_or_default()
    }

    /// The number of the parameter called `param` of `effects`, when it is the
    /// same in all that have one.
    fn place(&mut self, effects: Vec<Named>, param: &str) -> Option<usize> {
        let mut found = None;
        for (_, mn) in effects {
            let defs = self.defs;
            let places = self
                .places
                .entry(mn)
                .or_insert_with_key(|mn| places(mn, defs));
            match (places.get(param), found) {
                (None, _) => {}
                (Some(None), _) => return None,
                (Some(Some(n)), Some(other)) if *n != other => return None,
                (Some(n), _) => found = *n,
            }
        }
        found
    }
}

/// The text a call with one string literal has, `("Direction")`, and what
/// follows the call.
fn called(source: &str) -> Option<(&str, &str)> {
    let rest = source.trim_start().strip_prefix('(')?.trim_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let (text, rest) = rest[1..].split_once(quote)?;
    if text.contains(['\\', '\n', '\r']) {
        return None;
    }
    Some((text, rest.trim_start().strip_prefix(')')?))
}

fn places(mn: &str, defs: &dyn EffectDefs) -> Places {
    let mut out = Places::new();
    let Some(def) = defs.def(mn) else {
        return out;
    };
    // AE translates the names of its own effects only; the others' (a pseudo
    // effect's, a plug-in's) are the same in every language.
    let table = effects::ae_params(mn);
    let order: Option<Vec<u32>> = match table {
        Some(table) => Some(table.iter().map(|(id, _)| *id).collect()),
        // Those the table does not have: the controls AE's presets come with
        // (Drift Over Time), effects it no longer offers.
        None if mn.starts_with("ADBE ") && !NOT_NUMBERED.contains(&mn) => {
            let listed = |p: &&EffectParamDef| {
                (p.match_name.is_some() || !p.flags.hidden)
                    && !crate::aep::old_text::is_own(mn, p.id)
            };
            Some(def.params.iter().filter(listed).map(|p| p.id).collect())
        }
        None => None,
    };
    let params = def.params.iter().filter(|p| p.kind.value_type().is_some());
    let zh = if order.is_some() {
        defs.param_names_zh(&def)
    } else {
        Vec::new()
    };
    // (A definition from the project itself has the names of the AE it was made
    // in, which finds them.)
    for p in params {
        let place = order
            .as_ref()
            .and_then(|o| o.iter().position(|id| *id == p.id));
        let zh = zh.iter().filter(|(id, _)| *id == p.id);
        let names = zh.map(|(_, name)| name);
        for name in names.chain(Some(&p.name).filter(|n| n.is_ascii())) {
            out.entry(name.clone())
                .and_modify(|p| *p = None)
                .or_insert(place.map(|i| i + 1));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use bae_model::effect::{EffectDef, ParamKind};
    use bae_model::{Expression, PrimSpec};

    fn tree(name: &str, attrs: Vec<(&str, AttrSpec)>, children: Vec<PrimTree>) -> PrimTree {
        PrimTree {
            name: name.into(),
            spec: PrimSpec {
                attrs: attrs.into_iter().collect(),
                ..PrimSpec::default()
            },
            children,
        }
    }

    /// AE's Levels has Input Black third, after its histogram; an effect of
    /// another maker keeps its names, and what is no parameter stays.
    #[test]
    fn english_parameter_names_become_numbers() {
        let defs = |mn: &str| {
            let names: &[(u32, &str)] = match mn {
                "ADBE Slider Control" => &[(1, "Slider")],
                "ADBE Easy Levels2" => &[(1, "Channel:"), (3, "Input Black"), (4, "Input White")],
                "ADBE CM Throw" => &[(1, "Direction"), (2, "Speed")],
                "ADBE FreePin3" => &[(1, "Puppet Engine")],
                "Vendor Glow" => &[(1, "Slider"), (2, "Amount")],
                _ => return None,
            };
            let param = |&(id, name): &(u32, &str)| EffectParamDef {
                id,
                name: name.into(),
                match_name: None,
                kind: ParamKind::Angle,
                default: None,
                flags: Default::default(),
            };
            Some(EffectDef {
                match_name: mn.into(),
                name: mn.into(),
                category: String::new(),
                plugin: None,
                params: names.iter().map(param).collect(),
                thread_safe: true,
                gpu: false,
            })
        };
        let written = |source: &str| {
            let text = |s: &str| AttrSpec::with_value(Value::String(s.into()));
            let effect = |name, mn| {
                let attrs = vec![("name", text(name)), ("match_name", text(mn))];
                tree(name, attrs, vec![])
            };
            let mut opacity = AttrSpec::with_value(Value::Float(100.));
            opacity.expression = Some(Expression::new(source));
            let effects = vec![
                effect("Speed", "ADBE Slider Control"),
                effect("Levels", "ADBE Easy Levels2"),
                effect("Drift", "ADBE CM Throw"),
                effect("Puppet", "ADBE FreePin3"),
                effect("Both", "ADBE Slider Control"),
            ];
            let mut doc = Interchange::new(crate::format::Generator {
                name: "test".into(),
                version: String::new(),
            });
            let layer = |name, opacity, effects| {
                let effects = tree("effects", vec![], effects);
                tree(name, vec![("opacity", opacity)], vec![effects])
            };
            let other = vec![
                effect("Glow", "Vendor Glow"),
                effect("Both", "Vendor Glow"),
                effect("Else", "Vendor Glow"),
                effect("Else", "ADBE Slider Control"),
            ];
            let none = AttrSpec::with_value(Value::Float(1.));
            doc.prims = vec![layer("L", opacity, effects), layer("M", none, other)];
            let out = numbered(&doc, &defs);
            let changed = matches!(out, Cow::Owned(_));
            let spec = &out.prims[0].spec.attrs["opacity"];
            let source = spec.expression.as_ref().unwrap().source.clone();
            (source, changed)
        };
        for (source, want) in [
            (r#"effect("Speed")("Slider")"#, r#"effect("Speed")(1)"#),
            (r#"effect("Drift")("Speed")"#, r#"effect("Drift")(2)"#),
            // The layer's own, whatever others are called so.
            (r#"effect("Both")("Slider")"#, r#"effect("Both")(1)"#),
            (
                r#"s = thisComp.layer("A").effect( 'Speed' ) ( 'Slider' ).value * 2; effect("Levels")("Input Black") + s"#,
                r#"s = thisComp.layer("A").effect( 'Speed' ) ( 1 ).value * 2; effect("Levels")(3) + s"#,
            ),
            (
                r#"effect("Speed").param("Slider")"#,
                r#"effect("Speed").param(1)"#,
            ),
        ] {
            assert_eq!(written(source), (want.to_owned(), true));
        }
        for source in [
            r#"effect("Speed")(1)"#,
            r#"effect("Speed")("ADBE Slider Control-0001")"#,
            r#"thisComp.layer("M").effect("Glow")("Amount")"#,
            // Of either maker: which one it is depends on the layer.
            r#"thisComp.layer(index + 1).effect("Both")("Slider")"#,
            r#"effect("Else")("Slider")"#,
            r#"effect("Puppet")("Puppet Engine")"#,
            r#"effect("Nobody")("Slider")"#,
            r#"myeffect("Speed")("Slider") + text.sourceText"#,
        ] {
            assert_eq!(written(source), (source.to_owned(), false));
        }
    }

    /// Expressions with an effect's Chinese name and its parameter's: the number
    /// works in every After Effects; the name stays, unless others have the
    /// English one.
    #[test]
    fn chinese_names_become_numbers_too() {
        struct Defs;
        impl EffectDefs for Defs {
            fn def(&self, mn: &str) -> Option<EffectDef> {
                let slider = EffectParamDef {
                    id: 1,
                    name: "Slider".into(),
                    match_name: None,
                    kind: ParamKind::Angle,
                    default: None,
                    flags: Default::default(),
                };
                (mn == "ADBE Slider Control").then(|| EffectDef {
                    match_name: mn.into(),
                    name: "Slider Control".into(),
                    category: String::new(),
                    plugin: None,
                    params: vec![slider],
                    thread_safe: true,
                    gpu: false,
                })
            }
            fn default_names(&self, _: &str) -> Vec<String> {
                ["Slider Control", "滑块控制"].map(String::from).to_vec()
            }
            fn param_names_zh(&self, _: &EffectDef) -> Vec<(u32, String)> {
                vec![(1, "滑块".into())]
            }
        }
        // What is written of the expressions `sources`, one a layer, each with two
        // sliders nobody renamed and one called 速度; and the names AE gets.
        let written = |sources: &[&str]| {
            let text = |s: &str| AttrSpec::with_value(Value::String(s.into()));
            let layer = |source: &&str| {
                let effect = |name: &str| {
                    let mn = text("ADBE Slider Control");
                    tree(name, vec![("name", text(name)), ("match_name", mn)], vec![])
                };
                let effects = ["Slider Control", "Slider Control 2", "速度"].map(effect);
                let mut opacity = AttrSpec::with_value(Value::Float(100.));
                opacity.expression = Some(Expression::new(*source));
                let effects = tree("effects", vec![], effects.to_vec());
                tree("L", vec![("opacity", opacity)], vec![effects])
            };
            let mut doc = Interchange::new(crate::format::Generator {
                name: "test".into(),
                version: String::new(),
            });
            doc.prims = sources.iter().map(layer).collect();
            let doc = numbered(&doc, &Defs).into_owned();
            let source = |t: &PrimTree| t.spec.attrs["opacity"].expression.clone();
            let sources = doc.prims.iter().filter_map(source).map(|x| x.source);
            let sources: Vec<String> = sources.collect();
            let defs = super::super::definitions::Definitions::new(&doc, &Defs);
            let name = |name| defs.quoted_name("ADBE Slider Control", name);
            (sources, [name("Slider Control"), name("Slider Control 2")])
        };
        let named = |names: [&str; 2]| names.map(|n| (!n.is_empty()).then(|| n.to_owned()));
        for (sources, want, names) in [
            (
                vec![r#"effect("滑块控制")("滑块")"#],
                vec![r#"effect("滑块控制")(1)"#],
                ["滑块控制", ""],
            ),
            (
                vec![r#"thisComp.layer("L").effect("滑块控制 2")(1) + effect("速度")("滑块")"#],
                vec![r#"thisComp.layer("L").effect("滑块控制 2")(1) + effect("速度")(1)"#],
                ["", "滑块控制 2"],
            ),
            (
                vec![
                    r#"effect("滑块控制")("滑块")"#,
                    r#"effect("Slider Control")("Slider")"#,
                ],
                vec![
                    r#"effect("Slider Control")(1)"#,
                    r#"effect("Slider Control")(1)"#,
                ],
                ["Slider Control", ""],
            ),
        ] {
            let want = want.into_iter().map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(written(&sources), (want, named(names)));
        }
    }
}
