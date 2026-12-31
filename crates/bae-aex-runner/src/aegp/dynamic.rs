//! The AEGP Dynamic Stream suite, every version by name: the property
//! trees of the comp's layers as BAE sent them with the frame
//! ([`bae_aex_host::ipc::CompLayer::tree`]). A plug-in that walks a layer
//! BAE sent no tree for makes the frame render again with the trees
//! (BAE learns the plug-in walks layers). In idle time and while the user
//! works with the plug-in any layer's tree is there, and changed through
//! BAE's scripting ([`super::scene`]); while a frame is drawn that is
//! refused, as AE does.

// SDK constants are u32 on macOS and i32 on Windows: casts are uniform.
#![allow(clippy::unnecessary_cast)]

use std::ffi::{CStr, c_char};
use std::sync::Mutex;

use after_effects_sys as ae;
use bae_aex_host::ipc::{LayerDetail, StreamGroup};

use super::streams::{StreamRef, new_stream, on_stream, stream};
use super::{STUB_SLOTS, Stub, bad, by_name, draws, fresh, idle, locked, ok, scene};
use crate::host::tree::{HIDDEN_TOO, TreeEntry};
use crate::host::{FrameCall, When, running};

/// # Safety
/// Called while the plug-in runs a command.
unsafe fn frame<'a>() -> Option<&'a mut FrameCall> {
    // SAFETY: as the caller accepts.
    unsafe { running() }?.frame.as_mut()
}

/// The tree of layer `layer` in `frame`.
pub(super) fn tree(frame: &FrameCall, layer: u32) -> Option<&[TreeEntry]> {
    frame.slot(layer).map(crate::host::CompSlot::entries)
}

/// Node `index` of layer `layer`'s tree.
pub(super) fn entry(frame: &FrameCall, layer: u32, index: u32) -> Option<&TreeEntry> {
    tree(frame, layer)?.get(index as usize)
}

/// The tree node a stream handle is.
///
/// # Safety
/// Called while the plug-in runs a command; `h` is null or a stream the
/// runner gave out.
unsafe fn node<'a>(h: ae::AEGP_StreamRefH) -> Option<(&'a TreeEntry, u32, u32)> {
    // SAFETY: as the caller accepts.
    let StreamRef::Tree { layer, index } = (unsafe { stream(h) })? else {
        return None;
    };
    // SAFETY: as the caller accepts.
    let frame = unsafe { scene::frame_of(layer) }?;
    Some((entry(frame, layer, index)?, layer, index))
}

/// The tree node a stream handle is, that of one of the effect's own parameters too: AE's
/// streams are all in the tree (Stardust finds its place among its layer's effects so).
///
/// # Safety
/// As [`node`].
unsafe fn placed<'a>(h: ae::AEGP_StreamRefH) -> Option<(&'a TreeEntry, u32, u32)> {
    // SAFETY: as the caller accepts.
    let (known, s) = unsafe { (node(h), stream(h)?) };
    let StreamRef::Param(i) = s else {
        return known;
    };
    // SAFETY: as above.
    let frame = unsafe { frame()? };
    let layer = frame.when.layer.id;
    if tree(frame, layer).is_none_or(<[TreeEntry]>::is_empty) {
        frame.want_layers(LayerDetail::Trees);
        return None;
    }
    let index = parameter_node(frame, layer, frame.place?, i)?;
    Some((entry(frame, layer, index)?, layer, index))
}

/// Parameter `i` (0 the layer it is on) of effect `effect` of `layer`, in the layer's tree.
pub(super) fn parameter_node(frame: &FrameCall, layer: u32, effect: u32, i: usize) -> Option<u32> {
    let effect = effect_node(frame, layer, effect)?;
    let params = parameter_count(effect);
    effect.children.get(..params)?.get(i).copied()
}

/// Effect `effect` of `layer` in the layer's tree.
pub(super) fn effect_node(frame: &FrameCall, layer: u32, effect: u32) -> Option<&TreeEntry> {
    let tree = tree(frame, layer)?;
    let mut groups = tree.first()?.children.iter().map(|c| &tree[*c as usize]);
    let effects = groups.find(|g| g.match_name == *"ADBE Effect Parade")?;
    let effect = *effects.children.get(effect as usize)?;
    Some(&tree[effect as usize])
}

/// How many parameters the effect has, the layer it is on among them.
pub(super) fn parameter_count(effect: &TreeEntry) -> usize {
    let ending = crate::host::tree::effect_ending();
    effect.children.len().saturating_sub(ending)
}

/// Writes `v` to the plug-in's out value.
///
/// # Safety
/// `out` is null or the plug-in's out value.
unsafe fn put<T>(out: *mut T, v: T) -> ae::A_Err {
    // SAFETY: as the caller accepts.
    match unsafe { fresh(out) } {
        Some(out) => {
            *out = v;
            ok()
        }
        None => bad(),
    }
}

/// AEGP_GetNewStreamRefForLayer: the layer's root group.
unsafe extern "C" fn for_layer(
    _: ae::AEGP_PluginID,
    layer: ae::AEGP_LayerH,
    out: *mut ae::AEGP_StreamRefH,
) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    let _ = unsafe { fresh(out) };
    // SAFETY: layer handles are `When`s first.
    let Some(when) = (unsafe { layer.cast::<When>().as_ref() }) else {
        return bad();
    };
    let id = when.layer.id;
    // SAFETY: called in a command or an idle hook.
    let Some(frame) = (unsafe { scene::frame_of(id) }) else {
        return bad();
    };
    if tree(frame, id).is_none_or(<[TreeEntry]>::is_empty) {
        frame.want_layers(LayerDetail::Trees);
        return crate::gaps::refused(ae::A_Err_GENERIC as ae::A_Err);
    }
    // SAFETY: the plug-in's out value.
    unsafe {
        put(
            out,
            new_stream(StreamRef::Tree {
                layer: id,
                index: 0,
            }),
        )
    }
}

