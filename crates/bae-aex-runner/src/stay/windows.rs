//! Windows: a message loop. AE's functions give the plug-in BAE's main window; a window of
//! its own that is active in this process, while BAE's is in front, would be the one in front
//! in AE. Only the program in front may put another there, so BAE is asked to.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

use bae_aex_host::ipc::Reply;
use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, RECT};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentProcessId, GetCurrentThreadId, SetEvent,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetActiveWindow, GetAsyncKeyState, GetKeyState, IsWindowEnabled,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumThreadWindows, GWL_EXSTYLE,
    GetForegroundWindow, GetMessageW, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId,
    IDC_ARROW, IsWindowVisible, KillTimer, LoadCursorW, MSG, MsgWaitForMultipleObjectsEx,
    PM_NOREMOVE, PM_QS_SENDMESSAGE, PeekMessageW, PostThreadMessageW, QS_SENDMESSAGE,
    RegisterClassW, SW_HIDE, SW_SHOW, SetForegroundWindow, SetTimer, SetWindowTextW, ShowWindow,
    TranslateMessage, WM_CLOSE, WM_NULL, WNDCLASSW, WS_CAPTION, WS_CLIPCHILDREN, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

use super::{EVERY, NEW, Next, PANEL, bae_in_front, tick};
use crate::general;
use crate::host::dialog;

static MAIN_THREAD: AtomicU32 = AtomicU32::new(0);
/// The timer runs.
static TICKS: AtomicBool = AtomicBool::new(false);
/// A window of the plug-in's was in front.
static TOOK: AtomicBool = AtomicBool::new(false);

pub(super) fn begin(owner: usize) {
    dialog::OWNER.store(owner, Ordering::Relaxed);
    // As AE's process (26.2.1): the plug-in reckons in the pixels of the screen its window is on.
    // In one that does not, Windows scales what it says once more (FX Console's window was half
    // as wide again as what is in it, at 150 %).
    // SAFETY: before the plug-in is there.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let mut message = MSG::default();
    // SAFETY: looks for a message, which makes the thread's queue: what others post it from
    // now on is there.
    unsafe {
        PeekMessageW(
            &mut message,
            std::ptr::null_mut(),
            WM_NULL,
            WM_NULL,
            PM_NOREMOVE,
        );
        MAIN_THREAD.store(GetCurrentThreadId(), Ordering::Release);
    }
}

/// Set when an answer of BAE's is there.
static ANSWERED: OnceLock<usize> = OnceLock::new();

fn event() -> HANDLE {
    // SAFETY: a new event without a name, unset by whoever waited for it.
    let new = || unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) as usize };
    *ANSWERED.get_or_init(new) as HANDLE
}

/// There is something new in what [`wait_for`] looks at.
pub(super) fn answered() {
    // SAFETY: the event above, which is never closed.
    unsafe { SetEvent(event()) };
}

/// The next of BAE's `answers`; none once it is gone. The thread's windows are given meanwhile
/// what others send them: BAE's window owns them, so Windows tells them when one of the system's
/// opens over it, and that one waits until they have heard it.
pub(super) fn wait_for<T>(answers: &Receiver<T>) -> Option<T> {
    /// (Should an event be missed.)
    const LOOKS: u32 = 100;
    let mut message = MSG::default();
    loop {
        match answers.try_recv() {
            Ok(answer) => return Some(answer),
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty) => {}
        }
        let event = event();
        // SAFETY: one event, and room for a message: only what is sent is looked for, which is
        // given to its window in there, and nothing is taken from the queue.
        unsafe {
            MsgWaitForMultipleObjectsEx(1, &event, LOOKS, QS_SENDMESSAGE, 0);
            PeekMessageW(
                &mut message,
                std::ptr::null_mut(),
                0,
                0,
                PM_NOREMOVE | PM_QS_SENDMESSAGE,
            );
        }
    }
}

