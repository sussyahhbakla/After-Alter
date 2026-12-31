//! Stub CEP WebView host for platforms where system WebView embedding (`wry`)
//! is not enabled (currently Linux, keeping the desktop binary free of a
//! mandatory webkit2gtk runtime dependency).

#![allow(dead_code, clippy::needless_pass_by_ref_mut)]

use std::rc::Rc;
use std::sync::Arc;

use bae_cep::bridge::Message;
use bae_cep::menu::MenuItem;
use bae_ui::PanelId;

use crate::cep::{Loaded, Placement};

/// The menu ids of a CEP page's context menu lines: `cep.context.<n>`.
pub const CONTEXT_MENU: &str = "cep.context.";

/// No-op CEP WebView container on platforms without `wry`.
#[derive(Default)]
pub(super) struct CepViews;

impl CepViews {
    #[expect(clippy::too_many_arguments)]
    pub fn sync(
        &mut self,
        _window: &winit::window::Window,
        _windows: &dyn Fn(egui::ViewportId) -> Option<Arc<winit::window::Window>>,
        _zoom: f32,
        _placements: Vec<Placement>,
        _open: &[PanelId],
        _pages: &crate::cep::PageInfo,
        _wake: &Rc<dyn Fn()>,
    ) -> Vec<PanelId> {
        Vec::new()
    }

    pub fn give_back_keyboard(&self, _viewport: egui::ViewportId) {}

    pub fn viewport_of(&self, _panel: &PanelId) -> Option<egui::ViewportId> {
        None
    }

    pub fn move_out(&mut self, _from: egui::ViewportId, _main: &winit::window::Window) {}

    pub fn open_page(&self, _panel: &PanelId) {}

    pub fn take(&self, _posted: Vec<(PanelId, String)>) -> Vec<(PanelId, Arc<Loaded>, Message)> {
        Vec::new()
    }

    pub fn run(&self, _panel: &PanelId, _script: &str) {}

    pub fn broadcast(&self, _script: impl Fn(&str) -> String) {}

    pub fn flyouts(&mut self, _open: Vec<PanelId>, _chosen: Vec<(PanelId, String, String)>) {}

    pub fn set_context_menu(&mut self, _panel: &PanelId, _items: Vec<MenuItem>) {}

    pub fn update_context_menu(
        &mut self,
        _panel: &PanelId,
        _id: &str,
        _enabled: bool,
        _checked: bool,
    ) {
    }

    pub fn show_context_menu(&mut self, _window: &winit::window::Window, _panel: &PanelId) {}

    pub fn context_menu_chosen(&mut self, _index: &str) {}

    pub fn start(&mut self, _loaded: Arc<Loaded>) {}

    pub fn stop(&mut self, _panel: &PanelId) -> bool {
        false
    }

    pub fn set_text_focus(&mut self, _panel: &PanelId, _on: bool) {}

    pub fn page_takes_edit_keys(&self, _window: &winit::window::Window) -> bool {
        false
    }

    pub fn waiting(&self) -> bool {
        false
    }

    pub fn is_idle(&self) -> bool {
        true
    }
}

pub fn page_edit(_action: &str) {}
