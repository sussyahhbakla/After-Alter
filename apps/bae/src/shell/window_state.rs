//! Persisted main-window geometry (`<state dir>/window.json`).

use bae_platform::VersionedSettings;
use serde::{Deserialize, Serialize};
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Window, WindowAttributes};

/// File name in the state directory.
pub const FILE_NAME: &str = "window.json";
/// Workspace layouts, panel view state and shortcut customizations.
pub const WORKBENCH_FILE_NAME: &str = "workspaces.json";

/// `bae-ui`'s workbench state as a versioned settings file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WorkbenchSettings(pub bae_ui::WorkbenchState);

impl VersionedSettings for WorkbenchSettings {
    const KIND: &'static str = "bae-workspaces";
    const VERSION: u32 = 1;
}

/// Main window geometry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowState {
    /// Inner size in logical points.
    pub size: [f64; 2],
    /// Outer position in physical pixels (absent: let the OS place the window).
    pub position: Option<[i32; 2]>,
    /// Maximized (zoomed) state.
    pub maximized: bool,
    /// Borderless full screen.
    pub fullscreen: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            size: [1440.0, 900.0],
            position: None,
            maximized: false,
            fullscreen: false,
        }
    }
}

impl VersionedSettings for WindowState {
    const KIND: &'static str = "bae-window-state";
    const VERSION: u32 = 1;
}

impl WindowState {
    /// Smallest window we restore (anything smaller is treated as corrupt).
    const MIN_SIZE: [f64; 2] = [640.0, 400.0];

    /// The size to open with, at most the `largest`.
    fn size_within(&self, largest: [f64; 2]) -> [f64; 2] {
        let [w, h] = self.size;
        if w.is_finite() && h.is_finite() {
            [
                w.min(largest[0]).max(Self::MIN_SIZE[0]),
                h.min(largest[1]).max(Self::MIN_SIZE[1]),
            ]
        } else {
            Self::default().size
        }
    }

    /// Window attributes restoring this state. A saved position is only used if
    /// it is still on a connected monitor (displays change between sessions).
    pub fn apply(
        &self,
        mut attributes: WindowAttributes,
        event_loop: &ActiveEventLoop,
    ) -> WindowAttributes {
        #[cfg(target_os = "linux")]
        let size = self.size_within(largest(event_loop));
        #[cfg(not(target_os = "linux"))]
        let size = self.size_within([f64::INFINITY; 2]);
        attributes = attributes
            .with_inner_size(LogicalSize::new(size[0], size[1]))
            .with_min_inner_size(LogicalSize::new(Self::MIN_SIZE[0], Self::MIN_SIZE[1]))
            .with_maximized(self.maximized);
        if let Some([x, y]) = self.position
            && on_some_monitor(event_loop, x, y)
        {
            attributes = attributes.with_position(PhysicalPosition::new(x, y));
        }
        if self.fullscreen {
            // (X11 takes the one with the pointer otherwise.)
            let monitor = self.position.filter(|_| cfg!(target_os = "linux"));
            let monitor = monitor
                .and_then(|at| (event_loop.available_monitors()).find(|m| Area::of(m).holds(at)));
            attributes =
                attributes.with_fullscreen(Some(winit::window::Fullscreen::Borderless(monitor)));
        }
        attributes
    }

    /// Captures the current geometry. While maximized or full screen, the
    /// restored (normal) geometry is kept from `previous` so un-maximizing after
    /// the next launch returns to the user's size; its place only on the same monitor.
    pub fn capture(window: &Window, previous: &WindowState) -> WindowState {
        let maximized = window.is_maximized();
        let fullscreen = window.fullscreen().is_some();
        let minimized = window.is_minimized().unwrap_or(false);
        if maximized || fullscreen || minimized {
            let several = window.available_monitors().count() > 1;
            let monitor = window.current_monitor().filter(|_| several);
            return WindowState {
                position: placed_on(monitor.map(|m| Area::of(&m)), previous.position),
                maximized,
                fullscreen,
                size: previous.size,
            };
        }
        let size = window.inner_size().to_logical::<f64>(window.scale_factor());
        WindowState {
            size: [size.width, size.height],
            position: corner(window),
            maximized: false,
            fullscreen: false,
        }
    }

