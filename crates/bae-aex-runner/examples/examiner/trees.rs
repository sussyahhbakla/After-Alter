//! The property trees of the layers of a comp the examiner is not in, while the user works
//! (USER_CHANGED_PARAM 23): every property with what is said of it. Then (24) masks, shapes and
//! texts changed through them, and (26) a comp with every kind of shape and text selector, from
//! which `gen/layer_tree.py` makes the sections of `gen/layer_tree.tsv` for them.

use std::ffi::{CStr, c_char};
use std::mem::zeroed;

use after_effects_sys as ae;

use crate::{Ask, call, library};

const D: &str = "AEGP Dynamic Stream Suite";
const S: &str = "AEGP Stream Suite";
const K: &str = "AEGP Keyframe Suite";
const T: &str = "AEGP Text Document Suite";
const L: &str = "AEGP Layer Suite";

struct Suites {
    layer: &'static ae::AEGP_LayerSuite9,
    stream: &'static ae::AEGP_StreamSuite6,
    tree: &'static ae::AEGP_DynamicStreamSuite4,
    keys: &'static ae::AEGP_KeyframeSuite5,
    outline: &'static ae::AEGP_MaskOutlineSuite3,
    document: &'static ae::AEGP_TextDocumentSuite1,
}

/// # Safety
/// Called in a command of an AE host.
pub unsafe fn ask(a: &Ask) {
    let every = a.is("USER_CHANGED_PARAM 26");
    let walks = a.is("USER_CHANGED_PARAM 23") || every;
    if !walks && !a.is("USER_CHANGED_PARAM 24") {
        return;
    }
    // SAFETY: as the caller says; the suites' structs at those versions.
    unsafe {
        let all = (
            a.suite(ae::kAEGPLayerSuite, ae::kAEGPLayerSuiteVersion9 as u32),
            a.suite(ae::kAEGPStreamSuite, ae::kAEGPStreamSuiteVersion6 as u32),
            a.suite(
                ae::kAEGPDynamicStreamSuite,
                ae::kAEGPDynamicStreamSuiteVersion4 as u32,
            ),
            a.suite(
                ae::kAEGPKeyframeSuite,
                ae::kAEGPKeyframeSuiteVersion5 as u32,
            ),
            a.suite(
                ae::kAEGPMaskOutlineSuite,
                ae::kAEGPMaskOutlineSuiteVersion3 as u32,
            ),
            a.suite(
                ae::kAEGPTextDocumentSuite,
                ae::kAEGPTextDocumentSuiteVersion1 as u32,
            ),
        );
        let (Some(layer), Some(stream), Some(tree), Some(keys), Some(outline), Some(document)) =
            all
        else {
            a.note(D, "the suites", 0, "not all");
            return;
        };
        let s = Suites {
            layer,
            stream,
            tree,
            keys,
            outline,
            document,
        };
        let which = if every { "all kinds" } else { "trees" };
        let Some(comp) = library::comp_called(a, which) else {
            a.note(D, "the comp", 0, "is not there");
            return;
        };
        let mut n = 0;
        call!(s.layer, AEGP_GetCompNumLayers(comp, &mut n));
        for i in 0..n {
            // (From below when they are changed: After Effects does not go on for long after a
            // mask is deleted.)
            let i = if walks { i } else { n - 1 - i };
            let mut layer = std::ptr::null_mut();
            call!(s.layer, AEGP_GetCompLayerByIndex(comp, i, &mut layer));
            let (mut name, mut source) = (std::ptr::null_mut(), std::ptr::null_mut());
            call!(
                s.layer,
                AEGP_GetLayerName(a.id(), layer, &mut name, &mut source)
            );
            let (name, of) = (a.text(name), a.text(source));
            let name = if name == "\"\"" { of } else { name };
            let name = name.trim_matches('"').to_owned();
            if walks {
                place(a, &s, layer, &name);
            }
            let mut root = std::ptr::null_mut();
            let e = call!(
                s.tree,
                AEGP_GetNewStreamRefForLayer(a.id(), layer, &mut root)
            );
            a.note(D, &format!("the tree of {name}"), e, !root.is_null());
            if root.is_null() {
                continue;
            }
            if walks {
                walk(a, &s, root, &name, 0);
            } else {
                change(a, &s, root, &name);
            }
            call!(s.stream, AEGP_DisposeStream(root));
        }
    }
}

