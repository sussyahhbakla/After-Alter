//! macOS: `NSApp`'s own loop. A program that is not in front is told so by `NSApp`, and its
//! windows get no keys; here `NSApp` answers for BAE, and the process is made the one in
//! front when a window of the plug-in's is to have the keyboard.

use std::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering};

use objc2::encode::{Encode, Encoding};
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{class, msg_send, sel};

use super::{EVERY, Next, PANEL, bae_in_front, tick};
use crate::host::dialog;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopCommonModes: *const c_void;
    fn CFRunLoopGetMain() -> *mut c_void;
    fn CFRunLoopTimerCreate(
        allocator: *const c_void,
        fires: f64,
        interval: f64,
        flags: usize,
        order: isize,
        callout: extern "C" fn(*mut c_void, *mut c_void),
        context: *mut c_void,
    ) -> *mut c_void;
    fn CFRunLoopAddTimer(run_loop: *mut c_void, timer: *mut c_void, mode: *const c_void);
    fn CFRunLoopTimerSetNextFireDate(timer: *mut c_void, at: f64);
    fn CFRunLoopTimerSetTolerance(timer: *mut c_void, seconds: f64);
    fn CFRunLoopWakeUp(run_loop: *mut c_void);
    fn CFAbsoluteTimeGetCurrent() -> f64;
}

unsafe extern "C" {
    fn getppid() -> i32;
}

/// In a hundred years.
const NEVER: f64 = 100.0 * 365.0 * 86400.0;

static TIMER: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
/// What stands for BAE's window: `NSApp` says it has the keyboard while BAE is in front.
static BAES: AtomicPtr<AnyObject> = AtomicPtr::new(std::ptr::null_mut());
/// This process was put in front for a window of the plug-in's.
static TOOK: AtomicBool = AtomicBool::new(false);

/// What the methods did that are replaced here.
static IS_ACTIVE: AtomicUsize = AtomicUsize::new(0);
static KEY_WINDOW: AtomicUsize = AtomicUsize::new(0);
static MAIN_WINDOW: AtomicUsize = AtomicUsize::new(0);
static MAKE_KEY: AtomicUsize = AtomicUsize::new(0);
static MAKE_KEY_AND_ORDER: AtomicUsize = AtomicUsize::new(0);

type Asks<T> = unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> T;
type Orders = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);

/// `method` of `class` is `with` from now on. What it was goes to `was`.
///
/// # Safety
/// `with` has the signature of the method.
unsafe fn replace(class: &AnyClass, method: Sel, with: Imp, was: &AtomicUsize) {
    let Some(old) = class.instance_method(method) else {
        return;
    };
    was.store(old.implementation() as usize, Ordering::Relaxed);
    // SAFETY: a method of the class with its own types; the new one takes the same.
    unsafe {
        let types: *const c_char = objc2::ffi::method_getTypeEncoding(std::ptr::from_ref(old));
        objc2::ffi::class_replaceMethod(std::ptr::from_ref(class).cast_mut(), method, with, types);
    }
}

/// What `was` did, asked of `this`.
unsafe fn asks<T>(was: &AtomicUsize, this: *mut AnyObject, sel: Sel) -> T {
    // SAFETY: the method that `replace` found, of this signature.
    unsafe {
        let f: Asks<T> = std::mem::transmute(was.load(Ordering::Relaxed));
        f(this, sel)
    }
}

unsafe extern "C-unwind" fn is_active(this: *mut AnyObject, sel: Sel) -> Bool {
    if bae_in_front() {
        return Bool::YES;
    }
    // SAFETY: NSApp's method.
    unsafe { asks(&IS_ACTIVE, this, sel) }
}

/// The window NSApp has itself, or BAE's.
unsafe fn window(was: &AtomicUsize, this: *mut AnyObject, sel: Sel) -> *mut AnyObject {
    // SAFETY: NSApp's method.
    let own: *mut AnyObject = unsafe { asks(was, this, sel) };
    if own.is_null() && bae_in_front() {
        return BAES.load(Ordering::Relaxed);
    }
    own
}

unsafe extern "C-unwind" fn key_window(this: *mut AnyObject, sel: Sel) -> *mut AnyObject {
    // SAFETY: as NSApp's.
    unsafe { window(&KEY_WINDOW, this, sel) }
}

unsafe extern "C-unwind" fn main_window(this: *mut AnyObject, sel: Sel) -> *mut AnyObject {
    // SAFETY: as NSApp's.
    unsafe { window(&MAIN_WINDOW, this, sel) }
}

/// A window of the plug-in's is to have the keyboard: the process it is in is the one in
/// front then. BAE's own has it back.
fn wants_keys(window: *mut AnyObject) {
    if window == BAES.load(Ordering::Relaxed) {
        give_back();
    } else if !in_front() {
        TOOK.store(true, Ordering::Relaxed);
        dialog::activate();
    }
}

unsafe extern "C-unwind" fn make_key(this: *mut AnyObject, sel: Sel) {
    if this != BAES.load(Ordering::Relaxed) {
        // SAFETY: NSWindow's method.
        unsafe { asks::<()>(&MAKE_KEY, this, sel) };
    }
    wants_keys(this);
}

