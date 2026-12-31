//! The AEGP Item suite, every version by name: comps (the effect's while a
//! frame renders, any in idle time) and the footage, solids and comps
//! layers show, from what BAE sent about them.

// SDK constants are u32 on macOS and i32 on Windows: casts are uniform.
#![allow(clippy::unnecessary_cast)]

use std::ffi::{c_char, c_void};
use std::sync::Mutex;

use after_effects_sys as ae;
use bae_aex_host::ipc::{CompInfo, SourceItem};

use super::script::{idle_comp, item_handle, item_of, utf16_handle};
use super::{STUB_SLOTS, Stub, bad, by_name, fresh, ok};
use crate::host::running;

/// What an item is, as the suite reports it.
#[derive(Default)]
pub(super) struct Facts {
    pub(super) id: u32,
    pub(super) comp: bool,
    pub(super) name: String,
    pub(super) size: [u32; 2],
    pub(super) duration: f64,
    pub(super) frame_rate: [u32; 2],
    pub(super) pixel_aspect: f64,
    pub(super) has_video: bool,
    pub(super) has_audio: bool,
    pub(super) label: i32,
    pub(super) comment: String,
    pub(super) folder: bool,
    /// The id of the folder it is in, 0 the project's own.
    pub(super) parent: u32,
    pub(super) selected: bool,
    pub(super) missing: bool,
    pub(super) proxied: bool,
    pub(super) uses_proxy: bool,
    /// Where it is played, seconds.
    pub(super) time: f64,
}

/// The item id of the project's root folder: no other item's.
pub(super) const ROOT: u32 = u32::MAX;

impl Facts {
    fn of_comp(c: &CompInfo) -> Self {
        Facts {
            id: c.id,
            comp: true,
            name: c.name.clone(),
            size: [c.width, c.height],
            duration: c.duration,
            frame_rate: c.frame_rate,
            pixel_aspect: c.pixel_aspect,
            has_video: true,
            has_audio: false,
            label: c.label,
            comment: c.comment.clone(),
            ..Facts::default()
        }
    }

    fn of_source(s: &SourceItem) -> Self {
        Facts {
            id: s.id,
            comp: s.kind == "comp",
            name: s.name.clone(),
            size: s.size,
            duration: s.duration,
            frame_rate: s.frame_rate,
            pixel_aspect: s.pixel_aspect,
            has_video: s.has_video,
            has_audio: s.has_audio,
            label: s.label,
            comment: s.comment.clone(),
            ..Facts::default()
        }
    }

    fn root() -> Self {
        Facts {
            id: 0,
            comp: false,
            // (AE's own name of it goes by its language.)
            name: "Root".into(),
            size: [0, 0],
            duration: 0.0,
            frame_rate: [1, 1],
            pixel_aspect: 1.0,
            has_video: false,
            has_audio: false,
            label: 2,
            folder: true,
            ..Facts::default()
        }
    }
}

/// What item handle `item` is: a layer's source as BAE sent it, the
/// rendering effect's comp, or a comp in idle time.
fn facts(item: ae::AEGP_ItemH) -> Option<Facts> {
    let (id, source) = item_of(item)?;
    if id == ROOT {
        return Some(Facts::root());
    }
    if super::draws() {
        if let Some(s) = source {
            return Some(Facts::of_source(&s));
        }
    } else if let Some(facts) = super::library::facts(id) {
        // As it is in the project now.
        return Some(facts);
    }
    // SAFETY: called while the plug-in runs a command or an idle hook.
    match unsafe { running() }.and_then(|c| c.frame.as_ref()) {
        Some(frame) => {
            // (An effect rendered on its own is in a comp of its layer's size.)
            let own = frame.comp_info.clone();
            let own = own.unwrap_or_else(|| super::comp::alone(&frame.when));
            match own.id == id {
                true => Some(Facts::of_comp(&own)),
                false => frame.nested_item(id).map(|n| Facts::of_comp(&n.info)),
            }
        }
        None => None,
    }
}

/// Writes what `get` makes of item `item` to `out`.
///
/// # Safety
/// `out` is null or the plug-in's out value.
pub(super) unsafe fn answer<T>(
    item: ae::AEGP_ItemH,
    out: *mut T,
    get: impl FnOnce(&Facts) -> T,
) -> ae::A_Err {
    // SAFETY: as the caller accepts.
    match (facts(item), unsafe { fresh(out) }) {
        (Some(f), Some(out)) => {
            *out = get(&f);
            ok()
        }
        _ => bad(),
    }
}

