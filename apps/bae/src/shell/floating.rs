//! Floating panel windows: each egui immediate viewport the dock opens
//! (`bae_ui::dock`, a floating panel group) is an OS window of its own, as
//! AE's floating panels are, with its own surface and input.
//!
//! The dock runs one nested egui pass per floating window inside the main
//! window's pass. The renderer installed here gives that pass its window's
//! input and keeps its output; after the main pass the shell draws it with
//! the main window's GPU device and UI renderer (the one the viewers' frames
//! are registered with), presents it, makes the windows asked for and closes
//! those the dock no longer shows.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use bae_gpu::surface::{SurfaceColorPreference, SurfaceOptions, WindowSurface};
use bae_gpu::{GpuContext, wgpu};
use egui::{ViewportBuilder, ViewportId, ViewportInfo};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

#[cfg(windows)]
mod tool_window {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongW, STYLESTRUCT, SetWindowLongW, WM_NCDESTROY, WM_STYLECHANGING,
        WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    const ID: usize = 1;

    fn tool_style(style: u32) -> u32 {
        (style | WS_EX_TOOLWINDOW.0) & !WS_EX_APPWINDOW.0
    }

    pub(super) fn install(window: &winit::window::Window) -> anyhow::Result<()> {
        let hwnd = super::super::dialogs::hwnd(window)
            .ok_or_else(|| anyhow::anyhow!("missing floating window handle"))?;
        let client = window.inner_size();
        // SAFETY: we own this hidden HWND and call on its window thread.
        unsafe {
            SetWindowSubclass(hwnd, Some(window_proc), ID, 0).ok()?;
            let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
            SetWindowLongW(hwnd, GWL_EXSTYLE, tool_style(style as u32) as i32);
        }
        // The narrower caption changes the non-client height.
        let _ = window.request_inner_size(client);
        Ok(())
    }

    // winit replaces the extended style when e.g. visibility changes.
    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        message: u32,
        w: WPARAM,
        l: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        // SAFETY: Windows supplies a writable STYLESTRUCT for this synchronous
        // message. No pointer or application state survives the callback.
        unsafe {
            if message == WM_STYLECHANGING && w.0 as i32 == GWL_EXSTYLE.0 {
                let style = &mut *(l.0 as *mut STYLESTRUCT);
                style.styleNew = tool_style(style.styleNew);
            } else if message == WM_NCDESTROY {
                let _ = RemoveWindowSubclass(hwnd, Some(window_proc), ID);
            }
            DefSubclassProc(hwnd, message, w, l)
        }
    }

    #[test]
    fn tool_windows_keep_other_extended_styles() {
        use windows::Win32::UI::WindowsAndMessaging::WS_EX_WINDOWEDGE;
        let style = tool_style(WS_EX_WINDOWEDGE.0 | WS_EX_APPWINDOW.0);
        assert_eq!(style, WS_EX_WINDOWEDGE.0 | WS_EX_TOOLWINDOW.0);
        assert_eq!(tool_style(style), style);
    }
}

/// A floating panel can leave the main window even on a single display.
/// `BAE_NATIVE_FLOATING=0` or `=1` takes precedence over Preferences ▸ Appearance.
pub(super) fn enabled(prefs: &bae_prefs::Preferences) -> bool {
    let asked = std::env::var_os("BAE_NATIVE_FLOATING").map(|v| v != "0");
    #[cfg(target_os = "linux")]
    let wayland = super::window_system::is_wayland();
    #[cfg(not(target_os = "linux"))]
    let wayland = false;
    as_preferred(prefs, asked, wayland)
}

/// On Wayland such a window can be dragged but not docked again: nobody says where it is.
fn as_preferred(prefs: &bae_prefs::Preferences, asked: Option<bool>, wayland: bool) -> bool {
    asked.unwrap_or_else(|| !wayland && prefs.bool(bae_prefs::keys::FLOATING_WINDOWS))
}

#[test]
fn floating_windows_follow_the_preference_and_recovery_override_on_any_display() {
    let mut prefs = bae_prefs::Preferences::default();
    assert!(as_preferred(&prefs, None, false));
    assert!(!as_preferred(&prefs, Some(false), false));
    assert!(!as_preferred(&prefs, None, true));
    assert!(as_preferred(&prefs, Some(true), true));
    prefs.set(bae_prefs::keys::FLOATING_WINDOWS, false);
    assert!(!as_preferred(&prefs, None, false));
    assert!(as_preferred(&prefs, Some(true), false));
}

/// Whether the places of windows on the desktop are pixels.
pub(super) const PLACED_IN_PIXELS: bool = cfg!(any(windows, target_os = "linux"));

/// How many pixels a unit of the desktop is, in which the dock has the places of windows and
/// of the pointer: a point of the main window on Windows and Linux, where windows are placed in
/// pixels and each has the scale of its screen (at 150 % beside one at 100 % the points of each
/// start elsewhere). `None` on macOS, whose desktop has points of its own.
fn desktop_unit(root: &ViewportInfo, zoom: f32) -> Option<f32> {
    let scale = (root.native_pixels_per_point).filter(|_| PLACED_IN_PIXELS)?;
    Some(scale * zoom)
}

/// What egui knows of a window: its places on the desktop in the desktop's units.
pub(super) fn look_at(
    info: &mut ViewportInfo,
    ctx: &egui::Context,
    window: &Window,
    unit: Option<f32>,
    first: bool,
) {
    egui_winit::update_viewport_info(info, ctx, window, first);
    if let Some(unit) = unit {
        let at = egui_winit::inner_rect_in_points(window, unit);
        info.inner_rect = (info.inner_rect.zip(at))
            .map(|(own, at)| egui::Rect::from_min_size(at.min, own.size()));
        if info.outer_rect.is_some() {
            info.outer_rect = egui_winit::outer_rect_in_points(window, unit);
        }
    }
    // One on another virtual desktop is nowhere, as one that is minimized.
    #[cfg(target_os = "linux")]
    if info.outer_rect.is_some() && super::x11::is_elsewhere(window) {
        info.outer_rect = None;
    }
    #[cfg(target_os = "linux")]
    if let (Some(_), Some(frame)) = (info.outer_rect, super::x11::frame(window)) {
        let unit = unit.unwrap_or_else(|| egui_winit::pixels_per_point(ctx, window));
        let content = egui_winit::inner_rect_in_points(window, unit);
        info.outer_rect = content.map(|content| with_frame(content, frame, unit));
    }
}

