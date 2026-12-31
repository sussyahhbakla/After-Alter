//! The effects an app has, for everything that asks for one by its AE matchName: panels,
//! scripts, reading and writing AE projects, and expressions, which name an effect's
//! parameters (`effect("Gaussian Blur")("Blurriness")`).
//!
//! [`crate::EffectsModule`] publishes them: a program with the effects has all of this,
//! whatever else it is made of.

use std::sync::{Arc, RwLock};

use bae_app::{Owner, Registry, Resources};
use bae_model::{EffectDef, EffectParamDef, ParamKind};
use bae_render::effect::registry_id;

use crate::catalog::EffectInfo;

/// The app's effect registries (definitions and catalog entries), as an app
/// resource for panels, menus and scripts.
#[derive(Clone)]
pub struct EffectRegistries {
    /// Parameter definitions (built-in and plugin effects).
    pub defs: Arc<Registry<EffectDef>>,
    /// Catalog entries of built-in effects (Chinese names, keywords).
    pub infos: Arc<Registry<EffectInfo>>,
}

impl std::fmt::Debug for EffectRegistries {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EffectRegistries").finish_non_exhaustive()
    }
}

impl EffectRegistries {
    /// The definition of `match_name`.
    pub fn def(&self, match_name: &str) -> Option<Arc<EffectDef>> {
        bae_render::effect::registered(&self.defs, match_name)
    }

    /// The catalog entry of `match_name` (built-in effects).
    pub fn info(&self, match_name: &str) -> Option<Arc<EffectInfo>> {
        bae_render::effect::registered(&self.infos, match_name)
    }
}

/// The registries every panel sees; also kept process-wide for code without
/// resources at hand (property labels in the timeline).
static GLOBAL: RwLock<Option<EffectRegistries>> = RwLock::new(None);

/// Makes `registries` the process-wide ones, which expressions name effects' parameters by.
pub fn publish(registries: EffectRegistries) {
    put(&mut GLOBAL.write().unwrap(), registries);
}

/// [`publish`] unless there are some: those of the process's app, not of another one made
/// beside it (tests, which take effects out of theirs).
pub(crate) fn publish_first(registries: EffectRegistries) {
    let mut global = GLOBAL.write().unwrap();
    if global.is_none() {
        put(&mut global, registries);
    }
}

/// The owner of the definitions [`define_pseudo`] registers.
const PSEUDO: &str = "project-pseudo-effects";

/// Registers pseudo effect `match_name` by the `definition` an instance of it carries (AE's
/// controls defined in XML, `Pseudo/…`, Dropdown Menu Controls among them), unless it is known.
pub fn define_pseudo(defs: &Registry<EffectDef>, match_name: &str, definition: &str) {
    let id = registry_id(match_name);
    if !bae_model::effect::is_pseudo(match_name) || defs.contains(&id) {
        return;
    }
    let def = serde_json::from_str::<EffectDef>(definition).ok();
    if let Some(def) = def.filter(|def| def.match_name == match_name) {
        let _ = defs.register(Owner::module(PSEUDO), id.into_owned(), def);
    }
}

fn put(global: &mut Option<EffectRegistries>, registries: EffectRegistries) {
    bae_anim::set_effect_params(Arc::new(ParamNames(registries.clone())));
    *global = Some(registries);
}

/// The names an effect has while nobody renamed it: in English, and in Chinese
/// where that is another; `def` is the app's definition of it. As the panels
/// show it, and AE for its own. Where BAE writes the name of a new one not as AE
/// does ("Change To Color"), that is the third.
pub fn default_names(match_name: &str, def: Option<&EffectDef>) -> Vec<String> {
    let (name, zh) = match bae_catalog::ae_effect(match_name) {
        Some(e) => (e.name, Some(e.name_zh)),
        None => match def {
            Some(def) => (&*def.name, bae_i18n::translation(&def.name)),
            None => return Vec::new(),
        },
    };
    let own = def.map(|def| &*def.name).filter(|own| *own != name);
    let zh = zh.filter(|zh| own.is_some() || *zh != name);
    [Some(name), zh, own]
        .into_iter()
        .flatten()
        .map(str::to_owned)
        .collect()
}

