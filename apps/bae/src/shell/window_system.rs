//! Linux has two window systems. The windows go through X11 wherever there is an X server, on a
//! Wayland desktop through its XWayland: Wayland tells a program neither where its windows are nor
//! where the pointer is, and panels that float and dock again need both. Preferences ▸ Appearance ▸
//! Window System takes the other one, `BAE_DISPLAY` (`x11`, `wayland`, `auto`) for one start.
//! One that is not there never keeps BAE from starting while the other is.

use std::ffi::{CStr, OsString};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::OnceLock;

use winit::event_loop::{EventLoop, EventLoopBuilder};
use winit::window::WindowAttributes;

const ASKED_ENV: &str = "BAE_DISPLAY";
/// The file name of BAE's entry in the menu of programs (`assets/linux`), without its end.
const ENTRY: &str = "io.github.felixdad.bae";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum System {
    X11,
    Wayland,
}

/// The one BAE's windows go through, and its name.
static USED: OnceLock<(System, &str)> = OnceLock::new();

/// Has `builder` take the window system that is wanted, or the other one where that is not there.
/// (Before it builds: winit makes one event loop at most, also when it could not.)
pub(super) fn choose<T>(builder: &mut EventLoopBuilder<T>, prefs: &bae_prefs::Preferences) {
    use winit::platform::wayland::EventLoopBuilderExtWayland as _;
    use winit::platform::x11::EventLoopBuilderExtX11 as _;
    let variable = std::env::var(ASKED_ENV).ok();
    let asked = asked(
        variable.as_deref(),
        prefs.str(bae_prefs::keys::WINDOW_SYSTEM),
    );
    let taken = take(asked, is_there);
    if let Some(asked) = asked.filter(|asked| Some(*asked) != taken) {
        tracing::warn!("{asked:?} was asked for and is not there");
    }
    match taken {
        Some(System::X11) => drop(builder.with_x11()),
        Some(System::Wayland) => drop(builder.with_wayland()),
        // winit says what is missing.
        None => {}
    }
}

/// The event loop is there: from now on it is known what its windows are.
pub(super) fn chosen<T>(event_loop: &EventLoop<T>) {
    use winit::platform::x11::EventLoopExtX11 as _;
    let (_, name) = USED.get_or_init(|| match event_loop.is_x11() {
        true if super::x11::is_xwayland() => (System::X11, "X11 (XWayland)"),
        true => (System::X11, "X11"),
        false => (System::Wayland, "Wayland"),
    });
    tracing::info!("window system: {name}");
    bae_platform::crash::set_context("window system", *name);
}

/// Says whose window it will be: by the entry's name the task bar finds BAE's icon, and that all of
/// them are of one program. (winit keeps one name for both window systems.)
pub(super) fn named(attributes: WindowAttributes) -> WindowAttributes {
    use winit::platform::wayland::WindowAttributesExtWayland as _;
    attributes.with_name(ENTRY, bae_platform::BINARY_NAME)
}

pub(super) fn is_x11() -> bool {
    matches!(USED.get(), Some((System::X11, _)))
}

pub(super) fn is_wayland() -> bool {
    matches!(USED.get(), Some((System::Wayland, _)))
}

/// The name of the one in use.
pub(crate) fn name() -> Option<&'static str> {
    USED.get().map(|(_, name)| *name)
}

/// The one asked for, `None` where that is left to BAE: the variable counts before the preference.
fn asked(variable: Option<&str>, preference: &str) -> Option<System> {
    let read = |text: &str| match text.trim().to_ascii_lowercase().as_str() {
        "x11" => Some(Some(System::X11)),
        "wayland" => Some(Some(System::Wayland)),
        "auto" => Some(None),
        _ => None,
    };
    let variable = variable.filter(|text| !text.trim().is_empty());
    if let Some(text) = variable
        && read(text).is_none()
    {
        tracing::warn!("{ASKED_ENV}={text}: neither x11 nor wayland nor auto");
    }
    (variable.and_then(read).or_else(|| read(preference))).flatten()
}

/// The first of the two that is there, beginning with the one asked for or else with X11.
fn take(asked: Option<System>, is_there: impl Fn(System) -> bool) -> Option<System> {
    let order = match asked {
        None | Some(System::X11) => [System::X11, System::Wayland],
        Some(System::Wayland) => [System::Wayland, System::X11],
    };
    order.into_iter().find(|system| is_there(*system))
}

fn is_there(system: System) -> bool {
    match system {
        System::X11 => opens(X11_LIBRARIES) && super::x11::connect(),
        System::Wayland => opens(WAYLAND_LIBRARIES) && wayland_listens(),
    }
}

