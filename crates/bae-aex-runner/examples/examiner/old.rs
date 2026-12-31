//! The versions of suites whose functions take or give something else than the newest one's
//! (USER_CHANGED_PARAM 27): solids and selections of the Comp suite, collections, worlds, whole
//! frames, values of keyframes and markers, comments. In a comp of its own.

use std::ffi::{CStr, c_char};
use std::mem::zeroed;

use after_effects_sys as ae;

use crate::{Ask, call};

const COMP: &str = "AEGP Comp Suite";
const LIST: &str = "AEGP Collection Suite";
const WORLD: &str = "AEGP World Suite";
const RENDER: &str = "AEGP Render Suite";
const KEYS: &str = "AEGP Keyframe Suite";
const STREAM: &str = "AEGP Stream Suite";
const ITEM: &str = "AEGP Item Suite";

fn wide(text: &str) -> Vec<ae::A_UTF16Char> {
    text.encode_utf16().chain([0]).map(|u| u as _).collect()
}

fn t(value: i32, scale: u32) -> ae::A_Time {
    ae::A_Time {
        value: value as ae::A_long,
        scale: scale as ae::A_u_long,
    }
}

/// A text of the system's code page, as far as it goes.
unsafe fn narrow(text: *const c_char) -> String {
    // SAFETY: the caller's NUL-terminated text.
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}

struct Suites {
    layer: &'static ae::AEGP_LayerSuite9,
    comp: &'static ae::AEGP_CompSuite12,
    item: &'static ae::AEGP_ItemSuite9,
    stream: &'static ae::AEGP_StreamSuite6,
    key: &'static ae::AEGP_KeyframeSuite5,
}

/// # Safety
/// Called in a command of an AE host.
pub unsafe fn ask(a: &Ask) {
    // SAFETY: as the caller says; the suites' structs at those versions.
    unsafe {
        let all = (
            a.suite(ae::kAEGPLayerSuite, ae::kAEGPLayerSuiteVersion9 as u32),
            a.suite(ae::kAEGPCompSuite, ae::kAEGPCompSuiteVersion12 as u32),
            a.suite(ae::kAEGPItemSuite, ae::kAEGPItemSuiteVersion9 as u32),
            a.suite(ae::kAEGPStreamSuite, ae::kAEGPStreamSuiteVersion6 as u32),
            a.suite(
                ae::kAEGPKeyframeSuite,
                ae::kAEGPKeyframeSuiteVersion5 as u32,
            ),
        );
        let (Some(layer), Some(comp), Some(item), Some(stream), Some(key)) = all else {
            return;
        };
        let s = Suites {
            layer,
            comp,
            item,
            stream,
            key,
        };
        worlds(a);
        let Some(made) = comps(a, &s) else { return };
        selections(a, &s, made, "");
        // (BAE has a selection in the comp only that is open.)
        if let Some((_, layer)) = crate::project::layers(a).first() {
            let mut open = std::ptr::null_mut();
            call!(s.layer, AEGP_GetLayerParentComp(*layer, &mut open));
            selections(a, &s, open, "open: ");
        }
        comments(a, &s, made);
        frames(a, &s, made);
        solids(a, &s, made);
        names(a, &s, made);
        keys(a, &s, made);
        expressions(a, &s, made);
        markers(a, &s);
    }
}

const SQUARE: ae::A_Ratio = ae::A_Ratio { num: 1, den: 1 };
const RATE: ae::A_Ratio = ae::A_Ratio { num: 25, den: 1 };

/// Layer `layer` as `<index> <name> <duration>`.
unsafe fn layer_of(a: &Ask, s: &Suites, layer: ae::AEGP_LayerH) -> String {
    if layer.is_null() {
        return "none".into();
    }
    // SAFETY: the host's suites and handles; out values are locals.
    unsafe {
        let (mut index, mut long): (_, ae::A_Time) = (-7, zeroed());
        call!(s.layer, AEGP_GetLayerIndex(layer, &mut index));
        let mode = ae::AEGP_LTimeMode_CompTime as ae::AEGP_LTimeMode;
        call!(s.layer, AEGP_GetLayerDuration(layer, mode, &mut long));
        let (mut name, mut source) = (std::ptr::null_mut(), std::ptr::null_mut());
        call!(
            s.layer,
            AEGP_GetLayerName(a.id(), layer, &mut name, &mut source)
        );
        let (name, source) = (a.text(name), a.text(source));
        let long = f64::from(long.value) / f64::from(long.scale.max(1));
        format!("{index} {name} of {source} lasts {long:.3}")
    }
}