/// The loop looks at what is new. From any thread.
pub(super) fn wake() {
    let thread = MAIN_THREAD.load(Ordering::Acquire);
    // SAFETY: a message without data to the thread of the loop.
    unsafe { PostThreadMessageW(thread, WM_NULL, 0, 0) };
}

fn is_own(window: HWND) -> bool {
    let mut process = 0;
    // SAFETY: any window, and an out value.
    unsafe {
        GetWindowThreadProcessId(window, &mut process);
        process == GetCurrentProcessId()
    }
}

/// Whether a window of this process is the one in front.
pub(super) fn in_front() -> bool {
    // SAFETY: gives a window or null.
    let front = unsafe { GetForegroundWindow() };
    !front.is_null() && is_own(front)
}

/// `GetKeyState` as the plug-in has it ([`super::program`]). The system's knows of the keys a
/// thread's own windows are given; in AE these are all there are, here BAE's windows get them:
/// while BAE is in front it is told what is down. (Found by GrushTom, #2839: FX Console asks
/// this function for its keys.)
///
/// Nothing is written to the thread's own table: once a window of the plug-in's belongs to
/// BAE's, Windows has one table for both (tried), so BAE could lose a Ctrl it was just given.
pub(super) unsafe extern "system" fn key_state(key: i32) -> i16 {
    // SAFETY: asks for a key.
    unsafe {
        let own = GetKeyState(key);
        if !bae_in_front() || in_front() {
            return own;
        }
        let pressed = |key| GetAsyncKeyState(key) < 0;
        let down = pressed(key) && !super::keys::are_kept(key, pressed);
        // (The lowest bit: whether Caps Lock and the like are on.)
        own & 1 | if down { -128 } else { 0 }
    }
}

/// Whether the plug-in has a window that is seen and can have the keyboard: an input method's
/// bar, which lives in the thread it types for, cannot.
fn has_window() -> bool {
    unsafe extern "system" fn seen(window: HWND, found: LPARAM) -> i32 {
        // SAFETY: a window of this thread, and `found` below.
        unsafe {
            let bar = GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE != 0;
            if IsWindowVisible(window) != 0 && IsWindowEnabled(window) != 0 && !bar {
                *(found as *mut bool) = true;
                return 0;
            }
        }
        1
    }
    let mut found = false;
    // SAFETY: the callback writes to `found` before this returns.
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(seen), &raw mut found as LPARAM) };
    found
}

/// The plug-in's window comes to the front, and BAE's once it is gone.
pub(super) fn hand_over() {
    if in_front() {
        TOOK.store(true, Ordering::Relaxed);
        if !has_window() {
            back();
        }
        return;
    }
    // SAFETY: gives a window of this thread or null.
    let active = unsafe { GetActiveWindow() };
    // SAFETY: as above.
    let seen = !active.is_null() && is_own(active) && unsafe { IsWindowVisible(active) } != 0;
    if seen && bae_in_front() {
        general::turn().say(&Reply::InFront(active as usize));
        return;
    }
    // (With its window gone nobody is in front, unless the user went elsewhere.)
    // SAFETY: gives a window or null.
    if TOOK.swap(false, Ordering::Relaxed) && unsafe { GetForegroundWindow() }.is_null() {
        back();
    }
}

/// BAE's window is in front again.
fn back() {
    TOOK.store(false, Ordering::Relaxed);
    if let Some(bae) = dialog::owner() {
        // SAFETY: BAE's window; what this process may do while it was in front last.
        unsafe { SetForegroundWindow(bae.cast()) };
    }
}

/// A window for a panel of the plug-in's: BAE's main window owns it, so that it stays above
/// that. It is closed and shown again, and never goes.
#[derive(Clone, Copy)]
pub(crate) struct Window(usize);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().filter(|c| *c != 0).chain([0]).collect()
}

