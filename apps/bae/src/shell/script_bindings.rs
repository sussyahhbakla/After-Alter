//! Present installed script commands with the shell's existing menu and keymap registries.

use bae_app::{AppBuilder, Owner, Registry};
use bae_plugin::scripts::{ScriptBindings, ScriptEntry, SwitchedOff, TemplateEntry};
use bae_ui::{Binding, Chord, Invocation, KeymapBindings, MenuItemSpec};
use std::sync::Arc;

#[derive(Debug)]
struct Bindings {
    frame: Arc<crate::cep::Frame>,
    panels: Arc<Registry<bae_ui::PanelKind>>,
    menu: Arc<Registry<MenuItemSpec>>,
    keys: Arc<Registry<KeymapBindings>>,
}

pub(super) fn install(app: &mut AppBuilder) {
    let frame = Arc::new(crate::cep::Frame::default());
    app.insert_resource(frame.clone());
    let bindings = Bindings {
        frame,
        panels: app.registry(),
        menu: app.registry(),
        keys: app.registry(),
    };
    app.insert_resource::<Arc<dyn ScriptBindings>>(Arc::new(bindings));
}

impl ScriptBindings for Bindings {
    fn update(
        &self,
        id: &str,
        entries: &[ScriptEntry],
        templates: &[TemplateEntry],
        plugin: Option<&bae_plugin::LoadedPlugin>,
    ) {
        let owner = Owner::plugin(id);
        let pages = self.frame.update_pages(id, plugin, &self.panels);
        self.menu.batch(|tx| {
            tx.unregister_owner(&owner);
            for (key, title) in pages {
                let menu = MenuItemSpec::new(
                    &["Window", "Extensions"],
                    &title,
                    bae_ui::action::ids::OPEN_PANEL,
                )
                .params(serde_json::json!({"id": key, "float":[636,453]}))
                .workspace(bae_ui_motion::menus::WORKSPACE);
                if let Err(error) = tx.register(owner.clone(), format!("menu.window.{key}"), menu) {
                    tracing::warn!("{error}");
                }
            }
            for entry in entries {
                let Some(path) = &entry.menu else { continue };
                let action = &entry.info.id;
                let parts: Vec<_> = path.split('/').collect();
                let mut item = MenuItemSpec::new(&parts, &entry.info.title, action);
                item.title_zh = entry.name_zh.clone();
                if let Err(error) = tx.register(owner.clone(), action.as_str(), item) {
                    tracing::warn!("{error}");
                }
            }
            for template in templates {
                let new = bae_ui::action::ids::NEW_PROJECT;
                let path = ["File", "New", "From Template"];
                let mut item = MenuItemSpec::new(&path, &template.name, new)
                    .params(serde_json::json!({ "template": template.path }));
                item.title_zh = template.name_zh.clone();
                let key = format!("template.{id}.{}", template.id);
                if let Err(error) = tx.register(owner.clone(), key, item) {
                    tracing::warn!("{error}");
                }
            }
        });
        self.keys.batch(|tx| {
            tx.unregister_owner(&owner);
            for entry in entries {
                let action = &entry.info.id;
                for (workspace, shortcut) in &entry.shortcuts {
                    let chord = match Chord::parse(shortcut) {
                        Ok(chord) => chord,
                        Err(error) => {
                            tracing::warn!("{action}: {error}");
                            continue;
                        }
                    };
                    let binding = Binding {
                        chord,
                        action: action.clone(),
                        params: serde_json::Value::Null,
                        when: None,
                    };
                    let bindings = KeymapBindings::new(bae_ui::presets::AE_KEYMAP, vec![binding])
                        .for_workspace(workspace);
                    if let Err(error) =
                        tx.register(owner.clone(), format!("{action}.{workspace}"), bindings)
                    {
                        tracing::warn!("{error}");
                    }
                }
            }
        });
    }