/// AEGP_GetStreamDepth: 0 for the layer, 1 for its groups …
unsafe extern "C" fn depth(h: ae::AEGP_StreamRefH, out: *mut ae::A_long) -> ae::A_Err {
    // SAFETY: called in a command; the plug-in's handle.
    let Some((_, layer, mut index)) = (unsafe { placed(h) }) else {
        return bad();
    };
    // SAFETY: as above.
    let Some(tree) = (unsafe { scene::frame_of(layer) }).and_then(|f| tree(f, layer)) else {
        return bad();
    };
    let mut d = 0;
    while let Some(parent) = tree[index as usize].parent {
        (d, index) = (d + 1, parent);
    }
    // SAFETY: the plug-in's out value.
    unsafe { put(out, d) }
}

/// AEGP_GetStreamGroupingType.
unsafe extern "C" fn grouping(
    h: ae::AEGP_StreamRefH,
    out: *mut ae::AEGP_StreamGroupingType,
) -> ae::A_Err {
    // SAFETY: called in a command; the plug-in's handle.
    let kind = match unsafe { node(h) } {
        Some((e, ..)) => match e.group {
            StreamGroup::Leaf => ae::AEGP_StreamGroupingType_LEAF,
            StreamGroup::Named => ae::AEGP_StreamGroupingType_NAMED_GROUP,
            StreamGroup::Indexed => ae::AEGP_StreamGroupingType_INDEXED_GROUP,
        },
        // Effect parameter, layer and mask streams are properties.
        // SAFETY: as above.
        None if unsafe { stream(h) }.is_some() => ae::AEGP_StreamGroupingType_LEAF,
        None => return bad(),
    };
    // SAFETY: the plug-in's out value.
    unsafe { put(out, kind as ae::AEGP_StreamGroupingType) }
}

/// AEGP_GetNumStreamsInGroup.
unsafe extern "C" fn count(h: ae::AEGP_StreamRefH, out: *mut ae::A_long) -> ae::A_Err {
    // SAFETY: called in a command; the plug-in's handle and out value.
    match unsafe { node(h) } {
        // SAFETY: the plug-in's out value.
        Some((e, ..)) if e.group != StreamGroup::Leaf => unsafe {
            put(out, e.children.len() as ae::A_long)
        },
        _ => bad(),
    }
}

/// AEGP_GetDynamicStreamFlags: every stream has its eye. Effect parameters have
/// mutable UI flags; while a frame renders they are as they were set up.
unsafe extern "C" fn flags(h: ae::AEGP_StreamRefH, out: *mut ae::AEGP_DynStreamFlags) -> ae::A_Err {
    // SAFETY: this stream belongs to the running command.
    if let Some((hidden, disabled)) = unsafe { shown(h) } {
        let mut flags = ae::AEGP_DynStreamFlag_ACTIVE_EYEBALL as u32;
        if hidden {
            flags |= ae::AEGP_DynStreamFlag_HIDDEN as u32 | HIDDEN_TOO;
        }
        if disabled {
            flags |= ae::AEGP_DynStreamFlag_DISABLED as u32;
        }
        // SAFETY: the plug-in's out value.
        return unsafe { put(out, flags as _) };
    }
    // SAFETY: called in a command; the plug-in's handle and out value.
    match unsafe { node(h) } {
        // SAFETY: the plug-in's out value.
        Some((e, ..)) => unsafe { put(out, e.flags as _) },
        None => bad(),
    }
}

/// AEGP_GetNewStreamRefByIndex.
unsafe extern "C" fn by_index(
    _: ae::AEGP_PluginID,
    parent: ae::AEGP_StreamRefH,
    index: ae::A_long,
    out: *mut ae::AEGP_StreamRefH,
) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    let _ = unsafe { fresh(out) };
    // SAFETY: called in a command; the plug-in's handle and out value.
    let Some((e, layer, _)) = (unsafe { node(parent) }) else {
        return bad();
    };
    match usize::try_from(index).ok().and_then(|i| e.children.get(i)) {
        // SAFETY: as above.
        Some(&child) => unsafe {
            put(
                out,
                new_stream(StreamRef::Tree {
                    layer,
                    index: child,
                }),
            )
        },
        None => bad(),
    }
}

/// AEGP_GetNewStreamRefByMatchname: the group's member with that match
/// name (AE errs without one).
unsafe extern "C" fn by_match_name(
    _: ae::AEGP_PluginID,
    parent: ae::AEGP_StreamRefH,
    name: *const c_char,
    out: *mut ae::AEGP_StreamRefH,
) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    let _ = unsafe { fresh(out) };
    // SAFETY: called in a command; the plug-in's handle and NUL-terminated
    // name.
    let (Some((e, layer, _)), false) = (unsafe { node(parent) }, name.is_null()) else {
        return bad();
    };
    // SAFETY: as above.
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    // SAFETY: as above.
    let Some(tree) = (unsafe { scene::frame_of(layer) }).and_then(|f| tree(f, layer)) else {
        return bad();
    };
    let found = e
        .children
        .iter()
        .copied()
        .find(|&c| tree[c as usize].match_name == *name);
    match found {
        // SAFETY: the plug-in's out value.
        Some(child) => unsafe {
            put(
                out,
                new_stream(StreamRef::Tree {
                    layer,
                    index: child,
                }),
            )
        },
        None => bad(),
    }
}

