//! What a request to close the main window is about. A floating panel is a window of its own in AE;
//! where BAE draws it in the main window, what closes such a window comes here: Alt+F4, or a mouse
//! gesture that closes the window under the pointer. Then only the panel goes, not BAE.

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{PtInRect, ScreenToClient};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState, VK_F4, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetClientRect, GetCursorPos, GetShellWindow, GetWindowThreadProcessId,
    WindowFromPoint,
};

/// How the window was asked to close.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum By {
    /// Alt+F4: what has the keyboard is meant.
    Key,
    /// With the pointer over what the window shows: what is there is meant.
    Pointer,
}

/// `None`: the main window itself is meant: by the ✕ in its frame, on the taskbar (also in the
/// small picture that comes up there), or by a program with the pointer elsewhere.
pub(super) fn meant(window: HWND) -> Option<By> {
    // SAFETY: plain queries with valid out pointers; `window` is alive while it is asked.
    unsafe {
        // (Pressed in an extension's page it comes by way of another program.)
        let down = |key: i32| GetKeyState(key) < 0 || GetAsyncKeyState(key) < 0;
        if down(i32::from(VK_F4.0)) && down(i32::from(VK_MENU.0)) {
            return Some(By::Key);
        }
        let mut at = POINT::default();
        GetCursorPos(&mut at).ok()?;
        let program = |window: HWND| {
            let mut id = 0;
            GetWindowThreadProcessId(window, Some(&mut id));
            id
        };
        let under = GetAncestor(WindowFromPoint(at), GA_ROOT);
        if under != window && program(under) == program(GetShellWindow()) {
            return None;
        }
        let mut inside = RECT::default();
        GetClientRect(window, &mut inside).ok()?;
        (ScreenToClient(window, &mut at).as_bool() && PtInRect(&inside, at).as_bool())
            .then_some(By::Pointer)
    }
}
