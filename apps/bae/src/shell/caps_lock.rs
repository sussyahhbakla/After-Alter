//! Caps Lock from the system (egui and winit do not report it), for
//! [`bae_ui::keylocks::KeyLocks`].

#[cfg(target_os = "macos")]
pub(super) fn on() -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceFlagsState(state: i32) -> u64;
    }
    // kCGEventSourceStateCombinedSessionState, kCGEventFlagMaskAlphaShift.
    // SAFETY: a pure query of the modifier state; no pointers involved.
    unsafe { CGEventSourceFlagsState(0) & (1 << 16) != 0 }
}

#[cfg(windows)]
pub(super) fn on() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};
    // SAFETY: a pure query of the key's toggle state; no pointers involved.
    unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) & 1 != 0 }
}

/// The light of the keyboard, which X11 and Wayland both keep right. Asked in
/// every frame: only its file is read then, the keyboards are looked for again
/// where there is none.
#[cfg(target_os = "linux")]
pub(super) fn on() -> bool {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    static LIGHTS: std::sync::Mutex<(Option<Instant>, Vec<PathBuf>)> =
        std::sync::Mutex::new((None, Vec::new()));
    let Ok(mut lights) = LIGHTS.lock() else {
        return false;
    };
    let (looked, lights) = &mut *lights;
    if lights.is_empty() && looked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
        *looked = Some(Instant::now());
        let leds = std::fs::read_dir("/sys/class/leds").into_iter().flatten();
        *lights = leds
            .flatten()
            .filter(|led| led.file_name().to_string_lossy().ends_with("::capslock"))
            .map(|led| led.path().join("brightness"))
            .collect();
    }
    let read = |light: &PathBuf| std::fs::read_to_string(light);
    let mut gone = false;
    let on = lights.iter().any(|light| match read(light) {
        Ok(text) => text.trim() != "0",
        Err(_) => {
            gone = true;
            false
        }
    });
    if gone {
        lights.clear();
    }
    on
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
pub(super) fn on() -> bool {
    false
}