/// The main window, for the floating ones that make room for its menus and dialogs.
#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Debug)]
struct MainWindow {
    /// It or a floating one has the keyboard.
    active: bool,
    minimized: bool,
}

/// Whether a floating window lies behind the main one from now on; `behind`: it does already.
/// `covers`: it is where a menu or a dialog of that is open; `nothing_open`: none is any more.
#[cfg(target_os = "linux")]
fn lies_behind(behind: bool, covers: bool, nothing_open: bool, main: MainWindow) -> bool {
    match behind {
        _ if main.minimized => false,
        // Until all is closed, wherever the next menu opens. It comes back with BAE, not over
        // another program.
        true => !(nothing_open && main.active),
        false => covers,
    }
}

/// Which window hears what is typed: one only, and a floating one stays in front of the main one,
/// also when that needs the keyboard.
#[cfg(target_os = "linux")]
#[derive(Default)]
struct Keyboard {
    /// The text field of the main window that had it last.
    field: Option<egui::Id>,
    /// The windows with an open dialog: the main one, or that of a panel which asks something.
    dialogs: Vec<ViewportId>,
    /// The window that had it before the first of them.
    before_dialogs: Option<ViewportId>,
    /// One of the windows was given it since the last frame.
    came: Came,
    /// When the window that had it lost it.
    left: Option<std::time::Instant>,
}

#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Came {
    #[default]
    No,
    /// From another window of BAE's, by a click.
    Over,
    /// From another program: they all come back from the task bar.
    Back,
}

#[cfg(target_os = "linux")]
impl Keyboard {
    /// Whom to hand it to. `has_it`: the window of BAE's that has it now, if any; `field`: the
    /// text field of the main window that wants it; `dialogs`: the windows one is open in.
    fn goes_to(
        &mut self,
        has_it: Option<ViewportId>,
        field: Option<egui::Id>,
        dialogs: Vec<ViewportId>,
    ) -> Option<ViewportId> {
        let typed_in = (field.is_some() && field != self.field).then_some(ViewportId::ROOT);
        self.field = field;
        let came = std::mem::take(&mut self.came);
        let before = std::mem::replace(&mut self.dialogs, dialogs);
        let dialogs = &self.dialogs;
        if before.is_empty() && !dialogs.is_empty() {
            self.before_dialogs = has_it;
        }
        let opened = dialogs.iter().find(|window| !before.contains(window));
        // A dialog of the main window is one for all of BAE. Under one of a panel the user may
        // type into the other windows, as on Windows.
        let taken = match dialogs.contains(&ViewportId::ROOT) {
            true => came != Came::No,
            false => came == Came::Back,
        };
        let closed = has_it.is_some_and(|window| before.contains(&window));
        let wanted = match dialogs.last() {
            None => (self.before_dialogs.take()).filter(|_| closed).or(typed_in),
            Some(_) if opened.is_some() => opened.copied(),
            // The user goes from one dialog to the other.
            Some(_) if has_it.is_some_and(|window| dialogs.contains(&window)) => None,
            Some(window) => (taken || closed).then_some(*window),
        };
        // (Not when the user went on to another program.)
        wanted.filter(|window| has_it.is_some_and(|has_it| has_it != *window))
    }
}

/// `content` with what is around it ([`super::x11::frame`]), a unit of it being `unit` pixels.
#[cfg(target_os = "linux")]
fn with_frame(content: egui::Rect, frame: [u16; 4], unit: f32) -> egui::Rect {
    let [left, right, above, below] = frame.map(|side| f32::from(side) / unit);
    egui::Rect::from_min_max(
        content.min - egui::vec2(left, above),
        content.max + egui::vec2(right, below),
    )
}

pub(super) type Shared = Rc<RefCell<Floats>>;

/// One floating window.
pub(super) struct Float {
    pub window: Arc<Window>,
    pub surface: WindowSurface,
    pub state: egui_winit::State,
    info: ViewportInfo,
    builder: ViewportBuilder,
    /// When it last had the keyboard: windows that lie one on the other are in this order.
    in_front: std::time::Instant,
    /// It gives way to something of the main window ([`Floats::give_way`]).
    #[cfg(target_os = "linux")]
    behind: bool,
    /// A text field had the keyboard in the window's last pass: its keys
    /// stay in it (otherwise the app's shortcuts hear them too).
    pub typing: bool,
    pub held: super::numpad::Held,
    #[cfg(target_os = "macos")]
    control_click: bool,
}

/// A floating window's pass this frame, to draw after the main pass.
pub(super) struct Drawn {
    pub id: ViewportId,
    pub shapes: Vec<egui::epaint::ClippedShape>,
    pub pixels_per_point: f32,
    pub platform: egui::PlatformOutput,
}

/// What a new floating window is made with.
pub(super) struct NewWindows<'a> {
    pub gpu: &'a Arc<GpuContext>,
    pub options: SurfaceOptions,
    /// The main window: Windows keeps owned windows above their owner.
    pub owner: &'a Window,
    /// The app is in front (macOS keeps floating panels above the main
    /// window only then).
    pub active: bool,
    /// Screen readers' requests come back through the event loop.
    pub proxy: super::Proxy,
}

