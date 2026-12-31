//! The AEGP Layer Mask and Mask Outline suites, every version: the masks
//! of the effect's layer as BAE sent them with the frame.
//!
//! A mask handle is the mask's place in the layer (boxed); an outline is
//! a copy owned by the stream value that gave it (a mask stream's), so
//! the outline functions that change it change that copy, as in AE until
//! the value is set back. Changing the layer's masks themselves is not
//! done while a frame renders (AE refuses project changes then); in idle
//! time and while the user works with the plug-in it is, and any layer's
//! are told of ([`super::scene`]).

// SDK constants are u32 on macOS and i32 on Windows: casts are uniform.
#![allow(clippy::unnecessary_cast)]

use std::sync::Mutex;

use after_effects_sys as ae;
use bae_aex_host::ipc::{LayerDetail, LayerKind, MaskPath, SceneMask};

use super::streams::{StreamRef, on_stream};
use super::{STUB_SLOTS, Stub, bad, by_name, draws, fresh, idle, locked, ok, scene};
use crate::host::tree::TreeEntry;
use crate::host::{FrameCall, When, running, unsupported};

/// The running frame.
///
/// # Safety
/// Called while the plug-in runs a command.
unsafe fn frame<'a>() -> Option<&'a mut FrameCall> {
    // SAFETY: as the caller accepts.
    unsafe { running() }?.frame.as_mut()
}

/// Whether `layer` is the effect's own layer (whose masks BAE sends).
///
/// # Safety
/// `layer` is null or a layer handle the runner gave out.
unsafe fn own(frame: &FrameCall, layer: ae::AEGP_LayerH) -> bool {
    // SAFETY: as the caller accepts: layer handles are `When`s.
    unsafe { layer.cast::<When>().as_ref() }.is_some_and(|w| w.layer.id == frame.when.layer.id)
}

/// What a mask handle holds.
#[derive(Clone, Copy)]
enum Held {
    /// Its place among those of the effect's layer, in the frame that is drawn.
    Drawn(usize),
    /// The property it is while none is ([`scene::node`]).
    Node(u32),
}

fn give(held: Held) -> ae::AEGP_MaskRefH {
    Box::into_raw(Box::new(held)).cast()
}

/// Mask `place` of layer `layer` while no frame is drawn.
fn mask_at(layer: u32, place: usize) -> Option<Held> {
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let tree = unsafe { scene::frame_of(layer) }?.slot(layer)?.entries();
    let parade = tree.iter().find(|e| e.match_name == *"ADBE Mask Parade")?;
    scene::node(layer, *parade.children.get(place)?).map(Held::Node)
}

/// The property of mask `h`, while no frame is drawn.
///
/// # Safety
/// `h` is null or from [`give`], not disposed.
unsafe fn node(h: ae::AEGP_MaskRefH) -> Option<u32> {
    // SAFETY: as the caller accepts.
    match unsafe { h.cast::<Held>().as_ref() }? {
        Held::Node(node) => Some(*node),
        Held::Drawn(_) => None,
    }
}

/// The stream of mask `h` that is called `name` in the layer's tree; `None`: itself. (While a
/// frame is drawn BAE is asked for the tree if it is not there.)
///
/// # Safety
/// `h` is null or from [`give`], not disposed; called while the plug-in runs a command or an
/// idle hook.
pub(super) unsafe fn property(h: ae::AEGP_MaskRefH, name: Option<&str>) -> Option<StreamRef> {
    // SAFETY: as the caller accepts.
    let (layer, index) = match unsafe { h.cast::<Held>().as_ref() }? {
        Held::Node(node) => scene::found(*node)?,
        Held::Drawn(place) => {
            // SAFETY: as the caller accepts.
            let frame = unsafe { frame() }?;
            let layer = frame.when.layer.id;
            of(frame, layer)?;
            let tree = frame.slot(layer)?.entries();
            let parade = tree.iter().find(|e| e.match_name == *"ADBE Mask Parade")?;
            (layer, *parade.children.get(*place)?)
        }
    };
    let Some(name) = name else {
        return Some(StreamRef::Tree { layer, index });
    };
    // SAFETY: as the caller accepts.
    let tree = unsafe { scene::frame_of(layer) }?.slot(layer)?.entries();
    let parts = &tree.get(index as usize)?.children;
    let part = (parts.iter()).find(|c| tree[**c as usize].match_name == *name)?;
    Some(StreamRef::Tree {
        layer,
        index: *part,
    })
}

/// Mask `h` as it is now, while no frame is drawn.
///
/// # Safety
/// As [`node`].
unsafe fn now(h: ae::AEGP_MaskRefH) -> Option<(MaskPath, SceneMask)> {
    // SAFETY: as the caller accepts.
    let (layer, place) = scene::place(unsafe { node(h) }?)?;
    let comp = scene::comp_of(layer)?;
    let facts = comp.mask_facts(layer).get(place)?.clone();
    Some((comp.masks_of(layer).into_iter().nth(place)?, facts))
}

/// Runs the ExtendScript `body` with `p` the mask `h`: what it returns.
///
/// # Safety
/// As [`node`].
unsafe fn on_mask(h: ae::AEGP_MaskRefH, body: &str) -> Result<String, ae::A_Err> {
    if draws() {
        return Err(locked());
    }
    // SAFETY: as the caller accepts.
    let mask = unsafe { property(h, None) }.ok_or_else(bad)?;
    on_stream(mask, body)
}

/// [`on_mask`], for what only changes it.
///
/// # Safety
/// As [`node`].
unsafe fn change(h: ae::AEGP_MaskRefH, body: &str) -> ae::A_Err {
    // SAFETY: as the caller accepts.
    unsafe { on_mask(h, body) }.map_or_else(|e| e, |_| ok())
}

