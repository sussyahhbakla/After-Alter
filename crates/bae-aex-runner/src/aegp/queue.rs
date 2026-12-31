//! The render queue (AEGP Render Queue, Render Queue Item and Output Module suites): its items
//! and their output modules, read and changed through BAE's scripting, in idle time and while
//! the user works with the plug-in. A frame carries a read-only snapshot of the queue state.

// SDK constants are u32 on macOS and i32 on Windows: casts are uniform.
#![allow(clippy::unnecessary_cast)]
// Handles are where the boxes are: those stay.
#![allow(clippy::vec_box)]

use std::ffi::{CStr, c_char, c_void};
use std::sync::{Mutex, PoisonError};

use after_effects_sys as ae;
use serde::de::DeserializeOwned;

use super::comp::id_of;
use super::script::{item_handle, utf16_handle};
use super::{STUB_SLOTS, Stub, bad, by_name, draws, fresh, idle, locked, ok};

type E = ae::A_Err;
type Item = ae::AEGP_RQItemRefH;
type Module = ae::AEGP_OutputModuleRefH;

/// What a handle of an item is: its number in BAE. (As long as the program runs: plug-ins
/// keep them.)
static ITEMS: Mutex<Vec<Box<i64>>> = Mutex::new(Vec::new());
/// What a handle of an output module is: its item's number, and its place there.
static MODULES: Mutex<Vec<Box<(i64, usize)>>> = Mutex::new(Vec::new());

/// The handle of `what`, the same one for the same.
fn handle<T: PartialEq>(all: &Mutex<Vec<Box<T>>>, what: T) -> *mut c_void {
    let mut all = all.lock().unwrap_or_else(PoisonError::into_inner);
    let at = all.iter().position(|h| **h == what).unwrap_or_else(|| {
        all.push(Box::new(what));
        all.len() - 1
    });
    (&raw mut *all[at]).cast()
}

/// What handle `h` is of.
fn known<T: Copy>(all: &Mutex<Vec<Box<T>>>, h: *mut c_void) -> Result<T, E> {
    let all = all.lock().unwrap_or_else(PoisonError::into_inner);
    let found = all.iter().find(|b| std::ptr::eq(&***b, h.cast::<T>()));
    found.map(|b| **b).ok_or_else(bad)
}

/// Runs the ExtendScript `body` with `all` the queue and `j` for JSON, and reads what it gives.
fn run<T: DeserializeOwned>(body: &str) -> Result<T, E> {
    if draws() {
        return Err(locked());
    }
    let text = idle::run(&format!(
        "(function () {{ {} var all = app.project.renderQueue; {body} }})()",
        idle::TO_JSON
    ))?;
    serde_json::from_str(&text).map_err(|_| crate::gaps::refused(ae::A_Err_GENERIC as E))
}

/// [`run`] with `q` the item `item`.
fn on<T: DeserializeOwned>(item: Item, body: &str) -> Result<T, E> {
    let id = known(&ITEMS, item.cast())?;
    run(&format!(
        "var q = null, i; for (i = 1; i <= all.numItems; i++) if (all.item(i)._id === {id}) q = all.item(i); \
         if (!q) throw new Error('the item is gone'); {body}"
    ))
}

/// [`on`] with `m` its output module `module`.
fn of<T: DeserializeOwned>(item: Item, module: Module, body: &str) -> Result<T, E> {
    let (_, place) = known(&MODULES, module.cast())?;
    on(
        item,
        &format!("var m = q.outputModule({}); {body}", place + 1),
    )
}

/// Writes what was read to the plug-in's `out`.
///
/// # Safety
/// `out` is null or the plug-in's out value.
unsafe fn put<T, O>(read: Result<T, E>, out: *mut O, as_it: impl FnOnce(T) -> O) -> E {
    // SAFETY: as the caller accepts.
    match (read, unsafe { fresh(out) }) {
        (Ok(v), Some(out)) => {
            *out = as_it(v);
            ok()
        }
        (Ok(_), None) => bad(),
        (Err(e), _) => e,
    }
}

fn done(changed: Result<bool, E>) -> E {
    changed.map_or_else(|e| e, |_| ok())
}

fn seconds(t: f64) -> ae::A_Time {
    ae::A_Time {
        value: t.round() as ae::A_long,
        scale: 1,
    }
}

// ---------------------------------------------------------------- the queue