/// Where the layer is, and how large.
unsafe fn place(a: &Ask, s: &Suites, layer: ae::AEGP_LayerH, name: &str) {
    // SAFETY: the host's suites and handles; out values are locals.
    unsafe {
        let mut kind = -7;
        call!(s.layer, AEGP_GetLayerObjectType(layer, &mut kind));
        // (After Effects does not live through the bounds of a camera or a light.)
        let drawn = kind != ae::AEGP_ObjectType_CAMERA as ae::AEGP_ObjectType
            && kind != ae::AEGP_ObjectType_LIGHT as ae::AEGP_ObjectType;
        for seconds in [0, 1] {
            let t = ae::A_Time {
                value: seconds,
                scale: 1,
            };
            let mut m: ae::A_Matrix4 = zeroed();
            let e = call!(s.layer, AEGP_GetLayerToWorldXform(layer, &t, &mut m));
            let rows = m.mat.map(|r| r.map(|v| format!("{v:.3}")).join(" "));
            a.note(
                L,
                &format!("{name}: where it is at {seconds} s"),
                e,
                rows.join(" / "),
            );
            if !drawn {
                continue;
            }
            let mode = ae::AEGP_LTimeMode_CompTime as ae::AEGP_LTimeMode;
            let mut b: ae::A_FloatRect = zeroed();
            let e = call!(s.layer, AEGP_GetLayerMaskedBounds(layer, mode, &t, &mut b));
            a.note(
                L,
                &format!("{name}: its masked bounds at {seconds} s"),
                e,
                format!("{:.2} {:.2} {:.2} {:.2}", b.left, b.top, b.right, b.bottom),
            );
        }
    }
}

unsafe fn match_name(s: &Suites, h: ae::AEGP_StreamRefH) -> String {
    let mut name = [0 as c_char; 64];
    // SAFETY: as in `place`.
    unsafe {
        call!(s.tree, AEGP_GetMatchName(h, name.as_mut_ptr()));
        CStr::from_ptr(name.as_ptr()).to_string_lossy().into_owned()
    }
}

/// The value of property `h` at `t` seconds of the comp.
unsafe fn value(a: &Ask, s: &Suites, h: ae::AEGP_StreamRefH, kind: u32, t: i32) -> String {
    // SAFETY: as in `place`; the union's member is that of the type.
    unsafe {
        let time = ae::A_Time { value: t, scale: 1 };
        let mode = ae::AEGP_LTimeMode_CompTime as ae::AEGP_LTimeMode;
        let mut v: ae::AEGP_StreamValue2 = zeroed();
        let e = call!(
            s.stream,
            AEGP_GetNewStreamValue(a.id(), h, mode, &time, 0, &mut v)
        );
        if e != 0 {
            return format!("error {e}");
        }
        let is = |k| kind == k as u32;
        let said = if is(ae::AEGP_StreamType_OneD) {
            format!("{:.4}", v.val.one_d)
        } else if is(ae::AEGP_StreamType_TwoD) || is(ae::AEGP_StreamType_TwoD_SPATIAL) {
            format!("{:.4} {:.4}", v.val.two_d.x, v.val.two_d.y)
        } else if is(ae::AEGP_StreamType_ThreeD) || is(ae::AEGP_StreamType_ThreeD_SPATIAL) {
            let d = v.val.three_d;
            format!("{:.4} {:.4} {:.4}", d.x, d.y, d.z)
        } else if is(ae::AEGP_StreamType_COLOR) {
            let c = v.val.color;
            format!(
                "{:.4} {:.4} {:.4} {:.4}",
                c.alphaF, c.redF, c.greenF, c.blueF
            )
        } else if is(ae::AEGP_StreamType_MASK) {
            path(s, v.val.mask)
        } else if is(ae::AEGP_StreamType_TEXT_DOCUMENT) {
            let mut text = std::ptr::null_mut();
            let e = call!(
                s.document,
                AEGP_GetNewText(a.id(), v.val.text_documentH, &mut text)
            );
            format!("{e} {}", a.text(text))
        } else {
            "a value".into()
        };
        call!(s.stream, AEGP_DisposeStreamValue(&mut v));
        said
    }
}

