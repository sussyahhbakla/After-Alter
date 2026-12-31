//! Frames of the project's comps a plug-in asks for (AEGP_RenderOptionsSuite and
//! AEGP_RenderAndCheckoutFrame): while the user works with it, in idle time, or for a command
//! in the menus. BAE draws them as it draws one for a script. AE refuses it while it draws a
//! frame itself, and so does BAE.

// SDK constants are u32 on macOS and i32 on Windows: casts are uniform.
#![allow(clippy::unnecessary_cast)]

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use after_effects_sys as ae;

use super::render::{Receipt, format_of};
use super::script::item_id;
use super::{STUB_SLOTS, Stub, bad, by_name, draws, fresh, idle, locked, ok, script};
use crate::host::{ARGB32, make_world, store_pixel};

type Options = ae::AEGP_RenderOptionsH;
type E = ae::A_Err;

/// What an options handle holds: AE's at first (26.2.1), and what the plug-in set.
#[derive(Clone, Copy)]
struct Asked {
    item: u32,
    time: ae::A_Time,
    step: ae::A_Time,
    field: ae::PF_Field,
    world: ae::AEGP_WorldType,
    down: [ae::A_short; 2],
    /// All of the frame while it is empty.
    region: ae::A_LRect,
    matte: ae::AEGP_MatteMode,
    order: ae::AEGP_ChannelOrder,
    guides: ae::A_Boolean,
    quality: ae::AEGP_ItemQuality,
}

/// # Safety
/// `h` is null or from [`give`], not disposed.
unsafe fn asked<'a>(h: Options) -> Option<&'a mut Asked> {
    // SAFETY: as the caller accepts.
    unsafe { h.cast::<Asked>().as_mut() }
}

fn give(asked: Asked, out: &mut Options) -> E {
    *out = Box::into_raw(Box::new(asked)).cast();
    ok()
}

/// AEGP_NewFromItem.
unsafe extern "C" fn new_from_item(
    _: ae::AEGP_PluginID,
    item: ae::AEGP_ItemH,
    out: *mut Options,
) -> E {
    // SAFETY: the plug-in's out value.
    let (Some(out), Some((id, _))) = (unsafe { fresh(out) }, script::item_of(item)) else {
        return bad();
    };
    // (A solid or a still has no frames: AE says 0/1.)
    let footage = || {
        let rate = idle::run(&format!("String({}.frameRate)", idle::comp_expr(id)));
        let rate = rate.ok().and_then(|r| r.trim().parse::<f64>().ok());
        let rate = rate.filter(|r| *r > 0.0).map(idle::ratio);
        rate.map_or([0, 1], |[second, frame]| [frame, second])
    };
    // (The comp of the effect is known.)
    // SAFETY: called from the plug-in, with no frame borrowed.
    let current = unsafe { super::frame_now() }
        .filter(|f| f.comp_info.as_ref().is_some_and(|c| c.id == id))
        .map(|f| [f.when.comp_step() as u32, f.when.at.scale]);
    let step = current.unwrap_or_else(|| {
        idle::comp(id).map_or_else(footage, |c| [c.frame_rate[1], c.frame_rate[0]])
    });
    give(
        Asked {
            item: id,
            time: ae::A_Time { value: 0, scale: 1 },
            step: ae::A_Time {
                value: step[0] as ae::A_long,
                scale: step[1] as ae::A_u_long,
            },
            field: ae::PF_Field_FRAME as ae::PF_Field,
            world: ae::AEGP_WorldType_8 as ae::AEGP_WorldType,
            down: [1, 1],
            region: ae::A_LRect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            matte: ae::AEGP_MatteMode_STRAIGHT as ae::AEGP_MatteMode,
            order: ae::AEGP_ChannelOrder_ARGB as ae::AEGP_ChannelOrder,
            guides: 0,
            quality: ae::AEGP_ItemQuality_BEST as ae::AEGP_ItemQuality,
        },
        out,
    )
}