#[derive(Default)]
pub(super) struct Floats {
    windows: HashMap<ViewportId, Float>,
    /// The main window's viewport info this frame: every pass's input
    /// carries every viewport's.
    root: ViewportInfo,
    /// See [`desktop_unit`].
    unit: Option<f32>,
    /// The main pass's clock: nested passes run on it too.
    time: Option<f64>,
    drawn: Vec<Drawn>,
    /// Texture changes of the nested passes, in order.
    deltas: Vec<egui::TexturesDelta>,
    /// Viewports shown this frame that have no window yet.
    wanted: Vec<(ViewportId, ViewportBuilder)>,
    /// Whether the floating windows float above the main window.
    above: bool,
    /// The window shown translucent (following the pointer).
    translucent: Option<ViewportId>,
    /// Projects dropped on floating windows where no panel took them.
    dropped: Vec<std::path::PathBuf>,
    #[cfg(target_os = "linux")]
    keyboard: Keyboard,
}

impl Floats {
    /// Makes `shared` the renderer of egui's immediate viewports.
    pub fn install(shared: &Shared) {
        let weak: Weak<RefCell<Floats>> = Rc::downgrade(shared);
        egui::Context::set_immediate_viewport_renderer(move |ctx, viewport| {
            let egui::ImmediateViewport {
                ids,
                builder,
                mut viewport_ui_cb,
            } = viewport;
            // The panel tab already shows the title. Keep it on the accessible
            // window node without repeating it in the Windows tool caption.
            #[cfg(windows)]
            let (builder, accessible_name) = {
                let mut builder = builder;
                let name = builder.title.replace(String::new());
                (builder, name)
            };
            let mut input = match weak.upgrade() {
                Some(floats) => floats.borrow_mut().input(ctx, ids.this, &builder),
                None => egui::RawInput {
                    viewport_id: ids.this,
                    ..Default::default()
                },
            };
            // A window that is not there yet names no size of its card's textures. egui would take
            // a small one and make all letters anew for it, in the middle of the main window's
            // pass: that showed others in their places.
            let largest = || ctx.input(|i| i.max_texture_side);
            input.max_texture_side.get_or_insert_with(largest);
            // The dock's code runs here (no borrow held: it may open
            // another viewport). A project dropped where no panel of the
            // window took it opens, as on the main window (#866).
            let mut dropped = None;
            bae_ui::keymap::note_presses(ctx, &input);
            let output = ctx.run_ui(input, |ui| {
                #[cfg(windows)]
                if let Some(name) = &accessible_name {
                    ui.ctx()
                        .accesskit_node_builder(egui::accesskit_root_id(), |node| {
                            node.set_label(name.as_str());
                        });
                }
                viewport_ui_cb(ui);
                dropped = bae_ui_motion::import::untaken_project_drop(ui.ctx());
                bae_ui::color_picker::aim_in_window(ui.ctx());
            });
            if let (Some(floats), Some(path)) = (weak.upgrade(), dropped) {
                floats.borrow_mut().dropped.push(path);
            }
            if let Some(floats) = weak.upgrade() {
                floats.borrow_mut().record(ctx, ids.this, builder, output);
            }
        });
    }

    /// Before the main pass: the main window's info and clock.
    pub fn begin(&mut self, ctx: &egui::Context, root: &ViewportInfo, time: Option<f64>) {
        self.root = root.clone();
        self.unit = desktop_unit(root, ctx.zoom_factor());
        bae_ui::dock::set_desktop_unit(ctx, self.unit);
        self.time = time;
        self.drawn.clear();
        self.wanted.clear();
    }