/// AEGP_GetActiveItem: the active comp BAE said, in idle time. AE 26.2.1 says the comp that is
/// open while it draws and sets up effects, too: there it is the comp the frame is of.
unsafe extern "C" fn active_item(item: *mut ae::AEGP_ItemH) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    let Some(out) = (unsafe { fresh(item) }) else {
        return bad();
    };
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let frame = unsafe { running() }.and_then(|c| c.frame.as_ref());
    let drawn = |f: &crate::host::FrameCall| match &f.comp_info {
        Some(comp) => comp.id,
        None => super::comp::alone(&f.when).id,
    };
    let comp = idle_comp().map(|c| c.id).or_else(|| frame.map(drawn));
    *out = comp.map_or(std::ptr::null_mut(), item_handle);
    ok()
}

/// AEGP_GetItemParentFolder: in a frame the project's own (BAE says of no other).
unsafe extern "C" fn item_folder(item: ae::AEGP_ItemH, folder: *mut ae::AEGP_ItemH) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    unsafe {
        answer(item, folder, |f| match f.folder {
            true if f.id == 0 => std::ptr::null_mut(),
            _ if f.parent == 0 => item_handle(ROOT),
            _ => item_handle(f.parent),
        })
    }
}

/// AEGP_GetItemLabel.
unsafe extern "C" fn item_label(item: ae::AEGP_ItemH, label: *mut ae::AEGP_LabelID) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    unsafe { answer(item, label, |f| f.label as ae::AEGP_LabelID) }
}

/// AEGP_GetItemComment (since AEGP_ItemSuite9).
unsafe extern "C" fn item_comment(
    item: ae::AEGP_ItemH,
    comment: *mut ae::AEGP_MemHandle,
) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    unsafe { answer(item, comment, |f| utf16_handle(&f.comment)) }
}

/// AEGP_GetItemCommentLength (to AEGP_ItemSuite8): in the system's code page.
unsafe extern "C" fn item_comment_length(
    item: ae::AEGP_ItemH,
    length: *mut ae::A_u_long,
) -> ae::A_Err {
    let bytes = |f: &Facts| crate::host::to_platform_text(&f.comment).len();
    // SAFETY: the plug-in's out value.
    unsafe { answer(item, length, |f| bytes(f) as ae::A_u_long) }
}

/// AEGP_GetItemComment (to AEGP_ItemSuite8): as much as goes into the plug-in's buffer.
unsafe extern "C" fn item_comment_old(
    item: ae::AEGP_ItemH,
    room: ae::A_u_long,
    comment: *mut c_char,
) -> ae::A_Err {
    let (Some(f), false) = (facts(item), comment.is_null()) else {
        return bad();
    };
    if room > 0 {
        let bytes = crate::host::platform_text_in(&f.comment, room as usize);
        // SAFETY: the plug-in's buffer of `room` bytes.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), comment, bytes.len()) };
    }
    ok()
}

/// AEGP_GetItemType: comps, and footage (solids too, as in AE).
unsafe extern "C" fn item_type(item: ae::AEGP_ItemH, ty: *mut ae::AEGP_ItemType) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    unsafe {
        answer(item, ty, |f| {
            if f.folder {
                ae::AEGP_ItemType_FOLDER as ae::AEGP_ItemType
            } else if f.comp {
                ae::AEGP_ItemType_COMP as ae::AEGP_ItemType
            } else {
                ae::AEGP_ItemType_FOOTAGE as ae::AEGP_ItemType
            }
        })
    }
}

/// AEGP_GetItemID.
unsafe extern "C" fn item_id(item: ae::AEGP_ItemH, id: *mut ae::A_long) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    unsafe { answer(item, id, |f| f.id as ae::A_long) }
}

