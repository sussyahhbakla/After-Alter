//! The AEGP Collection suite: lists of things a plug-in selects or hands over
//! (the Comp suite's selections), owned by the plug-in until it disposes of
//! them. An item of version 1 is one of version 2 without its last field.

use std::sync::Mutex;

use after_effects_sys as ae;

use super::{STUB_SLOTS, Stub, bad, by_name, fresh, ok};

/// A collection: its items as the plug-in reads and writes them.
struct Collection {
    items: Vec<ae::AEGP_CollectionItemV2>,
}

/// A new collection holding `items`, for the plug-in to dispose of.
pub(super) fn new_collection(items: Vec<ae::AEGP_CollectionItemV2>) -> ae::AEGP_Collection2H {
    Box::into_raw(Box::new(Collection { items })).cast()
}

/// A layer as a collection item.
pub(super) fn layer_item(layer: ae::AEGP_LayerH) -> ae::AEGP_CollectionItemV2 {
    ae::AEGP_CollectionItemV2 {
        type_: ae::AEGP_CollectionItemType_LAYER as ae::AEGP_CollectionItemType,
        u: ae::AEGP_CollectionItemV2__bindgen_ty_1 {
            layer: ae::AEGP_LayerCollectionItem { layerH: layer },
        },
        stream_refH: std::ptr::null_mut(),
    }
}

/// # Safety
/// `h` is null or a collection [`new_collection`] or AEGP_NewCollection
/// made, not disposed of.
unsafe fn collection<'a>(h: ae::AEGP_Collection2H) -> Option<&'a mut Collection> {
    // SAFETY: as the caller accepts.
    unsafe { h.cast::<Collection>().as_mut() }
}

/// The layers in collection `h`, in order (other items left out).
///
/// # Safety
/// As [`collection`].
pub(super) unsafe fn layers(h: ae::AEGP_Collection2H) -> Option<Vec<ae::AEGP_LayerH>> {
    // SAFETY: as the caller accepts.
    let c = unsafe { collection(h) }?;
    let layer = ae::AEGP_CollectionItemType_LAYER as ae::AEGP_CollectionItemType;
    // SAFETY: a layer item's union holds a layer.
    Some(
        c.items
            .iter()
            .filter(|i| i.type_ == layer)
            .map(|i| unsafe { i.u.layer.layerH })
            .collect(),
    )
}

/// AEGP_NewCollection.
unsafe extern "C" fn new(_: ae::AEGP_PluginID, out: *mut ae::AEGP_Collection2H) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    match unsafe { fresh(out) } {
        Some(out) => {
            *out = new_collection(Vec::new());
            ok()
        }
        None => bad(),
    }
}

/// AEGP_DisposeCollection.
unsafe extern "C" fn dispose(h: ae::AEGP_Collection2H) -> ae::A_Err {
    if h.is_null() {
        return bad();
    }
    // SAFETY: a collection made here, disposed of once.
    drop(unsafe { Box::from_raw(h.cast::<Collection>()) });
    ok()
}

/// AEGP_GetCollectionNumItems.
unsafe extern "C" fn count(h: ae::AEGP_Collection2H, n: *mut ae::A_u_long) -> ae::A_Err {
    // SAFETY: the plug-in's collection and out value.
    match unsafe { (collection(h), fresh(n)) } {
        (Some(c), Some(out)) => {
            *out = c.items.len() as ae::A_u_long;
            ok()
        }
        _ => bad(),
    }
}

/// AEGP_GetCollectionItemByIndex.
unsafe extern "C" fn item(
    h: ae::AEGP_Collection2H,
    index: ae::A_u_long,
    out: *mut ae::AEGP_CollectionItemV2,
) -> ae::A_Err {
    // SAFETY: the plug-in's collection and out value.
    match unsafe { (collection(h), fresh(out)) } {
        (Some(c), Some(out)) => match c.items.get(index as usize) {
            Some(i) => {
                *out = *i;
                ok()
            }
            None => bad(),
        },
        _ => bad(),
    }
}

/// AEGP_CollectionPushBack.
unsafe extern "C" fn push(
    h: ae::AEGP_Collection2H,
    item: *const ae::AEGP_CollectionItemV2,
) -> ae::A_Err {
    // SAFETY: the plug-in's collection and item.
    match unsafe { (collection(h), item.as_ref()) } {
        (Some(c), Some(i)) => {
            c.items.push(*i);
            ok()
        }
        _ => bad(),
    }
}

const _: () = assert!(
    std::mem::offset_of!(ae::AEGP_CollectionItem, u)
        == std::mem::offset_of!(ae::AEGP_CollectionItemV2, u)
        && size_of::<ae::AEGP_CollectionItem>() <= size_of::<ae::AEGP_CollectionItemV2>()
);

/// AEGP_GetCollectionItemByIndex (version 1).
unsafe extern "C" fn item_1(
    h: ae::AEGP_Collection2H,
    index: ae::A_u_long,
    out: *mut ae::AEGP_CollectionItem,
) -> ae::A_Err {
    // SAFETY: all-zero is an item: numbers and pointers alone.
    let mut whole: ae::AEGP_CollectionItemV2 = unsafe { std::mem::zeroed() };
    // SAFETY: the plug-in's collection and out value.
    let (err, out) = unsafe { (item(h, index, &mut whole), fresh(out)) };
    match out {
        // SAFETY: the same fields, in the same places (checked above).
        Some(out) if err == ok() => *out = unsafe { std::mem::transmute_copy(&whole) },
        Some(_) => return err,
        None => return bad(),
    }
    ok()
}