/// A comp made by the first version, which gives its item, and a solid of each.
unsafe fn comps(a: &Ask, s: &Suites) -> Option<ae::AEGP_CompH> {
    // SAFETY: as in `layer_of`.
    unsafe {
        let old: &ae::AEGP_CompSuite1 =
            a.suite(ae::kAEGPCompSuite, ae::kAEGPCompSuiteVersion1 as u32)?;
        let mut item = std::ptr::null_mut();
        let e = call!(
            old,
            AEGP_CreateComp(
                std::ptr::null_mut(),
                c"old comp".as_ptr(),
                64,
                32,
                &SQUARE,
                &t(4, 1),
                &RATE,
                &mut item
            )
        );
        let mut comp = std::ptr::null_mut();
        let back = call!(s.comp, AEGP_GetCompFromItem(item, &mut comp));
        let mut size = [-7; 2];
        let [w, h] = &mut size;
        let sized = call!(s.item, AEGP_GetItemDimensions(item, w, h));
        a.note(
            COMP,
            "4 AEGP_CreateComp",
            e,
            format!("comp of it {back}, size {sized} {}x{}", size[0], size[1]),
        );
        if comp.is_null() {
            return None;
        }
        let red = ae::AEGP_ColorVal {
            alphaF: 1.0,
            redF: 1.0,
            greenF: 0.0,
            blueF: 0.0,
        };
        let mut layer = std::ptr::null_mut();
        let e = call!(
            old,
            AEGP_CreateSolidInComp(c"solid 4".as_ptr(), 64, 32, &red, item, &mut layer)
        );
        a.note(COMP, "4 AEGP_CreateSolidInComp", e, layer_of(a, s, layer));
        let second: Option<&ae::AEGP_CompSuite2> =
            a.suite(ae::kAEGPCompSuite, ae::kAEGPCompSuiteVersion2 as u32);
        if let Some(old) = second {
            for (name, long) in [(c"solid 6", Some(t(2, 1))), (c"solid 6 whole", None)] {
                let mut layer = std::ptr::null_mut();
                let long = long.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
                let e = call!(
                    old,
                    AEGP_CreateSolidInComp(name.as_ptr(), 64, 32, &red, item, long, &mut layer)
                );
                a.note(
                    COMP,
                    &format!("6 AEGP_CreateSolidInComp {name:?}"),
                    e,
                    layer_of(a, s, layer),
                );
            }
        }
        let third: Option<&ae::AEGP_CompSuite3> =
            a.suite(ae::kAEGPCompSuite, ae::kAEGPCompSuiteVersion3 as u32);
        if let Some(old) = third {
            let mut layer = std::ptr::null_mut();
            let name = c"solid 7";
            let e = call!(
                old,
                AEGP_CreateSolidInComp(name.as_ptr(), 64, 32, &red, comp, &t(3, 1), &mut layer)
            );
            a.note(COMP, "7 AEGP_CreateSolidInComp", e, layer_of(a, s, layer));
        }
        Some(comp)
    }
}

unsafe fn nth(s: &Suites, comp: ae::AEGP_CompH, index: i32) -> ae::AEGP_LayerH {
    let mut layer = std::ptr::null_mut();
    // SAFETY: as in `layer_of`.
    unsafe {
        call!(
            s.layer,
            AEGP_GetCompLayerByIndex(comp, index as _, &mut layer)
        )
    };
    layer
}

/// A collection of the first version, item by item.
unsafe fn told(
    a: &Ask,
    s: &Suites,
    list: &ae::AEGP_CollectionSuite1,
    h: ae::AEGP_CollectionH,
) -> String {
    // SAFETY: as in `layer_of`; a union's member is the one its type says.
    unsafe {
        let mut n = 77;
        let e = call!(list, AEGP_GetCollectionNumItems(h, &mut n));
        let mut said = format!("{e} {n}:");
        for i in 0..n.min(9) {
            let mut item: ae::AEGP_CollectionItem = zeroed();
            call!(list, AEGP_GetCollectionItemByIndex(h, i, &mut item));
            let kind = item.type_ as u32;
            said += &match kind {
                k if k == ae::AEGP_CollectionItemType_LAYER as u32 => {
                    format!(" [layer {}]", layer_of(a, s, item.u.layer.layerH))
                }
                k if k == ae::AEGP_CollectionItemType_MASK as u32 => {
                    format!(" [mask {}]", item.u.mask.index)
                }
                k if k == ae::AEGP_CollectionItemType_EFFECT as u32 => {
                    format!(" [effect {}]", item.u.effect.index)
                }
                k => format!(" [type {k}]"),
            };
        }
        said
    }
}

fn layer_item(layer: ae::AEGP_LayerH) -> ae::AEGP_CollectionItem {
    // SAFETY: all-zero is an item: numbers and pointers alone.
    let mut item: ae::AEGP_CollectionItem = unsafe { zeroed() };
    item.type_ = ae::AEGP_CollectionItemType_LAYER as _;
    item.u.layer = ae::AEGP_LayerCollectionItem { layerH: layer };
    item
}