/// AEGP_AddCompToRenderQueue: `path` is where it goes.
unsafe extern "C" fn add_comp(comp: ae::AEGP_CompH, path: *const c_char) -> E {
    let Some(comp) = id_of(comp) else {
        return bad();
    };
    // SAFETY: the plug-in's text, or null.
    let path = (!path.is_null()).then(|| unsafe { CStr::from_ptr(path) });
    let path = path.map(|p| crate::host::from_platform_text(p.to_bytes()));
    let file = path.filter(|p| !p.is_empty()).map_or(String::new(), |p| {
        format!("q.outputModule(1).file = new File({});", idle::file(&p))
    });
    done(run(&format!(
        "var q = all.items.add({}); {file} return 'true';",
        idle::comp_expr(comp)
    )))
}

unsafe extern "C" fn set_state(state: ae::AEGP_RenderQueueState) -> E {
    let what = match state as u32 {
        s if s == ae::AEGP_RenderQueueState_STOPPED as u32 => {
            "if (all.rendering) all.stopRendering();"
        }
        s if s == ae::AEGP_RenderQueueState_PAUSED as u32 => "all.pauseRendering(true);",
        s if s == ae::AEGP_RenderQueueState_RENDERING as u32 => "all.render();",
        _ => return bad(),
    };
    done(run(&format!("{what} return 'true';")))
}

unsafe extern "C" fn state(out: *mut ae::AEGP_RenderQueueState) -> E {
    let rendering = if draws() {
        // While a plug-in sets itself up there is no frame yet: AE (26.2.1) answers that the
        // queue stands still.
        // SAFETY: this command owns the running frame. No script or queue
        // mutation is allowed while the host waits for that frame.
        Ok(unsafe { super::frame_now() }.is_some_and(|frame| frame.queue_rendering))
    } else {
        run::<bool>("return j(!!all.rendering);")
    };
    // SAFETY: the plug-in's out value.
    unsafe {
        put(rendering, out, |on| match on {
            true => ae::AEGP_RenderQueueState_RENDERING as _,
            false => ae::AEGP_RenderQueueState_STOPPED as _,
        })
    }
}

#[test]
fn frame_reads_queue_state_but_cannot_change_it() {
    let stopped = ae::AEGP_RenderQueueState_STOPPED as ae::AEGP_RenderQueueState;
    let active = ae::AEGP_RenderQueueState_RENDERING as ae::AEGP_RenderQueueState;
    for (queue, expected, other) in [(false, stopped, active), (true, active, stopped)] {
        for drawing in [false, true] {
            super::streams::tests::with_frame(|frame| {
                frame.rendering = drawing;
                frame.queue_rendering = queue;
                let mut value = other;
                // SAFETY: the frame is live. Each out pointer is either valid or explicitly null.
                unsafe {
                    assert_eq!(state(&mut value), ok());
                    assert_eq!(value, expected);
                    assert_eq!(set_state(other), ae::A_Err_CONST_PROJECT_MODIFICATION as E);
                    assert_eq!(state(std::ptr::null_mut()), ae::A_Err_PARAMETER as E);
                    value = other;
                    assert_eq!(state(&mut value), ok());
                    assert_eq!(value, expected);
                }
            });
        }
    }
}

/// A plug-in that is refused this while it sets itself up may give up its number at BAE, and with
/// it all it does when a control changes.
#[test]
fn the_queue_stands_still_while_a_plug_in_sets_itself_up() {
    super::streams::tests::with_frame(|_| {
        // SAFETY: the test's own command, which nothing else refers to.
        let call = unsafe { crate::host::running() }.unwrap();
        let frame = call.frame.take();
        let mut value = ae::AEGP_RenderQueueState_RENDERING as ae::AEGP_RenderQueueState;
        // SAFETY: a valid place for the answer.
        let answer = unsafe { state(&mut value) };
        call.frame = frame;
        assert_eq!(answer, ok());
        assert_eq!(
            value,
            ae::AEGP_RenderQueueState_STOPPED as ae::AEGP_RenderQueueState
        );
    });
}

// ---------------------------------------------------------------- its items

unsafe extern "C" fn count(out: *mut ae::A_long) -> E {
    // SAFETY: the plug-in's out value.
    unsafe { put(run("return String(all.numItems);"), out, |n| n) }
}

/// The item at `place` (from 0), or none.
fn at(place: i64) -> Result<Option<i64>, E> {
    run(&format!(
        "var i = {}; return i > 0 && i <= all.numItems ? String(all.item(i)._id) : 'null';",
        place + 1
    ))
}