    /// Every floating window's viewport info.
    pub fn infos(&self) -> impl Iterator<Item = (ViewportId, ViewportInfo)> + '_ {
        self.windows.iter().map(|(id, f)| (*id, f.info.clone()))
    }

    /// The input of viewport `id`'s pass: its window's, or (no window yet)
    /// an empty one the size it asks for.
    fn input(
        &mut self,
        ctx: &egui::Context,
        id: ViewportId,
        builder: &ViewportBuilder,
    ) -> egui::RawInput {
        let mut viewports: egui::ViewportIdMap<ViewportInfo> = self.infos().collect();
        viewports.insert(ViewportId::ROOT, self.root.clone());
        let mut input = match self.windows.get_mut(&id) {
            Some(f) => {
                look_at(&mut f.info, ctx, &f.window, self.unit, false);
                if f.info.focused == Some(true) {
                    f.in_front = std::time::Instant::now();
                }
                viewports.insert(id, f.info.clone());
                #[cfg_attr(not(target_os = "macos"), expect(unused_mut))]
                let mut input = f.state.take_egui_input(&f.window);
                #[cfg(target_os = "macos")]
                super::control_click_as_secondary(&mut input.events, &mut f.control_click);
                input
            }
            None => {
                if !self.wanted.iter().any(|(w, _)| *w == id) {
                    self.wanted.push((id, builder.clone()));
                }
                let size = builder.inner_size.unwrap_or(egui::vec2(360.0, 420.0));
                // egui needs the pass's own viewport among them.
                viewports.insert(
                    id,
                    ViewportInfo {
                        inner_rect: Some(egui::Rect::from_min_size(
                            builder.position.unwrap_or_default(),
                            size,
                        )),
                        ..Default::default()
                    },
                );
                egui::RawInput {
                    viewport_id: id,
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                }
            }
        };
        input.viewports = viewports;
        input.time = self.time.or(input.time);
        input
    }

    /// Keeps a nested pass's output and applies its builder to the window.
    fn record(
        &mut self,
        ctx: &egui::Context,
        id: ViewportId,
        builder: ViewportBuilder,
        output: egui::FullOutput,
    ) {
        self.deltas.push(output.textures_delta);
        let Some(f) = self.windows.get_mut(&id) else {
            return;
        };
        f.info.events.clear();
        let mut commands = window_commands(&mut f.builder, builder, &f.info);
        if let Some(unit) = self.unit {
            #[cfg(target_os = "linux")]
            commands.retain(|command| match command {
                egui::ViewportCommand::OuterPosition(at) => !carried(&f.window, *at * unit),
                _ => true,
            });
            let own = egui_winit::pixels_per_point(ctx, &f.window);
            for command in &mut commands {
                if let egui::ViewportCommand::OuterPosition(at) = command {
                    *at *= unit / own;
                }
            }
        }
        let mut actions = Vec::new();
        egui_winit::process_viewport_commands(ctx, &mut f.info, commands, &f.window, &mut actions);
        self.drawn.push(Drawn {
            id,
            shapes: output.shapes,
            pixels_per_point: output.pixels_per_point,
            platform: output.platform_output,
        });
    }

    /// The nested passes' texture changes, in order.
    pub fn take_deltas(&mut self) -> egui::TexturesDelta {
        let mut all = egui::TexturesDelta::default();
        for delta in self.deltas.drain(..) {
            all.append(delta);
        }
        all
    }

    /// Projects dropped on floating windows where no panel took them.
    pub fn take_dropped(&mut self) -> Vec<std::path::PathBuf> {
        std::mem::take(&mut self.dropped)
    }

    /// The nested passes of this frame.
    pub fn take_drawn(&mut self) -> Vec<Drawn> {
        std::mem::take(&mut self.drawn)
    }

    /// After the main pass: the viewports' commands, the windows of
    /// viewports no longer shown closed (returned, still open, so what lives
    /// in them can move out first), new ones made.
    pub fn finish(
        &mut self,
        ctx: &egui::Context,
        event_loop: &ActiveEventLoop,
        viewports: &egui::OrderedViewportIdMap<egui::ViewportOutput>,
        new: NewWindows<'_>,
    ) -> Vec<(ViewportId, Arc<Window>)> {
        for (id, output) in viewports {
            if let Some(f) = self.windows.get_mut(id) {
                let mut actions = Vec::new();
                egui_winit::process_viewport_commands(
                    ctx,
                    &mut f.info,
                    output.commands.iter().cloned(),
                    &f.window,
                    &mut actions,
                );
            }
        }
        let gone: Vec<ViewportId> = self
            .windows
            .keys()
            .filter(|id| !viewports.contains_key(id))
            .copied()
            .collect();
        let closed = gone
            .into_iter()
            .filter_map(|id| self.windows.remove(&id).map(|f| (id, f.window)))
            .collect();
        for (id, builder) in std::mem::take(&mut self.wanted) {
            if !viewports.contains_key(&id) || self.windows.contains_key(&id) {
                continue;
            }
            match make_window(ctx, event_loop, id, &builder, &new, self.unit) {
                Ok(f) => {
                    f.window.request_redraw();
                    self.windows.insert(id, f);
                }
                Err(error) => tracing::error!("cannot open a floating panel window: {error:#}"),
            }
        }
        self.set_above(new.active);
        closed
    }

    /// macOS: floating windows stay above the main window while the app is
    /// in front and are ordinary windows otherwise (AE 26.2.1).
    pub fn set_above(&mut self, active: bool) {
        if !cfg!(target_os = "macos") || self.above == active {
            return;
        }
        self.above = active;
        let level = if active {
            winit::window::WindowLevel::AlwaysOnTop
        } else {
            winit::window::WindowLevel::Normal
        };
        for f in self.windows.values() {
            f.window.set_window_level(level);
        }
    }

    pub fn viewport_of(&self, window: WindowId) -> Option<ViewportId> {
        self.windows
            .iter()
            .find(|(_, f)| f.window.id() == window)
            .map(|(id, _)| *id)
    }

    /// The floating window `window`, by its winit id.
    pub fn by_window(&mut self, window: WindowId) -> Option<&mut Float> {
        self.windows.values_mut().find(|f| f.window.id() == window)
    }

    pub fn get_mut(&mut self, id: ViewportId) -> Option<&mut Float> {
        self.windows.get_mut(&id)
    }

    /// The main window's output changed (Preferences ▸ Video ▸ Enable HDR
    /// Previews): one renderer draws them all.
    pub fn set_color(&mut self, color: SurfaceColorPreference) {
        for f in self.windows.values_mut() {
            f.surface.set_color(color);
            f.window.request_redraw();
        }
    }

    /// The white and the format of each follow the display it is on; whether any changed,
    /// and when to look again.
    pub fn look_at_displays(
        &mut self,
        now: std::time::Instant,
        attentive: bool,
    ) -> (bool, Option<std::time::Instant>) {
        let (mut changed, mut next) = (false, None);
        for f in self.windows.values_mut() {
            if f.surface.look_at_display(now, attentive) {
                f.window.request_redraw();
                changed = true;
            }
            next = f.surface.look_again_at().into_iter().chain(next).min();
        }
        (changed, next)
    }

    /// The format and colour space each is drawn in.
    pub fn outputs(
        &self,
    ) -> impl Iterator<Item = (wgpu::TextureFormat, wgpu::SurfaceColorSpace)> + '_ {
        (self.windows.values()).map(|f| (f.surface.format(), f.surface.color_space()))
    }

    pub fn window(&self, id: ViewportId) -> Option<&Arc<Window>> {
        self.windows.get(&id).map(|f| &f.window)
    }

    pub fn windows(&self) -> impl Iterator<Item = &Arc<Window>> {
        self.windows.values().map(|f| &f.window)
    }

    /// The floating window at `pos` (points on the screen) and `pos` in it; of several the one
    /// in front.
    pub fn at(&self, ctx: &egui::Context, pos: egui::Pos2) -> Option<(ViewportId, egui::Pos2)> {
        let there = self.windows.iter().filter_map(|(id, f)| {
            // (It is minimized, or on another virtual desktop.)
            f.info.outer_rect?;
            let own = egui_winit::pixels_per_point(ctx, &f.window);
            let unit = self.unit.unwrap_or(own);
            let inner = egui_winit::inner_rect_in_points(&f.window, unit)?;
            let at = ((pos - inner.min) * unit / own).to_pos2();
            inner.contains(pos).then_some((f.in_front, *id, at))
        });
        let (_, id, at) = there.max_by_key(|(in_front, ..)| *in_front)?;
        Some((id, at))
    }

    /// The user closed a floating window: the dock hears it in the next
    /// pass (its panels close, as in AE).
    pub fn close_requested(&mut self, id: ViewportId) {
        if let Some(f) = self.windows.get_mut(&id) {
            f.info.events.push(egui::ViewportEvent::Close);
            f.window.request_redraw();
        }
    }

    pub fn any_focused(&self) -> bool {
        self.windows.values().any(|f| f.window.has_focus())
    }

    /// One of BAE's windows was given the keyboard, or lost it.
    #[cfg(target_os = "linux")]
    pub fn keyboard_came(&mut self, came: bool) {
        let keyboard = &mut self.keyboard;
        if !came {
            keyboard.left = Some(std::time::Instant::now());
            return;
        }
        let away = keyboard.left.take().map(|since| since.elapsed());
        let came = match away.is_some_and(|away| away > super::menu_windows::ON_ITS_WAY) {
            true => Came::Back,
            false => Came::Over,
        };
        keyboard.came = keyboard.came.max(came);
    }

    /// Hands the keyboard on ([`Keyboard`]): to the main window when a text field there asks for it,
    /// to the window of an open dialog (`dialogs`: those with one), and after that back again.
    #[cfg(target_os = "linux")]
    pub fn hand_keyboard(&mut self, ctx: &egui::Context, main: &Window, dialogs: Vec<ViewportId>) {
        let field = ctx.memory(|m| m.focused());
        let field = field.filter(|_| ctx.text_edit_focused());
        let has_it = self.windows.iter().find(|(_, f)| f.window.has_focus());
        let has_it = has_it.map(|(id, _)| *id);
        let has_it = has_it.or(main.has_focus().then_some(ViewportId::ROOT));
        match self.keyboard.goes_to(has_it, field, dialogs) {
            Some(ViewportId::ROOT) => main.focus_window(),
            Some(id) => {
                if let Some(f) = self.windows.get(&id) {
                    f.window.focus_window();
                }
            }
            None => {}
        }
    }

    /// Floating windows lie in front of the main one. While a menu, a list or a dialog of that is
    /// open (`open`: where, in its points), those that would hide it go behind it.
    #[cfg(target_os = "linux")]
    pub fn give_way(&mut self, main: &Window, open: &[egui::Rect]) {
        let corner = self.root.inner_rect.map_or(egui::Pos2::ZERO, |r| r.min);
        let main_is = MainWindow {
            active: main.has_focus() || self.any_focused(),
            minimized: self.root.minimized == Some(true),
        };
        let mut windows: Vec<&mut Float> = self.windows.values_mut().collect();
        windows.sort_by_key(|f| f.in_front);
        // What the next one comes back over: those in front of it before lie over it again.
        let (mut under, mut one_came_back) = (main, false);
        for f in windows {
            let own = f.info.outer_rect.unwrap_or(egui::Rect::NOTHING);
            let hides = |open: &egui::Rect| open.translate(corner.to_vec2()).intersects(own);
            let covers = open.iter().any(hides);
            let behind = lies_behind(f.behind, covers, open.is_empty(), main_is);
            let comes_back = f.behind && !behind;
            one_came_back |= comes_back;
            if behind && !f.behind {
                super::x11::lay_behind(&f.window, main);
            } else if one_came_back && !behind {
                super::x11::lay_over(&f.window, main, under);
            }
            // The window manager minimizes what belongs to the main window with it, which this one
            // did not until now.
            if comes_back && main_is.minimized {
                f.window.set_minimized(true);
            }
            f.behind = behind;
            if !behind {
                under = &f.window;
            }
        }
    }

    /// The floating window with the keyboard.
    pub fn focused(&mut self) -> Option<&mut Float> {
        self.windows.values_mut().find(|f| f.window.has_focus())
    }

    /// Tells every floating window what only `heard` was told.
    #[cfg(target_os = "linux")]
    pub fn tell_others(&mut self, heard: WindowId, event: &winit::event::WindowEvent) {
        for f in self.windows.values_mut() {
            if f.window.id() != heard {
                let _ = f.state.on_window_event(&f.window, event);
            }
        }
    }

    /// Drops every window (a new GPU device: the dock makes them again).
    pub fn clear(&mut self) -> Vec<(ViewportId, Arc<Window>)> {
        self.windows.drain().map(|(id, f)| (id, f.window)).collect()
    }
}