/// AEGP_CollectionPushBack (version 1).
unsafe extern "C" fn push_1(
    h: ae::AEGP_Collection2H,
    item: *const ae::AEGP_CollectionItem,
) -> ae::A_Err {
    // SAFETY: all-zero is an item: numbers and pointers alone.
    let mut whole: ae::AEGP_CollectionItemV2 = unsafe { std::mem::zeroed() };
    if item.is_null() {
        return bad();
    }
    // SAFETY: the plug-in's item; the same fields, in the same places
    // (checked above).
    unsafe {
        *(&raw mut whole).cast::<ae::AEGP_CollectionItem>() = *item;
        push(h, &whole)
    }
}

/// AEGP_CollectionErase: items `first` up to (not including) `last`.
unsafe extern "C" fn erase(
    h: ae::AEGP_Collection2H,
    first: ae::A_u_long,
    last: ae::A_u_long,
) -> ae::A_Err {
    // SAFETY: the plug-in's collection.
    match unsafe { collection(h) } {
        Some(c) if first <= last && last as usize <= c.items.len() => {
            c.items.drain(first as usize..last as usize);
            ok()
        }
        _ => bad(),
    }
}

fn implemented(version: i32) -> Vec<(&'static str, Stub)> {
    type H = ae::AEGP_Collection2H;
    type E = ae::A_Err;
    let (item, push) = if version < ae::kAEGPCollectionSuiteVersion2 as i32 {
        (
            slot!(
                item_1,
                unsafe extern "C" fn(H, ae::A_u_long, *mut ae::AEGP_CollectionItem) -> E
            ),
            slot!(
                push_1,
                unsafe extern "C" fn(H, *const ae::AEGP_CollectionItem) -> E
            ),
        )
    } else {
        (
            slot!(
                item,
                unsafe extern "C" fn(H, ae::A_u_long, *mut ae::AEGP_CollectionItemV2) -> E
            ),
            slot!(
                push,
                unsafe extern "C" fn(H, *const ae::AEGP_CollectionItemV2) -> E
            ),
        )
    };
    vec![
        (
            "AEGP_NewCollection",
            slot!(new, unsafe extern "C" fn(ae::AEGP_PluginID, *mut H) -> E),
        ),
        (
            "AEGP_DisposeCollection",
            slot!(dispose, unsafe extern "C" fn(H) -> E),
        ),
        (
            "AEGP_GetCollectionNumItems",
            slot!(count, unsafe extern "C" fn(H, *mut ae::A_u_long) -> E),
        ),
        ("AEGP_GetCollectionItemByIndex", item),
        ("AEGP_CollectionPushBack", push),
        (
            "AEGP_CollectionErase",
            slot!(
                erase,
                unsafe extern "C" fn(H, ae::A_u_long, ae::A_u_long) -> E
            ),
        ),
    ]
}

static TABLES: Mutex<Vec<(i32, &'static [Stub; STUB_SLOTS])>> = Mutex::new(Vec::new());

/// The suite at `version`.
pub(super) fn suite(version: i32) -> Option<*const std::ffi::c_void> {
    by_name(
        ae::kAEGPCollectionSuite,
        version,
        &implemented(version),
        &TABLES,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A collection one version of the suite made, read and changed by the other.
    #[test]
    fn both_versions_have_the_same_collections() {
        // SAFETY: the suites at those versions; every pointer is a local, layers are not read.
        unsafe {
            let one = &*suite(1).unwrap().cast::<ae::AEGP_CollectionSuite1>();
            let two = &*suite(2).unwrap().cast::<ae::AEGP_CollectionSuite2>();
            let mut h = std::ptr::null_mut();
            assert_eq!(one.AEGP_NewCollection.unwrap()(0, &mut h), ok());
            let layer = |n: usize| std::ptr::without_provenance_mut(n * 16);
            let mut item: ae::AEGP_CollectionItem = std::mem::zeroed();
            item.type_ = ae::AEGP_CollectionItemType_EFFECT as _;
            item.u.effect = ae::AEGP_EffectCollectionItem {
                layerH: layer(1),
                index: 3,
            };
            assert_eq!(one.AEGP_CollectionPushBack.unwrap()(h, &item), ok());
            let later: ae::AEGP_Collection2H = h.cast();
            let push = two.AEGP_CollectionPushBack.unwrap();
            assert_eq!(push(later, &layer_item(layer(2))), ok());

            let mut n = 0;
            assert_eq!(two.AEGP_GetCollectionNumItems.unwrap()(later, &mut n), ok());
            assert_eq!(n, 2);
            let mut whole: ae::AEGP_CollectionItemV2 = std::mem::zeroed();
            let get = two.AEGP_GetCollectionItemByIndex.unwrap();
            assert_eq!(get(later, 0, &mut whole), ok());
            assert_eq!(whole.type_, item.type_);
            assert_eq!({ whole.u.effect.index }, 3);
            assert!(whole.stream_refH.is_null());
            let get = one.AEGP_GetCollectionItemByIndex.unwrap();
            assert_eq!(get(h, 1, &mut item), ok());
            assert_eq!({ item.u.layer.layerH }, layer(2));
            assert_ne!(get(h, 2, &mut item), ok());
            assert_eq!(layers(later), Some(vec![layer(2)]));
            assert_eq!(one.AEGP_DisposeCollection.unwrap()(h), ok());
        }
    }
}