/// AEGP_GetRQItemByIndex: counted from 1; 0 is none, and no error (AE 26.2.1).
unsafe extern "C" fn by_index(place: ae::A_long, out: *mut Item) -> E {
    let item = match place {
        0 => Ok(None),
        _ => at(i64::from(place) - 1).and_then(|i| i.map(Some).ok_or_else(bad)),
    };
    // SAFETY: the plug-in's out value.
    unsafe {
        put(item, out, |id| {
            id.map_or(std::ptr::null_mut(), |id| handle(&ITEMS, id).cast())
        })
    }
}

/// AEGP_GetNextRQItem: the first after none; none after the last.
unsafe extern "C" fn next(item: Item, out: *mut Item) -> E {
    let found: Result<Option<i64>, E> = match item.is_null() {
        true => at(0),
        false => on(
            item,
            "var next = null; for (i = 1; i < all.numItems; i++) if (all.item(i)._id === q._id) \
             next = all.item(i + 1)._id; return String(next);",
        ),
    };
    // (After the last one an error: AE 26.2.1.)
    let found = match found {
        Ok(None) if !item.is_null() => Err(bad()),
        found => found,
    };
    // SAFETY: the plug-in's out value.
    unsafe {
        put(found, out, |id| {
            id.map_or(std::ptr::null_mut(), |id| handle(&ITEMS, id).cast())
        })
    }
}

unsafe extern "C" fn count_modules(item: Item, out: *mut ae::A_long) -> E {
    // SAFETY: the plug-in's out value.
    unsafe { put(on(item, "return String(q.numOutputModules);"), out, |n| n) }
}

/// (BAE's scripting has them as AE's has, which counts from 3013.)
unsafe extern "C" fn render_state(item: Item, out: *mut ae::AEGP_RenderItemStatusType) -> E {
    let state = on::<ae::A_long>(item, "return String(q.status - RQItemStatus.NEEDS_OUTPUT);");
    // SAFETY: the plug-in's out value.
    unsafe { put(state, out, |s| s as _) }
}

/// AEGP_SetRenderState: queued or not; what else there is comes of itself.
unsafe extern "C" fn set_render_state(item: Item, state: ae::AEGP_RenderItemStatusType) -> E {
    let queued = match state as i32 {
        s if s == ae::AEGP_RenderItemStatus_QUEUED as i32 => true,
        s if s == ae::AEGP_RenderItemStatus_UNQUEUED as i32
            || s == ae::AEGP_RenderItemStatus_NONE as i32 =>
        {
            false
        }
        _ => return bad(),
    };
    done(on(item, &format!("q.render = {queued}; return 'true';")))
}

unsafe extern "C" fn started(item: Item, out: *mut ae::A_Time) -> E {
    let when = on::<f64>(
        item,
        "return String(q.startTime ? q.startTime.getTime() / 1000 : 0);",
    );
    // SAFETY: the plug-in's out value.
    unsafe { put(when, out, seconds) }
}

unsafe extern "C" fn elapsed(item: Item, out: *mut ae::A_Time) -> E {
    let long = on::<f64>(item, "return String(q.elapsedSeconds || 0);");
    // SAFETY: the plug-in's out value.
    unsafe { put(long, out, seconds) }
}

unsafe extern "C" fn log_type(item: Item, out: *mut ae::AEGP_LogType) -> E {
    let kind = on::<ae::A_long>(item, "return String(q.logType - LogType.ERRORS_ONLY);");
    // SAFETY: the plug-in's out value.
    unsafe { put(kind, out, |k| k as _) }
}

unsafe extern "C" fn set_log_type(item: Item, kind: ae::AEGP_LogType) -> E {
    done(on(
        item,
        &format!("q.logType = LogType.ERRORS_ONLY + {kind}; return 'true';"),
    ))
}

/// AEGP_RemoveOutputModule: the ones after it are at other places then.
unsafe extern "C" fn remove_module(item: Item, module: Module) -> E {
    let (id, place) = match known(&MODULES, module.cast()) {
        Ok(known) => known,
        Err(e) => return e,
    };
    let e = done(of(item, module, "m.remove(); return 'true';"));
    if e == ok() {
        let mut all = MODULES.lock().unwrap_or_else(PoisonError::into_inner);
        for (of, at) in all.iter_mut().map(|m| &mut **m) {
            if *of == id && *at == place {
                *at = usize::MAX - 1;
            } else if *of == id && *at > place && *at < usize::MAX - 1 {
                *at -= 1;
            }
        }
    }
    e
}

