//! Panels of general plug-ins ("AEGP Workspace Panel Suite" 1, as Adobe's guide for plug-ins
//! documents it). In AE a panel is docked in its window; here it is a window of its own that
//! floats over BAE's, since the plug-in has a process of its own. It is made the first time
//! the plug-in has it shown, which plug-ins do for a command of theirs in the Window menu.

use std::ffi::{CStr, c_char, c_void};
use std::sync::{Mutex, MutexGuard, PoisonError};

use after_effects_sys as ae;

use super::{bad, ok};
use crate::gaps::not_yet;
use crate::general;
use crate::stay::Window;

#[repr(C)]
pub(super) struct PanelSuite1 {
    register: unsafe extern "C" fn(
        ae::AEGP_PluginID,
        *const c_char,
        Create,
        *mut c_void,
        ae::A_Boolean,
    ) -> ae::A_Err,
    unregister: unsafe extern "C" fn(*const c_char) -> ae::A_Err,
    set_title: unsafe extern "C" fn(*mut c_void, *const c_char) -> ae::A_Err,
    toggle: unsafe extern "C" fn(*const c_char) -> ae::A_Err,
    is_shown:
        unsafe extern "C" fn(*const c_char, *mut ae::A_Boolean, *mut ae::A_Boolean) -> ae::A_Err,
}

pub(super) static PANEL_SUITE1: PanelSuite1 = PanelSuite1 {
    register,
    unregister,
    set_title,
    toggle,
    is_shown,
};

/// The plug-in fills the panel: what it is handed for all, for this one, the view (`NSView`,
/// `HWND`) it is to fill, the panel, and room for its functions and what they are handed.
type Create = Option<
    unsafe extern "C" fn(
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut Functions,
        *mut *mut c_void,
    ) -> ae::A_Err,
>;

/// The sizes the panel likes, and its flyout menu. (Not asked for: the window has any size,
/// and no such menu.)
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Functions([usize; 3]);

struct Panel {
    plugin: ae::AEGP_PluginID,
    name: String,
    create: usize,
    refcon: usize,
    window: Option<Window>,
}

static PANELS: Mutex<Vec<Panel>> = Mutex::new(Vec::new());

fn all() -> MutexGuard<'static, Vec<Panel>> {
    PANELS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The text (UTF-8) at `text`.
///
/// # Safety
/// It is null or ends in NUL.
unsafe fn name(text: *const c_char) -> Option<String> {
    // SAFETY: as the caller accepts.
    let text = (!text.is_null()).then(|| unsafe { CStr::from_ptr(text) });
    text.map(|t| t.to_string_lossy().into_owned())
}

unsafe extern "C" fn register(
    plugin: ae::AEGP_PluginID,
    text: *const c_char,
    create: Create,
    refcon: *mut c_void,
    _: ae::A_Boolean,
) -> ae::A_Err {
    // SAFETY: the plug-in's text.
    let (Some(name), Some(create)) = (unsafe { name(text) }, create) else {
        return bad();
    };
    if !general::stays() {
        not_yet("panels of effects");
    }
    let mut all = all();
    all.retain(|p| p.name != name);
    all.push(Panel {
        plugin,
        name,
        create: create as usize,
        refcon: refcon as usize,
        window: None,
    });
    ok()
}

unsafe extern "C" fn unregister(text: *const c_char) -> ae::A_Err {
    // SAFETY: the plug-in's text.
    let Some(name) = (unsafe { name(text) }) else {
        return bad();
    };
    let mut all = all();
    if let Some(p) = all.iter().find(|p| p.name == name)
        && let Some(window) = p.window
    {
        window.show(false);
    }
    all.retain(|p| p.name != name);
    ok()
}

/// (`panel` is what the plug-in was handed when it filled it: the window.)
unsafe extern "C" fn set_title(panel: *mut c_void, text: *const c_char) -> ae::A_Err {
    // SAFETY: the plug-in's text.
    let title = unsafe { name(text) };
    let window = all()
        .iter()
        .find_map(|p| p.window.filter(|w| w.handle() == panel));
    match (window, title) {
        (Some(window), Some(title)) => {
            window.set_title(&title);
            ok()
        }
        _ => bad(),
    }
}

/// AEGP_ToggleVisibility: shown, or gone again.
unsafe extern "C" fn toggle(text: *const c_char) -> ae::A_Err {
    // SAFETY: the plug-in's text.
    let name = unsafe { name(text) };
    let found = {
        let all = all();
        let panel = all.iter().find(|p| Some(&p.name) == name.as_ref());
        panel.map(|p| (p.plugin, p.name.clone(), p.create, p.refcon, p.window))
    };
    let Some((plugin, name, create, refcon, window)) = found else {
        return bad();
    };
    if let Some(window) = window {
        window.show(!window.is_shown());
        return ok();
    }
    if !general::stays() {
        return ok();
    }
    let Some(window) = Window::new(&name) else {
        return crate::gaps::refused(ae::A_Err_GENERIC as ae::A_Err);
    };
    if let Some(p) = all().iter_mut().find(|p| p.name == name) {
        p.window = Some(window);
    }
    let _doing = crate::crash::doing("a panel");
    let (mut functions, mut own) = (Functions::default(), std::ptr::null_mut());
    // SAFETY: the plug-in's function, with what it gave for it, a view that stays, and room
    // for what it gives.
    let e = unsafe {
        let create: Create = std::mem::transmute(create);
        create.map_or(ok(), |create| {
            create(
                general::refcon(plugin) as _,
                refcon as _,
                window.view(),
                window.handle(),
                &mut functions,
                &mut own,
            )
        })
    };
    match e == ok() {
        true => window.show(true),
        // (Asked for again it is tried again.)
        false => {
            if let Some(p) = all().iter_mut().find(|p| p.name == name) {
                p.window = None;
            }
        }
    }
    e
}

unsafe extern "C" fn is_shown(
    text: *const c_char,
    shown: *mut ae::A_Boolean,
    in_front: *mut ae::A_Boolean,
) -> ae::A_Err {
    // SAFETY: the plug-in's text.
    let name = unsafe { name(text) };
    let window = {
        let all = all();
        let panel = all.iter().find(|p| Some(&p.name) == name.as_ref());
        panel.and_then(|p| p.window)
    };
    let is = window.is_some_and(|w| w.is_shown());
    let front = is && window.is_some_and(|w| w.has_keys());
    for (out, v) in [(shown, is), (in_front, front)] {
        if !out.is_null() {
            // SAFETY: the plug-in's out value.
            unsafe { *out = v.into() };
        }
    }
    ok()
}

/// Whether the panels stay above other windows: as long as BAE or the plug-in is in front.
pub(crate) fn float(on: bool) {
    let windows: Vec<Window> = all().iter().filter_map(|p| p.window).collect();
    windows.into_iter().for_each(|w| w.float(on));
}