/// AEGP_GetMatchName: into the plug-in's AEGP_MAX_STREAM_MATCH_NAME_SIZE
/// buffer.
unsafe extern "C" fn match_name(h: ae::AEGP_StreamRefH, out: *mut c_char) -> ae::A_Err {
    // SAFETY: called in a command; the plug-in's handle.
    let (Some((e, ..)), false) = (unsafe { placed(h) }, out.is_null()) else {
        return bad();
    };
    let bytes = e.match_name.as_bytes();
    let n = bytes
        .len()
        .min(ae::AEGP_MAX_STREAM_MATCH_NAME_SIZE as usize - 1);
    // SAFETY: the plug-in's buffer holds the SDK's size.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), out, n);
        *out.add(n) = 0;
    }
    ok()
}

/// AEGP_GetNewParentStreamRef: null for the layer's root.
unsafe extern "C" fn parent(
    _: ae::AEGP_PluginID,
    h: ae::AEGP_StreamRefH,
    out: *mut ae::AEGP_StreamRefH,
) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    let _ = unsafe { fresh(out) };
    // SAFETY: called in a command; the plug-in's handle and out value.
    match unsafe { placed(h) } {
        Some((e, layer, _)) => {
            let up = e.parent.map_or(std::ptr::null_mut(), |p| {
                new_stream(StreamRef::Tree { layer, index: p })
            });
            // SAFETY: as above.
            unsafe { put(out, up) }
        }
        None => bad(),
    }
}

/// AEGP_GetStreamIndexInParent: of a member of an indexed group; AE (26.2.1) says error 3
/// for others, and 0.
unsafe extern "C" fn index_in_parent(h: ae::AEGP_StreamRefH, out: *mut ae::A_long) -> ae::A_Err {
    // SAFETY: called in a command; the plug-in's handle.
    let Some((e, layer, index)) = (unsafe { placed(h) }) else {
        return bad();
    };
    // SAFETY: as above.
    let siblings = e
        .parent
        .and_then(|p| unsafe { scene::frame_of(layer) }.and_then(|f| entry(f, layer, p)));
    if siblings.is_none_or(|p| p.group != StreamGroup::Indexed) {
        // SAFETY: the plug-in's out value.
        unsafe { put(out, 0) };
        return crate::gaps::refused(ae::A_Err_PARAMETER as ae::A_Err);
    }
    match siblings.and_then(|p| p.children.iter().position(|&c| c == index)) {
        // SAFETY: the plug-in's out value.
        Some(i) => unsafe { put(out, i as ae::A_long) },
        None => bad(),
    }
}

/// AEGP_GetStreamIsModified: not as in a new layer.
unsafe extern "C" fn is_modified(h: ae::AEGP_StreamRefH, out: *mut ae::A_Boolean) -> ae::A_Err {
    // SAFETY: called in a command; the plug-in's handle and out value.
    match unsafe { node(h) } {
        // SAFETY: the plug-in's out value.
        Some((e, ..)) => unsafe { put(out, e.modified.into()) },
        None => bad(),
    }
}

/// The ASCII name at `name`.
///
/// # Safety
/// It is null or ends in NUL.
unsafe fn named(name: *const c_char) -> Option<String> {
    // SAFETY: as the caller accepts.
    let name = (!name.is_null()).then(|| unsafe { CStr::from_ptr(name) })?;
    Some(name.to_string_lossy().into_owned())
}

/// Runs the ExtendScript `body` with `p` the property (or group) stream `h` is: what it
/// returns. Refused while a frame is drawn.
///
/// # Safety
/// `h` is null or a stream the plug-in has; called in a command or an idle hook.
unsafe fn on(h: ae::AEGP_StreamRefH, body: &str) -> Result<String, ae::A_Err> {
    if draws() {
        return Err(locked());
    }
    // SAFETY: as the caller accepts.
    let s = unsafe { stream(h) }.ok_or_else(bad)?;
    on_stream(s, body)
}

/// [`on`], for what says a place in the group: a number.
///
/// # Safety
/// As [`on`].
unsafe fn place_of(h: ae::AEGP_StreamRefH, body: &str) -> Result<u32, ae::A_Err> {
    // SAFETY: as the caller accepts.
    let said = unsafe { on(h, body) }?;
    said.trim().parse().map_err(|_| bad())
}

/// Whether stream `h` is a group whose members count: AE (26.2.1) adds to no other.
///
/// # Safety
/// As [`on`].
unsafe fn counts(h: ae::AEGP_StreamRefH) -> bool {
    // SAFETY: as the caller accepts.
    unsafe { node(h) }.is_some_and(|(e, ..)| e.group == StreamGroup::Indexed)
}