/// AEGP_GetComment: a handle to UTF-16 (`WIDE`), or into the plug-in's buffer.
unsafe extern "C" fn comment<const WIDE: bool>(item: Item, out: *mut c_void) -> E {
    if WIDE {
        // SAFETY: room for a handle, or null.
        let _ = unsafe { fresh(out.cast::<ae::AEGP_MemHandle>()) };
    }
    let text: String = match on(item, "return j(String(q.comment));") {
        Ok(text) => text,
        Err(e) => return e,
    };
    if out.is_null() {
        return bad();
    }
    // SAFETY: room for a handle, or a buffer of the SDK's size.
    unsafe {
        if WIDE {
            *out.cast::<ae::AEGP_MemHandle>() = utf16_handle(&text);
        } else {
            let room = ae::AEGP_MAX_RQITEM_COMMENT_SIZE as usize;
            let bytes = crate::host::platform_text_in(&text, room);
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), out.cast(), bytes.len());
        }
    }
    ok()
}

unsafe extern "C" fn set_comment<const WIDE: bool>(item: Item, text: *const c_void) -> E {
    // SAFETY: the plug-in's text.
    let Some(text) = (unsafe { idle::name(text, WIDE) }) else {
        return bad();
    };
    done(on(
        item,
        &format!("q.comment = {}; return 'true';", idle::quoted(&text)),
    ))
}

unsafe extern "C" fn comp_of(item: Item, out: *mut ae::AEGP_CompH) -> E {
    let comp = on::<u32>(item, "return String(q.comp.id);");
    // SAFETY: the plug-in's out value.
    unsafe { put(comp, out, |id| item_handle(id).cast()) }
}

unsafe extern "C" fn remove(item: Item) -> E {
    done(on(item, "q.remove(); return 'true';"))
}

// ---------------------------------------------------------------- their output modules

unsafe extern "C" fn module(item: Item, place: ae::A_long, out: *mut Module) -> E {
    let there = known(&ITEMS, item.cast()).and_then(|id| {
        let many: i64 = on(item, "return String(q.numOutputModules);")?;
        let place = i64::from(place);
        let known = (0..many).contains(&place);
        known.then_some((id, place as usize)).ok_or_else(bad)
    });
    // SAFETY: the plug-in's out value.
    unsafe { put(there, out, |m| handle(&MODULES, m).cast()) }
}

/// The function that reads a number `$body` gives of an output module, and the one that sets
/// it to `v`.
macro_rules! number {
    ($get:ident, $body:literal, $set:ident, $change:literal) => {
        unsafe extern "C" fn $get(item: Item, module: Module, out: *mut ae::A_long) -> E {
            // SAFETY: the plug-in's out value.
            unsafe { put(of(item, module, $body), out, |n: ae::A_long| n) }
        }
        unsafe extern "C" fn $set(item: Item, module: Module, v: ae::A_long) -> E {
            done(of(
                item,
                module,
                &format!("var v = {v}; {} return 'true';", $change),
            ))
        }
    };
}

number!(
    embeds,
    "return m.getSettings(GetSettingsFormat.NUMBER)['Include Project Link'] ? '1' : '0';",
    set_embeds,
    "m.setSetting('Include Project Link', v > 0);"
);
number!(
    afterwards,
    "return String(m.postRenderAction - PostRenderAction.IMPORT);",
    set_afterwards,
    "m.postRenderAction = PostRenderAction.IMPORT + v;"
);
number!(
    outputs,
    "var s = m.getSettings(GetSettingsFormat.NUMBER); \
     return String((s['Video Output'] ? 1 : 0) + (s['Output Audio'] > 1 ? 2 : 0));",
    set_outputs,
    "m.setSetting('Video Output', (v & 1) !== 0); m.setSetting('Output Audio', v & 2 ? 2 : 1);"
);
number!(
    channels,
    "return String(m.getSettings(GetSettingsFormat.NUMBER).Channels);",
    set_channels,
    "m._set({Channels: v});"
);