unsafe fn selections(a: &Ask, s: &Suites, comp: ae::AEGP_CompH, of: &str) {
    // SAFETY: as in `layer_of`.
    unsafe {
        let lists: Option<&ae::AEGP_CollectionSuite1> = a.suite(ae::kAEGPCollectionSuite, 1);
        let new: Option<&ae::AEGP_CollectionSuite2> = a.suite(ae::kAEGPCollectionSuite, 2);
        let (Some(list), Some(new)) = (lists, new) else {
            return;
        };
        let mut h = std::ptr::null_mut();
        let e = call!(list, AEGP_NewCollection(a.id(), &mut h));
        a.note(
            LIST,
            &format!("{of}1 AEGP_NewCollection"),
            e,
            told(a, s, list, h),
        );
        for index in [0, 2, 3] {
            let item = layer_item(nth(s, comp, index));
            let e = call!(list, AEGP_CollectionPushBack(h, &item));
            let about = format!("{of}1 AEGP_CollectionPushBack {index}");
            a.note(LIST, &about, e, told(a, s, list, h));
        }
        // (Beyond what there is After Effects does not live through it.)
        for (first, last) in [(1, 2), (0, 0)] {
            let e = call!(list, AEGP_CollectionErase(h, first, last));
            let about = format!("{of}1 AEGP_CollectionErase {first} {last}");
            a.note(LIST, &about, e, told(a, s, list, h));
        }
        macro_rules! selected {
            ($($suite:ident $version:literal)*) => {$(
                let suite: Option<&ae::$suite> = a.suite(ae::kAEGPCompSuite, $version);
                if let Some(suite) = suite {
                    // One more layer each time, so that a selection is not the last one's.
                    let layer = layer_item(nth(s, comp, 1));
                    call!(list, AEGP_CollectionPushBack(h, &layer));
                    let e = call!(suite, AEGP_SetSelection(comp, h));
                    a.note(COMP, &format!("{of}{} AEGP_SetSelection", $version), e, told(a, s, list, h));
                    let mut now = std::ptr::null_mut();
                    let e = call!(suite, AEGP_GetNewCollectionFromCompSelection(a.id(), comp, &mut now));
                    let about = format!("{of}{} AEGP_GetNewCollectionFromCompSelection", $version);
                    a.note(COMP, &about, e, told(a, s, list, now));
                    if !now.is_null() {
                        call!(list, AEGP_DisposeCollection(now));
                    }
                    let mut now = std::ptr::null_mut();
                    let e = call!(s.comp, AEGP_GetNewCollectionFromCompSelection(a.id(), comp, &mut now));
                    let mut n = 77;
                    call!(new, AEGP_GetCollectionNumItems(now, &mut n));
                    a.note(COMP, &format!("{of}26 the selection after {}", $version), e, n);
                    if !now.is_null() {
                        call!(new, AEGP_DisposeCollection(now));
                    }
                }
            )*};
        }
        selected!(AEGP_CompSuite1 4 AEGP_CompSuite2 6 AEGP_CompSuite3 7);
        let e = call!(list, AEGP_DisposeCollection(h));
        a.note(LIST, &format!("{of}1 AEGP_DisposeCollection"), e, "");
    }
}

unsafe fn comments(a: &Ask, s: &Suites, comp: ae::AEGP_CompH) {
    // SAFETY: as in `layer_of`; the buffer has room for what is asked.
    unsafe {
        let mut item = std::ptr::null_mut();
        call!(s.comp, AEGP_GetItemFromComp(comp, &mut item));
        macro_rules! said {
            ($($suite:ident $version:literal)*) => {$(
                let suite: Option<&ae::$suite> = a.suite(ae::kAEGPItemSuite, $version);
                if let Some(suite) = suite {
                    for text in ["", "a note", "备注 é"] {
                        let to = wide(text);
                        call!(s.item, AEGP_SetItemComment(item, to.as_ptr()));
                        let mut n = 77;
                        let e = call!(suite, AEGP_GetItemCommentLength(item, &mut n));
                        a.note(ITEM, &format!("{} AEGP_GetItemCommentLength {text:?}", $version), e, n);
                        for room in [0u32, 1, 4, n as u32, n as u32 + 1, 60] {
                            let mut buffer = [b'*' as c_char; 64];
                            let e = call!(suite, AEGP_GetItemComment(item, room as _, buffer.as_mut_ptr()));
                            // (All of it, to see where it ends.)
                            let used = buffer.iter().rposition(|c| *c != b'*' as c_char).map_or(0, |n| n + 1);
                            let bytes: Vec<String> = buffer[..used].iter().map(|c| format!("{:02x}", *c as u8)).collect();
                            a.note(ITEM, &format!("{} AEGP_GetItemComment {text:?} {room}", $version), e, bytes.join(" "));
                        }
                    }
                    let e = call!(suite, AEGP_SetItemComment(item, c"set by it".as_ptr()));
                    let mut now = std::ptr::null_mut();
                    call!(s.item, AEGP_GetItemComment(item, &mut now));
                    a.note(ITEM, concat!($version, " AEGP_SetItemComment"), e, a.text(now));
                }
            )*};
        }
        said!(AEGP_ItemSuite4 6 AEGP_ItemSuite5 7 AEGP_ItemSuite6 10 AEGP_ItemSuite7 11 AEGP_ItemSuite8 13);
        call!(s.item, AEGP_SetItemComment(item, wide("").as_ptr()));
    }
}

