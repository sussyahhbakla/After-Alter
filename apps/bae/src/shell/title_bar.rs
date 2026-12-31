//! Title bars that look like BAE: dark, or light with its light theme. The desktop draws them.
//! winit asks for them in GTK's way (`_GTK_THEME_VARIANT`), which KDE does not heed. KDE takes a
//! colour scheme by its file, and gets one where its own title bars are not like that anyway.

use std::cell::Cell;
use std::path::PathBuf;

use winit::window::Window;

use super::kde_keys::{data_folders, is_kde};

/// What the title bars go by.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    light: bool,
    /// Those of the desktop, where BAE knows it: on KDE.
    desktop_light: Option<bool>,
}

thread_local! {
    static DESKTOP_LIGHT: Cell<Option<bool>> = const { Cell::new(None) };
    /// What the windows were told last.
    static TOLD: Cell<Option<Look>> = const { Cell::new(None) };
}

/// Reads the desktop's: at the start, and when a window comes to the front, as the user may have
/// come from choosing others.
pub(super) fn read() {
    if super::window_system::is_x11() && is_kde() {
        DESKTOP_LIGHT.set(Some(is_light(&settings())));
    }
}

/// Whether the windows there are need to be told again. (winit cannot say on X11 what a window was
/// told.)
pub(super) fn changed() -> bool {
    let look = Look::now();
    TOLD.replace(Some(look)) != Some(look)
}

/// Tells the desktop how the title bar of `window` is to look.
pub(super) fn dress(window: &Window) {
    let look = Look::now();
    window.set_theme(Some(super::menu::title_theme(look.light)));
    if look.desktop_light.is_some() {
        super::x11::color_title(window, look.scheme(&data_folders()).as_deref());
    }
}

impl Look {
    fn now() -> Self {
        Self {
            light: bae_ui::theme::is_light(),
            desktop_light: DESKTOP_LIGHT.get(),
        }
    }

    /// The file of the scheme to ask for: none where the desktop's own does, or where KDE's two
    /// are not installed.
    fn scheme(self, folders: &[PathBuf]) -> Option<PathBuf> {
        if self.desktop_light == Some(self.light) {
            return None;
        }
        let file = match self.light {
            true => "color-schemes/BreezeLight.colors",
            false => "color-schemes/BreezeDark.colors",
        };
        let mut files = folders.iter().map(|folder| folder.join(file));
        files.find(|file| file.is_file())
    }
}

/// KDE's settings of colours, what the user chose before what the system came with.
fn settings() -> Vec<String> {
    let system = std::env::var("XDG_CONFIG_DIRS")
        .ok()
        .filter(|v| !v.is_empty());
    let system = system.unwrap_or_else(|| "/etc/xdg".to_owned());
    let own = bae_platform::dirs::user_config_dir();
    let folders = own.into_iter().chain(system.split(':').map(PathBuf::from));
    let files = folders.filter_map(|folder| std::fs::read(folder.join("kdeglobals")).ok());
    files
        .map(|file| String::from_utf8_lossy(&file).into_owned())
        .collect()
}

/// Whether the title bars in KDE's `settings` have dark text on something lighter. (The accent
/// colour, where the user wants it there, is neither dark nor light by itself.)
fn is_light(settings: &[String]) -> bool {
    let color = |group, entry| {
        let mut texts = settings.iter();
        texts.find_map(|text| brightness(value(text, group, entry)?))
    };
    let title = |group, back, text| Some(color(group, back)? > color(group, text)?);
    // (Schemes made before Plasma 5.21 have only the second.)
    title("[Colors:Header]", "BackgroundNormal", "ForegroundNormal")
        .or_else(|| title("[WM]", "activeBackground", "activeForeground"))
        // KDE's own from the start.
        .unwrap_or(true)
}

/// `entry` of `group` in a file of KDE's settings. (`[$i]` behind a name: nobody may change it.)
fn value<'a>(text: &'a str, group: &str, entry: &str) -> Option<&'a str> {
    let is = |name: &str, wanted: &str| name.trim_end().trim_end_matches("[$i]") == wanted;
    let mut lines = text.lines().map(str::trim);
    lines.find(|line| is(line, group))?;
    let entries = lines.take_while(|line| !line.starts_with('['));
    let mut entries = entries.filter_map(|line| line.split_once('='));
    entries.find_map(|(name, value)| is(name, entry).then_some(value))
}