unsafe fn path(s: &Suites, o: ae::AEGP_MaskOutlineValH) -> String {
    // SAFETY: as in `place`.
    unsafe {
        let (mut open, mut n) = (9, -7);
        call!(s.outline, AEGP_IsMaskOutlineOpen(o, &mut open));
        call!(s.outline, AEGP_GetMaskOutlineNumSegments(o, &mut n));
        let mut said = format!("open {open} segments {n}");
        for i in 0..n.clamp(0, 6) {
            let mut v: ae::AEGP_MaskVertex = zeroed();
            call!(s.outline, AEGP_GetMaskOutlineVertexInfo(o, i, &mut v));
            said += &format!(
                " ({:.2} {:.2} {:.2} {:.2} {:.2} {:.2})",
                v.x, v.y, v.tan_in_x, v.tan_in_y, v.tan_out_x, v.tan_out_y
            );
        }
        said
    }
}

/// `h` and all in it, with what is said of each.
unsafe fn walk(a: &Ask, s: &Suites, h: ae::AEGP_StreamRefH, about: &str, deep: u32) {
    // SAFETY: as in `place`.
    unsafe {
        let name = match_name(s, h);
        let (mut depth, mut group, mut flags) = (-7, -7, 0);
        call!(s.tree, AEGP_GetStreamDepth(h, &mut depth));
        call!(s.tree, AEGP_GetStreamGroupingType(h, &mut group));
        call!(s.tree, AEGP_GetDynamicStreamFlags(h, &mut flags));
        let mut place = -7;
        let placed = call!(s.tree, AEGP_GetStreamIndexInParent(h, &mut place));
        let mut modified = 9;
        call!(s.tree, AEGP_GetStreamIsModified(h, &mut modified));
        let (mut leader, mut follower) = (9, 9);
        let leads = call!(s.tree, AEGP_IsSeparationLeader(h, &mut leader));
        let follows = call!(s.tree, AEGP_IsSeparationFollower(h, &mut follower));
        let [mut english, mut own] = [std::ptr::null_mut(); 2];
        call!(s.stream, AEGP_GetStreamName(a.id(), h, 1, &mut english));
        call!(s.stream, AEGP_GetStreamName(a.id(), h, 0, &mut own));
        // (Those people can change; others are in the language of the host.)
        let own = Some(a.text(own)).filter(|own| own.starts_with("\"a "));
        let own = own.unwrap_or_default();
        let english = a.text(english);
        a.note(
            D,
            &format!("{about}: {name}"),
            0,
            format!(
                "depth {depth} group {} flags {:#x} place {placed} {place} modified {modified} leads {leads} {leader} follows {follows} {follower} called {english} {own}",
                group as i32, flags as u32
            ),
        );
        if group as i32 == ae::AEGP_StreamGroupingType_LEAF as i32 {
            leaf(a, s, h, &format!("{about}: {name}"));
            return;
        }
        let mut n = -7;
        let e = call!(s.tree, AEGP_GetNumStreamsInGroup(h, &mut n));
        a.note(D, &format!("{about}: how many in {name}"), e, n);
        // (Layer styles have hundreds, all alike.)
        if deep > 8 || name == "ADBE Layer Styles" {
            return;
        }
        for i in 0..n {
            let mut member = std::ptr::null_mut();
            call!(
                s.tree,
                AEGP_GetNewStreamRefByIndex(a.id(), h, i, &mut member)
            );
            if member.is_null() {
                continue;
            }
            let inside = match group as i32 == ae::AEGP_StreamGroupingType_INDEXED_GROUP as i32 {
                true => format!("{about} {name}[{i}]"),
                false => about.to_owned(),
            };
            walk(a, s, member, &inside, deep + 1);
            call!(s.stream, AEGP_DisposeStream(member));
        }
    }
}