unsafe fn worlds(a: &Ask) {
    // SAFETY: as in `layer_of`; pixels within the world.
    unsafe {
        let suite: Option<&ae::AEGP_WorldSuite1> = a.suite(ae::kAEGPWorldSuite, 1);
        let Some(w) = suite else { return };
        for kind in 0..=4 {
            let mut world = std::ptr::null_mut();
            let e = call!(w, AEGP_New(a.id(), kind, 7, 3, &mut world));
            a.note(
                WORLD,
                &format!("1 AEGP_New type {kind}"),
                e,
                !world.is_null(),
            );
            if world.is_null() {
                continue;
            }
            let (mut of, mut wide, mut high, mut row) = (77, -7, -7, 77);
            let typed = call!(w, AEGP_GetType(world, &mut of));
            let sized = call!(w, AEGP_GetSize(world, &mut wide, &mut high));
            let rows = call!(w, AEGP_GetRowBytes(world, &mut row));
            let mut effect: ae::PF_EffectWorld = zeroed();
            let filled = call!(w, AEGP_FillOutPFEffectWorld(world, &mut effect));
            let (mut eight, mut sixteen) = (std::ptr::null_mut(), std::ptr::null_mut());
            let in8 = call!(w, AEGP_GetBaseAddr8(world, &mut eight));
            let in16 = call!(w, AEGP_GetBaseAddr16(world, &mut sixteen));
            a.note(
                WORLD,
                &format!("1 of type {kind}"),
                0,
                format!(
                    "type {typed} {of} size {sized} {wide}x{high} row {rows} {} effect {filled} {}x{} {} base 8 {in8} {} base 16 {in16} {}",
                    row >= 28,
                    effect.width,
                    effect.height,
                    effect.rowbytes as i64 == row as i64,
                    !eight.is_null(),
                    !sixteen.is_null()
                ),
            );
            if kind == 1 && !eight.is_null() {
                *eight = ae::PF_Pixel8 {
                    alpha: 255,
                    red: 255,
                    green: 255,
                    blue: 255,
                };
            }
            let quality = ae::PF_Quality_HI as ae::PF_Quality;
            let blurred = call!(w, AEGP_FastBlur(1.0, 0, quality, world));
            a.note(
                WORLD,
                &format!("1 AEGP_FastBlur type {kind}"),
                blurred,
                if kind == 1 && !eight.is_null() {
                    (*eight).alpha < 255
                } else {
                    false
                },
            );
            let e = call!(w, AEGP_Dispose(world));
            a.note(WORLD, &format!("1 AEGP_Dispose type {kind}"), e, "");
        }
    }
}

/// What there is of a whole frame.
unsafe fn frame(a: &Ask, world: ae::AEGP_WorldH, region: &ae::A_LRect) -> String {
    // SAFETY: as in `worlds`.
    unsafe {
        let suite: Option<&ae::AEGP_WorldSuite3> = a.suite(ae::kAEGPWorldSuite, 3);
        let (Some(w), false) = (suite, world.is_null()) else {
            return "none".into();
        };
        let (mut wide, mut high, mut pixels) = (0, 0, std::ptr::null_mut());
        call!(w, AEGP_GetSize(world, &mut wide, &mut high));
        call!(w, AEGP_GetBaseAddr8(world, &mut pixels));
        let first = pixels.as_ref().map_or("none".into(), |p| {
            format!("{} {} {} {}", p.alpha, p.red, p.green, p.blue)
        });
        format!(
            "{wide}x{high} region {} {} {} {} first {first}",
            region.left, region.top, region.right, region.bottom
        )
    }
}