/// The Chinese names of `def`'s parameters, by id, where they are not the English
/// ones: an effect's own list first, as panels show them.
pub fn param_names_zh(def: &EffectDef) -> Vec<(u32, String)> {
    let info = global().and_then(|r| r.info(&def.match_name));
    chinese_names(def, info.as_deref())
}

fn chinese_names(def: &EffectDef, info: Option<&EffectInfo>) -> Vec<(u32, String)> {
    let own = info.map_or(&[][..], |i| &i.param_names_zh);
    let name = |p: &EffectParamDef| {
        let own = own.iter().find(|(id, _)| *id == p.id);
        let zh = own.map(|(_, zh)| zh.as_str());
        let zh = zh.or_else(|| bae_i18n::translation(&p.name))?;
        (zh != p.name).then(|| (p.id, zh.to_owned()))
    };
    def.params.iter().filter_map(name).collect()
}

/// Parameter names for expressions (`effect("Gaussian Blur")("Blurriness")`,
/// `("模糊度")` as zh AE writes it) from the effect definitions.
pub struct ParamNames(pub EffectRegistries);

impl bae_anim::EffectParams for ParamNames {
    fn id(&self, match_name: &str, name: &str) -> Option<u32> {
        let def = self.0.def(match_name)?;
        let named = |is: &dyn Fn(&EffectParamDef) -> bool| def.params.iter().find(|p| is(p));
        // The effect's own Chinese names first: the shared translations have
        // not all of them ("Contrast" is missing there).
        let info = self.0.info(match_name);
        let zh = |id: u32| {
            let names = info.as_ref().map_or(&[][..], |i| &i.param_names_zh);
            names.iter().any(|(i, zh)| *i == id && zh == name)
        };
        named(&|p| p.name == name || p.match_name.as_deref() == Some(name))
            .or_else(|| named(&|p| zh(p.id)))
            .or_else(|| named(&|p| bae_i18n::translation(&p.name) == Some(name)))
            .map(|p| p.id)
    }

    fn default_names(&self, match_name: &str) -> Vec<String> {
        default_names(match_name, self.0.def(match_name).as_deref())
    }

    fn name(&self, match_name: &str, id: u32) -> Option<String> {
        let def = self.0.def(match_name)?;
        def.param(id).map(|p| p.name.clone())
    }

    fn chinese_names(&self, match_name: &str) -> Vec<(u32, String)> {
        let def = self.0.def(match_name);
        let info = self.0.info(match_name);
        def.map_or_else(Vec::new, |def| chinese_names(&def, info.as_deref()))
    }

    fn count(&self, match_name: &str) -> Option<usize> {
        Some(ae_params(&*self.0.def(match_name)?).count())
    }

    fn id_at(&self, match_name: &str, index: usize) -> Option<u32> {
        let def = self.0.def(match_name)?;
        ae_params(&def).nth(index.checked_sub(1)?).map(|p| p.id)
    }

    fn position(&self, match_name: &str, id: u32) -> Option<usize> {
        param_position(&*self.0.def(match_name)?, id)
    }

    fn defaults(&self, match_name: &str) -> Vec<(u32, bae_model::Value)> {
        let Some(def) = self.0.def(match_name) else {
            return Vec::new();
        };
        // A point whose default is a fraction of the layer is not the same
        // on every layer.
        def.params
            .iter()
            .filter(|p| {
                p.flags.point_default_space() == bae_model::effect::PointDefaultSpace::Pixels
            })
            .filter_map(|p| Some((p.id, p.default.clone()?)))
            .collect()
    }

    fn counts(&self, match_name: &str, id: u32) -> bool {
        let def = self.0.def(match_name);
        let kind = def.as_ref().and_then(|def| Some(&def.param(id)?.kind));
        matches!(kind, Some(ParamKind::Slider { integer: true, .. }))
    }

    fn layers(&self, match_name: &str) -> Vec<(u32, bool)> {
        let Some(def) = self.0.def(match_name) else {
            return Vec::new();
        };
        (def.params.iter())
            .filter(|p| matches!(p.kind, ParamKind::Layer))
            .map(|p| (p.id, p.flags.default_ref == bae_model::effect::OWN_LAYER))
            .collect()
    }