unsafe extern "C-unwind" fn make_key_and_order(
    this: *mut AnyObject,
    sel: Sel,
    sender: *mut AnyObject,
) {
    if this != BAES.load(Ordering::Relaxed) {
        // SAFETY: NSWindow's method.
        unsafe {
            let f: Orders = std::mem::transmute(MAKE_KEY_AND_ORDER.load(Ordering::Relaxed));
            f(this, sel, sender);
        }
    }
    wants_keys(this);
}

#[repr(C)]
struct Rect([f64; 4]);

// SAFETY: laid out as NSRect: an origin and a size, four doubles.
unsafe impl Encode for Rect {
    const ENCODING: Encoding = Encoding::Struct(
        "CGRect",
        &[
            Encoding::Struct("CGPoint", &[Encoding::Double, Encoding::Double]),
            Encoding::Struct("CGSize", &[Encoding::Double, Encoding::Double]),
        ],
    );
}

pub(super) fn begin(_: usize) {
    let _ = dialog::application();
    // SAFETY: on the main thread, before the plug-in is there. The window is never seen and
    // never goes; the methods are replaced by ones of their signatures.
    unsafe {
        let screen: *mut AnyObject = msg_send![class!(NSScreen), mainScreen];
        let frame: Rect = match screen.is_null() {
            true => Rect([0.0, 0.0, 1280.0, 800.0]),
            false => msg_send![screen, visibleFrame],
        };
        let new: *mut AnyObject = msg_send![class!(NSWindow), alloc];
        // (With a title, buffered, not made before it is seen.)
        let baes: *mut AnyObject = msg_send![
            new,
            initWithContentRect: frame,
            styleMask: 1usize,
            backing: 2usize,
            defer: true,
        ];
        let _: () = msg_send![baes, setReleasedWhenClosed: false];
        let _: () = msg_send![baes, setAlphaValue: 0.0f64];
        let _: () = msg_send![baes, setIgnoresMouseEvents: true];
        BAES.store(baes, Ordering::Relaxed);

        let (app, window) = (class!(NSApplication), class!(NSWindow));
        let method = |f: *const ()| std::mem::transmute::<*const (), Imp>(f);
        let f = method(is_active as *const ());
        replace(app, sel!(isActive), f, &IS_ACTIVE);
        let f = method(key_window as *const ());
        replace(app, sel!(keyWindow), f, &KEY_WINDOW);
        let f = method(main_window as *const ());
        replace(app, sel!(mainWindow), f, &MAIN_WINDOW);
        let f = method(make_key as *const ());
        replace(window, sel!(makeKeyWindow), f, &MAKE_KEY);
        let f = method(make_key_and_order as *const ());
        replace(window, sel!(makeKeyAndOrderFront:), f, &MAKE_KEY_AND_ORDER);
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    pub(super) fn CGEventSourceKeyState(source: i32, key: u16) -> bool;
}

/// `CGEventSourceKeyState` as the plug-in has it ([`super::program`]): while BAE is in front,
/// what BAE acts on itself is not pressed ([`super::keys`]).
pub(super) unsafe extern "C" fn key_state(source: i32, key: u16) -> bool {
    // SAFETY: asks for a key.
    let pressed = |key: i32| unsafe { CGEventSourceKeyState(source, key as u16) };
    let key = i32::from(key);
    pressed(key) && !(super::keys::are_kept(key, pressed) && bae_in_front() && !in_front())
}

/// Whether this process is the one in front.
pub(super) fn in_front() -> bool {
    // SAFETY: NSApp's method, on the main thread.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        asks::<Bool>(&IS_ACTIVE, app, sel!(isActive)).as_bool()
    }
}

/// Whether a window of the plug-in's is there that can have the keyboard.
fn has_window() -> bool {
    let baes = BAES.load(Ordering::Relaxed);
    // SAFETY: NSApp's windows, on the main thread.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let windows: *mut AnyObject = msg_send![app, windows];
        let n: usize = msg_send![windows, count];
        (0..n).any(|i| {
            let window: *mut AnyObject = msg_send![windows, objectAtIndex: i];
            let (seen, keys): (bool, bool) = (
                msg_send![window, isVisible],
                msg_send![window, canBecomeKeyWindow],
            );
            window != baes && seen && keys
        })
    }
}

/// BAE is in front again once the plug-in's window is gone.
pub(super) fn hand_over() {
    if TOOK.load(Ordering::Relaxed) && in_front() && !has_window() {
        give_back();
    }
}

fn give_back() {
    TOOK.store(false, Ordering::Relaxed);
    // SAFETY: BAE is this process's parent. From macOS 14 on the program in front says who
    // comes after it.
    unsafe {
        let running = class!(NSRunningApplication);
        let bae: *mut AnyObject =
            msg_send![running, runningApplicationWithProcessIdentifier: getppid()];
        if bae.is_null() {
            return;
        }
        let from = sel!(activateFromApplication:options:);
        let gives: bool = msg_send![bae, respondsToSelector: from];
        let _: bool = if gives {
            let own: *mut AnyObject = msg_send![running, currentApplication];
            msg_send![bae, activateFromApplication: own, options: 0usize]
        } else {
            msg_send![bae, activateWithOptions: 0usize]
        };
    }
}

