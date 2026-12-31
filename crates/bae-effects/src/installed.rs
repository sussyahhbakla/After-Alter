//! The effects there are, as After Effects lists them for scripts (`app.effects`) and plug-ins
//! (`AEGP_GetNextInstalledEffect`): by its names, in its order. ([`bae_app::InstalledEffects`])

use std::collections::BTreeMap;

use bae_app::{InstalledEffect, Registry};
use bae_model::{ColdCollect as _, ColdSort as _, EffectDef};

/// BAE's own effect `own` as AE says it to plug-ins, in AE's Chinese version if `chinese`
/// (26.2.1 says 双向模糊, 模糊和锐化). Those AE has in no menu (the old ones it keeps for old
/// projects, Paint, Puppet) are in a category that says so, by which they are left out.
/// The controls that come with presets have no category.
pub fn as_in_ae(own: &EffectDef, chinese: bool) -> InstalledEffect {
    /// Layer ▸ Camera ▸ Create Stereo 3D Rig brings it.
    const STEREO: &str = "ADBE Stereo 3D Controls";
    let category = match own.category.as_str() {
        category if bae_catalog::ae_effect(&own.match_name).is_some() || own.plugin.is_some() => {
            category
        }
        _ if own.match_name == STEREO => "",
        "" => "",
        _ => bae_model::effect::UNLISTED,
    };
    let own = InstalledEffect {
        match_name: own.match_name.clone(),
        name: own.name.clone(),
        category: category.to_owned(),
    };
    if chinese { in_chinese(own) } else { own }
}

/// By the names AE's and BAE's own have there.
fn in_chinese(mut effect: InstalledEffect) -> InstalledEffect {
    let aes = bae_catalog::ae_effect(&effect.match_name).map(|e| e.name_zh);
    let own = || Some(crate::get(&effect.match_name)?.info.name_zh.as_str());
    if let Some(name) = aes.or_else(own).filter(|name| !name.is_empty()) {
        effect.name = name.to_owned();
    }
    if let Some(category) = bae_i18n::translation(&effect.category) {
        effect.category = category.to_owned();
    }
    effect
}

/// Those of `defs`, and those that are still to be read as their files say them (`waiting`), in
/// AE's order.
pub fn list(
    defs: &Registry<EffectDef>,
    waiting: Vec<InstalledEffect>,
    chinese: bool,
) -> Vec<InstalledEffect> {
    let waiting = waiting.into_iter().map(|e| match chinese {
        true => in_chinese(e),
        false => e,
    });
    let by_name = |e: InstalledEffect| (e.match_name.clone(), e);
    let mut all: BTreeMap<String, InstalledEffect> = waiting.map(by_name).cold_map();
    // (One that has just been read is in both.)
    let defs = defs.snapshot();
    let there = defs.iter().map(|entry| as_in_ae(entry.item(), chinese));
    all.extend(there.map(by_name));
    let mut all: Vec<_> = all.into_values().collect();
    all.cold_sort_by_cached_key(|e| bae_catalog::installed_order(&e.match_name).0);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AE's own effects as its Chinese version says them, others as they are; the old ones it
    /// hides in the category it hides them in.
    #[test]
    fn plug_ins_are_told_of_effects_as_in_ae() {
        let told_of =
            |plugin: Option<&str>, match_name: &str, name: &str, category: &str, chinese| {
                let own = bae_model::EffectDef {
                    match_name: match_name.into(),
                    name: name.into(),
                    category: category.into(),
                    plugin: plugin.map(|id| bae_model::effect::PluginRef {
                        id: id.into(),
                        version: String::new(),
                    }),
                    params: Vec::new(),
                    thread_safe: true,
                    gpu: true,
                };
                let said = as_in_ae(&own, chinese);
                assert_eq!(said.match_name, match_name);
                (said.name, said.category)
            };
        let told = |match_name: &str, name: &str, category: &str, chinese| {
            told_of(None, match_name, name, category, chinese)
        };
        let is = |name: &str, category: &str| (name.to_owned(), category.to_owned());
        let blur = |chinese| {
            told(
                "ADBE Bilateral",
                "Bilateral Blur",
                "Blur & Sharpen",
                chinese,
            )
        };
        assert_eq!(blur(true).0, "\u{53cc}\u{5411}\u{6a21}\u{7cca}");
        assert_eq!(blur(false), is("Bilateral Blur", "Blur & Sharpen"));
        let old = |chinese| told("ADBE Box Blur", "Box Blur", "Obsolete", chinese);
        assert_eq!(old(false), is("Box Blur", "_Obsolete"));
        assert_eq!(old(true).0, "\u{65b9}\u{6846}\u{6a21}\u{7cca}");
        // Others' are as they say themselves.
        let other = told_of(Some("vendor"), "Vendor", "Glow", "Vendor", true);
        assert_eq!(other, is("Glow", "Vendor"));
        // All of BAE's own, as AE 26.2.1 lists them (Chinese version, `app.effects`): those of
        // its menu in their categories, the presets' controls in none, the rest hidden.
        let menu: std::collections::HashSet<&str> = bae_catalog::ae_effects()
            .iter()
            .map(|e| e.match_name)
            .collect();
        let mut controls = 0;
        for own in crate::builtins().iter().map(|own| &own.info) {
            let said = told(&own.match_name, &own.name, &own.category, true);
            assert!(!said.0.is_empty(), "{}", own.match_name);
            let hidden = said.1 == bae_model::effect::UNLISTED;
            if menu.contains(own.match_name.as_str()) {
                assert!(!hidden && !said.1.is_empty(), "{}", own.match_name);
            } else {
                assert!(hidden || said.1.is_empty(), "{}", own.match_name);
            }
            if said.1.is_empty() {
                controls += 1;
                assert!(!said.0.is_ascii(), "{}: {}", own.match_name, said.0);
            }
        }
        assert!(controls > 40, "{controls}");
        assert_eq!(
            told("ADBE FreePin3", "Puppet", "Distort", false).1,
            "_Obsolete"
        );
        assert_eq!(
            told("ADBE Paint", "Paint", "Generate", false).1,
            "_Obsolete"
        );
    }

    /// What waits to be read is in the list from the beginning, in its place, and once.
    #[test]
    fn the_list_has_those_that_are_not_read_yet() {
        let defs = Registry::default();
        let own = |match_name: &str| {
            let own = crate::get(match_name).unwrap().registered_def();
            let id = bae_render::effect::registry_id(match_name).into_owned();
            defs.register(bae_app::Owner::module("test"), id, own)
                .unwrap();
        };
        own("ADBE Gaussian Blur 2");
        own("CC Lens");
        let waits = |match_name: &str, name: &str| InstalledEffect {
            match_name: match_name.into(),
            name: name.into(),
            category: "Vendor".into(),
        };
        let waiting = || {
            vec![
                waits("Vendor Glow", "Glow"),
                waits("CC Lens", "Another"),
                waits("A Vendor", "Shine"),
            ]
        };
        let names = |chinese| -> Vec<[String; 2]> {
            let all = list(&defs, waiting(), chinese).into_iter();
            all.map(|e| [e.match_name, e.name]).collect()
        };
        let is = [
            ["CC Lens", "CC Lens"],
            ["A Vendor", "Shine"],
            ["Vendor Glow", "Glow"],
            ["ADBE Gaussian Blur 2", "Gaussian Blur"],
        ];
        assert_eq!(names(false), is.map(|e| e.map(str::to_owned)));
        assert_eq!(names(true)[3][1], "\u{9ad8}\u{65af}\u{6a21}\u{7cca}");
    }
}