    /// Has `window`, which filled the screen, go back where [`WindowState::capture`] found it
    /// before. (winit does it, but takes the title bar of KWin 6 for none and puts it too low.)
    #[cfg(target_os = "linux")]
    pub fn put_back(&self, window: &Window) {
        if let Some([x, y]) = self.position
            && !self.maximized
        {
            window.set_outer_position(PhysicalPosition::new(x, y));
        }
    }
}

/// How large a window may be that BAE opens, in points: as all screens together. winit ends BAE
/// where X11 cannot have it so large, and a file that says so is read again at the next start.
#[cfg(target_os = "linux")]
pub(super) fn largest(event_loop: &ActiveEventLoop) -> [f64; 2] {
    let screens = event_loop.available_monitors();
    let screens = screens.map(|m| m.size().to_logical::<f64>(m.scale_factor()));
    let all = screens.reduce(|a, b| LogicalSize::new(a.width + b.width, a.height + b.height));
    all.map_or(WindowState::default().size, |all| [all.width, all.height])
}

/// Where `window` is on the desktop, its title bar included.
fn corner(window: &Window) -> Option<[i32; 2]> {
    #[cfg(target_os = "linux")]
    let corner = super::x11::corner(window);
    #[cfg(not(target_os = "linux"))]
    let corner = window.outer_position().ok();
    corner.map(|p| [p.x, p.y])
}

/// Where a monitor is on the desktop, in pixels.
#[derive(Clone, Copy, Debug)]
struct Area {
    corner: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
}

impl Area {
    fn of(monitor: &MonitorHandle) -> Self {
        Area {
            corner: monitor.position(),
            size: monitor.size(),
        }
    }

    /// Whether the title-bar area (top-left + 40 px) of a window at `position` is on it.
    fn holds(&self, position: [i32; 2]) -> bool {
        let Area { corner, size } = self;
        let (x, y) = (i64::from(position[0]) + 40, i64::from(position[1]) + 20);
        x >= i64::from(corner.x)
            && y >= i64::from(corner.y)
            && x < i64::from(corner.x) + i64::from(size.width)
            && y < i64::from(corner.y) + i64::from(size.height)
    }
}

fn on_some_monitor(event_loop: &ActiveEventLoop, x: i32, y: i32) -> bool {
    (event_loop.available_monitors()).any(|monitor| Area::of(&monitor).holds([x, y]))
}

/// The place of a window that fills `monitor`, for the next launch: `position`, where it was
/// before, or one on that monitor if it was on another. It would open there again otherwise.
fn placed_on(monitor: Option<Area>, position: Option<[i32; 2]>) -> Option<[i32; 2]> {
    match monitor {
        Some(area) if !position.is_some_and(|at| area.holds(at)) => {
            Some([area.corner.x + 40, area.corner.y + 40])
        }
        _ => position,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bae_platform::SettingsFile;

    #[test]
    fn round_trips_through_settings_file() {
        let dir = std::env::temp_dir().join(format!("bae-window-state-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = SettingsFile::<WindowState>::new(dir.join(FILE_NAME));
        assert_eq!(file.load().value, WindowState::default());
        let state = WindowState {
            size: [1200.0, 800.0],
            position: Some([10, 20]),
            maximized: true,
            fullscreen: false,
        };
        file.save(&state).unwrap();
        assert_eq!(file.load().value, state);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// On X11 a width of 70000 in the file ended BAE at every start.
    #[test]
    fn a_window_opens_with_a_size_that_makes_sense() {
        let opened = |w, h| {
            let state = WindowState {
                size: [w, h],
                ..Default::default()
            };
            state.size_within([4480.0, 1440.0])
        };
        assert_eq!(opened(1200.0, 800.0), [1200.0, 800.0]);
        assert_eq!(opened(70000.0, 10.0), [4480.0, 400.0]);
        assert_eq!(opened(f64::NAN, 800.0), WindowState::default().size);
    }

    /// Maximised on the second monitor, it came back on the first.
    #[test]
    fn a_window_that_filled_a_monitor_opens_there_again() {
        let second = Area {
            corner: PhysicalPosition::new(1920, -200),
            size: PhysicalSize::new(2560, 1440),
        };
        let there = placed_on(Some(second), Some([100, 100]));
        assert_eq!(there, Some([1960, -160]));
        assert!(second.holds(there.unwrap()));
        assert_eq!(placed_on(Some(second), None), there);
        let own = Some([2000, 0]);
        assert_eq!(placed_on(Some(second), own), own);
        // There is only one.
        assert_eq!(placed_on(None, own), own);
        assert_eq!(placed_on(None, None), None);
    }
}
