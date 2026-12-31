//! The fonts a comp is drawn with that this computer does not have: another one
//! is drawn instead, which nobody sees who looks at the finished movie only.

use bae_model::{PrimPath, Stage, Value};
use bae_package::FontUse;

/// The fonts of the text layers of `comp`, and of the comps in it, that are
/// neither installed nor came with the project, each with the layers. Those of
/// layers that are switched off are not counted. Not on the window's thread:
/// it waits until all fonts are known.
pub fn missing_fonts(stage: &Stage, comp: &PrimPath) -> Vec<FontUse> {
    let has = |name: &str| {
        let found = |fonts: &mut bae_text::FontSystem| {
            matches!(fonts.resolve(name), bae_text::FontMatch::Found(_)).then_some(())
        };
        bae_text::ask_fonts(found).is_some() || nobody_lacks(name)
    };
    missing(stage, comp, has)
}

/// [`missing_fonts`], each with the font that is drawn for it, where that is known (Linux).
pub fn missing_and_drawn(stage: &Stage, comp: &PrimPath) -> Vec<bae_render::MissingFont> {
    let with_other = |used: FontUse| {
        #[cfg(target_os = "linux")]
        let drawn = bae_text::ask_fonts(|fonts| fonts.drawn_for(&used.name)).map(|(name, _)| name);
        #[cfg(not(target_os = "linux"))]
        let drawn = None;
        bae_render::MissingFont { used, drawn }
    };
    let fonts = missing_fonts(stage, comp).into_iter();
    fonts.map(with_other).collect()
}

/// Whether `name` is After Effects' own font for emoji, which is on no computer (its projects and BAE's
/// name it for every emoji), and there are others to draw them with.
pub(crate) fn nobody_lacks(name: &str) -> bool {
    #[cfg(target_os = "linux")]
    return name == bae_text::EMOJI
        && bae_text::ask_fonts(|fonts| fonts.drawn_for(name)).is_some();
    #[cfg(not(target_os = "linux"))]
    return {
        let _ = name;
        false
    };
}

fn missing(stage: &Stage, comp: &PrimPath, has: impl Fn(&str) -> bool) -> Vec<FontUse> {
    let options = bae_package::CollectOptions {
        roots: vec![comp.clone()],
    };
    let is_on = |layer: &PrimPath| {
        let on = stage.prim(layer).and_then(|l| l.value("enabled").cloned());
        on != Some(Value::Bool(false))
    };
    let used = bae_package::collect::collect(stage, &options)
        .fonts
        .into_iter();
    used.filter(|font| !font.name.is_empty() && !has(&font.name))
        .filter_map(|mut font| {
            font.users.retain(is_on);
            (!font.users.is_empty()).then_some(font)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use bae_model::{AuthorId, CommandRegistry};
    use serde_json::json;

    use super::*;

    #[test]
    fn fonts_of_layers_that_are_drawn_and_not_there() {
        let mut stage = Stage::new();
        let mut reg = CommandRegistry::with_builtins();
        bae_motion::register_commands(&mut reg);
        let who = AuthorId::new("user:a").unwrap();
        let mut run = |id: &str, params: serde_json::Value| {
            let out = reg.execute(&mut stage, &who, id, params);
            out.unwrap_or_else(|e| panic!("{id}: {e}")).output["path"].clone()
        };
        let inner = run("comp.create", json!({"name": "inner"}));
        let outer = run("comp.create", json!({"name": "outer"}));
        let other = run("comp.create", json!({"name": "other"}));
        let mut text = |comp: &serde_json::Value, name: &str, font: &str| {
            let at =
                json!({"comp": comp, "name": name, "text": "a", "font": font, "position": [9, 9]});
            run("text.create", at)
        };
        let there = text(&outer, "there", "Here-Bold");
        let gone = text(&outer, "gone", "Gone-Bold");
        let nested = text(&inner, "nested", "Gone-Bold");
        let off = text(&outer, "off", "Off-Bold");
        text(&other, "elsewhere", "Elsewhere-Bold");
        run(
            "layer.create",
            json!({"comp": outer, "kind": "pre_comp", "source": inner}),
        );
        run(
            "layer.set_attr",
            json!({"layers": [off], "attr": "enabled", "value": {"type": "bool", "value": false}}),
        );
        let comp: PrimPath = serde_json::from_value(outer).unwrap();
        let found = missing(&stage, &comp, |name| name == "Here-Bold");
        let [font] = &found[..] else {
            panic!("{found:?}, not {there}")
        };
        assert_eq!(font.name, "Gone-Bold");
        let mut users: Vec<_> = font.users.iter().map(|u| json!(u)).collect();
        users.sort_by_key(|u| u.to_string());
        let mut wanted = vec![gone, nested];
        wanted.sort_by_key(|u| u.to_string());
        assert_eq!(users, wanted);
    }

    /// Emoji name a font that nobody can install: no reason to warn as long as there is one to draw them
    /// with. For every other font it is said which one that is.
    #[cfg(target_os = "linux")]
    #[test]
    fn emoji_lack_no_font_and_others_are_said_with_theirs() {
        use bae_text::EMOJI;
        let mut stage = Stage::new();
        let mut reg = CommandRegistry::with_builtins();
        bae_motion::register_commands(&mut reg);
        let who = AuthorId::new("user:a").unwrap();
        let mut run = |id: &str, params: serde_json::Value| {
            let out = reg.execute(&mut stage, &who, id, params);
            out.unwrap_or_else(|e| panic!("{id}: {e}")).output["path"].clone()
        };
        let comp = run("comp.create", json!({"name": "comp"}));
        for font in [EMOJI, "NobodyHasThis-Bold"] {
            run(
                "text.create",
                json!({"comp": comp, "text": "a", "font": font, "position": [9, 9]}),
            );
        }
        let comp: PrimPath = serde_json::from_value(comp).unwrap();
        let drawn = |name: &str| bae_text::ask_fonts(|fonts| fonts.drawn_for(name));
        let said = |names: &[&str]| {
            let each = names.iter().map(|name| (*name, drawn(name).map(|d| d.0)));
            each.map(|(name, font)| (name.to_owned(), font))
                .collect::<Vec<_>>()
        };
        let found = missing_and_drawn(&stage, &comp).into_iter();
        let mut found: Vec<_> = found.map(|f| (f.used.name, f.drawn)).collect();
        found.sort();
        if drawn(EMOJI).is_some() {
            assert_eq!(found, said(&["NobodyHasThis-Bold"]));
        } else {
            assert_eq!(found, said(&[EMOJI, "NobodyHasThis-Bold"]));
        }
    }
}