    /// In the menu it would be in, with why it is not: a click leads to where it can be wanted all
    /// the same.
    fn switched_off(&self, effects: &[SwitchedOff]) {
        let owner = Owner::module("bae-plugin-switched-off");
        self.menu.batch(|tx| {
            tx.unregister_owner(&owner);
            for effect in effects {
                let Invocation { id, mut params } = Invocation::plugin_market();
                params["search"] = effect.name.as_str().into();
                let category = match effect.category.trim() {
                    "" => "Uncategorized",
                    category => category,
                };
                let title = format!("{} (too slow here, switched off)", effect.name);
                let mut item = MenuItemSpec::new(&["Effect", category], &title, &id).params(params);
                let zh = effect.name_zh.as_ref();
                item.title_zh = zh.map(|zh| format!("{zh}（在这张显卡上太慢，已停用）"));
                let key = format!("switched-off.{}", effect.effect);
                if let Err(error) = tx.register(owner.clone(), key, item) {
                    tracing::warn!("{error}");
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;
    use bae_plugin::{DirSource, PluginModule, PluginRuntime, Scope};

    #[test]
    fn panel_install_update_and_unload_revoke_old_pages() {
        let mut builder = AppBuilder::new();
        install(&mut builder);
        builder.add_module(PluginModule);
        let app = builder.build();
        let runtime = app.resource::<PluginRuntime>().unwrap();
        let pages = &app.resource::<Arc<crate::cep::Frame>>().unwrap().pages;
        let menu = app.get_registry::<MenuItemSpec>().unwrap();
        let kinds = app.get_registry::<bae_ui::PanelKind>().unwrap();
        let package = DirSource::new(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/examples/stagger"),
        );
        let id = runtime.load(&package, Scope::User).unwrap();
        let key = format!("extension.{}.stagger", crate::cep::key_of(&id));
        let item = format!("menu.window.{key}");
        assert_eq!(menu.get(&item).unwrap().path, ["Window", "Extensions"]);
        assert!(kinds.get(&key).is_some());
        let page = || pages.lock().unwrap()[&key].clone();
        let old = page();
        runtime.load(&package, Scope::User).unwrap();
        let new = page();
        use std::sync::atomic::Ordering::Acquire;
        assert!(old.revoked.load(Acquire));
        assert!(!new.revoked.load(Acquire));
        runtime.unload(&id).unwrap();
        assert!(new.revoked.load(Acquire));
        assert!(menu.get(&item).is_none() && kinds.get(&key).is_none());
        assert!(pages.lock().unwrap().is_empty());
    }

    #[test]
    fn installed_grid_actions_follow_the_plugin_lifetime_in_an_open_document() {
        let mut builder = AppBuilder::new();
        install(&mut builder);
        builder.add_module(PluginModule);
        let app = builder.build();
        let mut document = Document::new(None);
        document.add_module_commands(&app);
        let runtime = app.resource::<PluginRuntime>().unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins/examples/align-to-grid");
        let id = runtime.load(&DirSource::new(dir), Scope::User).unwrap();
        let menu = app.get_registry::<MenuItemSpec>().unwrap();
        let keys = app.get_registry::<KeymapBindings>().unwrap();
        let command = "plugin.com.example.align-to-grid.align-to-grid";
        let automation = "script.com.example.align-to-grid.report-off-grid";
        let item = menu.get(command).unwrap();
        // (All in one place, whatever their manifests say.)
        assert_eq!(item.path, ["Animation", "Script Tools"]);
        assert_eq!(item.title_zh.as_deref(), Some("将图层对齐到网格"));
        assert_eq!(menu.get(automation).unwrap().path, item.path);
        let key = format!("{command}.motion");
        assert_eq!(keys.get(&key).unwrap().bindings[0].action, command);
        assert!(
            document
                .command_titles()
                .iter()
                .any(|(id, _)| id == command)
        );
        runtime.unload(&id).unwrap();
        assert!(menu.get(automation).is_none() && keys.get(&key).is_none());
        assert!(
            !document
                .command_titles()
                .iter()
                .any(|(id, _)| id == command)
        );
    }
}