unsafe extern "C" fn stretch(
    item: Item,
    module: Module,
    on: *mut ae::A_Boolean,
    quality: *mut ae::AEGP_StretchQuality,
    locked: *mut ae::A_Boolean,
) -> E {
    let body = "var s = m.getSettings(GetSettingsFormat.NUMBER); \
                return j([!!s.Resize, s['Resize Quality'], !!s['Lock Aspect Ratio']]);";
    let (is, how, both): (bool, i32, bool) = match of(item, module, body) {
        Ok(said) => said,
        Err(e) => return e,
    };
    // SAFETY: the plug-in's out values, or null.
    unsafe {
        if let Some(on) = fresh(on) {
            *on = is.into();
        }
        if let Some(quality) = fresh(quality) {
            *quality = how as _;
        }
        if let Some(locked) = fresh(locked) {
            *locked = both.into();
        }
    }
    ok()
}

unsafe extern "C" fn set_stretch(
    item: Item,
    module: Module,
    on: ae::A_Boolean,
    quality: ae::AEGP_StretchQuality,
) -> E {
    let body = format!(
        "m.setSettings({{'Resize': {}, 'Resize Quality': {}}}); return 'true';",
        on != 0,
        i32::from(quality as i32 == ae::AEGP_StretchQual_HIGH as i32)
    );
    done(of(item, module, &body))
}

unsafe extern "C" fn crop(
    item: Item,
    module: Module,
    on: *mut ae::A_Boolean,
    rect: *mut ae::A_Rect,
) -> E {
    let body = "var s = m.getSettings(GetSettingsFormat.NUMBER); return j([!!s.Crop, \
                s['Crop Left'], s['Crop Top'], s['Crop Right'], s['Crop Bottom']]);";
    let (is, left, top, right, bottom) = match of(item, module, body) {
        Ok(said) => said,
        Err(e) => return e,
    };
    let _: bool = is;
    // SAFETY: the plug-in's out values, or null.
    unsafe {
        if let Some(on) = fresh(on) {
            *on = is.into();
        }
        if let Some(rect) = fresh(rect) {
            *rect = ae::A_Rect {
                left,
                top,
                right,
                bottom,
            };
        }
    }
    ok()
}

unsafe extern "C" fn set_crop(item: Item, module: Module, on: ae::A_Boolean, r: ae::A_Rect) -> E {
    let body = format!(
        "m.setSettings({{'Crop': {}, 'Crop Left': {}, 'Crop Top': {}, 'Crop Right': {}, 'Crop Bottom': {}}}); \
         return 'true';",
        on != 0,
        r.left,
        r.top,
        r.right,
        r.bottom
    );
    done(of(item, module, &body))
}

unsafe extern "C" fn sound(
    item: Item,
    module: Module,
    format: *mut ae::AEGP_SoundDataFormat,
    on: *mut ae::A_Boolean,
) -> E {
    let body = "var s = m.getSettings(GetSettingsFormat.NUMBER); return j([s['Audio Sample Rate'], \
                s['Audio Bit Depth'], s['Audio Channels'], s['Output Audio'] > 1]);";
    let (rate, bytes, channels, is): (f64, i32, i32, bool) = match of(item, module, body) {
        Ok(said) => said,
        Err(e) => return e,
    };
    // SAFETY: the plug-in's out values, or null.
    unsafe {
        if let Some(format) = fresh(format) {
            *format = ae::AEGP_SoundDataFormat {
                sample_rateF: rate,
                encoding: match bytes {
                    4 => ae::AEGP_SoundEncoding_FLOAT as _,
                    _ => ae::AEGP_SoundEncoding_SIGNED_PCM as _,
                },
                bytes_per_sampleL: bytes as _,
                num_channelsL: channels as _,
            };
        }
        if let Some(on) = fresh(on) {
            *on = is.into();
        }
    }
    ok()
}

unsafe extern "C" fn set_sound(
    item: Item,
    module: Module,
    format: ae::AEGP_SoundDataFormat,
    on: ae::A_Boolean,
) -> E {
    let body = format!(
        "m.setSettings({{'Audio Sample Rate': {}, 'Audio Bit Depth': {}, 'Audio Channels': {}, \
         'Output Audio': {}}}); return 'true';",
        format.sample_rateF,
        format.bytes_per_sampleL,
        format.num_channelsL,
        if on != 0 { 2 } else { 1 }
    );
    done(of(item, module, &body))
}

unsafe extern "C" fn path(item: Item, module: Module, out: *mut ae::AEGP_MemHandle) -> E {
    let text = of::<String>(item, module, "return j(m.file ? m.file.fsName : '');");
    // SAFETY: the plug-in's out value.
    unsafe { put(text, out, |t| utf16_handle(&crate::wine::here(t))) }
}