/// Closed by the user it is only hidden.
unsafe extern "system" fn of_panel(
    window: HWND,
    message: u32,
    w: usize,
    l: LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    // SAFETY: a message to a window of this class.
    unsafe {
        if message == WM_CLOSE {
            ShowWindow(window, SW_HIDE);
            return 0;
        }
        DefWindowProcW(window, message, w, l)
    }
}

impl Window {
    pub(crate) fn new(title: &str) -> Option<Window> {
        static CLASS: std::sync::Once = std::sync::Once::new();
        let (class, title) = (wide("BAEPluginPanel"), wide(title));
        let owner = dialog::owner().unwrap_or(std::ptr::null_mut());
        // In the middle of BAE's window, as large as its screen's points are.
        let mut over = RECT::default();
        // SAFETY: a window or none, and room for its place.
        let dots = unsafe {
            GetWindowRect(owner, &mut over);
            GetDpiForWindow(owner).max(96) as i32
        };
        let [width, height] = PANEL.map(|size| size * dots / 96);
        let x = over.left + ((over.right - over.left - width) / 2).max(0);
        let y = over.top + ((over.bottom - over.top - height) / 2).max(0);
        // SAFETY: on the main thread. The class and the window have texts that end in NUL.
        unsafe {
            CLASS.call_once(|| {
                let class = WNDCLASSW {
                    lpfnWndProc: Some(of_panel),
                    hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                    // (COLOR_BTNFACE + 1: the system's own grey.)
                    hbrBackground: 16 as _,
                    lpszClassName: class.as_ptr(),
                    ..std::mem::zeroed()
                };
                RegisterClassW(&class);
            });
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_CLIPCHILDREN,
                x,
                y,
                width,
                height,
                owner,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            (!window.is_null()).then_some(Window(window as usize))
        }
    }

    pub(crate) fn handle(self) -> *mut std::ffi::c_void {
        self.0 as _
    }

    /// The window the plug-in fills.
    pub(crate) fn view(self) -> *mut std::ffi::c_void {
        self.handle()
    }

    pub(crate) fn set_title(self, title: &str) {
        // SAFETY: a window that never goes, and a text that ends in NUL.
        unsafe { SetWindowTextW(self.0 as HWND, wide(title).as_ptr()) };
    }

    pub(crate) fn show(self, on: bool) {
        // SAFETY: as above.
        unsafe { ShowWindow(self.0 as HWND, if on { SW_SHOW } else { SW_HIDE }) };
    }

    pub(crate) fn is_shown(self) -> bool {
        // SAFETY: as above.
        unsafe { IsWindowVisible(self.0 as HWND) != 0 }
    }

    pub(crate) fn has_keys(self) -> bool {
        // SAFETY: gives a window of this thread or null.
        unsafe { GetActiveWindow() as usize == self.0 }
    }

    /// (Its owner's place is its.)
    pub(crate) fn float(self, _: bool) {}
}

unsafe extern "system" fn fires(_: HWND, _: u32, timer: usize, _: u32) {
    if tick() == Next::Rest {
        // SAFETY: the timer that fires.
        unsafe { KillTimer(std::ptr::null_mut(), timer) };
        TICKS.store(false, Ordering::Relaxed);
        // (What BAE said since `tick` looked would wait else.)
        if NEW.load(Ordering::Relaxed) {
            wake();
        }
    }
}

pub(super) fn run() {
    let mut message = MSG::default();
    loop {
        if !TICKS.swap(true, Ordering::Relaxed) {
            // SAFETY: a timer of this thread's; `fires` has its signature.
            unsafe {
                SetTimer(
                    std::ptr::null_mut(),
                    0,
                    EVERY.as_millis() as u32,
                    Some(fires),
                )
            };
        }
        // SAFETY: the thread's messages, to the windows they are for. (WM_QUIT is for AE's
        // end: BAE's is what counts.)
        unsafe {
            GetMessageW(&mut message, std::ptr::null_mut(), 0, 0);
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}