/// AEGP_CanAddStream: never while a frame is drawn.
unsafe extern "C" fn can_add(
    group: ae::AEGP_StreamRefH,
    name: *const c_char,
    out: *mut ae::A_Boolean,
) -> ae::A_Err {
    // SAFETY: the plug-in's stream and out value.
    if draws() || !unsafe { counts(group) } {
        // SAFETY: as above.
        return unsafe { put(out, 0) };
    }
    // SAFETY: the plug-in's name.
    let Some(name) = (unsafe { named(name) }) else {
        return bad();
    };
    let body = format!(
        "return String(!!p.canAddProperty({}));",
        idle::quoted(&name)
    );
    // SAFETY: the plug-in's stream.
    match unsafe { on(group, &body) } {
        // SAFETY: the plug-in's out value.
        Ok(text) => unsafe { put(out, (text.trim() == "true").into()) },
        Err(e) => e,
    }
}

/// AEGP_AddStream: a member of an indexed group.
unsafe extern "C" fn add(
    _: ae::AEGP_PluginID,
    group: ae::AEGP_StreamRefH,
    name: *const c_char,
    out: *mut ae::AEGP_StreamRefH,
) -> ae::A_Err {
    // SAFETY: the plug-in's out value (or null) and name.
    let (out, name) = unsafe { (fresh(out), named(name)) };
    let Some(name) = name else { return bad() };
    // SAFETY: the plug-in's stream.
    if !draws() && !unsafe { counts(group) } {
        return bad();
    }
    let body = format!(
        "return String(p.addProperty({}).propertyIndex - 1);",
        idle::quoted(&name)
    );
    // SAFETY: the plug-in's stream.
    let place = match unsafe { place_of(group, &body) } {
        Ok(place) => place,
        Err(e) => return e,
    };
    let Some(out) = out else { return ok() };
    // SAFETY: as above.
    let Some((group, layer, _)) = (unsafe { node(group) }) else {
        return bad();
    };
    // SAFETY: as above.
    let tree = unsafe { scene::frame_of(layer) }.and_then(|f| tree(f, layer));
    let there = |c: &&u32| tree.is_some_and(|t| t[**c as usize].match_name == *name.as_str());
    let at = group.children.get(place as usize).filter(there);
    match at.or_else(|| group.children.iter().rfind(there)) {
        Some(&index) => {
            *out = new_stream(StreamRef::Tree { layer, index });
            ok()
        }
        None => bad(),
    }
}

/// AEGP_DeleteStream.
unsafe extern "C" fn delete(h: ae::AEGP_StreamRefH) -> ae::A_Err {
    // SAFETY: the plug-in's stream.
    let (done, node) = unsafe { (on(h, "p.remove();"), super::streams::node(h)) };
    if let Err(e) = done {
        return e;
    }
    if let Some((node, (_, at))) = node.and_then(|n| Some((n, scene::place(n)?))) {
        scene::taken(node, at as u32);
    }
    ok()
}

/// AEGP_ReorderStream.
unsafe extern "C" fn reorder(h: ae::AEGP_StreamRefH, to: ae::A_long) -> ae::A_Err {
    let Ok(to) = u32::try_from(to) else {
        return bad();
    };
    // SAFETY: the plug-in's stream.
    let (done, node) = unsafe {
        let body = format!("p.moveTo({});", to + 1);
        (on(h, &body), super::streams::node(h))
    };
    if let Err(e) = done {
        return e;
    }
    if let Some((node, (_, from))) = node.and_then(|n| Some((n, scene::place(n)?))) {
        scene::carried(node, from as u32, to);
    }
    ok()
}

/// AEGP_DuplicateStream: the copy's place.
unsafe extern "C" fn duplicate(
    _: ae::AEGP_PluginID,
    h: ae::AEGP_StreamRefH,
    out: *mut ae::A_long,
) -> ae::A_Err {
    // SAFETY: the plug-in's stream.
    let made = unsafe { place_of(h, "return String(p.duplicate().propertyIndex - 1);") };
    let place = match made {
        Ok(place) => place,
        Err(e) => return e,
    };
    // SAFETY: the plug-in's stream and out value (or null).
    unsafe {
        if let Some(node) = super::streams::node(h) {
            scene::put_in(node, place);
        }
        if let Some(out) = fresh(out) {
            *out = place as ae::A_long;
        }
    }
    ok()
}

/// AEGP_GetNewStreamRefForMask.
unsafe extern "C" fn for_mask(
    _: ae::AEGP_PluginID,
    mask: ae::AEGP_MaskRefH,
    out: *mut ae::AEGP_StreamRefH,
) -> ae::A_Err {
    // SAFETY: the plug-in's mask and out value.
    match unsafe { (super::masks::property(mask, None), fresh(out)) } {
        (Some(s), Some(out)) => {
            *out = new_stream(s);
            ok()
        }
        _ => bad(),
    }
}

/// How the parts of a separated position are called in the tree.
const PARTS: [&str; 3] = ["ADBE Position_0", "ADBE Position_1", "ADBE Position_2"];

/// The streams with parts of their own: a layer's position (AEGP_IsSeparationLeader), and the
/// parts (AEGP_IsSeparationFollower, `PART`). AE (26.2.1) says error 3 of a group.
unsafe extern "C" fn separates<const PART: bool>(
    h: ae::AEGP_StreamRefH,
    out: *mut ae::A_Boolean,
) -> ae::A_Err {
    // SAFETY: called in a command; the plug-in's handle.
    let name = unsafe { placed(h) }.map(|(e, ..)| &e.match_name);
    // SAFETY: as above.
    let layers = matches!(
        unsafe { stream(h) },
        Some(StreamRef::Layer { which: 1, .. })
    );
    // SAFETY: as above.
    if unsafe { node(h) }.is_some_and(|(e, ..)| e.group != StreamGroup::Leaf) {
        return crate::gaps::refused(ae::A_Err_PARAMETER as ae::A_Err);
    }
    let is = match name {
        Some(name) if PART => PARTS.iter().any(|p| *name == *p),
        Some(name) => *name == *"ADBE Position",
        // SAFETY: as above.
        None if unsafe { stream(h) }.is_some() => layers && !PART,
        None => return bad(),
    };
    // SAFETY: the plug-in's out value.
    unsafe { put(out, is.into()) }
}