unsafe extern "C" fn duplicate(_: ae::AEGP_PluginID, h: Options, out: *mut Options) -> E {
    // SAFETY: the plug-in's handle and out value.
    match unsafe { (asked(h), fresh(out)) } {
        (Some(asked), Some(out)) => give(*asked, out),
        _ => bad(),
    }
}

unsafe extern "C" fn dispose(h: Options) -> E {
    if h.is_null() {
        return bad();
    }
    // SAFETY: a box from `give`, disposed of once.
    drop(unsafe { Box::from_raw(h.cast::<Asked>()) });
    ok()
}

/// The two functions of a field: set to a value, and written to an out value.
macro_rules! field {
    ($set:ident, $get:ident, $field:ident, $ty:ty) => {
        unsafe extern "C" fn $set(h: Options, to: $ty) -> E {
            // SAFETY: the plug-in's handle.
            match unsafe { asked(h) } {
                Some(asked) => {
                    asked.$field = to;
                    ok()
                }
                None => bad(),
            }
        }
        unsafe extern "C" fn $get(h: Options, out: *mut $ty) -> E {
            // SAFETY: the plug-in's handle and out value.
            match unsafe { (asked(h), out.as_mut()) } {
                (Some(asked), Some(out)) => {
                    *out = asked.$field;
                    ok()
                }
                _ => bad(),
            }
        }
    };
}

field!(set_time, get_time, time, ae::A_Time);
field!(set_step, get_step, step, ae::A_Time);
field!(set_field, get_field, field, ae::PF_Field);
field!(set_world, get_world, world, ae::AEGP_WorldType);
field!(set_matte, get_matte, matte, ae::AEGP_MatteMode);
field!(set_order, get_order, order, ae::AEGP_ChannelOrder);
field!(set_guides, get_guides, guides, ae::A_Boolean);
field!(set_quality, get_quality, quality, ae::AEGP_ItemQuality);

unsafe extern "C" fn set_down(h: Options, x: ae::A_short, y: ae::A_short) -> E {
    // SAFETY: the plug-in's handle.
    match unsafe { asked(h) } {
        Some(asked) if x > 0 && y > 0 => {
            asked.down = [x, y];
            ok()
        }
        _ => bad(),
    }
}

unsafe extern "C" fn get_down(h: Options, x: *mut ae::A_short, y: *mut ae::A_short) -> E {
    // SAFETY: the plug-in's handle and out values.
    match unsafe { (asked(h), x.as_mut(), y.as_mut()) } {
        (Some(asked), Some(x), Some(y)) => {
            [*x, *y] = asked.down;
            ok()
        }
        _ => bad(),
    }
}

unsafe extern "C" fn set_region(h: Options, to: *const ae::A_LRect) -> E {
    // SAFETY: the plug-in's handle and region.
    match unsafe { (asked(h), to.as_ref()) } {
        (Some(asked), Some(to)) => {
            asked.region = *to;
            ok()
        }
        _ => bad(),
    }
}

unsafe extern "C" fn get_region(h: Options, out: *mut ae::A_LRect) -> E {
    // SAFETY: the plug-in's handle and out value.
    match unsafe { (asked(h), out.as_mut()) } {
        (Some(asked), Some(out)) => {
            *out = asked.region;
            ok()
        }
        _ => bad(),
    }
}

/// A picture BAE drew.
pub(super) struct Drawn {
    size: [i32; 2],
    /// Where a layer's begins, in the layer's pixels at full size.
    corner: [f64; 2],
    /// Editor input is premultiplied ARGB8. Script frames are straight RGBA8 or RGBA32F.
    editor_input: bool,
    bytes: Vec<u8>,
}