unsafe extern "C" fn set_path(item: Item, module: Module, to: *const ae::A_UTF16Char) -> E {
    // SAFETY: the plug-in's text.
    let Some(to) = (unsafe { idle::name(to.cast(), true) }) else {
        return bad();
    };
    let body = format!("m.file = new File({}); return 'true';", idle::file(&to));
    done(of(item, module, &body))
}

unsafe extern "C" fn add_module(item: Item, out: *mut Module) -> E {
    let made = known(&ITEMS, item.cast()).and_then(|id| {
        let many: usize = on(
            item,
            "q.outputModules.add(); return String(q.numOutputModules);",
        )?;
        Ok((id, many.saturating_sub(1)))
    });
    // SAFETY: the plug-in's out value.
    unsafe { put(made, out, |m| handle(&MODULES, m).cast()) }
}

/// AEGP_GetExtraOutputModuleInfo: the format's name, what else is to say of it, whether it is
/// a sequence, and whether frames of it can be written side by side.
unsafe extern "C" fn extra(
    item: Item,
    module: Module,
    format: *mut ae::AEGP_MemHandle,
    info: *mut ae::AEGP_MemHandle,
    sequence: *mut ae::A_Boolean,
    several: *mut ae::A_Boolean,
) -> E {
    // SAFETY: the plug-in's out values, or null.
    let _ = unsafe { (fresh(format), fresh(info)) };
    let body = "return j(String(m.getSettings(GetSettingsFormat.STRING).Format));";
    let name: String = match of(item, module, body) {
        Ok(name) => name,
        Err(e) => return e,
    };
    let is = name.contains("Sequence");
    // SAFETY: the plug-in's out values, or null.
    unsafe {
        if let Some(format) = fresh(format) {
            *format = utf16_handle(&name);
        }
        if let Some(info) = fresh(info) {
            *info = utf16_handle("");
        }
        for out in [sequence, several] {
            if let Some(out) = fresh(out) {
                *out = is.into();
            }
        }
    }
    ok()
}

// ---------------------------------------------------------------- tables