/// The layer of position `h`, and its parts in the layer's tree.
///
/// # Safety
/// `h` is null or a stream the plug-in has; called in a command or an idle hook.
unsafe fn parts(h: ae::AEGP_StreamRefH) -> Option<(u32, [u32; 3])> {
    // SAFETY: as the caller accepts.
    let (stream, node) = unsafe { (stream(h)?, node(h)) };
    let place = node.is_some_and(|(e, ..)| e.match_name == *"ADBE Position");
    let layer = match stream {
        StreamRef::Layer { layer, which: 1 } => layer,
        StreamRef::Tree { layer, .. } if place => layer,
        _ => return None,
    };
    // SAFETY: as the caller accepts.
    let tree = tree(unsafe { scene::frame_of(layer) }?, layer)?;
    let part = |name: &str| tree.iter().position(|e| e.match_name == *name);
    let [x, y, z] = PARTS.map(part);
    Some((layer, [x? as u32, y? as u32, z? as u32]))
}

/// AEGP_AreDimensionsSeparated.
unsafe extern "C" fn separated(h: ae::AEGP_StreamRefH, out: *mut ae::A_Boolean) -> ae::A_Err {
    let is = match draws() {
        // SAFETY: called in a command; the plug-in's handle.
        true => unsafe { parts(h) }.and_then(|(layer, [x, ..])| {
            // SAFETY: as above.
            let part = entry(unsafe { frame() }?, layer, x)?;
            // (The parts of one that is whole are hidden.)
            Some(part.flags & ae::AEGP_DynStreamFlag_HIDDEN as u32 == 0)
        }),
        // SAFETY: as above.
        false => match unsafe { on(h, "return String(p.dimensionsSeparated === true);") } {
            Ok(text) => Some(text.trim() == "true"),
            Err(e) => return e,
        },
    };
    match is {
        // SAFETY: the plug-in's out value.
        Some(is) => unsafe { put(out, is.into()) },
        None => bad(),
    }
}

/// AEGP_SetDimensionsSeparated.
unsafe extern "C" fn separate(h: ae::AEGP_StreamRefH, apart: ae::A_Boolean) -> ae::A_Err {
    let body = format!("p.dimensionsSeparated = {};", apart != 0);
    // SAFETY: the plug-in's stream.
    unsafe { on(h, &body) }.map_or_else(|e| e, |_| ok())
}

/// AEGP_GetSeparationFollower: 0 for X, 1 for Y, 2 for Z.
unsafe extern "C" fn follower(
    h: ae::AEGP_StreamRefH,
    dimension: ae::A_short,
    out: *mut ae::AEGP_StreamRefH,
) -> ae::A_Err {
    // SAFETY: the plug-in's stream and out value.
    let (parts, out) = unsafe { (parts(h), fresh(out)) };
    let part = parts.and_then(|(layer, parts)| {
        let index = *parts.get(usize::try_from(dimension).ok()?)?;
        Some(StreamRef::Tree { layer, index })
    });
    match (part, out) {
        (Some(part), Some(out)) => {
            *out = new_stream(part);
            ok()
        }
        _ => bad(),
    }
}

/// AEGP_GetSeparationLeader.
unsafe extern "C" fn leader(h: ae::AEGP_StreamRefH, out: *mut ae::AEGP_StreamRefH) -> ae::A_Err {
    // SAFETY: called in a command; the plug-in's stream and out value.
    let (node, out) = unsafe { (node(h), fresh(out)) };
    let part = node.filter(|(e, ..)| PARTS.iter().any(|p| e.match_name == *p));
    let whole = part.and_then(|(_, layer, _)| {
        // SAFETY: as above.
        let tree = tree(unsafe { scene::frame_of(layer) }?, layer)?;
        let index = tree.iter().position(|e| e.match_name == *"ADBE Position")?;
        Some(StreamRef::Tree {
            layer,
            index: index as u32,
        })
    });
    match (whole, out) {
        (Some(whole), Some(out)) => {
            *out = new_stream(whole);
            ok()
        }
        _ => bad(),
    }
}

/// AEGP_GetSeparationDimension.
unsafe extern "C" fn dimension(h: ae::AEGP_StreamRefH, out: *mut ae::A_short) -> ae::A_Err {
    // SAFETY: called in a command; the plug-in's stream.
    let node = unsafe { node(h) };
    let part = node.and_then(|(e, ..)| PARTS.iter().position(|p| e.match_name == *p));
    match part {
        // SAFETY: the plug-in's out value.
        Some(part) => unsafe { put(out, part as ae::A_short) },
        None => bad(),
    }
}

/// # Safety
/// The handle is live in this command. Do not retain the reference across callbacks.
unsafe fn parameter<'a>(h: ae::AEGP_StreamRefH) -> Option<&'a mut bae_aex_host::ipc::ParamUi> {
    // SAFETY: the caller supplies the plug-in's live stream.
    let StreamRef::Param(i) = (unsafe { stream(h) })? else {
        return None;
    };
    // SAFETY: runs on the command thread.
    crate::host::dialog::control(unsafe { running() }?, i)
}