/// Puts the corner of `window` at a pixel of the desktop ([`super::x11::carry`]).
#[cfg(target_os = "linux")]
fn carried(window: &Window, to: egui::Pos2) -> bool {
    super::x11::carry(window, winit::dpi::PhysicalPosition::new(to.x, to.y).cast())
}

fn window_commands(
    previous: &mut ViewportBuilder,
    requested: ViewportBuilder,
    _info: &ViewportInfo,
) -> Vec<egui::ViewportCommand> {
    let (commands, _recreate) = previous.patch(requested);
    // The dock saves the observed client size and outer position in this
    // pass. The next builder echoes both, even during a native frame drag.
    // (A menu goes on asking for what it asked for, a maximized window for
    // the size and place it goes back to.)
    #[cfg(any(windows, target_os = "linux"))]
    if previous.override_redirect != Some(true)
        && !(cfg!(target_os = "linux") && _info.maximized == Some(true))
    {
        if let Some(inner) = _info.inner_rect {
            previous.inner_size = Some(inner.size());
        }
        if let Some(outer) = _info.outer_rect {
            previous.position = Some(outer.min);
        }
    }
    commands
}

fn make_window(
    ctx: &egui::Context,
    event_loop: &ActiveEventLoop,
    id: ViewportId,
    builder: &ViewportBuilder,
    new: &NewWindows<'_>,
    unit: Option<f32>,
) -> anyhow::Result<Float> {
    use anyhow::Context as _;
    // Its size is in points of the screen it comes to lie on: it is put there first.
    let mut placed = builder.clone();
    let corner = unit.and_then(|unit| Some(placed.position.take()? * unit));
    #[cfg(target_os = "linux")]
    if let Some(size) = &mut placed.inner_size {
        let largest = super::window_state::largest(event_loop).map(|side| side as f32);
        *size = size.min(egui::Vec2::from(largest) / ctx.zoom_factor());
    }
    // Shown once its accesskit adapter exists (screen readers).
    let attributes =
        egui_winit::create_winit_window_attributes(ctx, placed.clone()).with_visible(false);
    #[cfg(target_os = "macos")]
    let attributes =
        attributes.with_theme(Some(super::menu::title_theme(bae_ui::theme::is_light())));
    #[cfg(windows)]
    let attributes = {
        use winit::platform::windows::WindowAttributesExtWindows as _;
        let (title, _) = super::menu::native_themes(bae_ui::theme::is_light());
        let attributes = attributes
            .with_theme(Some(title))
            .with_enabled_buttons(winit::window::WindowButtons::CLOSE)
            .with_skip_taskbar(true);
        // Owned by the main window: above it, minimized and hidden with it.
        match super::dialogs::hwnd(new.owner) {
            Some(hwnd) => attributes.with_owner_window(hwnd.0 as isize),
            None => attributes,
        }
    };
    #[cfg(target_os = "linux")]
    let is_menu = builder.override_redirect == Some(true);
    #[cfg(target_os = "linux")]
    let attributes = {
        use winit::platform::x11::{WindowAttributesExtX11 as _, WindowType};
        let type_ = match is_menu {
            true => WindowType::PopupMenu,
            false => WindowType::Utility,
        };
        let attributes = super::window_system::named(attributes)
            .with_x11_window_type(vec![type_])
            .with_override_redirect(is_menu);
        // A place that is not asked for from the start is not heeded.
        match corner {
            Some(at) => attributes.with_position(winit::dpi::PhysicalPosition::new(at.x, at.y)),
            None => attributes,
        }
    };
    #[cfg(not(any(target_os = "linux", windows)))]
    let _ = new.owner;
    let window = Arc::new(
        event_loop
            .create_window(attributes)
            .context("cannot create the window")?,
    );
    #[cfg(target_os = "linux")]
    if is_menu {
        super::x11::fill(&window, ctx.global_style().visuals.window_fill());
    } else {
        super::x11::set_icon(&window);
        super::x11::belong(&window, new.owner);
        super::title_bar::dress(&window);
    }
    if let Some(corner) = corner {
        window.set_outer_position(winit::dpi::PhysicalPosition::new(corner.x, corner.y));
    }
    egui_winit::apply_viewport_builder_to_window(ctx, &window, &placed);
    #[cfg(windows)]
    tool_window::install(&window)?;
    if cfg!(target_os = "macos") && new.active {
        window.set_window_level(winit::window::WindowLevel::AlwaysOnTop);
    }
    let surface = new.gpu.create_surface(window.clone())?;
    let size = window.inner_size();
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut surface = WindowSurface::new(new.gpu, surface, size.width, size.height, new.options)?;
    #[cfg(windows)]
    if let Some(hwnd) = super::dialogs::hwnd(&window) {
        surface.of_window(hwnd.0 as isize);
    }
    let mut state = egui_winit::State::new(
        ctx.clone(),
        id,
        &*window,
        Some(window.scale_factor() as f32),
        window.theme(),
        Some(new.gpu.limits().max_texture_dimension_2d as usize),
    );
    state.init_accesskit(event_loop, &window, new.proxy.for_window());
    window.set_visible(true);
    let mut info = ViewportInfo::default();
    look_at(&mut info, ctx, &window, unit, true);
    // The window manager knows it now: it may lie over the edge of the screen, too.
    #[cfg(target_os = "linux")]
    if let Some(corner) = corner.filter(|_| !is_menu) {
        carried(&window, corner);
    }
    Ok(Float {
        window,
        surface,
        state,
        info,
        builder: builder.clone(),
        in_front: std::time::Instant::now(),
        #[cfg(target_os = "linux")]
        behind: false,
        typing: false,
        held: super::numpad::Held::default(),
        #[cfg(target_os = "macos")]
        control_click: false,
    })
}