unsafe fn frames(a: &Ask, s: &Suites, comp: ae::AEGP_CompH) {
    // SAFETY: as in `layer_of`.
    unsafe {
        let options: Option<&ae::AEGP_RenderOptionsSuite4> = a.suite(
            ae::kAEGPRenderOptionsSuite,
            ae::kAEGPRenderOptionsSuiteVersion4 as u32,
        );
        let Some(o) = options else { return };
        let mut item = std::ptr::null_mut();
        call!(s.comp, AEGP_GetItemFromComp(comp, &mut item));
        let (mut one, mut two) = (std::ptr::null_mut(), std::ptr::null_mut());
        call!(o, AEGP_NewFromItem(a.id(), item, &mut one));
        call!(o, AEGP_SetWorldType(one, ae::AEGP_WorldType_8 as _));
        call!(o, AEGP_SetTime(one, t(1, 1)));
        if one.is_null() {
            return;
        }
        let e = call!(o, AEGP_Duplicate(a.id(), one, &mut two));
        a.note("AEGP Render Options Suite", "AEGP_Duplicate", e, "");
        macro_rules! drawn {
            ($($suite:ident $version:literal)*) => {$(
                let suite: Option<&ae::$suite> = a.suite(ae::kAEGPRenderSuite, $version);
                if let Some(r) = suite {
                    let mut receipt = std::ptr::null_mut();
                    let e = call!(r, AEGP_RenderAndCheckoutFrame(one, None, std::ptr::null_mut(), &mut receipt));
                    let (mut world, mut region): (_, ae::A_LRect) = (std::ptr::null_mut(), zeroed());
                    let (mut in_it, mut all) = (-7, -7);
                    if !receipt.is_null() {
                        in_it = call!(r, AEGP_GetReceiptWorld(receipt, &mut world));
                        all = call!(r, AEGP_GetRenderedRegion(receipt, &mut region));
                    }
                    a.note(RENDER, concat!($version, " AEGP_RenderAndCheckoutFrame"), e, format!("world {in_it} region {all} {}", frame(a, world, &region)));
                    if !receipt.is_null() {
                        let e = call!(r, AEGP_CheckinFrame(receipt));
                        a.note(RENDER, concat!($version, " AEGP_CheckinFrame"), e, "");
                    }
                }
            )*};
        }
        drawn!(AEGP_RenderSuite1 1 AEGP_RenderSuite2 2 AEGP_RenderSuite3 3 AEGP_RenderSuite4 5 AEGP_RenderSuite5 8);
        // Whether one frame is enough for another: a time, a size, a depth.
        let suite: Option<&ae::AEGP_RenderSuite5> =
            a.suite(ae::kAEGPRenderSuite, ae::kAEGPRenderSuiteVersion5 as u32);
        let Some(r) = suite else { return };
        let enough = |about: &str| {
            let mut is = 9;
            let e = call!(r, AEGP_IsRenderedFrameSufficient(one, two, &mut is));
            a.note(
                RENDER,
                &format!("AEGP_IsRenderedFrameSufficient {about}"),
                e,
                is,
            );
        };
        enough("the same");
        call!(o, AEGP_SetTime(two, t(2, 1)));
        enough("another time");
        call!(o, AEGP_SetTime(two, t(1, 1)));
        call!(o, AEGP_SetDownsampleFactor(two, 2, 2));
        enough("half as large");
        call!(o, AEGP_SetDownsampleFactor(two, 1, 1));
        call!(o, AEGP_SetDownsampleFactor(one, 2, 2));
        enough("twice as large");
        call!(o, AEGP_SetDownsampleFactor(one, 1, 1));
        call!(o, AEGP_SetWorldType(two, ae::AEGP_WorldType_16 as _));
        enough("deeper");
        call!(o, AEGP_SetWorldType(two, ae::AEGP_WorldType_8 as _));
        // Whether something changed since then.
        let mut stamp: ae::AEGP_TimeStamp = zeroed();
        let e = call!(r, AEGP_GetCurrentTimestamp(&mut stamp));
        a.note(RENDER, "AEGP_GetCurrentTimestamp", e, "");
        let changed = |about: &str| {
            let mut is = 9;
            let e = call!(
                r,
                AEGP_HasItemChangedSinceTimestamp(item, &t(0, 1), &t(4, 1), &stamp, &mut is)
            );
            a.note(
                RENDER,
                &format!("AEGP_HasItemChangedSinceTimestamp {about}"),
                e,
                is,
            );
            let mut is = 9;
            let e = call!(r, AEGP_IsItemWorthwhileToRender(one, &stamp, &mut is));
            a.note(
                RENDER,
                &format!("AEGP_IsItemWorthwhileToRender {about}"),
                e,
                is,
            );
        };
        changed("nothing changed");
        let color = ae::AEGP_ColorVal {
            alphaF: 1.0,
            redF: 0.0,
            greenF: 0.0,
            blueF: 1.0,
        };
        call!(s.comp, AEGP_SetCompBGColor(comp, &color));
        changed("the background changed");
        let video = ae::AEGP_LayerFlag_VIDEO_ACTIVE as ae::AEGP_LayerFlags;
        call!(
            s.layer,
            AEGP_SetLayerFlag(nth(s, comp, 0), video as _, 0 as _)
        );
        changed("a layer went");
        call!(
            s.layer,
            AEGP_SetLayerFlag(nth(s, comp, 0), video as _, 1 as _)
        );
        for handle in [one, two] {
            if !handle.is_null() {
                call!(o, AEGP_Dispose(handle));
            }
        }
    }
}

