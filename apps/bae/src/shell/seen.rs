//! Whether anybody can see a window of BAE's: one that is minimized, on another desktop
//! or wholly behind other windows is not drawn (#2658).
//!
//! macOS says it of each window. Windows does not (what a covered window presents it
//! takes and throws away), so the windows in front are looked at, by the rules Chrome
//! has for the same: only what certainly hides everything behind it counts.

use winit::window::Window;

/// How often a window is looked at: while it has a picture to show, nothing says when
/// another window went away from it.
pub(super) const LOOK: std::time::Duration = std::time::Duration::from_millis(100);

/// How often after that, while a picture is owed to a window that was hidden. (macOS
/// says when it is seen again; this is for the time it does not.)
pub(super) const LOOK_AGAIN: std::time::Duration =
    std::time::Duration::from_millis(if cfg!(target_os = "macos") { 1000 } else { 100 });

/// Between two passes of the interface where nobody sees it: what goes on in it goes on
/// (playback, scripts, caching), only not for the eye.
pub(super) const PACE: std::time::Duration = std::time::Duration::from_millis(100);

#[cfg(target_os = "macos")]
pub(super) fn hidden(window: &Window) -> bool {
    use objc2::{msg_send, runtime::AnyObject};
    use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    /// `NSWindowOcclusionStateVisible`.
    const VISIBLE: usize = 1 << 1;
    let Ok(RawWindowHandle::AppKit(h)) = window.window_handle().map(|h| h.as_raw()) else {
        return false;
    };
    let view = h.ns_view.as_ptr().cast::<AnyObject>();
    // SAFETY: the view of a window that is alive, on the main thread; plain getters.
    unsafe {
        let window: *mut AnyObject = msg_send![view, window];
        if window.is_null() {
            return false;
        }
        let state: usize = msg_send![window, occlusionState];
        state & VISIBLE == 0
    }
}

#[cfg(windows)]
pub(super) fn hidden(window: &Window) -> bool {
    super::dialogs::hwnd(window).is_some_and(covered::hidden)
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(super) fn hidden(window: &Window) -> bool {
    window.is_minimized() == Some(true)
}

#[cfg(windows)]
mod covered {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{
        DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE, DwmGetWindowAttribute,
    };
    use windows::Win32::Graphics::Gdi::{
        COMPLEXREGION, CombineRgn, CreateRectRgnIndirect, DeleteObject, GetWindowRgnBox, HRGN,
        NULLREGION, RGN_AND, RGN_DIFF,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_HWNDPREV, GWL_EXSTYLE, GetForegroundWindow, GetLayeredWindowAttributes,
        GetSystemMetrics, GetWindow, GetWindowLongW, IsIconic, IsWindowVisible,
        LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA, LWA_COLORKEY, SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
        WS_EX_TRANSPARENT,
    };

    /// So many windows in front are looked at; the order may change meanwhile.
    const MOST: usize = 1000;

    struct Region(HRGN);

    impl Region {
        fn new(rect: &RECT) -> Self {
            // SAFETY: makes a region of our own, deleted once.
            Region(unsafe { CreateRectRgnIndirect(rect) })
        }
    }

    impl Drop for Region {
        fn drop(&mut self) {
            // SAFETY: as above.
            let _ = unsafe { DeleteObject(self.0.into()) };
        }
    }

    pub(super) fn hidden(window: HWND) -> bool {
        // SAFETY: queries of windows by handle; one that is gone fails.
        unsafe {
            // The one the user works in: said at once. Looking at all windows in front takes
            // up to a millisecond on a desktop with many (measured: 711, 208 of them in
            // front), and it is the one that plays that is looked at ten times a second.
            if GetForegroundWindow() == window {
                return false;
            }
            if IsIconic(window).as_bool() || cloaked(window) {
                return true;
            }
            let Some(place) = place(window) else {
                return false;
            };
            let (x, y) = (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
            );
            let screens = RECT {
                left: x,
                top: y,
                right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN),
                bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN),
            };
            // What is seen of it: what is on a screen, less what is in front.
            let seen = Region::new(&place);
            if CombineRgn(
                Some(seen.0),
                Some(seen.0),
                Some(Region::new(&screens).0),
                RGN_AND,
            ) == NULLREGION
            {
                // (No screen, as in a remote session that is not looked at.)
                return false;
            }
            let mut front = window;
            for _ in 0..MOST {
                front = match GetWindow(front, GW_HWNDPREV) {
                    Ok(next) if !next.is_invalid() => next,
                    _ => return false,
                };
                if let Some(over) = hides(front)
                    && CombineRgn(
                        Some(seen.0),
                        Some(seen.0),
                        Some(Region::new(&over).0),
                        RGN_DIFF,
                    ) == NULLREGION
                {
                    return true;
                }
            }
            false
        }
    }

    /// The part of the screen `window` hides, if it surely hides all of that.
    unsafe fn hides(window: HWND) -> Option<RECT> {
        // SAFETY: as in `hidden`.
        unsafe {
            if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
                return None;
            }
            let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
            // Overlays the mouse goes through, and floating windows that are often
            // larger than what is seen of them.
            if style & (WS_EX_TRANSPARENT.0 | WS_EX_TOOLWINDOW.0) != 0 {
                return None;
            }
            if style & WS_EX_LAYERED.0 != 0 {
                let mut alpha = 0u8;
                let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS::default();
                let (opaque, flags_at) = (Some(&raw mut alpha), Some(&raw mut flags));
                // (It fails for one that is drawn with its own transparency.)
                GetLayeredWindowAttributes(window, None, opaque, flags_at).ok()?;
                if flags.contains(LWA_COLORKEY) || flags.contains(LWA_ALPHA) && alpha < 255 {
                    return None;
                }
            }
            if GetWindowRgnBox(window, &mut RECT::default()) == COMPLEXREGION || cloaked(window) {
                return None;
            }
            place(window)
        }
    }

    /// On another virtual desktop, or an app the system keeps ready: visible to the
    /// functions, not to the eye.
    unsafe fn cloaked(window: HWND) -> bool {
        let mut why = 0u32;
        // SAFETY: `why` is what this attribute is.
        unsafe { attribute(window, DWMWA_CLOAKED, &mut why) && why != 0 }
    }

    /// Where it is on the screens, without the shadow and the unseen border.
    unsafe fn place(window: HWND) -> Option<RECT> {
        let mut rect = RECT::default();
        // SAFETY: `rect` is what this attribute is.
        let known = unsafe { attribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, &mut rect) };
        (known && rect.right > rect.left && rect.bottom > rect.top).then_some(rect)
    }

    unsafe fn attribute<T>(window: HWND, which: DWMWINDOWATTRIBUTE, to: &mut T) -> bool {
        // SAFETY: the caller gives the type `which` has.
        unsafe {
            DwmGetWindowAttribute(
                window,
                which,
                std::ptr::from_mut(to).cast(),
                size_of::<T>() as u32,
            )
            .is_ok()
        }
    }
}
