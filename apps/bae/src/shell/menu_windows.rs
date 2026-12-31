//! Menus in windows of their own, on X11 ([`bae_ui::menu_bar::windows`]): what closes them, and
//! the keys, which go to the window of the panel all the while.

use std::time::{Duration, Instant};

use bae_ui::action::Invocation;
use bae_ui::menu_bar::windows::MenuWindows;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::window::WindowId;

use super::menu::shell_chord;

/// On its way from one window of BAE to another the keyboard is in none.
pub(super) const ON_ITS_WAY: Duration = Duration::from_millis(200);

#[derive(Default)]
pub(super) struct Menus {
    pub windows: MenuWindows,
    /// The popup whose menu the last click of the left button closed: if that was on the button
    /// of a drop-down list, it is not to open the list again.
    clicked_away: Option<egui::Id>,
    /// Since when no window of BAE has the keyboard.
    left: Option<Instant>,
}

/// What an event of a window that is not the menu's own means for it.
#[derive(Debug, PartialEq)]
enum Means {
    Nothing,
    /// It closes. The window hears the event all the same, as on Windows.
    Closes,
    /// It is the menu's.
    Key,
    /// Nobody hears it: under an open menu nothing scrolls.
    Lost,
}

/// `owner`: it is the window with the menu's popup.
fn means(event: &WindowEvent, owner: bool) -> Means {
    match event {
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            ..
        } => Means::Closes,
        WindowEvent::Moved(_)
        | WindowEvent::Resized(_)
        | WindowEvent::ScaleFactorChanged { .. }
        | WindowEvent::CloseRequested
            if owner =>
        {
            Means::Closes
        }
        // The user took it by its title bar, whose clicks nobody hears of, or with Alt+Tab.
        WindowEvent::Focused(true) if !owner => Means::Closes,
        WindowEvent::KeyboardInput { .. } => Means::Key,
        WindowEvent::MouseWheel { .. } => Means::Lost,
        _ => Means::Nothing,
    }
}

impl super::Shell {
    /// Opens the menu a popup asked for.
    pub(super) fn open_menu(&mut self, request: bae_ui::native_menu::Request) {
        let Some(view) = &self.view else { return };
        if self.menus.clicked_away.take() == Some(request.owner) {
            bae_ui::native_menu::deliver(&view.egui_ctx, request.owner, None);
            self.redraw_viewport(request.viewport);
            return;
        }
        let keymap = self.workspace.keymap();
        let keys = |command: &Invocation| Some(shell_chord(keymap, command)?.display());
        self.menus.left = None;
        self.menus.windows.open(&view.egui_ctx, request, &keys);
    }

    /// `event` of the window `id`, before that has it: whether it was for the open menu alone.
    pub(super) fn menu_hears(&mut self, id: WindowId, event: &WindowEvent) -> bool {
        let pressed = match event {
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => Some(*button),
            _ => None,
        };
        if pressed.is_some() || matches!(event, WindowEvent::KeyboardInput { .. }) {
            self.menus.clicked_away = None;
        }
        let (Some(view), Some((popup, owner))) = (&mut self.view, self.menus.windows.owner())
        else {
            return false;
        };
        let mut floats = self.floats.borrow_mut();
        let viewport = match view.window.id() == id {
            true => Some(egui::ViewportId::ROOT),
            false => floats.viewport_of(id),
        };
        let Some(viewport) = viewport.filter(|v| !self.menus.windows.has(*v)) else {
            return false;
        };
        match means(event, viewport == owner) {
            Means::Nothing => {
                if let WindowEvent::Focused(focused) = event {
                    self.menus.left = (!focused).then(Instant::now);
                }
                false
            }
            Means::Closes => {
                self.menus.windows.close(&view.egui_ctx);
                self.menus.clicked_away = (pressed == Some(MouseButton::Left)).then_some(popup);
                false
            }
            Means::Lost => true,
            Means::Key => {
                let (state, window, held) = match floats.get_mut(viewport) {
                    Some(f) => (&mut f.state, &f.window, &mut f.held),
                    None => (&mut view.egui_state, &view.window, &mut view.held),
                };
                // (As into a text field: nothing is pasted into a menu.)
                let (_, before) = super::feed_event(state, window, event, held, true);
                let events = &mut state.egui_input_mut().events;
                for event in events.split_off(before.min(events.len())) {
                    match event {
                        egui::Event::Key {
                            key,
                            pressed: true,
                            modifiers,
                            ..
                        } => {
                            if !modifiers.alt && !modifiers.command {
                                self.menus.windows.key(&view.egui_ctx, key);
                            }
                        }
                        // (Of a key that went down before.)
                        egui::Event::Key { .. } => events.push(event),
                        _ => {}
                    }
                }
                true
            }
        }
    }

    /// Closes the open menu when the keyboard went to another program; when to look again.
    pub(super) fn leave_menu(&mut self) -> Option<Instant> {
        let view = self.view.as_ref()?;
        self.menus.windows.owner()?;
        let until = self.menus.left? + ON_ITS_WAY;
        if view.window.has_focus() || self.floats.borrow().any_focused() {
            self.menus.left = None;
            return None;
        }
        if Instant::now() < until {
            return Some(until);
        }
        self.menus.windows.close(&view.egui_ctx);
        None
    }
}

#[cfg(test)]
mod tests {
    use winit::dpi::PhysicalSize;
    use winit::event::DeviceId;

    use super::*;

    #[test]
    fn a_click_beside_a_menu_closes_it() {
        let click = |state, button| WindowEvent::MouseInput {
            device_id: DeviceId::dummy(),
            state,
            button,
        };
        use ElementState::{Pressed, Released};
        for button in [MouseButton::Left, MouseButton::Right] {
            assert_eq!(means(&click(Pressed, button), true), Means::Closes);
            assert_eq!(means(&click(Pressed, button), false), Means::Closes);
        }
        // The one that opened it is let go.
        let let_go = click(Released, MouseButton::Right);
        assert_eq!(means(&let_go, true), Means::Nothing);
        // Its panel is made larger; another one is not its business.
        let resized = WindowEvent::Resized(PhysicalSize::new(300, 200));
        assert_eq!(means(&resized, true), Means::Closes);
        assert_eq!(means(&resized, false), Means::Nothing);
        assert_eq!(means(&WindowEvent::RedrawRequested, true), Means::Nothing);
        // A panel comes to the front with its menu; another window instead of it.
        let chosen = WindowEvent::Focused(true);
        assert_eq!(means(&chosen, true), Means::Nothing);
        assert_eq!(means(&chosen, false), Means::Closes);
        assert_eq!(means(&WindowEvent::Focused(false), false), Means::Nothing);
    }
}