/// Whether the layer property whose stream `h` is is a group or has no value, and
/// whether it varies.
///
/// # Safety
/// As [`parameter`].
pub(super) unsafe fn leaf(h: ae::AEGP_StreamRefH) -> Option<(bool, bool)> {
    // SAFETY: as the caller accepts.
    let (node, ..) = unsafe { node(h) }?;
    let empty = node.kind == bae_aex_host::ipc::StreamKind::NoData;
    Some((empty, node.animated))
}

/// Whether the effect parameter whose stream `h` is is hidden, and disabled.
///
/// # Safety
/// As [`parameter`].
unsafe fn shown(h: ae::AEGP_StreamRefH) -> Option<(bool, bool)> {
    // SAFETY: as the caller accepts.
    if let Some(u) = unsafe { parameter(h) } {
        return Some((u.hidden, u.disabled));
    }
    // SAFETY: the caller supplies the plug-in's live stream, in a command.
    let (StreamRef::Param(i), call) = (unsafe { stream(h) }?, unsafe { running() }?) else {
        return None;
    };
    let def = call.frame.as_ref()?.defs.get(i)?;
    let is = |flag: i64| i64::from(def.ui_flags) & flag != 0;
    let (hidden, disabled) = (ae::PF_PUI_INVISIBLE as i64, ae::PF_PUI_DISABLED as i64);
    Some((is(hidden), is(disabled)))
}

unsafe extern "C" fn set_flag(
    h: ae::AEGP_StreamRefH,
    flag: ae::AEGP_DynStreamFlags,
    _: ae::A_Boolean,
    set: ae::A_Boolean,
) -> ae::A_Err {
    // SAFETY: the plug-in's stream, only for this call.
    let Some(u) = (unsafe { parameter(h) }) else {
        if flag as u32 != ae::AEGP_DynStreamFlag_ACTIVE_EYEBALL as u32 {
            return bad();
        }
        let body = format!("p.enabled = {};", set != 0);
        // SAFETY: as above.
        return unsafe { on(h, &body) }.map_or_else(|e| e, |_| ok());
    };
    match flag as u32 {
        f if f == ae::AEGP_DynStreamFlag_HIDDEN as u32 => u.hidden = set != 0,
        f if f == ae::AEGP_DynStreamFlag_DISABLED as u32 => u.disabled = set != 0,
        _ => return bad(),
    }
    ok()
}

unsafe extern "C" fn set_flag_v1(
    h: ae::AEGP_StreamRefH,
    flag: ae::AEGP_DynStreamFlags,
    set: ae::A_Boolean,
) -> ae::A_Err {
    // SAFETY: v1 omits the undoable argument.
    unsafe { set_flag(h, flag, 1, set) }
}

unsafe extern "C" fn set_name<const WIDE: bool>(
    h: ae::AEGP_StreamRefH,
    ptr: *const std::ffi::c_void,
) -> ae::A_Err {
    // SAFETY: the stream and NUL-terminated name belong to the running command.
    match unsafe { (parameter(h), super::idle::name(ptr, WIDE)) } {
        (Some(u), Some(name)) => {
            u.name = name;
            ok()
        }
        // SAFETY: the plug-in's stream.
        (None, Some(name)) => unsafe { on(h, &format!("p.name = {};", idle::quoted(&name))) }
            .map_or_else(|e| e, |_| ok()),
        _ => bad(),
    }
}

