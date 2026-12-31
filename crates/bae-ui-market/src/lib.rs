//! Window ▸ Plug-in Market: what there is, what is installed, and one click for each of
//! install, update, disable and remove. What is done is `bae-market`'s, on threads of its own
//! ([`Service`]); here it is only shown.

mod ask;
mod cards;
mod details;
mod installed;
mod panel;
mod place;
mod service;
mod shelves;
#[cfg(test)]
mod tests;
mod words;

use std::sync::Arc;

use bae_app::{AppBuilder, AppModule};
use bae_ui::dialog::DialogHost;
use bae_ui::{PanelContext, PanelKind};

pub use service::{Changed, Service, State};

/// The panel's id.
pub const PANEL: &str = bae_ui::PLUGIN_MARKET;

/// Registers the panel, and that a package dropped onto the window is installed. The app makes the
/// [`Service`] with [`Service::start`] once it has its folders.
pub struct MarketUiModule;

impl AppModule for MarketUiModule {
    fn name(&self) -> &str {
        "bae-ui-market"
    }

    fn build(&self, app: &mut AppBuilder) {
        register_words();
        app.register(
            PANEL,
            PanelKind::new("Plug-in Market", |spawn| {
                Box::new(panel::MarketPanel::new(spawn.state))
            }),
        )
        .expect("the plug-in market is registered once");
        app.register_arc::<dyn DialogHost>("bae-ui-market", Arc::new(Host))
            .expect("bae-ui-market registers one dialog host");
    }
}

/// Adds the panel's Chinese to the interface's table.
pub fn register_words() {
    bae_market::register_words();
    bae_ui::i18n::register(words::ZH);
}

fn is_package(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("baeplugin"))
}

struct Host;

impl DialogHost for Host {
    /// (The question is the panel's, in whichever window that is: the others can be used.)
    fn is_open(&self, _: &bae_app::Resources) -> bool {
        false
    }

    fn takes_escape(&self, resources: &bae_app::Resources) -> bool {
        (resources.get::<Arc<Service>>()).is_some_and(|s| !s.state().asked.is_empty())
    }

    fn ui(&self, ctx: &egui::Context, cx: &mut PanelContext<'_>) {
        let Some(service) = cx.resources.get::<Arc<Service>>().cloned() else {
            return;
        };
        // (Said in the main window, whether or not the market is still open.)
        let said = service.state().said.take();
        if let Some(said) = said {
            cx.notice(said);
        }
        // A `.baeplugin` dropped anywhere onto the window is installed.
        let dropped = ctx.input(|i| {
            let paths = i.raw.dropped_files.iter().map(|f| f.path().to_owned());
            paths.filter(|p| is_package(p)).collect::<Vec<_>>()
        });
        if !dropped.is_empty() {
            service.state().show_installed = true;
            let bae_ui::Invocation { id, params } = bae_ui::Invocation::plugin_market();
            cx.invoke_with(&id, params);
        }
        for path in dropped {
            service.install_file(path);
        }
    }
}