/// The mask a handle is, in the running frame.
///
/// # Safety
/// `mask` is null or from [`give`], not disposed.
pub(super) unsafe fn mask<'a>(mask: ae::AEGP_MaskRefH) -> Option<(usize, &'a MaskPath)> {
    // SAFETY: as the caller accepts.
    let Held::Drawn(index) = *unsafe { mask.cast::<Held>().as_ref() }? else {
        return None;
    };
    // SAFETY: called in a command.
    let frame = unsafe { frame() }?;
    Some((index, frame.masks.get(index)?))
}

/// Whether the masks that come with the frame lie in the comp, which is what the effects of a
/// text or of shapes draw in: the PF suites say them so.
pub(super) fn lie_in_comp(frame: &FrameCall) -> bool {
    matches!(frame.when.layer.kind, LayerKind::Text | LayerKind::Shape)
}

/// Mask `index` of the effect's layer, `m`, where it is in the layer (AEGP's suites, AE
/// 26.2.1). `tree`: the layer's.
pub(super) fn in_layer(m: &MaskPath, tree: &[TreeEntry], index: usize) -> Option<MaskPath> {
    let masks = tree.iter().find(|e| e.match_name == *"ADBE Mask Parade")?;
    let parts = &tree[*masks.children.get(index)? as usize].children;
    let part = |name: &str| {
        let mut parts = parts.iter().map(|c| &tree[*c as usize]);
        parts.find(|e| e.match_name == *name)
    };
    let shape = part("ADBE Mask Shape")?.path.as_ref()?;
    let mut own = m.clone();
    own.vertices.clone_from(&shape.vertices);
    if let Some(e) = part("ADBE Mask Feather") {
        own.feather = [e.value[0], e.value[1]];
    }
    if let Some(e) = part("ADBE Mask Offset") {
        own.expansion = e.value[0];
    }
    Some(own)
}

/// The masks of the effect's layer where they are in the layer. (Until BAE sent its tree, which
/// it is asked for: as they came.)
pub(super) fn of_layer(frame: &mut FrameCall) -> Vec<MaskPath> {
    let mut masks = frame.masks.clone();
    if !lie_in_comp(frame) || masks.is_empty() {
        return masks;
    }
    let slot = frame.slot(frame.when.layer.id);
    let tree = slot.map_or(&[][..], crate::host::CompSlot::entries);
    if tree.is_empty() {
        frame.want_layers(LayerDetail::Trees);
        return masks;
    }
    for (i, m) in masks.iter_mut().enumerate() {
        if let Some(own) = in_layer(m, tree, i) {
            *m = own;
        }
    }
    masks
}

/// An outline handle owning a copy of `m`.
pub(super) fn new_outline(m: &MaskPath) -> ae::AEGP_MaskOutlineValH {
    Box::into_raw(Box::new(m.clone())).cast()
}

/// Frees an outline from [`new_outline`].
///
/// # Safety
/// `outline` is from [`new_outline`], freed once.
pub(super) unsafe fn free_outline(outline: ae::AEGP_MaskOutlineValH) {
    if !outline.is_null() {
        // SAFETY: as the caller accepts.
        drop(unsafe { Box::from_raw(outline.cast::<MaskPath>()) });
    }
}

/// # Safety
/// `outline` is null or from [`new_outline`], not freed.
pub(super) unsafe fn outline<'a>(outline: ae::AEGP_MaskOutlineValH) -> Option<&'a mut MaskPath> {
    // SAFETY: as the caller accepts.
    unsafe { outline.cast::<MaskPath>().as_mut() }
}

// ---------------------------------------------------------------- layer masks

/// AEGP_GetLayerNumMasks.
unsafe extern "C" fn num_masks(layer: ae::AEGP_LayerH, count: *mut ae::A_long) -> ae::A_Err {
    if !draws() {
        // SAFETY: layer handles are `When`s first; the plug-in's out value.
        let (when, out) = unsafe { (layer.cast::<When>().as_ref(), fresh(count)) };
        let layer = when.map(|w| w.layer.id);
        // SAFETY: called in a command or an idle hook.
        let frame = layer.and_then(|id| Some((id, unsafe { scene::frame_of(id) }?)));
        return match (frame.and_then(|(id, frame)| of(frame, id)), out) {
            (Some(n), Some(out)) => {
                *out = n as ae::A_long;
                ok()
            }
            _ => bad(),
        };
    }
    // SAFETY: called in a command; `count` the plug-in's out value.
    let (Some(frame), Some(out)) = (unsafe { frame() }, unsafe { fresh(count) }) else {
        return bad();
    };
    // SAFETY: the plug-in's layer handle.
    if !unsafe { own(frame, layer) } {
        // SAFETY: layer handles are `When`s first.
        let id = unsafe { layer.cast::<When>().as_ref() }.map(|w| w.layer.id);
        return match id.and_then(|id| of(frame, id)) {
            Some(n) => {
                *out = n as ae::A_long;
                ok()
            }
            None => crate::gaps::refused(ae::A_Err_GENERIC as ae::A_Err),
        };
    }
    *out = frame.masks.len() as ae::A_long;
    ok()
}

/// How many masks the frame's layer `layer`, not the effect's own, has: from its
/// property tree (`None` until BAE has sent it: it comes with the frame drawn
/// again).
pub(super) fn of(frame: &mut crate::host::FrameCall, layer: u32) -> Option<usize> {
    let slot = frame.slot(layer)?;
    if !slot.tree.is_sent() {
        frame.want_layers(bae_aex_host::ipc::LayerDetail::Trees);
        return None;
    }
    let group = (slot.entries().iter()).find(|e| e.match_name == "ADBE Mask Parade");
    Some(group.map_or(0, |g| g.children.len()))
}

