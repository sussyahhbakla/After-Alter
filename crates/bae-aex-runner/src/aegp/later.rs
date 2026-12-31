//! Frames a plug-in does not wait for: AEGP_RenderAndCheckoutLayerFrame_Async, and the frames a
//! control of its own asks for through its context's manager (AEGP_CheckoutOrRender_…). BAE
//! draws the first when the command or the hook that asked is over, and calls the plug-in then,
//! on the thread AE calls it on; the others at once, as there is no later to draw them in.

// SDK constants are u32 on macOS and i32 on Windows: casts are uniform.
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use after_effects_sys as ae;

use super::{STUB_SLOTS, Stub, bad, by_name, fresh, ok};

type E = ae::A_Err;

struct Request {
    id: u64,
    /// A copy of the options it was asked with: ours.
    options: usize,
    ready: ae::AEGP_AsyncFrameReadyCallback,
    refcon: usize,
    cancelled: bool,
}

static WAITING: Mutex<Vec<Request>> = Mutex::new(Vec::new());

fn waiting() -> std::sync::MutexGuard<'static, Vec<Request>> {
    WAITING.lock().unwrap_or_else(|e| e.into_inner())
}

/// AEGP_RenderAndCheckoutLayerFrame_Async: a number for it, from 1 on; never 0.
pub(super) unsafe extern "C" fn render_layer(
    options: ae::AEGP_LayerRenderOptionsH,
    ready: ae::AEGP_AsyncFrameReadyCallback,
    refcon: ae::AEGP_AsyncFrameRequestRefcon,
    id: *mut ae::AEGP_AsyncRequestId,
) -> E {
    static NUMBER: AtomicU64 = AtomicU64::new(1);
    // SAFETY: the plug-in's out value.
    let Some(out) = (unsafe { id.as_mut() }) else {
        return bad();
    };
    // SAFETY: the plug-in's handle, which it may dispose of right after.
    let Some(options) = (unsafe { super::render::copied(options) }) else {
        return bad();
    };
    if ready.is_none() {
        return bad();
    }
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    waiting().push(Request {
        id: number,
        options: options as usize,
        ready,
        refcon: refcon as usize,
        cancelled: false,
    });
    *out = number as ae::AEGP_AsyncRequestId;
    ok()
}

/// AEGP_CancelAsyncRequest: the plug-in hears that it is cancelled, and gets no frame.
pub(super) unsafe extern "C" fn cancel(id: ae::AEGP_AsyncRequestId) -> E {
    if let Some(request) = waiting().iter_mut().find(|r| r.id == id as u64) {
        request.cancelled = true;
    }
    ok()
}

/// Draws what waits, and tells the plug-in. Called while it is still known who asks.
pub(crate) fn deliver() {
    // (What is asked for meanwhile waits for the next time.)
    for request in std::mem::take(&mut *waiting()) {
        let options = request.options as ae::AEGP_LayerRenderOptionsH;
        let mut receipt = std::ptr::null_mut();
        let mut err = ok();
        if !request.cancelled {
            // SAFETY: options of ours, and an out value.
            err = unsafe {
                super::render::render_layer(options, None, std::ptr::null_mut(), &mut receipt)
            };
        }
        // SAFETY: the copy `render_layer` made, disposed of once.
        unsafe { super::render::dispose_options(options) };
        if let Some(ready) = request.ready {
            let id = request.id as ae::AEGP_AsyncRequestId;
            let cancelled = ae::A_Boolean::from(request.cancelled);
            // SAFETY: the plug-in's function and what it wants to have back. (The receipt is
            // the plug-in's now.)
            unsafe { ready(id, cancelled, err, receipt, request.refcon as _) };
        }
    }
}

