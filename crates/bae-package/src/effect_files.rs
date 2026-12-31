//! Files an effect of somebody else's reads that no asset of the project names (an AE plug-in's
//! tables, models: `PF_Cmd_GET_EXTERNAL_DEPENDENCIES`). They are not packed, as AE's Collect
//! Files does not copy them either: the report says which there are.

use std::sync::{Arc, RwLock};

use bae_model::{PrimPath, PrimType, Stage, Value};

/// Knows what effects read.
pub trait EffectFiles: Send + Sync + std::fmt::Debug {
    /// What the effect at `effect` says it needs; `None`: nothing.
    fn of(&self, stage: &Stage, effect: &PrimPath) -> Option<String>;
}

static INSTALLED: RwLock<Option<Arc<dyn EffectFiles>>> = RwLock::new(None);

/// From now on `files` is asked about the effects of a project that is packed.
pub fn install_effect_files(files: Arc<dyn EffectFiles>) {
    *INSTALLED.write().unwrap() = Some(files);
}

/// Of the effects in `comps`: what each is called and what it needs, each said once.
pub(crate) fn said(stage: &Stage, comps: &[PrimPath]) -> Vec<String> {
    let Some(files) = INSTALLED.read().unwrap().clone() else {
        return Vec::new();
    };
    let mut all: Vec<String> = Vec::new();
    for path in stage.traverse() {
        let Some(effect) = stage.prim(&path).filter(|v| v.is_a(&PrimType::EFFECT)) else {
            continue;
        };
        if !path.ancestors().any(|p| comps.contains(&p)) {
            continue;
        }
        let Some(needs) = files.of(stage, &path) else {
            continue;
        };
        let name = effect.value("name").and_then(Value::as_str);
        let name = name.unwrap_or_else(|| path.name());
        // (One to a line, as plug-ins write them.)
        let needs = needs.split(['\r', '\n']).map(str::trim);
        let needs: Vec<&str> = needs.filter(|n| !n.is_empty()).collect();
        let line = format!("{name}: {}", needs.join(", "));
        if !needs.is_empty() && !all.contains(&line) {
            all.push(line);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use bae_model::{AuthorId, CommandRegistry};
    use serde_json::json;

    #[derive(Debug)]
    struct Tables;

    impl EffectFiles for Tables {
        fn of(&self, stage: &Stage, effect: &PrimPath) -> Option<String> {
            let name = stage.prim(effect)?.value("match_name")?.as_str()?;
            (name == "TEST Table").then(|| "/a.lut\r/b.obj\r".to_owned())
        }
    }

    /// Two of one effect are said once, those of other comps not at all.
    #[test]
    fn effects_say_their_files() {
        install_effect_files(Arc::new(Tables));
        let mut stage = Stage::new();
        let commands = CommandRegistry::with_builtins();
        let user = AuthorId::new("user:test").unwrap();
        let mut run = |id: &str, params| {
            commands.execute(&mut stage, &user, id, params).unwrap();
        };
        for (path, kind) in [
            ("/one", "Comp"),
            ("/two", "Comp"),
            ("/one/a", "Effect"),
            ("/one/b", "Effect"),
            ("/one/c", "Effect"),
            ("/two/d", "Effect"),
        ] {
            run("prim.create", json!({"path": path, "prim_type": kind}));
        }
        for (path, name) in [
            ("/one/a", "TEST Table"),
            ("/one/b", "TEST Table"),
            ("/one/c", "TEST Other"),
            ("/two/d", "TEST Table"),
        ] {
            for attr in ["match_name", "name"] {
                let value = Value::String(name.into());
                run(
                    "attr.set",
                    json!({"path": path, "attr": attr, "value": value}),
                );
            }
        }
        let one = [PrimPath::new("/one").unwrap()];
        assert_eq!(said(&stage, &one), ["TEST Table: /a.lut, /b.obj"]);
        assert!(said(&stage, &[]).is_empty());
    }
}