/// AEGP_GetLayerMaskByIndex.
unsafe extern "C" fn mask_by_index(
    layer: ae::AEGP_LayerH,
    index: ae::AEGP_MaskIndex,
    out: *mut ae::AEGP_MaskRefH,
) -> ae::A_Err {
    if !draws() {
        // SAFETY: layer handles are `When`s first; the plug-in's out value.
        let (when, out) = unsafe { (layer.cast::<When>().as_ref(), fresh(out)) };
        let place = usize::try_from(index).ok();
        let mask = when.zip(place).and_then(|(w, i)| mask_at(w.layer.id, i));
        return match (mask, out) {
            (Some(mask), Some(out)) => {
                *out = give(mask);
                ok()
            }
            _ => bad(),
        };
    }
    // SAFETY: called in a command; the plug-in's handle and out value.
    let (Some(frame), Some(out)) = (unsafe { frame() }, unsafe { fresh(out) }) else {
        return bad();
    };
    // SAFETY: the plug-in's layer handle.
    let own = unsafe { own(frame, layer) };
    match usize::try_from(index)
        .ok()
        .filter(|i| own && *i < frame.masks.len())
    {
        Some(i) => {
            *out = give(Held::Drawn(i));
            ok()
        }
        None => bad(),
    }
}

/// AEGP_DisposeMask.
unsafe extern "C" fn dispose_mask(mask: ae::AEGP_MaskRefH) -> ae::A_Err {
    if mask.is_null() {
        return bad();
    }
    // SAFETY: mask handles are boxes from `give`, disposed once.
    if let Held::Node(node) = *unsafe { Box::from_raw(mask.cast::<Held>()) } {
        scene::release(node);
    }
    ok()
}

/// Writes what `get` makes of mask `handle` to `out`.
///
/// # Safety
/// `handle` is null or from [`give`]; `out` null or the plug-in's.
unsafe fn answer<T>(
    handle: ae::AEGP_MaskRefH,
    out: *mut T,
    get: impl FnOnce(&MaskPath) -> T,
) -> ae::A_Err {
    if !draws() {
        // SAFETY: as the caller accepts.
        return match unsafe { (now(handle), fresh(out)) } {
            (Some((m, _)), Some(out)) => {
                *out = get(&m);
                ok()
            }
            _ => bad(),
        };
    }
    // SAFETY: as the caller accepts.
    match unsafe { (mask(handle), fresh(out)) } {
        (Some((_, m)), Some(out)) => {
            *out = get(m);
            ok()
        }
        _ => bad(),
    }
}

/// AEGP_GetMaskName (to AEGP_MaskSuite4): a buffer of AE's mask name size.
unsafe extern "C" fn mask_name(m: ae::AEGP_MaskRefH, name: *mut ae::A_char) -> ae::A_Err {
    let text = match draws() {
        // SAFETY: the plug-in's handle, in a command.
        true => unsafe { mask(m) }.map(|(_, m)| m.name.clone()),
        // SAFETY: the plug-in's handle, in a command or idle hook.
        false => unsafe { now(m) }.map(|(_, fact)| fact.name),
    };
    let (Some(text), false) = (text, name.is_null()) else {
        return bad();
    };
    let bytes = crate::host::platform_text_in(&text, ae::AEGP_MAX_MASK_NAME_SIZE as usize);
    // SAFETY: the plug-in's buffer of AEGP_MAX_MASK_NAME_SIZE bytes.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), name, bytes.len()) };
    ok()
}

/// AEGP_SetMaskName (AEGP_MaskSuite3 and 4).
unsafe extern "C" fn set_mask_name(m: ae::AEGP_MaskRefH, name: *mut ae::A_char) -> ae::A_Err {
    // SAFETY: the plug-in's NUL-terminated text.
    let Some(name) = (unsafe { idle::name(name.cast_const().cast(), false) }) else {
        return bad();
    };
    // (As AE 26.2.1: one that does not fit its room is none, and a mask of no name is called
    // what it is.)
    let name = match name.len() {
        0 => "Mask",
        n if n >= ae::AEGP_MAX_MASK_NAME_SIZE as usize => return bad(),
        _ => &name,
    };
    // SAFETY: the plug-in's handle.
    unsafe { change(m, &format!("p.name = {};", idle::quoted(name))) }
}

/// AEGP_GetMaskInvert.
unsafe extern "C" fn mask_invert(m: ae::AEGP_MaskRefH, out: *mut ae::A_Boolean) -> ae::A_Err {
    // SAFETY: the plug-in's handle and out value.
    unsafe { answer(m, out, |m| ae::A_Boolean::from(m.inverted)) }
}

/// AEGP_GetMaskMode.
unsafe extern "C" fn mask_mode(m: ae::AEGP_MaskRefH, out: *mut ae::PF_MaskMode) -> ae::A_Err {
    // SAFETY: the plug-in's handle and out value.
    unsafe { answer(m, out, |m| ae::PF_MaskMode::from(m.mode)) }
}

/// Writes what `get` makes of mask `handle` to `out`, where BAE says it only while no frame is
/// drawn; `what` it is, and what a frame's plug-in is told instead.
///
/// # Safety
/// As [`answer`].
unsafe fn fact<T>(
    handle: ae::AEGP_MaskRefH,
    out: *mut T,
    get: impl FnOnce(&SceneMask) -> T,
    what: &str,
    drawn: Option<T>,
) -> ae::A_Err {
    let known = match draws() {
        // SAFETY: as the caller accepts.
        true => unsafe { mask(handle) }.and(drawn),
        // SAFETY: as the caller accepts.
        false => unsafe { now(handle) }.map(|(_, m)| get(&m)),
    };
    // SAFETY: as the caller accepts; called while the plug-in runs a command.
    match unsafe { (known, fresh(out), running()) } {
        (Some(v), Some(out), _) => {
            *out = v;
            ok()
        }
        (None, Some(_), Some(call)) if draws() => unsupported(call, what),
        _ => bad(),
    }
}