fn implemented(version: i32) -> Vec<(&'static str, Stub)> {
    type S = ae::AEGP_StreamRefH;
    type E = ae::A_Err;
    type P = ae::AEGP_PluginID;
    type Whether = unsafe extern "C" fn(S, *mut ae::A_Boolean) -> E;
    vec![
        (
            "AEGP_GetNewStreamRefForMask",
            slot!(
                for_mask,
                unsafe extern "C" fn(P, ae::AEGP_MaskRefH, *mut S) -> E
            ),
        ),
        (
            "AEGP_IsSeparationLeader",
            slot!(separates::<false>, Whether),
        ),
        (
            "AEGP_IsSeparationFollower",
            slot!(separates::<true>, Whether),
        ),
        ("AEGP_AreDimensionsSeparated", slot!(separated, Whether)),
        (
            "AEGP_SetDimensionsSeparated",
            slot!(separate, unsafe extern "C" fn(S, ae::A_Boolean) -> E),
        ),
        (
            "AEGP_GetSeparationFollower",
            slot!(follower, unsafe extern "C" fn(S, ae::A_short, *mut S) -> E),
        ),
        (
            "AEGP_GetSeparationLeader",
            slot!(leader, unsafe extern "C" fn(S, *mut S) -> E),
        ),
        (
            "AEGP_GetSeparationDimension",
            slot!(dimension, unsafe extern "C" fn(S, *mut ae::A_short) -> E),
        ),
        (
            "AEGP_GetNewStreamRefForLayer",
            slot!(
                for_layer,
                unsafe extern "C" fn(P, ae::AEGP_LayerH, *mut S) -> E
            ),
        ),
        (
            "AEGP_GetStreamDepth",
            slot!(depth, unsafe extern "C" fn(S, *mut ae::A_long) -> E),
        ),
        (
            "AEGP_GetStreamGroupingType",
            slot!(
                grouping,
                unsafe extern "C" fn(S, *mut ae::AEGP_StreamGroupingType) -> E
            ),
        ),
        (
            "AEGP_GetNumStreamsInGroup",
            slot!(count, unsafe extern "C" fn(S, *mut ae::A_long) -> E),
        ),
        (
            "AEGP_GetDynamicStreamFlags",
            slot!(
                flags,
                unsafe extern "C" fn(S, *mut ae::AEGP_DynStreamFlags) -> E
            ),
        ),
        (
            "AEGP_GetNewStreamRefByIndex",
            slot!(
                by_index,
                unsafe extern "C" fn(P, S, ae::A_long, *mut S) -> E
            ),
        ),
        (
            "AEGP_GetNewStreamRefByMatchname",
            slot!(
                by_match_name,
                unsafe extern "C" fn(P, S, *const c_char, *mut S) -> E
            ),
        ),
        (
            "AEGP_GetMatchName",
            slot!(match_name, unsafe extern "C" fn(S, *mut c_char) -> E),
        ),
        (
            "AEGP_GetNewParentStreamRef",
            slot!(parent, unsafe extern "C" fn(P, S, *mut S) -> E),
        ),
        (
            "AEGP_GetStreamIndexInParent",
            slot!(
                index_in_parent,
                unsafe extern "C" fn(S, *mut ae::A_long) -> E
            ),
        ),
        (
            "AEGP_GetStreamIsModified",
            slot!(
                is_modified,
                unsafe extern "C" fn(S, *mut ae::A_Boolean) -> E
            ),
        ),
        (
            "AEGP_CanAddStream",
            slot!(
                can_add,
                unsafe extern "C" fn(S, *const c_char, *mut ae::A_Boolean) -> E
            ),
        ),
        (
            "AEGP_SetDynamicStreamFlag",
            if version == 1 {
                slot!(
                    set_flag_v1,
                    unsafe extern "C" fn(S, ae::AEGP_DynStreamFlags, ae::A_Boolean) -> E
                )
            } else {
                slot!(
                    set_flag,
                    unsafe extern "C" fn(
                        S,
                        ae::AEGP_DynStreamFlags,
                        ae::A_Boolean,
                        ae::A_Boolean,
                    ) -> E
                )
            },
        ),
        (
            "AEGP_DeleteStream",
            slot!(delete, unsafe extern "C" fn(S) -> E),
        ),
        (
            "AEGP_ReorderStream",
            slot!(reorder, unsafe extern "C" fn(S, ae::A_long) -> E),
        ),
        (
            "AEGP_DuplicateStream",
            slot!(duplicate, unsafe extern "C" fn(P, S, *mut ae::A_long) -> E),
        ),
        (
            "AEGP_SetStreamName",
            if version >= ae::kAEGPDynamicStreamSuiteVersion4 as i32 {
                slot!(
                    set_name::<true>,
                    unsafe extern "C" fn(S, *const std::ffi::c_void) -> E
                )
            } else {
                slot!(
                    set_name::<false>,
                    unsafe extern "C" fn(S, *const std::ffi::c_void) -> E
                )
            },
        ),
        (
            "AEGP_AddStream",
            slot!(add, unsafe extern "C" fn(P, S, *const c_char, *mut S) -> E),
        ),
    ]
}

