//! The project's items outside of frames, through BAE's scripting: all of them in AE's
//! order, what they are, and what a plug-in changes of them (names, folders, labels,
//! comments, the current time). What After Effects 26.2.1 answers was asked with the
//! examiner (`examples/examiner/library.rs`).

// SDK constants are u32 on macOS and i32 on Windows: casts are uniform.
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_char;

use after_effects_sys as ae;
use serde_json::Value as Json;

use super::items::{Facts, ROOT};
use super::script::{item_handle, item_of};
use super::{Stub, bad, draws, footage, fresh, idle, locked, ok};

type E = ae::A_Err;
type Item = ae::AEGP_ItemH;

fn json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, E> {
    serde_json::from_str(text).map_err(|_| crate::gaps::refused(ae::A_Err_GENERIC as E))
}

/// The ids of the project's items as AE goes through them: by name, what is in a folder
/// after it. (Without the project's own folder.)
pub(super) fn all() -> Result<Vec<u32>, E> {
    let source = "(function () { var out = []; function walk(f) { var all = [], i; \
        for (i = 1; i <= f.numItems; i++) all.push([String(f.item(i).name).toLowerCase(), i]); \
        all.sort(function (a, b) { return a[0] < b[0] ? -1 : (a[0] > b[0] ? 1 : a[1] - b[1]); }); \
        for (i = 0; i < all.length; i++) { var it = f.item(all[i][1]); out.push(it.id); \
        if (it instanceof FolderItem) walk(it); } } walk(app.project.rootFolder); \
        return '[' + out.join(',') + ']'; })()";
    json(&idle::run(source)?)
}

/// What item `id` is.
pub(super) fn facts(id: u32) -> Option<Facts> {
    let source = format!(
        "(function () {{ {} var i = app.project.itemByID({id}); if (!i) return ''; \
         function sound(i) {{ if (!(i instanceof CompItem)) return !!i.hasAudio; \
         for (var k = 1; k <= i.numLayers; k++) if (i.layer(k).hasAudio) return true; return false; }} \
         var folder = i instanceof FolderItem, up = i.parentFolder, root = app.project.rootFolder; \
         return j([folder ? 'folder' : (i instanceof CompItem ? 'comp' : 'footage'), i.name, i.width || 0, i.height || 0, \
         i.duration || 0, i.frameRate || 0, i.pixelAspect || 1, !!i.hasVideo, sound(i), i.label, i.comment, \
         up && up.name !== undefined && !(up._p === root._p) ? up.id : 0, !!i.selected, !!i.footageMissing, \
         !!i.proxySource, !!i.useProxy, i.time || 0]); }})()",
        idle::TO_JSON
    );
    let said = idle::run(&source).ok().filter(|s| !s.is_empty())?;
    let f: Vec<Json> = json(&said).ok()?;
    let number = |i: usize| f.get(i).and_then(Json::as_f64).unwrap_or(0.0);
    let on = |i: usize| f.get(i).and_then(Json::as_bool).unwrap_or(false);
    let text = |i: usize| f.get(i).and_then(Json::as_str).unwrap_or_default();
    Some(Facts {
        id,
        comp: text(0) == "comp",
        folder: text(0) == "folder",
        name: text(1).to_owned(),
        size: [number(2) as u32, number(3) as u32],
        duration: number(4),
        frame_rate: idle::ratio(number(5)),
        pixel_aspect: number(6),
        has_video: on(7),
        has_audio: on(8),
        label: number(9) as i32,
        comment: text(10).to_owned(),
        parent: number(11) as u32,
        selected: on(12),
        missing: on(13),
        proxied: on(14),
        uses_proxy: on(15),
        time: number(16),
    })
}

/// Runs the ExtendScript `body` with `i` the item: what it returns. AE refuses changes
/// while it draws.
fn change(item: Item, body: &str) -> Result<String, E> {
    if draws() {
        return Err(locked());
    }
    let there = item_of(item).filter(|(id, _)| *id != ROOT);
    let (id, _) = there.ok_or_else(bad)?;
    idle::run(&format!(
        "(function () {{ var i = app.project.itemByID({id}); if (!i) throw new Error('the item is gone'); {body} }})()"
    ))
}