/// The colour and size of a solid, and what comes after it, as the Item suite had it.
unsafe fn solids(a: &Ask, s: &Suites, comp: ae::AEGP_CompH) {
    // SAFETY: as in `layer_of`.
    unsafe {
        let old: Option<&ae::AEGP_ItemSuite3> =
            a.suite(ae::kAEGPItemSuite, ae::kAEGPItemSuiteVersion3 as u32);
        let Some(old) = old else { return };
        let (mut item, mut next) = (std::ptr::null_mut(), std::ptr::null_mut());
        call!(s.layer, AEGP_GetLayerSourceItem(nth(s, comp, 0), &mut item));
        let told = |about: &str| {
            let mut c: ae::AEGP_ColorVal = zeroed();
            let e = call!(old, AEGP_GetItemSolidColor(item, &mut c));
            let mut size = [-7; 2];
            let [w, h] = &mut size;
            call!(s.item, AEGP_GetItemDimensions(item, w, h));
            a.note(
                ITEM,
                &format!("5 AEGP_GetItemSolidColor {about}"),
                e,
                format!(
                    "{:.3} {:.3} {:.3} {:.3} of {}x{}",
                    c.alphaF, c.redF, c.greenF, c.blueF, size[0], size[1]
                ),
            );
        };
        told("at first");
        let color = ae::AEGP_ColorVal {
            alphaF: 1.0,
            redF: 0.25,
            greenF: 0.5,
            blueF: 0.75,
        };
        let e = call!(old, AEGP_SetSolidColor(item, color));
        a.note(ITEM, "5 AEGP_SetSolidColor", e, "");
        let e = call!(old, AEGP_SetSolidDimensions(item, 80, 40));
        a.note(ITEM, "5 AEGP_SetSolidDimensions", e, "");
        told("changed");
        let e = call!(old, AEGP_GetNextItem(item, &mut next));
        let mut name = std::ptr::null_mut();
        if !next.is_null() {
            call!(s.item, AEGP_GetItemName(a.id(), next, &mut name));
        }
        a.note(ITEM, "5 AEGP_GetNextItem", e, a.text(name));
        // (Later its layer is asked about at the first size.)
        call!(old, AEGP_SetSolidDimensions(item, 64, 32));
    }
}

/// A mask's name, longer than there is room for.
unsafe fn names(a: &Ask, s: &Suites, comp: ae::AEGP_CompH) {
    const M: &str = "AEGP Layer Mask Suite";
    // SAFETY: as in `layer_of`; a buffer with room.
    unsafe {
        let old: Option<&ae::AEGP_MaskSuite4> =
            a.suite(ae::kAEGPMaskSuite, ae::kAEGPMaskSuiteVersion4 as u32);
        let Some(old) = old else { return };
        let (mut mask, mut at) = (std::ptr::null_mut(), -7);
        call!(old, AEGP_CreateNewMask(nth(s, comp, 0), &mut mask, &mut at));
        if mask.is_null() {
            return;
        }
        for name in [
            c"a mask",
            c"a mask with a name of more than thirty letters",
            c"",
        ] {
            let mut to = [0 as c_char; 64];
            for (to, from) in to.iter_mut().zip(name.to_bytes()) {
                *to = *from as _;
            }
            let e = call!(old, AEGP_SetMaskName(mask, to.as_mut_ptr()));
            let mut said = [b'*' as c_char; 80];
            said[79] = 0;
            let got = call!(old, AEGP_GetMaskName(mask, said.as_mut_ptr()));
            let used = said.iter().position(|c| *c == 0).unwrap_or(0);
            a.note(
                M,
                &format!("5 AEGP_SetMaskName {name:?}"),
                e,
                format!("{got} {used} {}", narrow(said[..].as_ptr())),
            );
        }
        call!(old, AEGP_DisposeMask(mask));
    }
}