static TABLES: Mutex<Vec<(i32, &'static [Stub; STUB_SLOTS])>> = Mutex::new(Vec::new());

/// The suite at `version`: each slot by its function's name in that
/// version (from the SDK's struct; `None` for a version AE never had).
pub(super) fn suite(version: i32) -> Option<*const std::ffi::c_void> {
    by_name(
        ae::kAEGPDynamicStreamSuite,
        version,
        &implemented(version),
        &TABLES,
    )
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::host::{Call, World};
    use bae_aex_host::ipc::{
        CompLayer, Depth, FrameTime, IDENTITY, LayerInfo, LayerKind, StreamKind, StreamNode,
    };

    pub(in crate::aegp) fn node(
        match_name: &str,
        group: StreamGroup,
        children: Vec<StreamNode>,
    ) -> StreamNode {
        StreamNode {
            match_name: match_name.into(),
            name: match_name.trim_start_matches("ADBE ").into(),
            group,
            children,
            ..StreamNode::default()
        }
    }

    pub(in crate::aegp) fn layer(id: u32, tree: Option<StreamNode>) -> CompLayer {
        CompLayer {
            id,
            start: 0.0,
            in_point: 0.0,
            out_point: 10.0,
            stretch: 1.0,
            adjustment: false,
            three_d: false,
            kind: LayerKind::Av,
            to_world: Some(IDENTITY),
            effects: Vec::new(),
            streams: Vec::new(),
            facts: None,
            tree: tree.map(std::sync::Arc::new),
            text_outlines: Vec::new(),
            nested: None,
            definitions: Vec::new(),
            keys: None,
        }
    }

    /// A plug-in walks layer 1's tree (Transform › Position, an animated
    /// Opacity) by match name and index and reads a property; walking layer
    /// 2, sent without a tree, fails and asks for the trees.
    #[test]
    fn a_layer_tree_is_walked_and_a_missing_one_asked_for() {
        let position = StreamNode {
            kind: StreamKind::TwoDSpatial,
            value: [64.0, 32.0, 0.0, 0.0],
            ..node("ADBE Position", StreamGroup::Leaf, Vec::new())
        };
        let opacity = StreamNode {
            kind: StreamKind::OneD,
            value: [50.0, 0.0, 0.0, 0.0],
            animated: true,
            ..node("ADBE Opacity", StreamGroup::Leaf, Vec::new())
        };
        let transform = node(
            "ADBE Transform Group",
            StreamGroup::Named,
            vec![position, opacity],
        );
        let masks = node("ADBE Mask Parade", StreamGroup::Indexed, Vec::new());
        let root = node("ADBE AV Layer", StreamGroup::Named, vec![masks, transform]);
        let comp = [layer(1, Some(root)), layer(2, None)];
        let when = When {
            at: FrameTime {
                time: 0,
                step: 1,
                scale: 30,
            },
            scale: 1.0,
            layer: LayerInfo {
                start: 0.0,
                in_point: 0.0,
                out_point: 10.0,
                stretch: 1.0,
                draft: false,
                pixel_aspect: 1.0,
                duration: 10.0,
                adjustment: false,
                three_d: false,
                solid: false,
                bounds: [0.0, 0.0, 4.0, 4.0],
                comp_background: [0.0; 3],
                to_world: Some(IDENTITY),
                kind: LayerKind::Av,
                id: 1,
            },
            linear: false,
            asked: None,
        };
        let mut pixels = [0u8; 64];
        let mut input = World {
            width: 4,
            height: 4,
            depth: Depth::Eight,
            origin: [0, 0],
            pixels: &mut pixels,
        };
        type Value = unsafe extern "C" fn(
            ae::AEGP_PluginID,
            ae::AEGP_StreamRefH,
            ae::AEGP_LTimeMode,
            *const ae::A_Time,
            ae::A_Boolean,
            *mut ae::AEGP_StreamValue2,
        ) -> ae::A_Err;
        type Varying = unsafe extern "C" fn(ae::AEGP_StreamRefH, *mut ae::A_Boolean) -> ae::A_Err;
        let stream_suite = ae::kAEGPStreamSuite;
        let version = ae::kAEGPStreamSuiteVersion5 as i32;
        // SAFETY: the slots hold the functions of those names, with the
        // SDK's signatures.
        let (value, varying): (Value, Varying) = unsafe {
            (
                std::mem::transmute::<Stub, Value>(super::super::function(
                    stream_suite,
                    version,
                    "AEGP_GetNewStreamValue",
                )),
                std::mem::transmute::<Stub, Varying>(super::super::function(
                    stream_suite,
                    version,
                    "AEGP_IsStreamTimevarying",
                )),
            )
        };
        Call::running_frame(when, &mut input, &mut [], &comp, true, |call| {
            let frame = call.frame.as_mut().unwrap();
            let one = frame.layer_handle(1).unwrap();
            let two = frame.layer_handle(2).unwrap();
            // SAFETY: handles of the running frame; out values are locals.
            unsafe {
                let mut root = std::ptr::null_mut();
                assert_eq!(for_layer(0, one, &mut root), ok());
                let mut n = 0;
                assert_eq!(count(root, &mut n), ok());
                // (All of AE's groups, with what BAE sent of them.)
                assert_eq!(n, 15);
                let mut g: ae::AEGP_StreamGroupingType = 0;
                assert_eq!(grouping(root, &mut g), ok());
                assert_eq!(
                    g,
                    ae::AEGP_StreamGroupingType_NAMED_GROUP as ae::AEGP_StreamGroupingType
                );
                let mut group = std::ptr::null_mut();
                assert_eq!(
                    by_match_name(0, root, c"ADBE Transform Group".as_ptr(), &mut group),
                    ok()
                );
                let mut leaf = std::ptr::null_mut();
                assert_eq!(by_index(0, group, 1, &mut leaf), ok());
                let mut name = [0 as c_char; ae::AEGP_MAX_STREAM_MATCH_NAME_SIZE as usize + 1];
                assert_eq!(match_name(leaf, name.as_mut_ptr()), ok());
                assert_eq!(CStr::from_ptr(name.as_ptr()), c"ADBE Position");
                let mut d = 0;
                assert_eq!(depth(leaf, &mut d), ok());
                assert_eq!(d, 2);
                let mut up = std::ptr::null_mut();
                assert_eq!(parent(0, leaf, &mut up), ok());
                assert_eq!(match_name(up, name.as_mut_ptr()), ok());
                assert_eq!(CStr::from_ptr(name.as_ptr()), c"ADBE Transform Group");
                let t = ae::A_Time { value: 0, scale: 1 };
                let mut v: ae::AEGP_StreamValue2 = std::mem::zeroed();
                let layer_time = ae::AEGP_LTimeMode_LayerTime as ae::AEGP_LTimeMode;
                assert_eq!(value(0, leaf, layer_time, &t, 0, &mut v), ok());
                assert_eq!((v.val.three_d.x, v.val.three_d.y), (64.0, 32.0));
                // (Only members of indexed groups have a place in AE.)
                assert_eq!(index_in_parent(leaf, &mut n), 3);
                let mut on = 1;
                assert_eq!(varying(leaf, &mut on), ok());
                assert_eq!(on, 0);
                // A group varies when a member does.
                assert_eq!(varying(group, &mut on), ok());
                assert_eq!(on, 1);
                let mut none = std::ptr::null_mut();
                assert_ne!(for_layer(0, two, &mut none), ok());
            }
            let wanted = call.frame.as_ref().unwrap().layers_wanted;
            assert_eq!(wanted, Some(LayerDetail::Trees));
        });
    }
}