fn done(result: Result<String, E>) -> E {
    result.map_or_else(|e| e, |_| ok())
}

/// The plug-in's text as a literal of a script.
///
/// # Safety
/// `text` is null or a NUL-terminated text: UTF-16, or (`WIDE` false) the system's.
unsafe fn literal<const WIDE: bool>(text: *const std::ffi::c_void) -> Option<String> {
    // SAFETY: as the caller accepts.
    unsafe { idle::name(text, WIDE) }.map(|t| idle::quoted(&t))
}

type Text = *const std::ffi::c_void;

/// AEGP_SetItemName, UTF-16 since version 8 of the bindings' structs.
unsafe extern "C" fn set_name<const WIDE: bool>(item: Item, name: Text) -> E {
    // SAFETY: the plug-in's text.
    match unsafe { literal::<WIDE>(name) } {
        Some(name) => done(change(item, &format!("i.name = {name};"))),
        None => bad(),
    }
}

/// AEGP_SetItemComment.
unsafe extern "C" fn set_comment<const WIDE: bool>(item: Item, comment: Text) -> E {
    // SAFETY: the plug-in's text.
    match unsafe { literal::<WIDE>(comment) } {
        Some(text) => done(change(item, &format!("i.comment = {text};"))),
        None => bad(),
    }
}

/// AEGP_SetItemLabel.
unsafe extern "C" fn set_label(item: Item, label: ae::AEGP_LabelID) -> E {
    let label = label as i32;
    if !(0..=16).contains(&label) {
        return bad();
    }
    done(change(item, &format!("i.label = {label};")))
}

/// AEGP_SetItemParentFolder.
unsafe extern "C" fn set_folder(item: Item, into: Item) -> E {
    match footage::folder(into) {
        Some(folder) => done(change(item, &format!("i.parentFolder = {folder};"))),
        None => bad(),
    }
}

/// AEGP_SelectItem.
unsafe extern "C" fn select(item: Item, on: ae::A_Boolean, alone: ae::A_Boolean) -> E {
    let others = match alone {
        0 => "",
        _ => {
            "var s = app.project.selection; for (var k = 0; k < s.length; k++) s[k].selected = false;"
        }
    };
    done(change(item, &format!("{others} i.selected = {};", on != 0)))
}

/// AEGP_IsItemSelected.
unsafe extern "C" fn is_selected(item: Item, out: *mut ae::A_Boolean) -> E {
    // SAFETY: the plug-in's out value.
    unsafe { super::items::answer(item, out, |f| f.selected.into()) }
}

/// AEGP_SetItemUseProxy.
unsafe extern "C" fn use_proxy(item: Item, on: ae::A_Boolean) -> E {
    done(change(item, &format!("i.useProxy = {};", on != 0)))
}

/// AEGP_DeleteItem.
unsafe extern "C" fn delete(item: Item) -> E {
    done(change(item, "i.remove();"))
}

/// AEGP_CreateNewFolder: in the project's own folder without another.
unsafe extern "C" fn new_folder<const WIDE: bool>(name: Text, into: Item, out: *mut Item) -> E {
    if draws() {
        return locked();
    }
    // SAFETY: the plug-in's text.
    let (Some(name), Some(into)) = (unsafe { literal::<WIDE>(name) }, footage::folder(into)) else {
        return bad();
    };
    let source = format!(
        "(function () {{ var f = app.project.items.addFolder({name}); f.parentFolder = {into}; return String(f.id); }})()"
    );
    let made = idle::run(&source).and_then(|id| json::<u32>(id.trim()));
    // SAFETY: the plug-in's out value.
    match (made, unsafe { fresh(out) }) {
        (Ok(id), Some(out)) => {
            *out = item_handle(id);
            ok()
        }
        (Err(e), _) => e,
        _ => bad(),
    }
}