/// The libraries winit opens when it starts: without one of them it gives up, or ends BAE.
const X11_LIBRARIES: &[&CStr] = &[
    c"libX11.so.6",
    c"libX11-xcb.so.1",
    c"libXcursor.so.1",
    c"libXi.so.6",
    c"libxkbcommon.so.0",
    c"libxkbcommon-x11.so.0",
];
const WAYLAND_LIBRARIES: &[&CStr] = &[c"libwayland-client.so.0", c"libxkbcommon.so.0"];

fn opens(libraries: &[&CStr]) -> bool {
    libraries.iter().all(|library| {
        // SAFETY: the system's own library, which stays loaded for winit.
        let opened = unsafe { !libc::dlopen(library.as_ptr(), libc::RTLD_LAZY).is_null() };
        if !opened {
            tracing::warn!("{} is not installed", library.to_string_lossy());
        }
        opened
    })
}

/// Whether a Wayland desktop answers where winit will look for it.
fn wayland_listens() -> bool {
    let set = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    // (A connection somebody made for BAE. It can be used once, so it is not tried.)
    set("WAYLAND_SOCKET").is_some()
        || socket(set("WAYLAND_DISPLAY"), set("XDG_RUNTIME_DIR"))
            .is_some_and(|socket| UnixStream::connect(socket).is_ok())
}

fn socket(display: Option<OsString>, folder: Option<OsString>) -> Option<PathBuf> {
    let display = PathBuf::from(display?);
    match display.is_absolute() {
        true => Some(display),
        false => Some(PathBuf::from(folder?).join(display)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use System::{Wayland, X11};

    #[test]
    fn the_variable_counts_before_the_preference() {
        assert_eq!(asked(None, "auto"), None);
        assert_eq!(asked(None, "wayland"), Some(Wayland));
        assert_eq!(asked(Some("x11"), "wayland"), Some(X11));
        assert_eq!(asked(Some(" Wayland "), "x11"), Some(Wayland));
        assert_eq!(asked(Some("auto"), "wayland"), None);
        // One that says nothing is as good as none.
        assert_eq!(asked(Some(""), "wayland"), Some(Wayland));
        assert_eq!(asked(Some("mir"), "wayland"), Some(Wayland));
        assert_eq!(asked(None, "quartz"), None);
    }

    #[test]
    fn x11_is_taken_where_it_is_there_and_never_one_that_is_not() {
        let both = |_| true;
        assert_eq!(take(None, both), Some(X11));
        assert_eq!(take(Some(X11), both), Some(X11));
        assert_eq!(take(Some(Wayland), both), Some(Wayland));
        for asked in [None, Some(X11), Some(Wayland)] {
            for only in [X11, Wayland] {
                assert_eq!(take(asked, |system| system == only), Some(only));
            }
            assert_eq!(take(asked, |_| false), None);
        }
    }

    /// XWayland starts with the first program that asks for it.
    #[test]
    fn the_other_one_is_left_alone_where_the_first_is_there() {
        let looked = std::cell::RefCell::new(Vec::new());
        let look = |system| {
            looked.borrow_mut().push(system);
            true
        };
        take(Some(Wayland), look);
        assert_eq!(looked.take(), [Wayland]);
    }

    #[test]
    fn a_wayland_desktop_is_looked_for_where_winit_looks() {
        let some = |text: &str| Some(OsString::from(text));
        let run = "/run/user/1000";
        let at = |display, folder| socket(display, folder);
        assert_eq!(
            at(some("wayland-0"), some(run)),
            Some(PathBuf::from("/run/user/1000/wayland-0"))
        );
        assert_eq!(at(some("/tmp/w"), some(run)), Some(PathBuf::from("/tmp/w")));
        assert_eq!(at(some("/tmp/w"), None), Some(PathBuf::from("/tmp/w")));
        assert_eq!(at(some("wayland-0"), None), None);
        assert_eq!(at(None, some(run)), None);
    }

    #[test]
    fn the_windows_bear_the_name_of_the_entry_in_the_menu() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/linux");
        let entry = std::fs::read_to_string(format!("{folder}/{ENTRY}.desktop")).unwrap();
        let class = format!("StartupWMClass={ENTRY}");
        assert!(entry.lines().any(|line| line == class), "{entry}");
    }

    #[test]
    fn the_preference_has_the_three_answers() {
        let pref = bae_prefs::schema::find(bae_prefs::keys::WINDOW_SYSTEM).unwrap();
        let bae_prefs::Kind::Choice { options, .. } = pref.kind else {
            panic!("not a choice");
        };
        let read: Vec<_> = options.iter().map(|o| asked(None, o.value)).collect();
        assert_eq!(read, [None, Some(X11), Some(Wayland)]);
        assert_eq!(pref.default, bae_prefs::DefaultValue::Str("auto"));
    }
}