/// Two keyframes of a layer's position and opacity, read and set by the old versions.
unsafe fn keys(a: &Ask, s: &Suites, comp: ae::AEGP_CompH) {
    // SAFETY: as in `layer_of`.
    unsafe {
        let layer = nth(s, comp, 0);
        let mode = ae::AEGP_LTimeMode_CompTime as ae::AEGP_LTimeMode;
        for (what, which) in [
            ("opacity", ae::AEGP_LayerStream_OPACITY as u32),
            ("position", ae::AEGP_LayerStream_POSITION as u32),
        ] {
            let mut h = std::ptr::null_mut();
            call!(
                s.stream,
                AEGP_GetNewLayerStream(a.id(), layer, which as _, &mut h)
            );
            if h.is_null() {
                continue;
            }
            for second in [0, 1] {
                let mut at = -7;
                let e = call!(s.key, AEGP_InsertKeyframe(h, mode, &t(second, 1), &mut at));
                a.note(
                    KEYS,
                    &format!("5 AEGP_InsertKeyframe {what} {second}"),
                    e,
                    at,
                );
            }
            macro_rules! told {
                ($($suite:ident $version:literal)*) => {$(
                    let suite: Option<&ae::$suite> = a.suite(ae::kAEGPKeyframeSuite, $version);
                    if let Some(k) = suite {
                        let mut v: ae::AEGP_StreamValue = zeroed();
                        v.streamH = h;
                        v.val.three_d = ae::AEGP_ThreeDVal { x: 10.0 * f64::from($version), y: 20.0, z: 0.0 };
                        let e = call!(k, AEGP_SetKeyframeValue(h, 1, &v));
                        a.note(KEYS, &format!("{} AEGP_SetKeyframeValue {what}", $version), e, "");
                        for at in 0..3 {
                            let mut v: ae::AEGP_StreamValue = zeroed();
                            let e = call!(k, AEGP_GetNewKeyframeValue(a.id(), h, at, &mut v));
                            let said = v.val.three_d;
                            let said = if what == "opacity" { format!("{:.3}", said.x) } else { format!("{:.3} {:.3} {:.3}", said.x, said.y, said.z) };
                            a.note(KEYS, &format!("{} AEGP_GetNewKeyframeValue {what} {at}", $version), e, format!("{} {said}", v.streamH == h));
                        }
                        let (mut before, mut after): (ae::AEGP_StreamValue, ae::AEGP_StreamValue) = (zeroed(), zeroed());
                        before.streamH = h;
                        before.val.three_d = ae::AEGP_ThreeDVal { x: -3.0, y: f64::from($version), z: 0.0 };
                        after.streamH = h;
                        after.val.three_d = ae::AEGP_ThreeDVal { x: 3.0, y: -f64::from($version), z: 0.0 };
                        let e = call!(k, AEGP_SetKeyframeSpatialTangents(h, 1, &before, &after));
                        a.note(KEYS, &format!("{} AEGP_SetKeyframeSpatialTangents {what}", $version), e, "");
                        let (mut before, mut after): (ae::AEGP_StreamValue, ae::AEGP_StreamValue) = (zeroed(), zeroed());
                        let e = call!(k, AEGP_GetNewKeyframeSpatialTangents(a.id(), h, 1, &mut before, &mut after));
                        let (b, f) = (before.val.three_d, after.val.three_d);
                        a.note(KEYS, &format!("{} AEGP_GetNewKeyframeSpatialTangents {what}", $version), e, format!("{:.3} {:.3} {:.3}, {:.3} {:.3} {:.3}", b.x, b.y, b.z, f.x, f.y, f.z));
                    }
                )*};
            }
            told!(AEGP_KeyframeSuite1 1 AEGP_KeyframeSuite2 2 AEGP_KeyframeSuite3 3);
            macro_rules! added {
                ($($suite:ident $version:literal)*) => {$(
                    let suite: Option<&ae::$suite> = a.suite(ae::kAEGPKeyframeSuite, $version);
                    if let Some(k) = suite {
                        let (mut many, mut at) = (std::ptr::null_mut(), -7);
                        call!(k, AEGP_StartAddKeyframes(h, &mut many));
                        call!(k, AEGP_AddKeyframes(many, mode, &t(2, 1), &mut at));
                        let mut v: ae::AEGP_StreamValue = zeroed();
                        v.streamH = h;
                        v.val.three_d = ae::AEGP_ThreeDVal { x: 50.0 + f64::from($version), y: 5.0, z: 0.0 };
                        let e = call!(k, AEGP_SetAddKeyframe(many, at as _, &v));
                        let ended = call!(k, AEGP_EndAddKeyframes(1 as _, many));
                        let mut v: ae::AEGP_StreamValue = zeroed();
                        call!(k, AEGP_GetNewKeyframeValue(a.id(), h, 2, &mut v));
                        a.note(KEYS, &format!("{} AEGP_SetAddKeyframe {what}", $version), e, format!("index {at} ended {ended} is {:.3}", v.val.three_d.x));
                    }
                )*};
            }
            added!(AEGP_KeyframeSuite2 2 AEGP_KeyframeSuite3 3);
            call!(s.stream, AEGP_DisposeStream(h));
        }
    }
}