    fn shares(&self, match_name: &str) -> Vec<(u32, [f64; 2])> {
        let Some(def) = self.0.def(match_name) else {
            return Vec::new();
        };
        let range = |p: &EffectParamDef| match &p.kind {
            ParamKind::Slider {
                valid_min,
                valid_max,
                display,
                ..
            } if display == "fraction" => Some([*valid_min, *valid_max]),
            _ => None,
        };
        // Those of 0 to 100 are percentages as they are.
        def.params
            .iter()
            .filter_map(|p| Some((p.id, range(p)?)))
            .filter(|(_, r)| r[1] > r[0] && *r != [0.0, 100.0])
            .collect()
    }

    fn range(&self, match_name: &str, id: u32) -> Option<[f64; 2]> {
        self.0.def(match_name)?.param(id)?.kind.range()
    }

    fn define(&self, match_name: &str, definition: &str) {
        define_pseudo(&self.0.defs, match_name, definition);
    }

    fn is_plugin(&self, match_name: &str) -> bool {
        // (BAE's own CC Particle World reads the Opacity Map there.)
        let def = self.0.def(match_name);
        def.is_some_and(|def| def.plugin.is_some() || match_name == "CC Particle World")
    }
}

/// The parameters AE lists for `def`, in its order: `effect("X")(n)` is the
/// n-th (group ends count, AE 26.2.1). BAE's own helpers have no place:
/// a built-in effect's hidden parameters without an AE matchName (the
/// Input Stage menu beside each layer parameter, the values Lumetri Color's
/// custom controls edit). A plugin's parameters all count.
pub fn ae_params(def: &EffectDef) -> impl Iterator<Item = &EffectParamDef> {
    def.params
        .iter()
        .filter(|p| def.plugin.is_some() || p.match_name.is_some() || !p.flags.hidden)
}

/// AE's 1-based position of parameter `id` of `def` (`None`: a helper AE
/// does not list, or no such parameter).
pub fn param_position(def: &EffectDef, id: u32) -> Option<usize> {
    ae_params(def).position(|p| p.id == id).map(|i| i + 1)
}

/// The effect registries of `resources`, or the process-wide ones.
pub fn registries(resources: &Resources) -> Option<EffectRegistries> {
    resources.get::<EffectRegistries>().cloned().or_else(global)
}

/// The process-wide registries.
pub fn global() -> Option<EffectRegistries> {
    GLOBAL.read().unwrap().clone()
}

/// The app's definition of `match_name` (the process-wide registries), for
/// code without resources at hand (reading presets on a worker).
pub fn definition(match_name: &str) -> Option<Arc<EffectDef>> {
    global()?.def(match_name)
}

/// BAE's effect definitions by AE matchName, for reading an AE project off
/// the UI thread, and for writing one. Resolve a missing name from the
/// installed AE plug-ins before deciding whether to keep a placeholder, or
/// that its parameters cannot be written: they may not have been read yet.
pub fn ae_effect_lookup(
    resources: &Resources,
) -> impl Fn(&str) -> Option<bae_model::effect::EffectDef> + Send + 'static {
    let effects = registries(resources);
    let pending = resources.get::<bae_app::PendingRegistrations>().cloned();
    let pending = pending.or_else(bae_app::PendingRegistrations::published);
    move |name| {
        let effects = effects.as_ref()?;
        let def = effects.def(name).or_else(|| {
            let known = bae_model::effect::registered_name(name);
            pending.as_ref()?.resolve(known);
            effects.def(name)
        })?;
        Some((*def).clone())
    }
}

/// Whether the UI shows Chinese.
pub fn chinese() -> bool {
    bae_i18n::lang() == bae_i18n::Lang::Zh
}

/// Localized label of `param` of effect `match_name`.
pub fn param_label(match_name: &str, param: &EffectParamDef) -> String {
    if chinese()
        && let Some(info) = global().and_then(|r| r.info(match_name))
        && let Some((_, zh)) = info.param_names_zh.iter().find(|(id, _)| *id == param.id)
    {
        return zh.clone();
    }
    bae_i18n::tr(&param.name).to_owned()
}

/// Localized label of parameter `id` of the effect at `effect` (the
/// timeline's property names); `None` when the effect is unknown.
pub fn param_label_of(match_name: &str, id: u32) -> Option<String> {
    let def = global()?.def(match_name)?;
    let param = def.param(id)?;
    Some(param_label(match_name, param))
}