/// A window for a panel of the plug-in's. It is closed and shown again, and never goes.
#[derive(Clone, Copy)]
pub(crate) struct Window(usize);

impl Window {
    pub(crate) fn new(title: &str) -> Option<Window> {
        /// With a title, closed and resized by the user, and the small title of a panel.
        const STYLE: usize = 1 | 2 | 8 | 16;
        let [width, height] = PANEL.map(f64::from);
        // SAFETY: on the main thread; a window that never goes.
        let window = unsafe {
            let new: *mut AnyObject = msg_send![class!(NSPanel), alloc];
            let window: *mut AnyObject = msg_send![
                new,
                initWithContentRect: Rect([0.0, 0.0, width, height]),
                styleMask: STYLE,
                backing: 2usize,
                defer: false,
            ];
            if window.is_null() {
                return None;
            }
            let _: () = msg_send![window, setReleasedWhenClosed: false];
            // (The process is hardly ever the one in front.)
            let _: () = msg_send![window, setHidesOnDeactivate: false];
            let _: () = msg_send![window, center];
            Window(window as usize)
        };
        window.set_title(title);
        window.float(true);
        Some(window)
    }

    fn object(self) -> *mut AnyObject {
        self.0 as *mut AnyObject
    }

    pub(crate) fn handle(self) -> *mut c_void {
        self.0 as *mut c_void
    }

    /// The view the plug-in fills.
    pub(crate) fn view(self) -> *mut c_void {
        // SAFETY: a window that never goes, on the main thread.
        let view: *mut AnyObject = unsafe { msg_send![self.object(), contentView] };
        view.cast()
    }

    pub(crate) fn set_title(self, title: &str) {
        let title = std::ffi::CString::new(title.replace('\0', "")).unwrap_or_default();
        // SAFETY: as above; the text ends in NUL.
        unsafe {
            let text: *mut AnyObject =
                msg_send![class!(NSString), stringWithUTF8String: title.as_ptr()];
            let _: () = msg_send![self.object(), setTitle: text];
        }
    }

    pub(crate) fn show(self, on: bool) {
        let none: *mut AnyObject = std::ptr::null_mut();
        // SAFETY: as above.
        unsafe {
            let _: () = match on {
                true => msg_send![self.object(), orderFrontRegardless],
                false => msg_send![self.object(), orderOut: none],
            };
        }
    }

    pub(crate) fn is_shown(self) -> bool {
        // SAFETY: as above.
        unsafe { msg_send![self.object(), isVisible] }
    }

    pub(crate) fn has_keys(self) -> bool {
        // SAFETY: as above.
        unsafe { msg_send![self.object(), isKeyWindow] }
    }

    /// Above BAE's windows, or among those of other programs.
    pub(crate) fn float(self, on: bool) {
        const NORMAL: isize = 0;
        const FLOATING: isize = 3;
        let level = if on { FLOATING } else { NORMAL };
        // SAFETY: as above.
        let _: () = unsafe { msg_send![self.object(), setLevel: level] };
    }
}

extern "C" fn fires(timer: *mut c_void, _: *mut c_void) {
    if tick() == Next::Rest {
        // SAFETY: the timer that fires.
        unsafe { CFRunLoopTimerSetNextFireDate(timer, CFAbsoluteTimeGetCurrent() + NEVER) };
        // (What BAE said since `tick` looked would wait else.)
        if super::NEW.load(std::sync::atomic::Ordering::Relaxed) {
            wake();
        }
    }
}

/// The timer fires soon, on the main thread. From any thread.
pub(super) fn wake() {
    let timer = TIMER.load(Ordering::Acquire);
    if !timer.is_null() {
        // SAFETY: a timer that never goes; run loops and their timers take this from any
        // thread.
        unsafe {
            CFRunLoopTimerSetNextFireDate(timer, CFAbsoluteTimeGetCurrent());
            CFRunLoopWakeUp(CFRunLoopGetMain());
        }
    }
}

pub(super) fn run() {
    let every = EVERY.as_secs_f64();
    // SAFETY: on the main thread. The timer runs in the plug-in's own loops too (a menu, a
    // window it waits for), where `tick` lets it be.
    unsafe {
        let null: *mut c_void = std::ptr::null_mut();
        let at = CFAbsoluteTimeGetCurrent();
        let timer = CFRunLoopTimerCreate(null, at, every, 0, 0, fires, null);
        CFRunLoopTimerSetTolerance(timer, every / 6.0);
        CFRunLoopAddTimer(CFRunLoopGetMain(), timer, kCFRunLoopCommonModes);
        TIMER.store(timer, Ordering::Release);
        let app = dialog::application();
        loop {
            let _: () = msg_send![app, run];
            // (Somebody stopped it: AE goes on.)
        }
    }
}