/// AEGP_GetMaskMotionBlurState: a frame's plug-in is told that it is as the layer's.
unsafe extern "C" fn mask_blur(m: ae::AEGP_MaskRefH, out: *mut ae::AEGP_MaskMBlur) -> ae::A_Err {
    let same = ae::AEGP_MaskMBlur_SAME_AS_LAYER as ae::AEGP_MaskMBlur;
    let of = |m: &SceneMask| ae::AEGP_MaskMBlur::from(m.blur);
    // SAFETY: the plug-in's handle and out value.
    unsafe { fact(m, out, of, "a mask's motion blur", Some(same)) }
}

/// AEGP_GetMaskFeatherFalloff.
unsafe extern "C" fn mask_falloff(
    m: ae::AEGP_MaskRefH,
    out: *mut ae::AEGP_MaskFeatherFalloff,
) -> ae::A_Err {
    // SAFETY: the plug-in's handle and out value.
    unsafe {
        answer(m, out, |m| {
            if m.linear_falloff {
                ae::AEGP_MaskFeatherFalloff_LINEAR as ae::AEGP_MaskFeatherFalloff
            } else {
                ae::AEGP_MaskFeatherFalloff_SMOOTH as ae::AEGP_MaskFeatherFalloff
            }
        })
    }
}

/// AEGP_GetMaskID.
unsafe extern "C" fn mask_id(m: ae::AEGP_MaskRefH, out: *mut ae::AEGP_MaskIDVal) -> ae::A_Err {
    // SAFETY: the plug-in's handle and out value.
    unsafe { answer(m, out, |m| m.id as ae::AEGP_MaskIDVal) }
}

unsafe extern "C" fn mask_color(m: ae::AEGP_MaskRefH, out: *mut ae::AEGP_ColorVal) -> ae::A_Err {
    let of = |m: &SceneMask| ae::AEGP_ColorVal {
        alphaF: 1.0,
        redF: m.color[0],
        greenF: m.color[1],
        blueF: m.color[2],
    };
    // SAFETY: the plug-in's handle and out value.
    unsafe { fact(m, out, of, "a mask's colour", None) }
}

unsafe extern "C" fn mask_locked(m: ae::AEGP_MaskRefH, out: *mut ae::A_Boolean) -> ae::A_Err {
    let of = |m: &SceneMask| m.locked.into();
    // SAFETY: the plug-in's handle and out value.
    unsafe { fact(m, out, of, "whether a mask is locked", None) }
}

unsafe extern "C" fn mask_roto(m: ae::AEGP_MaskRefH, out: *mut ae::A_Boolean) -> ae::A_Err {
    let of = |m: &SceneMask| m.roto_bezier.into();
    // SAFETY: the plug-in's handle and out value.
    unsafe { fact(m, out, of, "whether a mask is RotoBezier", None) }
}

// The functions that change a mask: refused while a frame is drawn, as AE does.

unsafe extern "C" fn set_invert(m: ae::AEGP_MaskRefH, on: ae::A_Boolean) -> ae::A_Err {
    // SAFETY: the plug-in's handle.
    unsafe { change(m, &format!("p.inverted = {};", on != 0)) }
}

unsafe extern "C" fn set_locked(m: ae::AEGP_MaskRefH, on: ae::A_Boolean) -> ae::A_Err {
    // SAFETY: the plug-in's handle.
    unsafe { change(m, &format!("p.locked = {};", on != 0)) }
}

unsafe extern "C" fn set_roto(m: ae::AEGP_MaskRefH, on: ae::A_Boolean) -> ae::A_Err {
    // SAFETY: the plug-in's handle.
    unsafe { change(m, &format!("p.rotoBezier = {};", on != 0)) }
}

unsafe extern "C" fn set_mode(m: ae::AEGP_MaskRefH, mode: ae::PF_MaskMode) -> ae::A_Err {
    // (BAE's scripting has them in the order of these.)
    // SAFETY: the plug-in's handle.
    unsafe { change(m, &format!("p.maskMode = MaskMode.NONE + {mode};")) }
}

unsafe extern "C" fn set_blur(m: ae::AEGP_MaskRefH, blur: ae::AEGP_MaskMBlur) -> ae::A_Err {
    let name = match blur as u32 {
        b if b == ae::AEGP_MaskMBlur_SAME_AS_LAYER as u32 => "SAME_AS_LAYER",
        b if b == ae::AEGP_MaskMBlur_OFF as u32 => "OFF",
        b if b == ae::AEGP_MaskMBlur_ON as u32 => "ON",
        _ => return bad(),
    };
    // SAFETY: the plug-in's handle.
    unsafe { change(m, &format!("p.maskMotionBlur = MaskMotionBlur.{name};")) }
}

unsafe extern "C" fn set_falloff(
    m: ae::AEGP_MaskRefH,
    falloff: ae::AEGP_MaskFeatherFalloff,
) -> ae::A_Err {
    let linear = falloff == ae::AEGP_MaskFeatherFalloff_LINEAR as ae::AEGP_MaskFeatherFalloff;
    let name = if linear { "FFO_LINEAR" } else { "FFO_SMOOTH" };
    // SAFETY: the plug-in's handle.
    unsafe {
        change(
            m,
            &format!("p.maskFeatherFalloff = MaskFeatherFalloff.{name};"),
        )
    }
}

unsafe extern "C" fn set_color(m: ae::AEGP_MaskRefH, color: *const ae::AEGP_ColorVal) -> ae::A_Err {
    // SAFETY: the plug-in's color.
    let Some(c) = (unsafe { color.as_ref() }) else {
        return bad();
    };
    let body = format!("p.color = [{}, {}, {}];", c.redF, c.greenF, c.blueF);
    // SAFETY: the plug-in's handle.
    unsafe { change(m, &body) }
}