/// Has BAE draw `of` (an ExtendScript expression of a comp, of footage, or of a layer, which
/// is drawn in its own space with its masks and its first `effects` effects) at `time`: every
/// `every`th pixel, for a world of `format`.
pub(super) fn drawn(
    of: &str,
    time: f64,
    every: ae::A_short,
    format: u32,
    effects: Option<u32>,
) -> Result<Drawn, E> {
    static NUMBER: AtomicU32 = AtomicU32::new(0);
    let refused = || crate::gaps::refused(ae::A_Err_GENERIC as E);
    let bits = if format == ARGB32 { 8 } else { 32 };
    let file: PathBuf = std::env::temp_dir().join(format!(
        "bae-frame-{}-{}",
        std::process::id(),
        NUMBER.fetch_add(1, Ordering::Relaxed)
    ));
    let effects = effects.map_or(String::new(), |n| format!(", {n}"));
    let source = format!(
        "(function () {{ var o = {of}; if (!o || !o.__frame) return ''; \
         return o.__frame({time}, {}, {bits}, {}{effects}).join(' '); }})()",
        every.max(1),
        idle::quoted(&file.to_string_lossy())
    );
    let said = idle::run(&source);
    let bytes = std::fs::read(&file);
    let _ = std::fs::remove_file(&file);
    let numbers: Vec<f64> = said?.split(' ').filter_map(|n| n.parse().ok()).collect();
    let [width, height, x, y] = numbers[..] else {
        return Err(refused());
    };
    let size = [width as i32, height as i32];
    let each = if bits == 8 { 4 } else { 16 };
    let bytes = bytes.map_err(|_| refused())?;
    if size.contains(&0) || bytes.len() != size[0] as usize * size[1] as usize * each {
        return Err(refused());
    }
    Ok(Drawn {
        editor_input: false,
        size,
        corner: [x, y],
        bytes,
    })
}

impl Drawn {
    /// Only its `part` (in pixels of full size, each `every`th of which is there), as AE (26.2.1)
    /// gives a frame of which a part was asked: all of it while that is empty.
    fn cut(self, part: &ae::A_LRect, every: ae::A_short) -> Drawn {
        let every = i32::from(every.max(1));
        let [width, height] = self.size;
        let ends = |from: ae::A_long, to: ae::A_long, size: i32| {
            let from = (from.max(0) as i32 / every).min(size);
            let to = (to.max(0) as i32).saturating_add(every - 1) / every;
            [from, to.clamp(from, size)]
        };
        let [left, right] = ends(part.left, part.right, width);
        // (Its rows are whole pairs of the frame's.)
        let [top, bottom] = ends(part.top & !1, part.bottom.saturating_add(1) & !1, height);
        if left == right || top == bottom {
            return self;
        }
        let each = self.bytes.len() / (width * height) as usize;
        let rows = (top..bottom).flat_map(|y| {
            let row = (y * width) as usize * each;
            &self.bytes[row + left as usize * each..row + right as usize * each]
        });
        Drawn {
            editor_input: self.editor_input,
            size: [right - left, bottom - top],
            corner: [left * every, top * every].map(f64::from),
            bytes: rows.copied().collect(),
        }
    }