/// AEGP_GetItemFlags: video, audio, still, missing, its proxy.
unsafe extern "C" fn item_flags(item: ae::AEGP_ItemH, flags: *mut ae::AEGP_ItemFlags) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    unsafe {
        answer(item, flags, |f| {
            let mut out = 0;
            if f.has_video {
                out |= ae::AEGP_ItemFlag_HAS_VIDEO as u32;
            }
            if f.has_audio {
                // (On: BAE has no switch for it on items.)
                out |= ae::AEGP_ItemFlag_HAS_AUDIO as u32;
                out |= ae::AEGP_ItemFlag_HAS_ACTIVE_AUDIO as u32;
            }
            if !f.comp && !f.folder && f.duration == 0.0 {
                out |= ae::AEGP_ItemFlag_STILL as u32;
            }
            for (on, flag) in [
                (f.missing, ae::AEGP_ItemFlag_MISSING as u32),
                (f.proxied, ae::AEGP_ItemFlag_HAS_PROXY as u32),
                (f.uses_proxy, ae::AEGP_ItemFlag_USING_PROXY as u32),
            ] {
                out |= if on { flag } else { 0 };
            }
            out as ae::AEGP_ItemFlags
        })
    }
}

/// AEGP_GetItemName (AEGP_ItemSuite8 on): a UTF-16 handle.
unsafe extern "C" fn item_name(
    _: ae::AEGP_PluginID,
    item: ae::AEGP_ItemH,
    name: *mut ae::AEGP_MemHandle,
) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    unsafe { answer(item, name, |f| utf16_handle(&f.name)) }
}

/// AEGP_GetItemName (to AEGP_ItemSuite7): a buffer of AE's item name size.
unsafe extern "C" fn item_name_old(item: ae::AEGP_ItemH, name: *mut c_char) -> ae::A_Err {
    let (Some(f), false) = (facts(item), name.is_null()) else {
        return bad();
    };
    let bytes = crate::host::platform_text_in(&f.name, ae::AEGP_MAX_ITEM_NAME_SIZE as usize);
    // SAFETY: the plug-in's buffer of AEGP_MAX_ITEM_NAME_SIZE bytes.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), name, bytes.len()) };
    ok()
}

/// AEGP_GetItemDimensions.
unsafe extern "C" fn item_dimensions(
    item: ae::AEGP_ItemH,
    width: *mut ae::A_long,
    height: *mut ae::A_long,
) -> ae::A_Err {
    // SAFETY: the plug-in's out values.
    match (facts(item), unsafe { (fresh(width), fresh(height)) }) {
        (Some(f), (Some(w), Some(h))) => {
            (*w, *h) = (f.size[0] as ae::A_long, f.size[1] as ae::A_long);
            ok()
        }
        _ => bad(),
    }
}

/// AEGP_GetItemPixelAspectRatio.
unsafe extern "C" fn item_pixel_aspect(item: ae::AEGP_ItemH, ratio: *mut ae::A_Ratio) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    unsafe {
        answer(item, ratio, |f| {
            let aspect = crate::host::aspect_ratio(f.pixel_aspect);
            ae::A_Ratio {
                num: aspect.num as ae::A_long,
                den: aspect.den as ae::A_u_long,
            }
        })
    }
}

/// AEGP_GetItemDuration, in the item's frame-rate units: a comp's in whole frames; of a folder
/// and of a still nothing (AE 26.2.1).
unsafe extern "C" fn item_duration(item: ae::AEGP_ItemH, duration: *mut ae::A_Time) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    unsafe {
        answer(item, duration, |f| {
            let [scale, step] = f.frame_rate.map(|n| n.max(1));
            let units = f.duration * f64::from(scale);
            let (value, scale) = match () {
                () if f.folder => (0.0, 600),
                () if f.comp => ((units / f64::from(step)).round() * f64::from(step), scale),
                () if f.duration == 0.0 => (0.0, 1),
                // (A placeholder's.)
                () if f.missing && f.duration.fract() == 0.0 => (f.duration, 1),
                () => (units.round(), scale),
            };
            ae::A_Time {
                value: value as ae::A_long,
                scale: scale as ae::A_u_long,
            }
        })
    }
}

