//! The part of the display usable by dialogs, relative to the client origin.
use egui::{Rect, pos2};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

#[cfg(target_os = "macos")]
pub(super) fn work_area(window: &Window) -> Option<Rect> {
    use objc2::{msg_send, runtime::AnyObject};
    use objc2_foundation::NSRect;

    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    let view: *mut AnyObject = handle.ns_view.as_ptr().cast();
    // SAFETY: winit supplies a live NSView on the main thread. Both rectangles
    // are in screen points, where y increases upwards.
    unsafe {
        let win: *mut AnyObject = msg_send![view, window];
        let screen: *mut AnyObject = msg_send![win, screen];
        if screen.is_null() {
            return None;
        }
        let visible: NSRect = msg_send![screen, visibleFrame];
        let bounds: NSRect = msg_send![view, bounds];
        let local: NSRect =
            msg_send![view, convertRect: bounds, toView: std::ptr::null_mut::<AnyObject>()];
        let client: NSRect = msg_send![win, convertRectToScreen: local];
        let x = visible.origin.x - client.origin.x;
        let y = client.origin.y + client.size.height - visible.origin.y - visible.size.height;
        Some(Rect::from_min_size(
            pos2(x as f32, y as f32),
            egui::vec2(visible.size.width as f32, visible.size.height as f32),
        ))
    }
}

#[cfg(windows)]
pub(super) fn work_area(window: &Window) -> Option<Rect> {
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::Graphics::Gdi::{
        ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };

    let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    let hwnd = HWND(handle.hwnd.get() as _);
    let mut origin = POINT::default();
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the window owns this HWND and the output buffers live across the calls.
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if !GetMonitorInfoW(monitor, &mut info).as_bool()
            || !ClientToScreen(hwnd, &mut origin).as_bool()
        {
            return None;
        }
    }
    let r = info.rcWork;
    let point = |x, y| pos2((x - origin.x) as f32, (y - origin.y) as f32);
    Some(
        Rect::from_min_max(point(r.left, r.top), point(r.right, r.bottom))
            / window.scale_factor() as f32,
    )
}