    /// A receipt with it in a world of `format`, its colours straight or multiplied with its
    /// alpha, their order turned round or not.
    pub(super) fn receipt(
        &self,
        format: u32,
        every: ae::A_short,
        straight: bool,
        turned: bool,
    ) -> ae::AEGP_FrameReceiptH {
        let [width, height] = self.size;
        // SAFETY: all-zero is a valid PF_EffectWorld.
        let mut world = Box::new(unsafe { std::mem::zeroed::<ae::PF_EffectWorld>() });
        make_world(width, height, format, &mut world);
        let each = self.bytes.len() / (width * height * 4) as usize;
        let mut channels = self.bytes.chunks_exact(each);
        let mut next = || {
            let bytes = channels.next().unwrap_or_default();
            match bytes.try_into() {
                Ok(four) => f32::from_le_bytes(four),
                Err(_) => f32::from(bytes.first().copied().unwrap_or(0)) / 255.0,
            }
        };
        for y in 0..height {
            for x in 0..width {
                let channels = [next(), next(), next(), next()];
                let [a, r, g, b] = if self.editor_input {
                    channels
                } else {
                    let [r, g, b, a] = channels;
                    [a, r, g, b]
                };
                let by = match (self.editor_input, straight) {
                    (true, true) if a > 0.0 => 1.0 / a,
                    (false, false) => a,
                    _ => 1.0,
                };
                let mut v = [a, r * by, g * by, b * by];
                if turned {
                    v.reverse();
                }
                // SAFETY: (x, y) is inside the world.
                unsafe { store_pixel(&world, x, y, v) };
            }
        }
        let [left, top] = self
            .corner
            .map(|at| (at / f64::from(every.max(1))).floor() as ae::A_long);
        let at = ae::A_LRect {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        Receipt::give(Box::into_raw(world).cast(), at)
    }
}

/// AEGP_RenderAndCheckoutFrame.
pub(super) unsafe extern "C" fn render(
    h: Options,
    _: ae::AEGP_RenderSuiteCheckForCancel,
    _: ae::AEGP_CancelRefcon,
    receipt: *mut ae::AEGP_FrameReceiptH,
) -> E {
    // SAFETY: the plug-in's out value and handle.
    let (Some(out), Some(asked)) = (unsafe { (fresh(receipt), asked(h)) }) else {
        return bad();
    };
    if draws() {
        return locked();
    }
    let Some(format) = format_of(asked.world) else {
        return bad();
    };
    let time = f64::from(asked.time.value) / f64::from(asked.time.scale.max(1));
    let every = asked.down[0].max(asked.down[1]);
    // Rendering this comp through the script would wait for the same editor.
    // Take the input just before its effect, then use the normal crop and receipt.
    // SAFETY: the plug-in is in a callback and no call or frame is borrowed.
    let editor = unsafe { crate::host::running() }
        .filter(|c| {
            c.frame
                .as_ref()
                .and_then(|f| f.comp_info.as_ref())
                .is_some_and(|i| i.id == asked.item)
        })
        .and_then(|c| c.dialog.as_ref());
    let picture = if let Some(editor) = editor {
        let at = bae_aex_host::ipc::LayerTime {
            time: asked.time.value,
            scale: asked.time.scale,
        };
        let Some((size, bytes)) = editor.pixels(at, every.max(1) as u32) else {
            return bad();
        };
        Drawn {
            size: size.map(|n| n as i32),
            corner: [0.0; 2],
            editor_input: true,
            bytes,
        }
    } else {
        match drawn(&idle::comp_expr(asked.item), time, every, format, None) {
            Ok(picture) => picture,
            Err(e) => return e,
        }
    };
    let picture = picture.cut(&asked.region, every);
    let straight = asked.matte as u32 == ae::AEGP_MatteMode_STRAIGHT as u32;
    let turned = asked.order as u32 == ae::AEGP_ChannelOrder_BGRA as u32;
    *out = picture.receipt(format, every, straight, turned);
    ok()
}

/// AEGP_IsRenderedFrameSufficient: AE (26.2.1) looks at how large the frames are and how deep,
/// not at when they are.
unsafe extern "C" fn sufficient(
    rendered: Options,
    proposed: Options,
    out: *mut ae::A_Boolean,
) -> E {
    // SAFETY: the plug-in's handles and out value.
    match unsafe { (asked(rendered), asked(proposed), fresh(out)) } {
        (Some(a), Some(b), Some(out)) => {
            *out = ((a.item, a.down, a.world) == (b.item, b.down, b.world)).into();
            ok()
        }
        _ => bad(),
    }
}

/// AEGP_IsItemWorthwhileToRender: BAE keeps no frames that are not.
unsafe extern "C" fn worthwhile(
    _: Options,
    _: *const ae::AEGP_TimeStamp,
    out: *mut ae::A_Boolean,
) -> E {
    // SAFETY: the plug-in's out value.
    match unsafe { fresh(out) } {
        Some(out) => {
            *out = 1;
            ok()
        }
        None => bad(),
    }
}

/// AEGP_HasItemChangedSinceTimestamp: the project did, whichever item it was.
unsafe extern "C" fn has_changed(
    _: ae::AEGP_ItemH,
    _: *const ae::A_Time,
    _: *const ae::A_Time,
    since: *const ae::AEGP_TimeStamp,
    out: *mut ae::A_Boolean,
) -> E {
    // SAFETY: the plug-in's stamp and out value.
    let (Some(since), Some(out)) = (unsafe { (since.as_ref(), fresh(out)) }) else {
        return bad();
    };
    let mut now = *since;
    // SAFETY: a stamp of this function.
    let e = unsafe { script::current_timestamp(&mut now) };
    *out = (e != ok() || now.a != since.a).into();
    ok()
}

/// The items that were asked about a view, each at the place that stands for it.
static VIEWS: Mutex<Vec<&'static u32>> = Mutex::new(Vec::new());

/// AEGP_GetItemMRUView: something that stands for the viewer the item is in.
pub(super) unsafe extern "C" fn view(item: ae::AEGP_ItemH, out: *mut ae::AEGP_ItemViewP) -> E {
    // SAFETY: the plug-in's out value.
    match (item_id(item), unsafe { fresh(out) }) {
        (Some(id), Some(out)) => {
            let mut views = VIEWS.lock().unwrap_or_else(|e| e.into_inner());
            let known = views.iter().find(|v| ***v == id).copied();
            let view = known.unwrap_or_else(|| {
                let new: &'static u32 = Box::leak(Box::new(id));
                views.push(new);
                new
            });
            *out = std::ptr::from_ref(view).cast_mut().cast();
            ok()
        }
        _ => bad(),
    }
}

/// The item of a view of [`view`]'s.
fn viewed(view: ae::AEGP_ItemViewP) -> Option<u32> {
    let views = VIEWS.lock().unwrap_or_else(|e| e.into_inner());
    let known = views
        .iter()
        .find(|v| std::ptr::from_ref(**v).cast_mut().cast() == view)?;
    Some(**known)
}

/// AEGP_GetItemViewPlaybackTime: where the item is. BAE asks no plug-in anything while it
/// plays, so it never does.
unsafe extern "C" fn playback_time(
    view: ae::AEGP_ItemViewP,
    plays: *mut ae::A_Boolean,
    out: *mut ae::A_Time,
) -> E {
    // SAFETY: the plug-in's out values, the first of which it may leave out.
    let (plays, Some(out)) = (unsafe { (plays.as_mut(), fresh(out)) }) else {
        return bad();
    };
    let Some(id) = viewed(view) else {
        return bad();
    };
    if let Some(plays) = plays {
        *plays = 0;
    }
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let frame = unsafe { crate::host::running() }.and_then(|c| c.frame.as_ref());
    let frame = frame.filter(|f| f.comp_info.as_ref().is_some_and(|c| c.id == id));
    if let Some(frame) = frame {
        *out = frame.when.time(frame.when.comp_seconds());
        return ok();
    }
    let time = idle::run(&format!("String({}.time || 0)", idle::comp_expr(id)));
    let seconds = match time.map(|t| t.trim().parse::<f64>()) {
        Ok(Ok(seconds)) => seconds,
        Ok(Err(_)) => 0.0,
        Err(e) => return e,
    };
    let scale = idle::comp(id).map_or(600, |c| c.frame_rate[0]).max(1);
    *out = ae::A_Time {
        value: (seconds * f64::from(scale)).round() as ae::A_long,
        scale: scale as ae::A_u_long,
    };
    ok()
}

static VIEW_TABLES: Mutex<Vec<(i32, &'static [Stub; STUB_SLOTS])>> = Mutex::new(Vec::new());

/// The Item View suite at `version`.
pub(super) fn view_suite(version: i32) -> Option<*const std::ffi::c_void> {
    type Time = unsafe extern "C" fn(ae::AEGP_ItemViewP, *mut ae::A_Boolean, *mut ae::A_Time) -> E;
    let given = [("AEGP_GetItemViewPlaybackTime", slot!(playback_time, Time))];
    by_name(ae::kAEGPItemViewSuite, version, &given, &VIEW_TABLES)
}

/// AEGP_XformWorkingToViewColorSpace: the viewer shows what is worked in
/// ([`view_changes_colors`]), so it is a copy.
pub(super) unsafe extern "C" fn to_view_colors(
    view: ae::AEGP_ItemViewP,
    from: ae::AEGP_WorldH,
    to: ae::AEGP_WorldH,
) -> E {
    // SAFETY: worlds of the World suite are these.
    let worlds = unsafe {
        (
            from.cast::<ae::PF_EffectWorld>().as_ref(),
            to.cast::<ae::PF_EffectWorld>().as_ref(),
        )
    };
    let (Some(_), (Some(from), Some(to))) = (viewed(view), worlds) else {
        return bad();
    };
    if (from.width, from.height) != (to.width, to.height)
        || crate::host::world_format(from) != crate::host::world_format(to)
    {
        return bad();
    }
    for y in 0..from.height {
        for x in 0..from.width {
            // SAFETY: (x, y) is inside both.
            unsafe { store_pixel(to, x, y, crate::host::load_pixel(from, x, y)) };
        }
    }
    ok()
}

/// AEGP_GetBlendingTables: only a renderer of whole comps (an artisan) has what it is asked
/// with; AE (26.2.1) refuses any other so.
pub(super) unsafe extern "C" fn blending_tables(
    _: ae::PR_RenderContextH,
    out: *mut ae::PF_EffectBlendingTables,
) -> E {
    // SAFETY: the plug-in's out value.
    if let Some(out) = unsafe { out.as_mut() } {
        *out = std::ptr::null_mut();
    }
    crate::gaps::refused(ae::A_Err_STRUCT as E)
}

/// AEGP_DoesViewHaveColorSpaceXform: the frame is as BAE's viewer shows it.
pub(super) unsafe extern "C" fn view_changes_colors(
    _: ae::AEGP_ItemViewP,
    out: *mut ae::A_Boolean,
) -> E {
    // SAFETY: the plug-in's out value.
    match unsafe { fresh(out) } {
        Some(out) => {
            *out = 0;
            ok()
        }
        None => bad(),
    }
}

/// The Render suite's functions about these: a whole frame, whether one is enough for another,
/// whether something changed, and whether it is worthwhile.
pub(super) fn render_slots() -> [Stub; 4] {
    type Enough = unsafe extern "C" fn(Options, Options, *mut ae::A_Boolean) -> E;
    type Render = unsafe extern "C" fn(
        Options,
        ae::AEGP_RenderSuiteCheckForCancel,
        ae::AEGP_CancelRefcon,
        *mut ae::AEGP_FrameReceiptH,
    ) -> E;
    type Worth = unsafe extern "C" fn(Options, *const ae::AEGP_TimeStamp, *mut ae::A_Boolean) -> E;
    type Changed = unsafe extern "C" fn(
        ae::AEGP_ItemH,
        *const ae::A_Time,
        *const ae::A_Time,
        *const ae::AEGP_TimeStamp,
        *mut ae::A_Boolean,
    ) -> E;
    [
        slot!(render, Render),
        slot!(sufficient, Enough),
        slot!(has_changed, Changed),
        slot!(worthwhile, Worth),
    ]
}

static TABLES: Mutex<Vec<(i32, &'static [Stub; STUB_SLOTS])>> = Mutex::new(Vec::new());

/// The Render Options suite at `version`.
pub(super) fn options_suite(version: i32) -> Option<*const std::ffi::c_void> {
    macro_rules! f {
        ($name:literal, $f:expr $(, $t:ty)*) => {
            ($name, slot!($f, unsafe extern "C" fn($($t),*) -> E))
        };
    }
    type Id = ae::AEGP_PluginID;
    type Short = ae::A_short;
    #[rustfmt::skip]
    let given = [
        f!("AEGP_NewFromItem", new_from_item, Id, ae::AEGP_ItemH, *mut Options),
        f!("AEGP_Duplicate", duplicate, Id, Options, *mut Options),
        f!("AEGP_Dispose", dispose, Options),
        f!("AEGP_SetTime", set_time, Options, ae::A_Time),
        f!("AEGP_GetTime", get_time, Options, *mut ae::A_Time),
        f!("AEGP_SetTimeStep", set_step, Options, ae::A_Time),
        f!("AEGP_GetTimeStep", get_step, Options, *mut ae::A_Time),
        f!("AEGP_SetFieldRender", set_field, Options, ae::PF_Field),
        f!("AEGP_GetFieldRender", get_field, Options, *mut ae::PF_Field),
        f!("AEGP_SetWorldType", set_world, Options, ae::AEGP_WorldType),
        f!("AEGP_GetWorldType", get_world, Options, *mut ae::AEGP_WorldType),
        f!("AEGP_SetDownsampleFactor", set_down, Options, Short, Short),
        f!("AEGP_GetDownsampleFactor", get_down, Options, *mut Short, *mut Short),
        f!("AEGP_SetRegionOfInterest", set_region, Options, *const ae::A_LRect),
        f!("AEGP_GetRegionOfInterest", get_region, Options, *mut ae::A_LRect),
        f!("AEGP_SetMatteMode", set_matte, Options, ae::AEGP_MatteMode),
        f!("AEGP_GetMatteMode", get_matte, Options, *mut ae::AEGP_MatteMode),
        f!("AEGP_SetChannelOrder", set_order, Options, ae::AEGP_ChannelOrder),
        f!("AEGP_GetChannelOrder", get_order, Options, *mut ae::AEGP_ChannelOrder),
        f!("AEGP_GetRenderGuideLayers", get_guides, Options, *mut ae::A_Boolean),
        f!("AEGP_SetRenderGuideLayers", set_guides, Options, ae::A_Boolean),
        f!("AEGP_GetRenderQuality", get_quality, Options, *mut ae::AEGP_ItemQuality),
        f!("AEGP_SetRenderQuality", set_quality, Options, ae::AEGP_ItemQuality),
    ];
    by_name(ae::kAEGPRenderOptionsSuite, version, &given, &TABLES)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part of a frame is as large as it is, and begins where it does (AE 26.2.1); one that
    /// ends beyond the frame ends with it.
    #[test]
    fn a_part_of_a_frame_is_cut_out() {
        let whole = || Drawn {
            editor_input: false,
            size: [160, 90],
            corner: [0.0; 2],
            bytes: (0..160 * 90).flat_map(|i: u32| i.to_le_bytes()).collect(),
        };
        let part = |left, top, right, bottom| ae::A_LRect {
            left,
            top,
            right,
            bottom,
        };
        let first = |of: &Drawn| u32::from_le_bytes(of.bytes[..4].try_into().unwrap());
        let cut = whole().cut(&part(41, 20, 100, 61), 1);
        assert_eq!((cut.size, cut.corner), ([59, 42], [41.0, 20.0]));
        let cut = whole().cut(&part(41, 20, 200, 121), 2);
        assert_eq!((cut.size, cut.corner), ([80, 51], [40.0, 20.0]));
        assert_eq!((first(&cut), cut.bytes.len()), (10 * 160 + 20, 80 * 51 * 4));
        assert_eq!(whole().cut(&part(300, 170, 400, 200), 2).size, [10, 5]);
        assert_eq!(whole().cut(&part(0, 0, 0, 0), 2).size, [160, 90]);
    }
}