/// PF_GetContextAsyncManager: something that stands for the context.
pub(crate) unsafe extern "C" fn manager(
    _: *mut ae::PF_InData,
    extra: *mut ae::PF_EventExtra,
    out: *mut ae::PF_AsyncManagerP,
) -> ae::PF_Err {
    // SAFETY: the event the plug-in was given, and its out value.
    match unsafe { (extra.as_ref(), fresh(out)) } {
        (Some(extra), Some(out)) if !extra.contextH.is_null() => {
            *out = extra.contextH.cast();
            ok()
        }
        _ => bad(),
    }
}

unsafe extern "C" fn item_frame(
    manager: ae::PF_AsyncManagerP,
    _: ae::A_u_long,
    options: ae::AEGP_RenderOptionsH,
    receipt: *mut ae::AEGP_FrameReceiptH,
) -> E {
    if manager.is_null() {
        return bad();
    }
    // SAFETY: the plug-in's handle and out value.
    unsafe { super::pictures::render(options, None, std::ptr::null_mut(), receipt) }
}

unsafe extern "C" fn layer_frame(
    manager: ae::PF_AsyncManagerP,
    _: ae::A_u_long,
    options: ae::AEGP_LayerRenderOptionsH,
    receipt: *mut ae::AEGP_FrameReceiptH,
) -> E {
    if manager.is_null() {
        return bad();
    }
    // SAFETY: the plug-in's handle and out value.
    unsafe { super::render::render_layer(options, None, std::ptr::null_mut(), receipt) }
}

static TABLES: Mutex<Vec<(i32, &'static [Stub; STUB_SLOTS])>> = Mutex::new(Vec::new());

/// The Render Async Manager suite at `version`.
pub(super) fn suite(version: i32) -> Option<*const c_void> {
    type Item = unsafe extern "C" fn(
        ae::PF_AsyncManagerP,
        ae::A_u_long,
        ae::AEGP_RenderOptionsH,
        *mut ae::AEGP_FrameReceiptH,
    ) -> E;
    type Layer = unsafe extern "C" fn(
        ae::PF_AsyncManagerP,
        ae::A_u_long,
        ae::AEGP_LayerRenderOptionsH,
        *mut ae::AEGP_FrameReceiptH,
    ) -> E;
    let given = [
        (
            "AEGP_CheckoutOrRender_ItemFrame_AsyncManager",
            slot!(item_frame, Item),
        ),
        (
            "AEGP_CheckoutOrRender_LayerFrame_AsyncManager",
            slot!(layer_frame, Layer),
        ),
    ];
    by_name(ae::kAEGPRenderAsyncManagerSuite, version, &given, &TABLES)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A request is answered later, once: with what became of it, or that it was cancelled.
    #[test]
    fn frames_nobody_waits_for_come_later() {
        static SAID: Mutex<Vec<(u64, bool, bool, usize)>> = Mutex::new(Vec::new());
        unsafe extern "C" fn ready(
            id: ae::AEGP_AsyncRequestId,
            cancelled: ae::A_Boolean,
            err: E,
            receipt: ae::AEGP_FrameReceiptH,
            refcon: ae::AEGP_AsyncFrameRequestRefcon,
        ) -> E {
            assert!(receipt.is_null());
            let said = (id as u64, cancelled != 0, err != ok(), refcon as usize);
            SAID.lock().unwrap().push(said);
            ok()
        }
        let ask = |refcon: usize| {
            let options = super::super::render::some_options();
            let mut id = 0;
            // SAFETY: options of ours, a function and an out value of this test.
            let e = unsafe { render_layer(options, Some(ready), refcon as _, &mut id) };
            assert_eq!(e, ok());
            // SAFETY: made above.
            unsafe { super::super::render::dispose_options(options) };
            id
        };
        let (one, two) = (ask(5), ask(6));
        assert!(one != 0 && one != two && SAID.lock().unwrap().is_empty());
        // SAFETY: a number.
        assert_eq!(unsafe { cancel(two) }, ok());
        deliver();
        deliver();
        // (There is no project here to draw the first one of.)
        let said = [(one as u64, false, true, 5), (two as u64, true, false, 6)];
        assert_eq!(*SAID.lock().unwrap(), said);
    }
}