/// A property that is no group.
unsafe fn leaf(a: &Ask, s: &Suites, h: ae::AEGP_StreamRefH, about: &str) {
    // SAFETY: as in `place`.
    unsafe {
        let mut kind = -7;
        let e = call!(s.stream, AEGP_GetStreamType(h, &mut kind));
        let mut units = [0 as c_char; 64];
        call!(s.stream, AEGP_GetStreamUnitsText(h, 1, units.as_mut_ptr()));
        let units = CStr::from_ptr(units.as_ptr())
            .to_string_lossy()
            .into_owned();
        let (mut varies, mut kinds, mut moves) = (9, 0, 9);
        call!(s.stream, AEGP_CanVaryOverTime(h, &mut varies));
        call!(s.stream, AEGP_GetValidInterpolations(h, &mut kinds));
        call!(s.stream, AEGP_IsStreamTimevarying(h, &mut moves));
        let (mut flags, mut least, mut most) = (0, -7.0, -7.0);
        call!(
            s.stream,
            AEGP_GetStreamProperties(h, &mut flags, &mut least, &mut most)
        );
        let mut on = 9;
        call!(s.stream, AEGP_GetExpressionState(a.id(), h, &mut on));
        let mut keys = -7;
        call!(s.keys, AEGP_GetStreamNumKFs(h, &mut keys));
        a.note(
            S,
            about,
            e,
            format!(
                "type {} units {units:?} varies {varies} kinds {:#x} moves {moves} flags {:#x} from {least} to {most} expression {on} keys {keys}",
                kind as i32, kinds as u32, flags as u32
            ),
        );
        let none = [
            ae::AEGP_StreamType_NO_DATA as i32,
            ae::AEGP_StreamType_MARKER as i32,
        ];
        if none.contains(&(kind as i32)) {
            return;
        }
        for t in [0, 1] {
            let v = value(a, s, h, kind as u32, t);
            a.note(S, &format!("{about} at {t} s"), 0, v);
        }
        for k in 0..keys.clamp(0, 3) {
            let mut t: ae::A_Time = zeroed();
            let mode = ae::AEGP_LTimeMode_CompTime as ae::AEGP_LTimeMode;
            let e = call!(s.keys, AEGP_GetKeyframeTime(h, k, mode, &mut t));
            let mut v: ae::AEGP_StreamValue2 = zeroed();
            let e2 = call!(s.keys, AEGP_GetNewKeyframeValue(a.id(), h, k, &mut v));
            let said = match kind as i32 {
                m if e2 == 0 && m == ae::AEGP_StreamType_MASK as i32 => path(s, v.val.mask),
                o if e2 == 0 && o == ae::AEGP_StreamType_OneD as i32 => {
                    format!("{:.4}", v.val.one_d)
                }
                _ => format!("{e2}"),
            };
            if e2 == 0 {
                call!(s.stream, AEGP_DisposeStreamValue(&mut v));
            }
            let at = f64::from(t.value) / f64::from(t.scale.max(1));
            a.note(
                K,
                &format!("{about}: key {k}"),
                e,
                format!("{at:.4} {said}"),
            );
        }
    }
}

