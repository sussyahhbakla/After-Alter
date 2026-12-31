//! The keys that open the console of Edit ▸ Quick Apply where somebody else hears them as well:
//! plug-ins that look at the keyboard themselves, and macOS, which changes the input method with
//! Control+Space and gives it to no program.

use bae_aex::stay::Keys;
use bae_ui::Chord;

use crate::ui::Workspace;

/// The keys that open the console now; none where it is switched off.
pub(super) fn opens(workspace: &Workspace) -> impl Iterator<Item = Chord> {
    let console = bae_ui_motion::quick_apply_console();
    let bindings = workspace.keymap().bindings.iter();
    let its = bindings.filter(move |b| b.invocation() == console);
    its.map(|b| b.chord)
}

/// The same as plug-ins that stay are told of them: what BAE acts on nobody else hears of.
pub(super) fn kept(workspace: &Workspace) -> Vec<Keys> {
    opens(workspace).map(keys).collect()
}

fn keys(chord: Chord) -> Keys {
    const MAC: bool = cfg!(target_os = "macos");
    Keys {
        ctrl: if MAC { chord.mac_ctrl } else { chord.command },
        shift: chord.shift,
        alt: chord.alt,
        command: MAC && chord.command,
        key: chord.key.name().to_owned(),
    }
}

/// Control+Space where macOS takes it for itself: while Control is down, whether Space is pressed
/// and the window does not hear of it.
#[cfg(target_os = "macos")]
pub(super) mod taken {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    static CAME: AtomicBool = AtomicBool::new(false);
    static AWAY: AtomicBool = AtomicBool::new(false);
    static LOOKS: AtomicBool = AtomicBool::new(false);

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceFlagsState(state: i32) -> u64;
        fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
    }

    fn control_is_down() -> bool {
        // kCGEventSourceStateCombinedSessionState, kCGEventFlagMaskControl.
        // SAFETY: a pure query of the keyboard; no pointers involved.
        unsafe { CGEventSourceFlagsState(0) & (1 << 18) != 0 }
    }

    fn space_is_down() -> bool {
        // kVK_Space. SAFETY: as above.
        unsafe { CGEventSourceKeyState(0, 49) }
    }

    /// The window got the key.
    pub fn came() {
        CAME.store(true, Ordering::Relaxed);
    }

    /// Another program is in front (or the screen is locked): what is pressed is not for BAE.
    pub fn away() {
        AWAY.store(true, Ordering::Relaxed);
    }

    /// Control went down in BAE's window: until it is up again, or [`away`] is said, `then` runs
    /// should Space be pressed and [`came`] not be said. (Asking what is down is no listening to
    /// the keyboard: macOS wants no permission for it.)
    pub fn look(then: impl FnOnce() + Send + 'static) {
        if LOOKS.swap(true, Ordering::Relaxed) {
            return;
        }
        CAME.store(false, Ordering::Relaxed);
        AWAY.store(false, Ordering::Relaxed);
        let look = move || {
            let begun = Instant::now();
            let away = || AWAY.load(Ordering::Relaxed);
            while control_is_down() && !away() && begun.elapsed() < Duration::from_secs(10) {
                if space_is_down() {
                    std::thread::sleep(Duration::from_millis(100));
                    if !CAME.load(Ordering::Relaxed) && !away() {
                        then();
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            LOOKS.store(false, Ordering::Relaxed);
        };
        let thread = std::thread::Builder::new().name("control-space".into());
        if thread.spawn(look).is_err() {
            LOOKS.store(false, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plug-ins are told of the keys by the names both systems have for them.
    #[test]
    fn keys_are_told_as_they_are_pressed() {
        let told = |text: &str| {
            let keys = keys(Chord::parse(text).unwrap());
            ([keys.ctrl, keys.shift, keys.alt, keys.command], keys.key)
        };
        let is = |with, key: &str| (with, key.to_owned());
        assert_eq!(told("Ctrl+Space"), is([true, false, false, false], "Space"));
        assert_eq!(told("Shift+Tab"), is([false, true, false, false], "Tab"));
        let mac = cfg!(target_os = "macos");
        assert_eq!(told("Cmd+Alt+G"), is([!mac, false, true, mac], "G"));
    }
}