/// AEGP_CreateNewMask: the last one of the layer.
unsafe extern "C" fn new_mask(
    layer: ae::AEGP_LayerH,
    mask: *mut ae::AEGP_MaskRefH,
    index: *mut ae::A_long,
) -> ae::A_Err {
    // SAFETY: the plug-in's out values; layer handles are `When`s first.
    let (when, mask, index) = unsafe { (layer.cast::<When>().as_ref(), fresh(mask), fresh(index)) };
    let body = "var m = l.property('ADBE Mask Parade').addProperty('ADBE Mask Atom'); \
                return String(m.propertyIndex - 1);";
    let made = idle::change_layer(layer, body);
    let made = made.and_then(|n| n.trim().parse::<usize>().map_err(|_| bad()));
    let place = match made {
        Ok(place) => place,
        Err(e) => return e,
    };
    if let Some(index) = index {
        *index = place as ae::A_long;
    }
    let held = when.and_then(|w| mask_at(w.layer.id, place));
    match (held, mask) {
        (Some(held), Some(mask)) => {
            *mask = give(held);
            ok()
        }
        (Some(_), None) => ok(),
        (None, _) => bad(),
    }
}

/// AEGP_DeleteMaskFromLayer.
unsafe extern "C" fn delete_mask(m: ae::AEGP_MaskRefH) -> ae::A_Err {
    // SAFETY: the plug-in's handle.
    let (e, node) = unsafe { (change(m, "p.remove();"), node(m)) };
    if e == ok()
        && let Some(node) = node
        && let Some((_, at)) = scene::place(node)
    {
        scene::taken(node, at as u32);
    }
    e
}

/// AEGP_DuplicateMask.
unsafe extern "C" fn duplicate_mask(
    m: ae::AEGP_MaskRefH,
    out: *mut ae::AEGP_MaskRefH,
) -> ae::A_Err {
    // SAFETY: the plug-in's handle.
    let made = unsafe { on_mask(m, "return String(p.duplicate().propertyIndex - 1);") };
    let made = made.and_then(|n| n.trim().parse::<u32>().map_err(|_| bad()));
    let (made, node, out) = match made {
        // SAFETY: the plug-in's handle and out value.
        Ok(made) => unsafe { (made, node(m), fresh(out)) },
        Err(e) => return e,
    };
    let Some(node) = node else { return bad() };
    scene::put_in(node, made);
    let layer = scene::place(node).map(|(layer, _)| layer);
    match (layer.and_then(|l| mask_at(l, made as usize)), out) {
        (Some(held), Some(out)) => {
            *out = give(held);
            ok()
        }
        _ => bad(),
    }
}

// ---------------------------------------------------------------- outlines

/// Segments of an outline: one per vertex when closed, else one fewer.
fn segments(m: &MaskPath) -> usize {
    match m.vertices.len() {
        0 => 0,
        n if m.closed => n,
        n => n - 1,
    }
}

/// AEGP_IsMaskOutlineOpen.
unsafe extern "C" fn is_open(o: ae::AEGP_MaskOutlineValH, open: *mut ae::A_Boolean) -> ae::A_Err {
    // SAFETY: the plug-in's outline and out value.
    match unsafe { (outline(o), fresh(open)) } {
        (Some(m), Some(out)) => {
            *out = ae::A_Boolean::from(!m.closed);
            ok()
        }
        _ => bad(),
    }
}

/// AEGP_SetMaskOutlineOpen.
unsafe extern "C" fn set_open(o: ae::AEGP_MaskOutlineValH, open: ae::A_Boolean) -> ae::A_Err {
    // SAFETY: the plug-in's outline.
    match unsafe { outline(o) } {
        Some(m) => {
            m.closed = open == 0;
            ok()
        }
        None => bad(),
    }
}

/// AEGP_GetMaskOutlineNumSegments.
unsafe extern "C" fn num_segments(
    o: ae::AEGP_MaskOutlineValH,
    count: *mut ae::A_long,
) -> ae::A_Err {
    // SAFETY: the plug-in's outline and out value.
    match unsafe { (outline(o), fresh(count)) } {
        (Some(m), Some(out)) => {
            // (One of no points, which is open, has one less: AE 26.2.1.)
            *out = match m.vertices.is_empty() && !m.closed {
                true => -1,
                false => segments(m) as ae::A_long,
            };
            ok()
        }
        _ => bad(),
    }
}

/// AEGP_GetMaskOutlineVertexInfo: points 0 to the segment count (a closed
/// outline's last is its first).
unsafe extern "C" fn vertex_info(
    o: ae::AEGP_MaskOutlineValH,
    which: ae::AEGP_VertexIndex,
    vertex: *mut ae::AEGP_MaskVertex,
) -> ae::A_Err {
    // SAFETY: the plug-in's outline and out value.
    let (Some(m), Some(out)) = (unsafe { outline(o) }, unsafe { fresh(vertex) }) else {
        return bad();
    };
    let n = m.vertices.len();
    match usize::try_from(which)
        .ok()
        .filter(|w| n > 0 && *w <= segments(m))
    {
        Some(w) => {
            let [x, y, in_x, in_y, out_x, out_y] = m.vertices[w % n];
            *out = ae::AEGP_MaskVertex {
                x,
                y,
                tan_in_x: in_x,
                tan_in_y: in_y,
                tan_out_x: out_x,
                tan_out_y: out_y,
            };
            ok()
        }
        None => bad(),
    }
}

/// AEGP_SetMaskOutlineVertexInfo.
unsafe extern "C" fn set_vertex_info(
    o: ae::AEGP_MaskOutlineValH,
    which: ae::AEGP_VertexIndex,
    vertex: *const ae::AEGP_MaskVertex,
) -> ae::A_Err {
    // SAFETY: the plug-in's outline and value.
    let (Some(m), Some(v)) = (unsafe { outline(o) }, unsafe { vertex.as_ref() }) else {
        return bad();
    };
    match usize::try_from(which)
        .ok()
        .filter(|w| *w < m.vertices.len())
    {
        Some(w) => {
            m.vertices[w] = [v.x, v.y, v.tan_in_x, v.tan_in_y, v.tan_out_x, v.tan_out_y];
            ok()
        }
        None => bad(),
    }
}