/// The pointer on the screen and the left button, from the OS (a drag
/// leaving the window it started in: `bae_ui::dock::set_pointer`). In egui
/// points: `zoom` is the UI's zoom factor.
#[cfg(target_os = "macos")]
pub(super) fn os_pointer(_window: &Window, zoom: f32) -> Option<bae_ui::dock::ScreenPointer> {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::{NSPoint, NSRect};
    let event = AnyClass::get(c"NSEvent")?;
    let screen = AnyClass::get(c"NSScreen")?;
    // SAFETY: class methods of AppKit, on the main thread.
    let (at, buttons, height) = unsafe {
        let at: NSPoint = msg_send![event, mouseLocation];
        let buttons: usize = msg_send![event, pressedMouseButtons];
        let screens: *mut AnyObject = msg_send![screen, screens];
        if screens.is_null() {
            return None;
        }
        let count: usize = msg_send![screens, count];
        if count == 0 {
            return None;
        }
        let main: *mut AnyObject = msg_send![screens, objectAtIndex: 0usize];
        let frame: NSRect = msg_send![main, frame];
        (at, buttons, frame.size.height)
    };
    // AppKit counts up from the bottom of the main screen.
    Some(bae_ui::dock::ScreenPointer {
        pos: egui::pos2(at.x as f32 / zoom, (height - at.y) as f32 / zoom),
        down: buttons & 1 != 0,
    })
}

#[cfg(windows)]
pub(super) fn os_pointer(window: &Window, zoom: f32) -> Option<bae_ui::dock::ScreenPointer> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut at = POINT::default();
    // SAFETY: plain Win32 queries with a valid out pointer.
    let down = unsafe {
        GetCursorPos(&mut at).ok()?;
        (GetAsyncKeyState(i32::from(VK_LBUTTON.0)) as u16) & 0x8000 != 0
    };
    let scale = window.scale_factor() as f32 * zoom;
    Some(bae_ui::dock::ScreenPointer {
        pos: egui::pos2(at.x as f32 / scale, at.y as f32 / scale),
        down,
    })
}