/// AEGP_GetItemCurrentTime: of a comp in its own units; nothing moves in a still.
unsafe extern "C" fn current_time(item: Item, out: *mut ae::A_Time) -> E {
    // SAFETY: the plug-in's out value.
    unsafe {
        super::items::answer(item, out, |f| {
            let scale = match (f.folder, f.duration > 0.0) {
                (true, _) => 600,
                (_, true) => f.frame_rate[0].max(1),
                _ => 1,
            };
            ae::A_Time {
                value: (f.time * f64::from(scale)).round() as ae::A_long,
                scale: scale as ae::A_u_long,
            }
        })
    }
}

/// AEGP_SetItemCurrentTime.
unsafe extern "C" fn set_current_time(item: Item, to: *const ae::A_Time) -> E {
    // SAFETY: the plug-in's time.
    let Some(t) = (unsafe { to.as_ref() }).filter(|t| t.scale != 0) else {
        return bad();
    };
    let seconds = f64::from(t.value) / f64::from(t.scale);
    done(change(item, &format!("i.time = {seconds};")))
}

/// AEGP_GetTypeName, in English.
unsafe extern "C" fn type_name(kind: ae::AEGP_ItemType, out: *mut c_char) -> E {
    if out.is_null() {
        return bad();
    }
    let name = match kind as i32 {
        1 => c"Folder",
        2 => c"Composition",
        3 => c"Solid",
        4 => c"Footage",
        _ => {
            // SAFETY: the plug-in's buffer of AEGP_MAX_TYPE_NAME_SIZE bytes.
            unsafe { *out = 0 };
            return crate::gaps::refused(ae::A_Err_GENERIC as E);
        }
    };
    let bytes = name.to_bytes_with_nul();
    // SAFETY: as above.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), out, bytes.len()) };
    ok()
}

/// The functions of the Item suite that are here.
pub(super) fn given(version: i32) -> Vec<(&'static str, Stub)> {
    type Is = ae::A_Boolean;
    type Time = ae::A_Time;
    macro_rules! f {
        ($name:literal, $f:expr $(, $t:ty)*) => {
            ($name, slot!($f, unsafe extern "C" fn($($t),*) -> E))
        };
    }
    #[rustfmt::skip]
    let mut fns = vec![
        f!("AEGP_IsItemSelected", is_selected, Item, *mut Is),
        f!("AEGP_SelectItem", select, Item, Is, Is),
        f!("AEGP_GetTypeName", type_name, ae::AEGP_ItemType, *mut c_char),
        f!("AEGP_SetItemUseProxy", use_proxy, Item, Is),
        f!("AEGP_SetItemParentFolder", set_folder, Item, Item),
        f!("AEGP_GetItemCurrentTime", current_time, Item, *mut Time),
        f!("AEGP_SetItemCurrentTime", set_current_time, Item, *const Time),
        f!("AEGP_DeleteItem", delete, Item),
        f!("AEGP_SetItemLabel", set_label, Item, ae::AEGP_LabelID),
    ];
    #[rustfmt::skip]
    let named = match version >= ae::kAEGPItemSuiteVersion8 as i32 {
        true => [
            f!("AEGP_SetItemName", set_name::<true>, Item, Text),
            f!("AEGP_CreateNewFolder", new_folder::<true>, Text, Item, *mut Item),
        ],
        false => [
            f!("AEGP_SetItemName", set_name::<false>, Item, Text),
            f!("AEGP_CreateNewFolder", new_folder::<false>, Text, Item, *mut Item),
        ],
    };
    fns.extend(named);
    // (Comments became UTF-16 one version later than names.)
    fns.push(match version >= ae::kAEGPItemSuiteVersion9 as i32 {
        true => f!("AEGP_SetItemComment", set_comment::<true>, Item, Text),
        false => f!("AEGP_SetItemComment", set_comment::<false>, Item, Text),
    });
    fns
}