/// AEGP_CreateVertex: a vertex at `at` (a copy of its neighbour, as AE
/// makes one the plug-in then places).
unsafe extern "C" fn create_vertex(
    o: ae::AEGP_MaskOutlineValH,
    at: ae::AEGP_VertexIndex,
) -> ae::A_Err {
    // SAFETY: the plug-in's outline.
    let Some(m) = (unsafe { outline(o) }) else {
        return bad();
    };
    match usize::try_from(at).ok().filter(|a| *a <= m.vertices.len()) {
        Some(a) => {
            let like = m.vertices.get(a).or(m.vertices.last()).copied();
            m.vertices.insert(
                a,
                like.map_or([0.0; 6], |v| [v[0], v[1], 0.0, 0.0, 0.0, 0.0]),
            );
            ok()
        }
        None => bad(),
    }
}

/// AEGP_DeleteVertex.
unsafe extern "C" fn delete_vertex(
    o: ae::AEGP_MaskOutlineValH,
    at: ae::AEGP_VertexIndex,
) -> ae::A_Err {
    // SAFETY: the plug-in's outline.
    let Some(m) = (unsafe { outline(o) }) else {
        return bad();
    };
    match usize::try_from(at).ok().filter(|a| *a < m.vertices.len()) {
        Some(a) => {
            m.vertices.remove(a);
            ok()
        }
        None => bad(),
    }
}

/// AEGP_GetMaskOutlineNumFeathers.
unsafe extern "C" fn num_feathers(
    o: ae::AEGP_MaskOutlineValH,
    count: *mut ae::A_long,
) -> ae::A_Err {
    // SAFETY: the plug-in's outline and out value.
    match unsafe { (outline(o), fresh(count)) } {
        (Some(m), Some(out)) => {
            *out = m.feathers.len() as ae::A_long;
            ok()
        }
        _ => bad(),
    }
}

fn feather(f: &[f64; 7]) -> ae::AEGP_MaskFeather {
    ae::AEGP_MaskFeather {
        segment: f[0] as ae::A_long,
        segment_sF: f[1],
        radiusF: f[2],
        ui_corner_angleF: f[3] as ae::PF_FpShort,
        tensionF: f[4] as ae::PF_FpShort,
        interp: if f[5] != 0.0 {
            ae::AEGP_MaskFeatherInterp_HOLD_CW as ae::AEGP_MaskFeatherInterp
        } else {
            ae::AEGP_MaskFeatherInterp_NORMAL as ae::AEGP_MaskFeatherInterp
        },
        type_: if f[6] != 0.0 {
            ae::AEGP_MaskFeatherType_INNER as ae::AEGP_MaskFeatherType
        } else {
            ae::AEGP_MaskFeatherType_OUTER as ae::AEGP_MaskFeatherType
        },
    }
}

fn from_feather(f: &ae::AEGP_MaskFeather) -> [f64; 7] {
    [
        f64::from(f.segment),
        f.segment_sF,
        f.radiusF,
        f64::from(f.ui_corner_angleF),
        f64::from(f.tensionF),
        f64::from(u8::from(
            f.interp == ae::AEGP_MaskFeatherInterp_HOLD_CW as ae::AEGP_MaskFeatherInterp,
        )),
        f64::from(u8::from(
            f.type_ == ae::AEGP_MaskFeatherType_INNER as ae::AEGP_MaskFeatherType,
        )),
    ]
}

/// AEGP_GetMaskOutlineFeatherInfo.
unsafe extern "C" fn feather_info(
    o: ae::AEGP_MaskOutlineValH,
    which: ae::AEGP_FeatherIndex,
    out: *mut ae::AEGP_MaskFeather,
) -> ae::A_Err {
    // SAFETY: the plug-in's outline and out value.
    let (Some(m), Some(out)) = (unsafe { outline(o) }, unsafe { fresh(out) }) else {
        return bad();
    };
    match usize::try_from(which).ok().and_then(|w| m.feathers.get(w)) {
        Some(f) => {
            *out = feather(f);
            ok()
        }
        None => bad(),
    }
}

/// AEGP_SetMaskOutlineFeatherInfo.
unsafe extern "C" fn set_feather_info(
    o: ae::AEGP_MaskOutlineValH,
    which: ae::AEGP_VertexIndex,
    f: *const ae::AEGP_MaskFeather,
) -> ae::A_Err {
    // SAFETY: the plug-in's outline and value.
    let (Some(m), Some(f)) = (unsafe { outline(o) }, unsafe { f.as_ref() }) else {
        return bad();
    };
    match usize::try_from(which)
        .ok()
        .and_then(|w| m.feathers.get_mut(w))
    {
        Some(slot) => {
            *slot = from_feather(f);
            ok()
        }
        None => bad(),
    }
}

/// AEGP_CreateMaskOutlineFeather: kept in path order; its index out.
unsafe extern "C" fn create_feather(
    o: ae::AEGP_MaskOutlineValH,
    f: *const ae::AEGP_MaskFeather,
    index: *mut ae::AEGP_FeatherIndex,
) -> ae::A_Err {
    // SAFETY: the plug-in's outline, value and out value.
    let (Some(m), Some(f), Some(out)) = (unsafe { outline(o) }, unsafe { f.as_ref() }, unsafe {
        fresh(index)
    }) else {
        return bad();
    };
    let new = from_feather(f);
    let at = m
        .feathers
        .partition_point(|g| (g[0], g[1]) <= (new[0], new[1]));
    m.feathers.insert(at, new);
    *out = at as ae::AEGP_FeatherIndex;
    ok()
}

/// AEGP_DeleteMaskOutlineFeather.
unsafe extern "C" fn delete_feather(
    o: ae::AEGP_MaskOutlineValH,
    at: ae::AEGP_FeatherIndex,
) -> ae::A_Err {
    // SAFETY: the plug-in's outline.
    let Some(m) = (unsafe { outline(o) }) else {
        return bad();
    };
    match usize::try_from(at).ok().filter(|a| *a < m.feathers.len()) {
        Some(a) => {
            m.feathers.remove(a);
            ok()
        }
        None => bad(),
    }
}