/// The property of `root` that `names` lead to; null if there is none. (After Effects gives
/// something for a member that is not there, and does not live through a question to it.)
unsafe fn find(
    a: &Ask,
    s: &Suites,
    root: ae::AEGP_StreamRefH,
    names: &[&CStr],
) -> ae::AEGP_StreamRefH {
    let mut at = root;
    for name in names {
        let mut next = std::ptr::null_mut();
        // SAFETY: as in `place`. (The first member of a group that counts, whatever its name.)
        unsafe {
            let mut n = 0;
            call!(s.tree, AEGP_GetNumStreamsInGroup(at, &mut n));
            for i in 0..n {
                let mut member = std::ptr::null_mut();
                call!(
                    s.tree,
                    AEGP_GetNewStreamRefByIndex(a.id(), at, i, &mut member)
                );
                if match_name(s, member) == name.to_string_lossy() {
                    next = member;
                    break;
                }
                call!(s.stream, AEGP_DisposeStream(member));
            }
        }
        if next.is_null() {
            return next;
        }
        at = next;
    }
    at
}

/// Sets a path, a text, numbers and colours, adds to shapes and animators, and reads them.
unsafe fn change(a: &Ask, s: &Suites, root: ae::AEGP_StreamRefH, layer: &str) {
    // SAFETY: as in `place`.
    unsafe {
        let time = ae::A_Time { value: 0, scale: 1 };
        let mode = ae::AEGP_LTimeMode_CompTime as ae::AEGP_LTimeMode;
        let set = |name: &str, h: ae::AEGP_StreamRefH, to: &dyn Fn(&mut ae::AEGP_StreamVal2)| {
            let mut v: ae::AEGP_StreamValue2 = zeroed();
            let mut kind = -7;
            call!(s.stream, AEGP_GetStreamType(h, &mut kind));
            let e = call!(
                s.stream,
                AEGP_GetNewStreamValue(a.id(), h, mode, &time, 0, &mut v)
            );
            a.note(S, &format!("{layer}: {name} before"), e, "");
            if e != 0 {
                return;
            }
            to(&mut v.val);
            let e = call!(s.stream, AEGP_SetStreamValue(a.id(), h, &mut v));
            call!(s.stream, AEGP_DisposeStreamValue(&mut v));
            let now = value(a, s, h, kind as u32, 0);
            a.note(S, &format!("{layer}: {name} set"), e, now);
        };
        let atom = c"ADBE Mask Atom";
        let mask = find(a, s, root, &[c"ADBE Mask Parade", atom]);
        if !mask.is_null() {
            let mut second = std::ptr::null_mut();
            let parade = find(a, s, root, &[c"ADBE Mask Parade"]);
            let mut n = 0;
            call!(s.tree, AEGP_GetNumStreamsInGroup(parade, &mut n));
            if n > 1 {
                call!(
                    s.tree,
                    AEGP_GetNewStreamRefByIndex(a.id(), parade, 1, &mut second)
                );
            }
            if !second.is_null() {
                let shape = find(a, s, second, &[c"ADBE Mask Shape"]);
                set("the path of its second mask", shape, &|v| {
                    let mut p: ae::AEGP_MaskVertex = zeroed();
                    call!(s.outline, AEGP_GetMaskOutlineVertexInfo(v.mask, 0, &mut p));
                    (p.x, p.tan_out_x) = (77.0, 5.0);
                    call!(s.outline, AEGP_SetMaskOutlineVertexInfo(v.mask, 0, &p));
                    let e = call!(s.outline, AEGP_CreateVertex(v.mask, 2));
                    a.note(S, "a point more", e, "");
                });
                let opacity = find(a, s, second, &[c"ADBE Mask Opacity"]);
                set("the opacity of its second mask", opacity, &|v| {
                    v.one_d = 33.0
                });
                let feather = find(a, s, second, &[c"ADBE Mask Feather"]);
                set("the feather of its second mask", feather, &|v| {
                    v.two_d = ae::AEGP_TwoDVal { x: 4.0, y: 8.0 };
                });
                // The first one goes. (After Effects does not live through another question to
                // what was held of the second one.)
                let e = call!(s.tree, AEGP_DeleteStream(mask));
                a.note(D, "a mask deleted as a stream", e, "");
                let mut n = -7;
                call!(s.tree, AEGP_GetNumStreamsInGroup(parade, &mut n));
                a.note(D, "how many masks then are", 0, n);
                let opacity = find(
                    a,
                    s,
                    root,
                    &[c"ADBE Mask Parade", atom, c"ADBE Mask Opacity"],
                );
                a.note(
                    S,
                    "the opacity of the first then",
                    0,
                    value(a, s, opacity, 5, 0),
                );
            }
        }
        let text = find(
            a,
            s,
            root,
            &[c"ADBE Text Properties", c"ADBE Text Document"],
        );
        if !text.is_null() {
            set("its text", text, &|v| {
                let new: Vec<ae::A_u_short> = "Neu 新".encode_utf16().map(|u| u as _).collect();
                let e = call!(
                    s.document,
                    AEGP_SetText(v.text_documentH, new.as_ptr(), new.len() as _)
                );
                a.note(T, "AEGP_SetText", e, "");
            });
            let animators = find(
                a,
                s,
                root,
                &[c"ADBE Text Properties", c"ADBE Text Animators"],
            );
            let group = find(a, s, animators, &[c"ADBE Text Animator"]);
            let parts = find(a, s, group, &[c"ADBE Text Animator Properties"]);
            for name in [
                c"ADBE Text Opacity",
                c"ADBE Text Fill Color",
                c"ADBE Nothing",
            ] {
                let mut can = 9;
                let e = call!(s.tree, AEGP_CanAddStream(parts, name.as_ptr(), &mut can));
                a.note(D, &format!("an animator takes {name:?}"), e, can);
            }
            let mut added = std::ptr::null_mut();
            let e = call!(
                s.tree,
                AEGP_AddStream(a.id(), parts, c"ADBE Text Opacity".as_ptr(), &mut added)
            );
            a.note(D, "an animator's opacity", e, !added.is_null());
            if !added.is_null() {
                set("an animator's opacity", added, &|v| v.one_d = 25.0);
            }
        }
        let contents = find(a, s, root, &[c"ADBE Root Vectors Group"]);
        if !contents.is_null() {
            let mut n = -7;
            for name in [
                c"ADBE Vector Shape - Ellipse",
                c"ADBE Vector Graphic - Stroke",
            ] {
                let mut added = std::ptr::null_mut();
                let e = call!(
                    s.tree,
                    AEGP_AddStream(a.id(), contents, name.as_ptr(), &mut added)
                );
                a.note(D, &format!("to its contents {name:?}"), e, !added.is_null());
                let mut at = -7;
                if !added.is_null() {
                    call!(s.tree, AEGP_GetStreamIndexInParent(added, &mut at));
                    call!(s.tree, AEGP_ReorderStream(added, 0));
                }
                call!(s.tree, AEGP_GetNumStreamsInGroup(contents, &mut n));
                a.note(D, &format!("where {name:?} is"), 0, format!("{at} of {n}"));
            }
            let mut first = std::ptr::null_mut();
            call!(
                s.tree,
                AEGP_GetNewStreamRefByIndex(a.id(), contents, 0, &mut first)
            );
            a.note(D, "the first of its contents", 0, match_name(s, first));
            let color = find(a, s, first, &[c"ADBE Vector Stroke Color"]);
            set("a stroke's colour", color, &|v| {
                v.color = ae::AEGP_ColorVal {
                    alphaF: 1.0,
                    redF: 0.0,
                    greenF: 1.0,
                    blueF: 0.5,
                };
            });
        }
    }
}