/// Of `red,green,blue`, for comparing.
fn brightness(color: &str) -> Option<u32> {
    let mut parts = color.split(',').map(|part| part.trim().parse::<u8>().ok());
    let mut part = || parts.next().flatten().map(u32::from);
    Some(299 * part()? + 587 * part()? + 114 * part()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BREEZE_LIGHT: &str = "[Colors:Header]\nBackgroundNormal=222,224,226\n\
        ForegroundNormal=35,38,41\n\n[Colors:Header][Inactive]\nBackgroundNormal=239,240,241\n\n\
        [WM]\nactiveBackground=227,229,231\nactiveForeground=35,38,41\n";
    const BREEZE_DARK: &str = "[Colors:Header]\nBackgroundNormal=41,44,48\n\
        ForegroundNormal=252,252,252\n\n[Colors:Header][Inactive]\nBackgroundNormal=32,35,38\n";

    fn light(settings: &[&str]) -> bool {
        let settings: Vec<_> = settings.iter().map(|&text| text.to_owned()).collect();
        is_light(&settings)
    }

    #[test]
    fn title_bars_of_kde_are_light_until_its_settings_say_otherwise() {
        assert!(light(&[]));
        assert!(light(&["[General]\nColorScheme=BreezeLight\n"]));
        assert!(light(&[BREEZE_LIGHT]));
        assert!(!light(&[BREEZE_DARK]));
        // The user's come before the system's, also where the user's file is about other things.
        assert!(!light(&[BREEZE_DARK, BREEZE_LIGHT]));
        assert!(!light(&["[Icons]\nTheme=breeze\n", BREEZE_DARK]));
        // A scheme that has no colours for it but the window manager's.
        let old = "[Colors:Window]\nBackgroundNormal=239,240,241\n\
            [WM]\nactiveBackground=71,80,87\nactiveForeground=239,240,241\n";
        assert!(!light(&[old]));
        // One that the user of a shared computer cannot change.
        let fixed = BREEZE_DARK.replace("r]\nBackgroundNormal", "r][$i]\nBackgroundNormal[$i]");
        assert!(!light(&[&fixed, BREEZE_LIGHT]));
        // The accent colour with white on it goes with a dark program as it is.
        let accent = "[Colors:Header]\nBackgroundNormal=61,174,233\nForegroundNormal=255,255,255\n";
        assert!(!light(&[accent]));
        // Broken ones are none.
        for broken in [
            "[Colors:Header]",
            "[Colors:Header]\nBackgroundNormal=\nForegroundNormal=1,2\n",
            "[Colors:Header]\nBackgroundNormal=1,2,300\nForegroundNormal=red\n",
        ] {
            assert!(light(&[broken]), "{broken}");
            assert!(!light(&[broken, BREEZE_DARK]), "{broken}");
        }
    }

    #[test]
    fn only_title_bars_unlike_bae_get_another_scheme() {
        let folder = tempfile::tempdir().unwrap();
        let schemes = folder.path().join("color-schemes");
        let folders = [PathBuf::from("/nowhere"), folder.path().to_owned()];
        let scheme = |light, desktop_light| {
            let desktop_light = Some(desktop_light);
            Look {
                light,
                desktop_light,
            }
            .scheme(&folders)
        };
        assert_eq!(scheme(false, true), None, "it is not installed");
        std::fs::create_dir(&schemes).unwrap();
        for name in ["BreezeDark.colors", "BreezeLight.colors"] {
            std::fs::write(schemes.join(name), "").unwrap();
        }
        assert_eq!(scheme(false, true), Some(schemes.join("BreezeDark.colors")));
        assert_eq!(
            scheme(true, false),
            Some(schemes.join("BreezeLight.colors"))
        );
        assert_eq!(scheme(false, false), None);
        assert_eq!(scheme(true, true), None);
    }
}