// ---------------------------------------------------------------- tables

static MASK_TABLES: Mutex<Vec<(i32, &'static [Stub; STUB_SLOTS])>> = Mutex::new(Vec::new());
static OUTLINE_TABLES: Mutex<Vec<(i32, &'static [Stub; STUB_SLOTS])>> = Mutex::new(Vec::new());

/// The Layer Mask suite at `version`.
pub(super) fn mask_suite(version: i32) -> Option<*const std::ffi::c_void> {
    type M = ae::AEGP_MaskRefH;
    type E = ae::A_Err;
    type Switch = unsafe extern "C" fn(M, ae::A_Boolean) -> E;
    let given = [
        (
            "AEGP_GetLayerNumMasks",
            slot!(
                num_masks,
                unsafe extern "C" fn(ae::AEGP_LayerH, *mut ae::A_long) -> E
            ),
        ),
        (
            "AEGP_GetLayerMaskByIndex",
            slot!(
                mask_by_index,
                unsafe extern "C" fn(ae::AEGP_LayerH, ae::AEGP_MaskIndex, *mut M) -> E
            ),
        ),
        (
            "AEGP_DisposeMask",
            slot!(dispose_mask, unsafe extern "C" fn(M) -> E),
        ),
        (
            "AEGP_GetMaskName",
            slot!(mask_name, unsafe extern "C" fn(M, *mut ae::A_char) -> E),
        ),
        (
            "AEGP_SetMaskName",
            slot!(set_mask_name, unsafe extern "C" fn(M, *mut ae::A_char) -> E),
        ),
        (
            "AEGP_GetMaskInvert",
            slot!(
                mask_invert,
                unsafe extern "C" fn(M, *mut ae::A_Boolean) -> E
            ),
        ),
        (
            "AEGP_GetMaskMode",
            slot!(
                mask_mode,
                unsafe extern "C" fn(M, *mut ae::PF_MaskMode) -> E
            ),
        ),
        (
            "AEGP_GetMaskMotionBlurState",
            slot!(
                mask_blur,
                unsafe extern "C" fn(M, *mut ae::AEGP_MaskMBlur) -> E
            ),
        ),
        (
            "AEGP_GetMaskFeatherFalloff",
            slot!(
                mask_falloff,
                unsafe extern "C" fn(M, *mut ae::AEGP_MaskFeatherFalloff) -> E
            ),
        ),
        (
            "AEGP_GetMaskID",
            slot!(
                mask_id,
                unsafe extern "C" fn(M, *mut ae::AEGP_MaskIDVal) -> E
            ),
        ),
        (
            "AEGP_GetMaskColor",
            slot!(
                mask_color,
                unsafe extern "C" fn(M, *mut ae::AEGP_ColorVal) -> E
            ),
        ),
        (
            "AEGP_GetMaskLockState",
            slot!(
                mask_locked,
                unsafe extern "C" fn(M, *mut ae::A_Boolean) -> E
            ),
        ),
        (
            "AEGP_GetMaskIsRotoBezier",
            slot!(mask_roto, unsafe extern "C" fn(M, *mut ae::A_Boolean) -> E),
        ),
        ("AEGP_SetMaskInvert", slot!(set_invert, Switch)),
        ("AEGP_SetMaskLockState", slot!(set_locked, Switch)),
        ("AEGP_SetMaskIsRotoBezier", slot!(set_roto, Switch)),
        (
            "AEGP_SetMaskMode",
            slot!(set_mode, unsafe extern "C" fn(M, ae::PF_MaskMode) -> E),
        ),
        (
            "AEGP_SetMaskMotionBlurState",
            slot!(set_blur, unsafe extern "C" fn(M, ae::AEGP_MaskMBlur) -> E),
        ),
        (
            "AEGP_SetMaskFeatherFalloff",
            slot!(
                set_falloff,
                unsafe extern "C" fn(M, ae::AEGP_MaskFeatherFalloff) -> E
            ),
        ),
        (
            "AEGP_SetMaskColor",
            slot!(
                set_color,
                unsafe extern "C" fn(M, *const ae::AEGP_ColorVal) -> E
            ),
        ),
        (
            "AEGP_CreateNewMask",
            slot!(
                new_mask,
                unsafe extern "C" fn(ae::AEGP_LayerH, *mut M, *mut ae::A_long) -> E
            ),
        ),
        (
            "AEGP_DeleteMaskFromLayer",
            slot!(delete_mask, unsafe extern "C" fn(M) -> E),
        ),
        (
            "AEGP_DuplicateMask",
            slot!(duplicate_mask, unsafe extern "C" fn(M, *mut M) -> E),
        ),
    ];
    by_name(ae::kAEGPMaskSuite, version, &given, &MASK_TABLES)
}

/// The Mask Outline suite at `version`.
pub(super) fn outline_suite(version: i32) -> Option<*const std::ffi::c_void> {
    type O = ae::AEGP_MaskOutlineValH;
    type E = ae::A_Err;
    let given = [
        (
            "AEGP_IsMaskOutlineOpen",
            slot!(is_open, unsafe extern "C" fn(O, *mut ae::A_Boolean) -> E),
        ),
        (
            "AEGP_SetMaskOutlineOpen",
            slot!(set_open, unsafe extern "C" fn(O, ae::A_Boolean) -> E),
        ),
        (
            "AEGP_GetMaskOutlineNumSegments",
            slot!(num_segments, unsafe extern "C" fn(O, *mut ae::A_long) -> E),
        ),
        (
            "AEGP_GetMaskOutlineVertexInfo",
            slot!(
                vertex_info,
                unsafe extern "C" fn(O, ae::AEGP_VertexIndex, *mut ae::AEGP_MaskVertex) -> E
            ),
        ),
        (
            "AEGP_SetMaskOutlineVertexInfo",
            slot!(
                set_vertex_info,
                unsafe extern "C" fn(O, ae::AEGP_VertexIndex, *const ae::AEGP_MaskVertex) -> E
            ),
        ),
        (
            "AEGP_CreateVertex",
            slot!(
                create_vertex,
                unsafe extern "C" fn(O, ae::AEGP_VertexIndex) -> E
            ),
        ),
        (
            "AEGP_DeleteVertex",
            slot!(
                delete_vertex,
                unsafe extern "C" fn(O, ae::AEGP_VertexIndex) -> E
            ),
        ),
        (
            "AEGP_GetMaskOutlineNumFeathers",
            slot!(num_feathers, unsafe extern "C" fn(O, *mut ae::A_long) -> E),
        ),
        (
            "AEGP_GetMaskOutlineFeatherInfo",
            slot!(
                feather_info,
                unsafe extern "C" fn(O, ae::AEGP_FeatherIndex, *mut ae::AEGP_MaskFeather) -> E
            ),
        ),
        (
            "AEGP_SetMaskOutlineFeatherInfo",
            slot!(
                set_feather_info,
                unsafe extern "C" fn(O, ae::AEGP_VertexIndex, *const ae::AEGP_MaskFeather) -> E
            ),
        ),
        (
            "AEGP_CreateMaskOutlineFeather",
            slot!(
                create_feather,
                unsafe extern "C" fn(
                    O,
                    *const ae::AEGP_MaskFeather,
                    *mut ae::AEGP_FeatherIndex,
                ) -> E
            ),
        ),
        (
            "AEGP_DeleteMaskOutlineFeather",
            slot!(
                delete_feather,
                unsafe extern "C" fn(O, ae::AEGP_FeatherIndex) -> E
            ),
        ),
    ];
    by_name(ae::kAEGPMaskOutlineSuite, version, &given, &OUTLINE_TABLES)
}

#[cfg(test)]
mod tests {
    use bae_aex_host::ipc::{CompLayer, Depth, IDENTITY, StreamGroup, StreamKind, StreamNode};

    use super::*;
    use crate::host::{Call, World};

    fn part(name: &str, kind: StreamKind, value: [f64; 4]) -> StreamNode {
        StreamNode {
            match_name: name.into(),
            kind,
            value,
            ..StreamNode::default()
        }
    }

    fn group(name: &str, group: StreamGroup, children: Vec<StreamNode>) -> StreamNode {
        StreamNode {
            match_name: name.into(),
            group,
            children,
            ..StreamNode::default()
        }
    }

    /// Shapes with a mask around the middle of the comp: the frame has it where that is seen
    /// (the PF suites say it so), AEGP's suites where it is in the layer, whose middle is its
    /// origin. BAE is asked for the layer's tree when it did not come.
    #[test]
    fn a_mask_of_shapes_is_told_where_it_is_in_the_layer() {
        let at = |x: f64, y: f64| MaskPath {
            id: 1,
            name: "Mask 1".into(),
            closed: true,
            inverted: false,
            mode: 1,
            vertices: vec![[x, y, 0.0, 1.0, 0.0, 0.0]],
            opacity: 80.0,
            feather: [4.0, 4.0],
            expansion: 6.0,
            linear_falloff: false,
            feathers: Vec::new(),
        };
        let mut path = part("ADBE Mask Shape", StreamKind::Path, [0.0; 4]);
        path.path = Some(at(-60.0, -40.0));
        let mask = vec![
            path,
            part("ADBE Mask Feather", StreamKind::TwoD, [2.0, 2.0, 0.0, 0.0]),
            part("ADBE Mask Offset", StreamKind::OneD, [3.0, 0.0, 0.0, 0.0]),
        ];
        let mask = group("ADBE Mask Atom", StreamGroup::Named, mask);
        let masks = group("ADBE Mask Parade", StreamGroup::Indexed, vec![mask]);
        let root = group("ADBE Vector Layer", StreamGroup::Named, vec![masks]);
        let layer = |tree: Option<StreamNode>| CompLayer {
            id: 1,
            start: 0.0,
            in_point: 0.0,
            out_point: 5.0,
            stretch: 1.0,
            adjustment: false,
            three_d: false,
            kind: LayerKind::Shape,
            to_world: Some(IDENTITY),
            effects: Vec::new(),
            streams: Vec::new(),
            facts: None,
            tree: tree.map(std::sync::Arc::new),
            text_outlines: Vec::new(),
            nested: None,
            definitions: Vec::new(),
            keys: None,
        };
        let mut when = crate::host::tests::still_frame();
        for (kind, tree, x, wanted) in [
            (LayerKind::Shape, Some(root), -60.0, None),
            (LayerKind::Shape, None, 100.0, Some(LayerDetail::Trees)),
            // (One of a solid is in the layer anyway.)
            (LayerKind::Av, None, 100.0, None),
        ] {
            when.layer.kind = kind;
            let mut pixels = [0u8; 32];
            let mut input = World {
                width: 4,
                height: 2,
                depth: Depth::Eight,
                origin: [0, 0],
                pixels: &mut pixels,
            };
            Call::running_frame(when, &mut input, &mut [], &[layer(tree)], true, |call| {
                let frame = call.frame.as_mut().unwrap();
                frame.masks = vec![at(100.0, 50.0)];
                let told = of_layer(frame);
                assert_eq!(told[0].vertices[0][0], x);
                assert_eq!(told[0].opacity, 80.0);
                let own = x < 0.0;
                assert_eq!(told[0].feather[0], if own { 2.0 } else { 4.0 });
                assert_eq!(told[0].expansion, if own { 3.0 } else { 6.0 });
                assert_eq!(frame.layers_wanted.take(), wanted);
                assert_eq!(frame.masks[0].vertices[0][0], 100.0);
            });
        }
    }
}