fn implemented(version: i32) -> Vec<(&'static str, Stub)> {
    macro_rules! f {
        ($name:literal, $f:expr, $ty:ty) => {
            ($name, slot!($f, $ty))
        };
    }
    type I = ae::AEGP_ItemH;
    type E = ae::A_Err;
    let mut fns = vec![
        f!(
            "AEGP_GetActiveItem",
            active_item,
            unsafe extern "C" fn(*mut I) -> E
        ),
        f!(
            "AEGP_GetItemType",
            item_type,
            unsafe extern "C" fn(I, *mut ae::AEGP_ItemType) -> E
        ),
        f!(
            "AEGP_GetItemID",
            item_id,
            unsafe extern "C" fn(I, *mut ae::A_long) -> E
        ),
        f!(
            "AEGP_GetItemFlags",
            item_flags,
            unsafe extern "C" fn(I, *mut ae::AEGP_ItemFlags) -> E
        ),
        f!(
            "AEGP_GetItemDimensions",
            item_dimensions,
            unsafe extern "C" fn(I, *mut ae::A_long, *mut ae::A_long) -> E
        ),
        f!(
            "AEGP_GetItemPixelAspectRatio",
            item_pixel_aspect,
            unsafe extern "C" fn(I, *mut ae::A_Ratio) -> E
        ),
        f!(
            "AEGP_GetItemMRUView",
            super::pictures::view,
            unsafe extern "C" fn(I, *mut ae::AEGP_ItemViewP) -> E
        ),
        f!(
            "AEGP_GetItemDuration",
            item_duration,
            unsafe extern "C" fn(I, *mut ae::A_Time) -> E
        ),
    ];
    fns.push(f!(
        "AEGP_RenderNewItemSoundData",
        super::item_sound::of_item_suite,
        unsafe extern "C" fn(
            I,
            *const ae::A_Time,
            *const ae::A_Time,
            *const ae::AEGP_SoundDataFormat,
            *mut ae::AEGP_SoundDataH,
        ) -> E
    ));
    // The project's items (AEGP_ProjectH from the Proj suite).
    fns.push(f!(
        "AEGP_GetFirstProjItem",
        super::project::first_item,
        unsafe extern "C" fn(ae::AEGP_ProjectH, *mut I) -> E
    ));
    fns.push(f!(
        "AEGP_GetNextProjItem",
        super::project::next_item,
        unsafe extern "C" fn(ae::AEGP_ProjectH, I, *mut I) -> E
    ));
    fns.push(f!(
        "AEGP_GetItemParentFolder",
        item_folder,
        unsafe extern "C" fn(I, *mut I) -> E
    ));
    fns.push(f!(
        "AEGP_GetItemLabel",
        item_label,
        unsafe extern "C" fn(I, *mut ae::AEGP_LabelID) -> E
    ));
    fns.push(f!(
        "AEGP_GetNextItem",
        super::project::next_of_all,
        unsafe extern "C" fn(I, *mut I) -> E
    ));
    fns.extend(super::footage::of_items());
    fns.extend(super::library::given(version));
    // Comments became UTF-16 handles in AEGP_ItemSuite9, names in AEGP_ItemSuite8.
    if version >= ae::kAEGPItemSuiteVersion9 as i32 {
        fns.push(f!(
            "AEGP_GetItemComment",
            item_comment,
            unsafe extern "C" fn(I, *mut ae::AEGP_MemHandle) -> E
        ));
    } else {
        fns.push(f!(
            "AEGP_GetItemComment",
            item_comment_old,
            unsafe extern "C" fn(I, ae::A_u_long, *mut c_char) -> E
        ));
        fns.push(f!(
            "AEGP_GetItemCommentLength",
            item_comment_length,
            unsafe extern "C" fn(I, *mut ae::A_u_long) -> E
        ));
    }
    if version >= ae::kAEGPItemSuiteVersion8 as i32 {
        fns.push(f!(
            "AEGP_GetItemName",
            item_name,
            unsafe extern "C" fn(ae::AEGP_PluginID, I, *mut ae::AEGP_MemHandle) -> E
        ));
    } else {
        fns.push(f!(
            "AEGP_GetItemName",
            item_name_old,
            unsafe extern "C" fn(I, *mut c_char) -> E
        ));
    }
    fns
}

static TABLES: Mutex<Vec<(i32, &'static [Stub; STUB_SLOTS])>> = Mutex::new(Vec::new());

/// The suite at `version`: each slot by its function's name in that
/// version (from the SDK's struct; `None` for a version AE never had).
pub(super) fn suite(version: i32) -> Option<*const c_void> {
    by_name(ae::kAEGPItemSuite, version, &implemented(version), &TABLES)
}