/// `None` on Wayland, where no program is told.
#[cfg(target_os = "linux")]
pub(super) fn os_pointer(window: &Window, zoom: f32) -> Option<bae_ui::dock::ScreenPointer> {
    let (x, y, down) = super::x11::pointer()?;
    let scale = window.scale_factor() as f32 * zoom;
    Some(bae_ui::dock::ScreenPointer {
        pos: egui::pos2(f32::from(x) / scale, f32::from(y) / scale),
        down,
    })
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
pub(super) fn os_pointer(_window: &Window, _zoom: f32) -> Option<bae_ui::dock::ScreenPointer> {
    None
}

/// A floating window following the pointer shows translucent (AE); macOS
/// only (on Windows a layered window does not take the GPU swap chain's
/// frames: it stays opaque).
#[cfg(target_os = "macos")]
pub(super) fn set_alpha(window: &Window, alpha: f32) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(RawWindowHandle::AppKit(h)) = window.window_handle().map(|h| h.as_raw()) else {
        return;
    };
    let view: *mut AnyObject = h.ns_view.as_ptr().cast();
    // SAFETY: the window's own view, alive while the window is.
    unsafe {
        let ns_window: *mut AnyObject = msg_send![view, window];
        if !ns_window.is_null() {
            let _: () = msg_send![ns_window, setAlphaValue: f64::from(alpha)];
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn set_alpha(_window: &Window, _alpha: f32) {}

impl Floats {
    /// The window `translucent` shows translucent, the others opaque.
    pub fn set_translucent(&mut self, translucent: Option<ViewportId>) {
        if self.translucent == translucent {
            return;
        }
        if let Some(f) = self.translucent.and_then(|id| self.windows.get(&id)) {
            set_alpha(&f.window, 1.0);
        }
        // A window made this frame (Command-drag) is made translucent once
        // it exists.
        self.translucent = translucent.filter(|id| self.windows.contains_key(id));
        if let Some(f) = self.translucent.and_then(|id| self.windows.get(&id)) {
            set_alpha(&f.window, bae_ui::dock::DRAGGED_WINDOW_OPACITY);
        }
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use super::*;
    use egui::{Pos2, Rect, Vec2, ViewportCommand, vec2};

    #[test]
    fn moving_the_tool_caption_does_not_send_the_last_position_back() {
        let mut saved = Pos2::new(1156.0, 73.0);
        let mut previous = ViewportBuilder::default().with_position(saved);
        let end = Pos2::new(1703.0, 163.0);
        for actual in [Pos2::new(1190.0, 78.0), end, end] {
            let info = ViewportInfo {
                outer_rect: Some(Rect::from_min_size(actual, vec2(440.0, 338.0))),
                ..Default::default()
            };
            let builder = ViewportBuilder::default().with_position(saved);
            assert!(window_commands(&mut previous, builder, &info).is_empty());
            saved = actual;
        }
        let builder = ViewportBuilder::default().with_position(Pos2::ZERO);
        assert!(matches!(
            window_commands(&mut previous, builder, &ViewportInfo::default()).as_slice(),
            [ViewportCommand::OuterPosition(p)] if *p == Pos2::ZERO
        ));
    }

    /// With every new floating window, and every menu that has one, the main window showed wrong
    /// letters for a moment.
    #[test]
    fn a_new_window_leaves_the_letters_in_their_places() {
        const PANEL: &str = "panel";
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        let floats = Shared::default();
        Floats::install(&floats);
        let made_anew = |mut changes: egui::TexturesDelta| {
            let letters = changes.set.remove(&egui::TextureId::default());
            changes.clear();
            (letters.into_iter().flatten()).any(|change| change.is_whole())
        };
        let pass = |open: bool| {
            let input = egui::RawInput {
                max_texture_side: Some(16384),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                ui.label("Project");
                if open {
                    let (id, new) = (ViewportId::from_hash_of(PANEL), ViewportBuilder::default());
                    let panel = |ui: &mut egui::Ui, _| drop(ui.label(PANEL));
                    ui.ctx().show_viewport_immediate(id, new, panel);
                }
            });
            let own = std::mem::take(&mut out.textures_delta);
            made_anew(own) || made_anew(floats.borrow_mut().take_deltas())
        };
        assert!(pass(false), "the first letters");
        assert!(!pass(false));
        assert!(!pass(true), "the window opens");
        assert!(!pass(true));
        assert!(!pass(false), "and closes");
    }

    /// The menus and dialogs of the main window were hidden under a floating panel.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_panel_gives_way_to_what_is_open_in_the_main_window() {
        let main = MainWindow {
            active: true,
            minimized: false,
        };
        assert!(lies_behind(false, true, false, main));
        assert!(!lies_behind(false, false, false, main), "it hides nothing");
        assert!(lies_behind(true, false, false, main), "the next menu");
        assert!(!lies_behind(true, false, true, main), "all is closed");
        let away = MainWindow {
            active: false,
            ..main
        };
        assert!(lies_behind(true, false, true, away), "another program");
        let minimized = MainWindow {
            minimized: true,
            ..away
        };
        assert!(!lies_behind(true, true, false, minimized));
        assert!(!lies_behind(false, true, false, minimized));
    }

    /// What was typed for a dialog went to the window that had the keyboard before, or that was
    /// given it while the dialog was open. It is the window's that shows the dialog: the main one,
    /// or that of a panel (a marker's is in the Timeline).
    #[cfg(target_os = "linux")]
    #[test]
    fn the_window_with_the_dialog_hears_the_keys() {
        let (main, panel) = (ViewportId::ROOT, ViewportId::from_hash_of("panel"));
        for (asks, other) in [(main, panel), (panel, main)] {
            let mut keyboard = Keyboard::default();
            let mut hand = |has_it: ViewportId, came: Came, open: bool| {
                keyboard.came = came;
                keyboard.goes_to(
                    Some(has_it),
                    None,
                    open.then_some(asks).into_iter().collect(),
                )
            };
            assert_eq!(hand(other, Came::Over, false), None, "no dialog");
            assert_eq!(hand(other, Came::No, true), Some(asks), "a dialog opens");
            assert_eq!(hand(other, Came::No, true), None, "asked for once");
            assert_eq!(hand(asks, Came::Over, true), None);
            let back = hand(other, Came::Back, true);
            assert_eq!(back, Some(asks), "both come back from the task bar");
            assert_eq!(hand(asks, Came::Over, true), None);
            assert_eq!(hand(asks, Came::No, false), Some(other), "it is closed");
            assert_eq!(hand(other, Came::Over, false), None);

            assert_eq!(hand(asks, Came::Over, true), None, "its window had it");
            // A click elsewhere: only the main window's dialog is one for all of them.
            let clicked = hand(other, Came::Over, true);
            assert_eq!(clicked, (asks == main).then_some(main));
            let has_it = clicked.unwrap_or(other);
            assert_eq!(hand(has_it, Came::Over, true), None);
            assert_eq!(hand(has_it, Came::No, false), None, "and keeps it");
        }
        // Another program has it: nothing is taken from that.
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.goes_to(None, None, vec![main]), None);
        assert_eq!(keyboard.goes_to(None, None, vec![]), None);

        let field = Some(egui::Id::new("name"));
        let mut typed = |has_it| keyboard.goes_to(Some(has_it), field, vec![]);
        assert_eq!(typed(panel), Some(main), "a text field of the main window");
        assert_eq!(typed(panel), None, "a click on the panel");
    }

    /// With a dialog of the main window open, another one can be opened in a floating panel.
    #[cfg(target_os = "linux")]
    #[test]
    fn of_two_dialogs_the_one_clicked_hears_the_keys() {
        let main = ViewportId::ROOT;
        let [panel, other] = ["panel", "other"].map(ViewportId::from_hash_of);
        let mut keyboard = Keyboard::default();
        let mut hand = |has_it: ViewportId, came: Came, dialogs: &[ViewportId]| {
            keyboard.came = came;
            keyboard.goes_to(Some(has_it), None, dialogs.to_vec())
        };
        assert_eq!(hand(other, Came::Over, &[main]), Some(main));
        assert_eq!(hand(main, Came::Over, &[main]), None);
        assert_eq!(
            hand(main, Came::No, &[main, panel]),
            Some(panel),
            "the new one"
        );
        assert_eq!(hand(panel, Came::Over, &[main, panel]), None);
        assert_eq!(
            hand(main, Came::Over, &[main, panel]),
            None,
            "a click on the first"
        );
        assert_eq!(hand(other, Came::Over, &[main, panel]), Some(panel));
        assert_eq!(hand(panel, Came::Over, &[main, panel]), None);
        assert_eq!(
            hand(panel, Came::No, &[main]),
            Some(main),
            "the new one is closed"
        );
        assert_eq!(hand(main, Came::Over, &[main]), None);
        assert_eq!(hand(main, Came::No, &[]), Some(other), "both are");
    }

    /// On Plasma 6 a dragged panel came down a title bar lower than it was taken.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_title_bar_that_is_no_window_of_its_own_counts() {
        let content = Rect::from_min_size(Pos2::new(240.0, 81.0), vec2(1440.0, 900.0));
        let whole = with_frame(content, [0, 0, 28, 0], 1.0);
        assert_eq!(whole.min, Pos2::new(240.0, 53.0));
        assert_eq!(whole.max, content.max);
        // At 150 %, with a border.
        let whole = with_frame(content, [3, 6, 42, 9], 1.5);
        assert_eq!(whole.min, content.min - vec2(2.0, 28.0));
        assert_eq!(whole.max, content.max + vec2(4.0, 6.0));
    }

    #[test]
    fn resizing_does_not_replay_the_previous_frame_but_panel_growth_still_works() {
        let initial = vec2(323.0, 247.0) / 1.5;
        let final_size = vec2(639.0, 451.0) / 1.5;
        let mut previous = ViewportBuilder::default().with_inner_size(initial);
        let mut resize = |requested: Vec2, observed: Vec2| {
            let info = ViewportInfo {
                inner_rect: Some(Rect::from_min_size(Pos2::ZERO, observed)),
                ..Default::default()
            };
            let builder = ViewportBuilder::default().with_inner_size(requested);
            window_commands(&mut previous, builder, &info)
                .into_iter()
                .find_map(|cmd| match cmd {
                    ViewportCommand::InnerSize(size) => Some(size),
                    _ => None,
                })
        };
        // The dock builds with the last observation, then reads this frame's size.
        let mut saved = initial;
        for actual in [vec2(300.0, 220.0), final_size, final_size, final_size] {
            assert_eq!(resize(saved, actual), None);
            saved = actual;
        }
        let grown = saved + vec2(100.0, 50.0);
        assert_eq!(resize(grown, saved), Some(grown));
        assert_eq!(resize(saved, grown), None);
        assert_eq!(resize(grown, grown), None);
    }

    /// KWin has a button for it. The dock goes on with the size and the place from before.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_maximized_panel_is_left_as_it_is() {
        let own = Rect::from_min_size(Pos2::new(900.0, 200.0), vec2(360.0, 420.0));
        let whole = Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1040.0));
        let asked = || {
            let new = ViewportBuilder::default().with_position(own.min);
            new.with_inner_size(own.size())
        };
        let mut previous = asked();
        for (there, maximized) in [(own, false), (whole, true), (whole, true), (own, false)] {
            let info = ViewportInfo {
                inner_rect: Some(there),
                outer_rect: Some(there),
                maximized: Some(maximized),
                ..Default::default()
            };
            let commands = window_commands(&mut previous, asked(), &info);
            assert!(commands.is_empty(), "{commands:?}");
        }
    }
}