/// A layer's expression, read and set by every version: some have it in UTF-16.
unsafe fn expressions(a: &Ask, s: &Suites, comp: ae::AEGP_CompH) {
    // SAFETY: as in `layer_of`.
    unsafe {
        let which = ae::AEGP_LayerStream_ROTATION as u32;
        let mut h = std::ptr::null_mut();
        call!(
            s.stream,
            AEGP_GetNewLayerStream(a.id(), nth(s, comp, 0), which as _, &mut h)
        );
        if h.is_null() {
            return;
        }
        let text = wide("5 // é");
        let e = call!(s.stream, AEGP_SetExpression(a.id(), h, text.as_ptr()));
        a.note(STREAM, "11 AEGP_SetExpression", e, "");
        macro_rules! read {
            ($($suite:ident $version:literal)*) => {$(
                let old: Option<&ae::$suite> = a.suite(ae::kAEGPStreamSuite, $version);
                if let Some(old) = old {
                    let mut text = std::ptr::null_mut();
                    let e = call!(old, AEGP_GetExpression(a.id(), h, &mut text));
                    let bytes = if text.is_null() { Vec::new() } else { a.bytes(text) };
                    let said: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
                    a.note(STREAM, concat!($version, " AEGP_GetExpression"), e, said.join(" "));
                }
            )*};
        }
        read!(AEGP_StreamSuite1 4 AEGP_StreamSuite2 7 AEGP_StreamSuite3 8 AEGP_StreamSuite4 9 AEGP_StreamSuite5 10 AEGP_StreamSuite6 11);
        macro_rules! named {
            ($($suite:ident $version:literal)*) => {$(
                let old: Option<&ae::$suite> = a.suite(ae::kAEGPStreamSuite, $version);
                if let Some(old) = old {
                    let mut name = [b'*' as c_char; 80];
                    name[79] = 0;
                    let e = call!(old, AEGP_GetStreamName(h, 1 as _, name.as_mut_ptr()));
                    let used = name.iter().position(|c| *c == 0).unwrap_or(0);
                    a.note(STREAM, concat!($version, " AEGP_GetStreamName"), e, format!("{used} {}", narrow(name[..].as_ptr())));
                }
            )*};
        }
        named!(AEGP_StreamSuite1 4 AEGP_StreamSuite2 7 AEGP_StreamSuite3 8);
        macro_rules! set {
            ($($suite:ident $version:literal $text:literal)*) => {$(
                let old: Option<&ae::$suite> = a.suite(ae::kAEGPStreamSuite, $version);
                if let Some(old) = old {
                    let e = call!(old, AEGP_SetExpression(a.id(), h, $text.as_ptr()));
                    let mut text = std::ptr::null_mut();
                    call!(s.stream, AEGP_GetExpression(a.id(), h, &mut text));
                    a.note(STREAM, concat!($version, " AEGP_SetExpression"), e, a.text(text));
                }
            )*};
        }
        set!(AEGP_StreamSuite1 4 c"4 + 0" AEGP_StreamSuite2 7 c"7 + 0" AEGP_StreamSuite3 8 c"8 + 0" AEGP_StreamSuite4 9 c"9 + 0");
        call!(s.stream, AEGP_DisposeStream(h));
    }
}

/// An old marker value: a handle to four texts.
unsafe fn marker(h: ae::AEGP_MarkerValH) -> String {
    // SAFETY: a handle of the host's, or null: a pointer to a pointer to the struct.
    unsafe {
        let Some(m) = h.as_ref().and_then(|m| m.as_ref()) else {
            return "none".into();
        };
        let [name, url, target, chapter] = [
            m.nameAC.as_ptr(),
            m.urlAC.as_ptr(),
            m.targetAC.as_ptr(),
            m.chapterAC.as_ptr(),
        ]
        .map(|p| narrow(p.cast()));
        format!("{name:?} {url:?} {target:?} {chapter:?}")
    }
}

/// The markers of the layer `still` in the scene's first comp, which the old versions give in
/// another shape.
unsafe fn markers(a: &Ask, s: &Suites) {
    // SAFETY: as in `layer_of`.
    unsafe {
        let layers = crate::project::layers(a);
        let Some((_, layer)) = layers.iter().find(|(name, _)| name.contains("still")) else {
            return a.note(KEYS, "the layer \"still\"", -1, "not there");
        };
        let mut h = std::ptr::null_mut();
        let which = ae::AEGP_LayerStream_MARKER as u32;
        call!(
            s.stream,
            AEGP_GetNewLayerStream(a.id(), *layer, which as _, &mut h)
        );
        if h.is_null() {
            return;
        }
        let mode = ae::AEGP_LTimeMode_CompTime as ae::AEGP_LTimeMode;
        macro_rules! values {
            ($($suite:ident $version:literal $keys:ident $of:literal)*) => {$(
                let streams: Option<&ae::$suite> = a.suite(ae::kAEGPStreamSuite, $version);
                let keys: Option<&ae::$keys> = a.suite(ae::kAEGPKeyframeSuite, $of);
                if let (Some(old), Some(k)) = (streams, keys) {
                    for at in 0..2 {
                        let mut v: ae::AEGP_StreamValue = zeroed();
                        let e = call!(k, AEGP_GetNewKeyframeValue(a.id(), h, at, &mut v));
                        a.note(KEYS, &format!("{} AEGP_GetNewKeyframeValue marker {at}", $of), e, marker(v.val.markerH));
                        if e == 0 {
                            let e = call!(old, AEGP_DisposeStreamValue(&mut v));
                            a.note(STREAM, &format!("{} AEGP_DisposeStreamValue marker {at}", $version), e, v.val.markerH.is_null());
                        }
                    }
                    for hundredths in [0, 40, 70, 100] {
                        let mut v: ae::AEGP_StreamValue = zeroed();
                        let e = call!(old, AEGP_GetNewStreamValue(a.id(), h, mode, &t(hundredths, 100), 0 as _, &mut v));
                        a.note(STREAM, &format!("{} AEGP_GetNewStreamValue marker {hundredths}", $version), e, marker(v.val.markerH));
                        if e == 0 {
                            call!(old, AEGP_DisposeStreamValue(&mut v));
                        }
                    }
                }
            )*};
        }
        values!(AEGP_StreamSuite1 4 AEGP_KeyframeSuite1 1 AEGP_StreamSuite2 7 AEGP_KeyframeSuite3 3);
        call!(s.stream, AEGP_DisposeStream(h));
    }
}