type Tables = Mutex<Vec<(i32, &'static [Stub; STUB_SLOTS])>>;

macro_rules! table {
    ($(($name:literal, $f:expr, $t:ty)),* $(,)?) => {
        [$(($name, slot!($f, $t))),*]
    };
}

/// The Render Queue suite at `version`.
pub(super) fn queue_suite(version: i32) -> Option<*const c_void> {
    static TABLES: Tables = Mutex::new(Vec::new());
    let given = table![
        ("AEGP_AddCompToRenderQueue", add_comp, unsafe extern "C" fn(ae::AEGP_CompH, *const c_char) -> E),
        ("AEGP_SetRenderQueueState", set_state, unsafe extern "C" fn(ae::AEGP_RenderQueueState) -> E),
        ("AEGP_GetRenderQueueState", state, unsafe extern "C" fn(*mut ae::AEGP_RenderQueueState) -> E),
    ];
    by_name(ae::kAEGPRenderQueueSuite, version, &given, &TABLES)
}

/// The Render Queue Item suite at `version`. (Comments are UTF-16 from AEGP_RQItemSuite4 on.)
pub(super) fn item_suite(version: i32) -> Option<*const c_void> {
    static TABLES: Tables = Mutex::new(Vec::new());
    type Long = *mut ae::A_long;
    type Get = unsafe extern "C" fn(Item, *mut c_void) -> E;
    type Set = unsafe extern "C" fn(Item, *const c_void) -> E;
    let wide = version >= ae::kAEGPRQItemSuiteVersion4 as i32;
    let (get, set) = match wide {
        true => (slot!(comment::<true>, Get), slot!(set_comment::<true>, Set)),
        false => (
            slot!(comment::<false>, Get),
            slot!(set_comment::<false>, Set),
        ),
    };
    let mut given = table![
        ("AEGP_GetNumRQItems", count, unsafe extern "C" fn(Long) -> E),
        ("AEGP_GetRQItemByIndex", by_index, unsafe extern "C" fn(ae::A_long, *mut Item) -> E),
        ("AEGP_GetNextRQItem", next, unsafe extern "C" fn(Item, *mut Item) -> E),
        ("AEGP_GetNumOutputModulesForRQItem", count_modules, unsafe extern "C" fn(Item, Long) -> E),
        ("AEGP_GetRenderState", render_state, unsafe extern "C" fn(Item, *mut ae::AEGP_RenderItemStatusType) -> E),
        ("AEGP_SetRenderState", set_render_state, unsafe extern "C" fn(Item, ae::AEGP_RenderItemStatusType) -> E),
        ("AEGP_GetStartedTime", started, unsafe extern "C" fn(Item, *mut ae::A_Time) -> E),
        ("AEGP_GetElapsedTime", elapsed, unsafe extern "C" fn(Item, *mut ae::A_Time) -> E),
        ("AEGP_GetLogType", log_type, unsafe extern "C" fn(Item, *mut ae::AEGP_LogType) -> E),
        ("AEGP_SetLogType", set_log_type, unsafe extern "C" fn(Item, ae::AEGP_LogType) -> E),
        ("AEGP_RemoveOutputModule", remove_module, unsafe extern "C" fn(Item, Module) -> E),
        ("AEGP_GetCompFromRQItem", comp_of, unsafe extern "C" fn(Item, *mut ae::AEGP_CompH) -> E),
        ("AEGP_DeleteRQItem", remove, unsafe extern "C" fn(Item) -> E),
    ]
    .to_vec();
    given.extend([("AEGP_GetComment", get), ("AEGP_SetComment", set)]);
    by_name(ae::kAEGPRQItemSuite, version, &given, &TABLES)
}

/// The Output Module suite at `version` (AE 26.2.1 has the fourth only).
pub(super) fn module_suite(version: i32) -> Option<*const c_void> {
    static TABLES: Tables = Mutex::new(Vec::new());
    type Bool = *mut ae::A_Boolean;
    type Handle = *mut ae::AEGP_MemHandle;
    type GetLong = unsafe extern "C" fn(Item, Module, *mut ae::A_long) -> E;
    type SetLong = unsafe extern "C" fn(Item, Module, ae::A_long) -> E;
    let given = table![
        ("AEGP_GetOutputModuleByIndex", module, unsafe extern "C" fn(Item, ae::A_long, *mut Module) -> E),
        ("AEGP_GetEmbedOptions", embeds, GetLong),
        ("AEGP_SetEmbedOptions", set_embeds, SetLong),
        ("AEGP_GetPostRenderAction", afterwards, GetLong),
        ("AEGP_SetPostRenderAction", set_afterwards, SetLong),
        ("AEGP_GetEnabledOutputs", outputs, GetLong),
        ("AEGP_SetEnabledOutputs", set_outputs, SetLong),
        ("AEGP_GetOutputChannels", channels, GetLong),
        ("AEGP_SetOutputChannels", set_channels, SetLong),
        ("AEGP_GetStretchInfo", stretch, unsafe extern "C" fn(Item, Module, Bool, *mut ae::AEGP_StretchQuality, Bool) -> E),
        ("AEGP_SetStretchInfo", set_stretch, unsafe extern "C" fn(Item, Module, ae::A_Boolean, ae::AEGP_StretchQuality) -> E),
        ("AEGP_GetCropInfo", crop, unsafe extern "C" fn(Item, Module, Bool, *mut ae::A_Rect) -> E),
        ("AEGP_SetCropInfo", set_crop, unsafe extern "C" fn(Item, Module, ae::A_Boolean, ae::A_Rect) -> E),
        ("AEGP_GetSoundFormatInfo", sound, unsafe extern "C" fn(Item, Module, *mut ae::AEGP_SoundDataFormat, Bool) -> E),
        ("AEGP_SetSoundFormatInfo", set_sound, unsafe extern "C" fn(Item, Module, ae::AEGP_SoundDataFormat, ae::A_Boolean) -> E),
        ("AEGP_AddDefaultOutputModule", add_module, unsafe extern "C" fn(Item, *mut Module) -> E),
        ("AEGP_GetOutputFilePath", path, unsafe extern "C" fn(Item, Module, Handle) -> E),
        ("AEGP_SetOutputFilePath", set_path, unsafe extern "C" fn(Item, Module, *const ae::A_UTF16Char) -> E),
        ("AEGP_GetExtraOutputModuleInfo", extra, unsafe extern "C" fn(Item, Module, Handle, Handle, Bool, Bool) -> E),
    ];
    by_name(ae::kAEGPOutputModuleSuite, version, &given, &TABLES)
}
