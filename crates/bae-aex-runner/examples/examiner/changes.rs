//! A comp made while the user works (USER_CHANGED_PARAM 22), and changed in all ways there are:
//! its settings, layers, masks, effects, streams, and the properties of a layer by name.

use std::mem::zeroed;

use after_effects_sys as ae;

use crate::{Ask, call};

const L: &str = "AEGP Layer Suite";
const C: &str = "AEGP Comp Suite";
const M: &str = "AEGP Layer Mask Suite";
const S: &str = "AEGP Stream Suite";
const F: &str = "AEGP Effect Suite";
const D: &str = "AEGP Dynamic Stream Suite";

fn wide(text: &str) -> Vec<ae::A_UTF16Char> {
    text.encode_utf16().chain([0]).map(|u| u as _).collect()
}

fn t(value: i32, scale: u32) -> ae::A_Time {
    ae::A_Time {
        value: value as ae::A_long,
        scale: scale as ae::A_u_long,
    }
}

fn seconds(t: &ae::A_Time) -> String {
    match t.scale {
        0 => "never".into(),
        s => format!("{:.4}", f64::from(t.value) / f64::from(s)),
    }
}

struct Suites {
    layer: &'static ae::AEGP_LayerSuite9,
    comp: &'static ae::AEGP_CompSuite12,
    mask: &'static ae::AEGP_MaskSuite6,
    stream: &'static ae::AEGP_StreamSuite6,
    effect: &'static ae::AEGP_EffectSuite5,
    tree: &'static ae::AEGP_DynamicStreamSuite4,
}

/// # Safety
/// Called in a command of an AE host.
pub unsafe fn ask(a: &Ask) {
    if !a.is("USER_CHANGED_PARAM 22") {
        return;
    }
    // SAFETY: as the caller says; the suites' structs at those versions.
    unsafe {
        let all = (
            a.suite(ae::kAEGPLayerSuite, ae::kAEGPLayerSuiteVersion9 as u32),
            a.suite(ae::kAEGPCompSuite, ae::kAEGPCompSuiteVersion12 as u32),
            a.suite(ae::kAEGPMaskSuite, ae::kAEGPMaskSuiteVersion6 as u32),
            a.suite(ae::kAEGPStreamSuite, ae::kAEGPStreamSuiteVersion6 as u32),
            a.suite(ae::kAEGPEffectSuite, ae::kAEGPEffectSuiteVersion5 as u32),
            a.suite(
                ae::kAEGPDynamicStreamSuite,
                ae::kAEGPDynamicStreamSuiteVersion4 as u32,
            ),
        );
        let (Some(layer), Some(comp), Some(mask), Some(stream), Some(effect), Some(tree)) = all
        else {
            return;
        };
        let s = Suites {
            layer,
            comp,
            mask,
            stream,
            effect,
            tree,
        };
        let made = comps(a, &s);
        if made.is_null() {
            return;
        }
        let kept = layers(a, &s, made);
        if !kept.is_null() {
            streams(a, &s, kept);
            masks(a, &s, kept);
            effects(a, &s, kept);
            limits(a, &s, kept);
            tree_of(a, &s, kept);
        }
        list(a, &s, made, "at last");
    }
}

/// The layers of `comp`, top first, with what is said of each.
unsafe fn list(a: &Ask, s: &Suites, comp: ae::AEGP_CompH, when: &str) {
    // SAFETY: the host's suites and handles; out values are locals.
    unsafe {
        let mut n = -7;
        let e = call!(s.layer, AEGP_GetCompNumLayers(comp, &mut n));
        a.note(L, &format!("{when}: how many layers"), e, n);
        for i in 0..n.clamp(0, 30) {
            let mut layer = std::ptr::null_mut();
            call!(s.layer, AEGP_GetCompLayerByIndex(comp, i, &mut layer));
            if layer.is_null() {
                continue;
            }
            let (mut name, mut source) = (std::ptr::null_mut(), std::ptr::null_mut());
            call!(
                s.layer,
                AEGP_GetLayerName(a.id(), layer, &mut name, &mut source)
            );
            let (name, _) = (a.text(name), a.text(source));
            let (mut flags, mut kind, mut label) = (0, -7, -7);
            call!(s.layer, AEGP_GetLayerFlags(layer, &mut flags));
            call!(s.layer, AEGP_GetLayerObjectType(layer, &mut kind));
            call!(s.layer, AEGP_GetLayerLabel(layer, &mut label));
            let mode = ae::AEGP_LTimeMode_CompTime as ae::AEGP_LTimeMode;
            let (mut from, mut long, mut start): (ae::A_Time, ae::A_Time, ae::A_Time) =
                (zeroed(), zeroed(), zeroed());
            call!(s.layer, AEGP_GetLayerInPoint(layer, mode, &mut from));
            call!(s.layer, AEGP_GetLayerDuration(layer, mode, &mut long));
            call!(s.layer, AEGP_GetLayerOffset(layer, &mut start));
            let mut stretch: ae::A_Ratio = zeroed();
            call!(s.layer, AEGP_GetLayerStretch(layer, &mut stretch));
            let mut parent = std::ptr::null_mut();
            call!(s.layer, AEGP_GetLayerParent(layer, &mut parent));
            let mut above = -7;
            if !parent.is_null() {
                call!(s.layer, AEGP_GetLayerIndex(parent, &mut above));
            }
            let mut masks = -7;
            call!(s.mask, AEGP_GetLayerNumMasks(layer, &mut masks));
            let mut effects = -7;
            call!(s.effect, AEGP_GetLayerNumEffects(layer, &mut effects));
            a.note(
                L,
                &format!("{when}: layer {i}"),
                0,
                format!(
                    "{name} kind {} flags {flags:#x} label {label} from {} long {} start {} stretch {}/{} parent {above} masks {masks} effects {effects}",
                    kind as i32,
                    seconds(&from),
                    seconds(&long),
                    seconds(&start),
                    stretch.num,
                    stretch.den
                ),
            );
        }
    }
}

unsafe fn about(a: &Ask, s: &Suites, comp: ae::AEGP_CompH, when: &str) {
    // SAFETY: the host's suites and handles; out values are locals.
    unsafe {
        let mut fps = -7.0;
        call!(s.comp, AEGP_GetCompFramerate(comp, &mut fps));
        let (mut start, mut long, mut shown): (ae::A_Time, ae::A_Time, ae::A_Time) =
            (zeroed(), zeroed(), zeroed());
        call!(s.comp, AEGP_GetCompWorkAreaStart(comp, &mut start));
        call!(s.comp, AEGP_GetCompWorkAreaDuration(comp, &mut long));
        call!(s.comp, AEGP_GetCompDisplayStartTime(comp, &mut shown));
        let mut color: ae::AEGP_ColorVal = zeroed();
        call!(s.comp, AEGP_GetCompBGColor(comp, &mut color));
        let (mut samples, mut limit, mut flags) = (-7, -7, 0);
        call!(
            s.comp,
            AEGP_GetCompSuggestedMotionBlurSamples(comp, &mut samples)
        );
        call!(
            s.comp,
            AEGP_GetCompMotionBlurAdaptiveSampleLimit(comp, &mut limit)
        );
        call!(s.comp, AEGP_GetCompFlags(comp, &mut flags));
        let mut down: ae::AEGP_DownsampleFactor = zeroed();
        call!(s.comp, AEGP_GetCompDownsampleFactor(comp, &mut down));
        let (mut item, mut size) = (std::ptr::null_mut(), [-7, -7]);
        call!(s.comp, AEGP_GetItemFromComp(comp, &mut item));
        let (mut lasts, mut aspect): (ae::A_Time, ae::A_Ratio) = (zeroed(), zeroed());
        let items: Option<&ae::AEGP_ItemSuite9> =
            a.suite(ae::kAEGPItemSuite, ae::kAEGPItemSuiteVersion9 as u32);
        if let Some(items) = items {
            let [w, h] = &mut size;
            call!(items, AEGP_GetItemDimensions(item, w, h));
            call!(items, AEGP_GetItemDuration(item, &mut lasts));
            call!(items, AEGP_GetItemPixelAspectRatio(item, &mut aspect));
        }
        a.note(
            C,
            &format!("the comp {when}"),
            0,
            format!(
                "{}x{} aspect {}/{} lasts {} at {fps:.4} work {} {} shown from {} background {:.3} {:.3} {:.3} samples {samples} {limit} flags {flags:#x} down {} {}",
                size[0],
                size[1],
                aspect.num,
                aspect.den,
                seconds(&lasts),
                seconds(&start),
                seconds(&long),
                seconds(&shown),
                color.redF,
                color.greenF,
                color.blueF,
                down.xS,
                down.yS
            ),
        );
    }
}

/// A comp of its own, its settings changed.
unsafe fn comps(a: &Ask, s: &Suites) -> ae::AEGP_CompH {
    let mut comp = std::ptr::null_mut();
    // SAFETY: as in `about`.
    unsafe {
        let name = wide("made 合成");
        let (square, rate) = (
            ae::A_Ratio { num: 1, den: 1 },
            ae::A_Ratio { num: 25, den: 1 },
        );
        let e = call!(
            s.comp,
            AEGP_CreateComp(
                std::ptr::null_mut(),
                name.as_ptr(),
                200,
                100,
                &square,
                &t(4, 1),
                &rate,
                &mut comp
            )
        );
        a.note(C, "AEGP_CreateComp", e, !comp.is_null());
        if comp.is_null() {
            return comp;
        }
        about(a, s, comp, "made");
        let color = ae::AEGP_ColorVal {
            alphaF: 1.0,
            redF: 0.25,
            greenF: 0.5,
            blueF: 0.75,
        };
        let down = ae::AEGP_DownsampleFactor { xS: 2, yS: 2 };
        let wider = ae::A_Ratio { num: 2, den: 1 };
        let set = [
            (
                "AEGP_SetCompBGColor",
                call!(s.comp, AEGP_SetCompBGColor(comp, &color)),
            ),
            (
                "AEGP_SetCompFrameRate 30",
                call!(s.comp, AEGP_SetCompFrameRate(comp, &30.0)),
            ),
            (
                "AEGP_SetCompSuggestedMotionBlurSamples 32",
                call!(s.comp, AEGP_SetCompSuggestedMotionBlurSamples(comp, 32)),
            ),
            (
                "AEGP_SetCompMotionBlurAdaptiveSampleLimit 200",
                call!(s.comp, AEGP_SetCompMotionBlurAdaptiveSampleLimit(comp, 200)),
            ),
            (
                "AEGP_SetCompDisplayStartTime",
                call!(s.comp, AEGP_SetCompDisplayStartTime(comp, &t(10, 1))),
            ),
            (
                "AEGP_SetCompDuration",
                call!(s.comp, AEGP_SetCompDuration(comp, &t(5, 1))),
            ),
            (
                "AEGP_SetCompWorkAreaStartAndDuration",
                call!(
                    s.comp,
                    AEGP_SetCompWorkAreaStartAndDuration(comp, &t(1, 1), &t(2, 1))
                ),
            ),
            (
                "AEGP_SetCompDimensions",
                call!(s.comp, AEGP_SetCompDimensions(comp, 320, 180)),
            ),
            (
                "AEGP_SetCompPixelAspectRatio",
                call!(s.comp, AEGP_SetCompPixelAspectRatio(comp, &wider)),
            ),
            (
                "AEGP_SetCompDownsampleFactor",
                call!(s.comp, AEGP_SetCompDownsampleFactor(comp, &down)),
            ),
        ];
        for (what, e) in set {
            a.note(C, what, e, "");
        }
        about(a, s, comp, "changed");
        let mut copy = std::ptr::null_mut();
        let e = call!(s.comp, AEGP_DuplicateComp(comp, &mut copy));
        a.note(C, "AEGP_DuplicateComp", e, !copy.is_null());
        // (Later its layers are asked about at the first settings.)
        call!(s.comp, AEGP_SetCompPixelAspectRatio(comp, &square));
        call!(s.comp, AEGP_SetCompFrameRate(comp, &25.0));
        call!(s.comp, AEGP_SetCompDisplayStartTime(comp, &t(0, 1)));
    }
    comp
}

/// One of each kind, then all that can be done to one.
unsafe fn layers(a: &Ask, s: &Suites, comp: ae::AEGP_CompH) -> ae::AEGP_LayerH {
    // SAFETY: as in `about`.
    unsafe {
        let none = std::ptr::null_mut;
        let red = ae::AEGP_ColorVal {
            alphaF: 1.0,
            redF: 1.0,
            greenF: 0.0,
            blueF: 0.0,
        };
        let middle = ae::A_FloatPoint { x: 160.0, y: 90.0 };
        let (mut solid, mut null, mut camera, mut light) = (none(), none(), none(), none());
        let (mut text, mut boxed, mut shape) = (none(), none(), none());
        let name = wide("a solid");
        let e = call!(
            s.comp,
            AEGP_CreateSolidInComp(name.as_ptr(), 320, 180, &red, comp, &t(3, 1), &mut solid)
        );
        a.note(C, "AEGP_CreateSolidInComp", e, !solid.is_null());
        let name = wide("a null");
        let e = call!(
            s.comp,
            AEGP_CreateNullInComp(name.as_ptr(), comp, std::ptr::null(), &mut null)
        );
        a.note(C, "AEGP_CreateNullInComp", e, !null.is_null());
        let name = wide("a camera");
        let e = call!(
            s.comp,
            AEGP_CreateCameraInComp(name.as_ptr(), middle, comp, &mut camera)
        );
        a.note(C, "AEGP_CreateCameraInComp", e, !camera.is_null());
        let name = wide("a light");
        let e = call!(
            s.comp,
            AEGP_CreateLightInComp(name.as_ptr(), middle, comp, &mut light)
        );
        a.note(C, "AEGP_CreateLightInComp", e, !light.is_null());
        let e = call!(s.comp, AEGP_CreateTextLayerInComp(comp, 0, 1, &mut text));
        a.note(C, "AEGP_CreateTextLayerInComp", e, !text.is_null());
        let size = ae::A_FloatPoint { x: 100.0, y: 50.0 };
        let e = call!(
            s.comp,
            AEGP_CreateBoxTextLayerInComp(comp, 0, size, 1, &mut boxed)
        );
        a.note(C, "AEGP_CreateBoxTextLayerInComp", e, !boxed.is_null());
        let e = call!(s.comp, AEGP_CreateVectorLayerInComp(comp, &mut shape));
        a.note(C, "AEGP_CreateVectorLayerInComp", e, !shape.is_null());
        list(a, s, comp, "made");
        if solid.is_null() || null.is_null() {
            return solid;
        }
        // (The solid is what stays; its copy is thrown away.)
        let note = |what: &str, e: i32| a.note(L, what, e, "");
        let name = wide("renamed 图层");
        note(
            "AEGP_SetLayerName",
            call!(s.layer, AEGP_SetLayerName(solid, name.as_ptr())),
        );
        note(
            "AEGP_SetLayerLabel 5",
            call!(s.layer, AEGP_SetLayerLabel(solid, 5)),
        );
        note(
            "AEGP_SetLayerLabel 99",
            call!(s.layer, AEGP_SetLayerLabel(solid, 99)),
        );
        note(
            "AEGP_SetLayerParent",
            call!(s.layer, AEGP_SetLayerParent(solid, null)),
        );
        note(
            "AEGP_SetLayerParent itself",
            call!(s.layer, AEGP_SetLayerParent(solid, solid)),
        );
        note(
            "AEGP_ReorderLayer 0",
            call!(s.layer, AEGP_ReorderLayer(solid, 0)),
        );
        note(
            "AEGP_ReorderLayer 99",
            call!(s.layer, AEGP_ReorderLayer(solid, 99)),
        );
        note(
            "AEGP_ReorderLayer 1",
            call!(s.layer, AEGP_ReorderLayer(solid, 1)),
        );
        let mode = ae::AEGP_LTimeMode_CompTime as ae::AEGP_LTimeMode;
        note(
            "AEGP_SetLayerOffset",
            call!(s.layer, AEGP_SetLayerOffset(solid, &t(1, 2))),
        );
        note(
            "AEGP_SetLayerInPointAndDuration",
            call!(
                s.layer,
                AEGP_SetLayerInPointAndDuration(solid, mode, &t(1, 1), &t(3, 2))
            ),
        );
        let twice = ae::A_Ratio { num: 2, den: 1 };
        note(
            "AEGP_SetLayerStretch 2/1",
            call!(s.layer, AEGP_SetLayerStretch(solid, &twice)),
        );
        list(a, s, comp, "changed");
        let once = ae::A_Ratio { num: 1, den: 1 };
        note(
            "AEGP_SetLayerStretch 1/1",
            call!(s.layer, AEGP_SetLayerStretch(solid, &once)),
        );
        for bit in 0..22 {
            let flag = (1u32 << bit) as ae::AEGP_LayerFlags;
            let mut was = 0;
            call!(s.layer, AEGP_GetLayerFlags(solid, &mut was));
            let on = was & flag == 0;
            let e = call!(s.layer, AEGP_SetLayerFlag(solid, flag, on.into()));
            let mut is = 0;
            call!(s.layer, AEGP_GetLayerFlags(solid, &mut is));
            a.note(
                L,
                &format!("AEGP_SetLayerFlag {:#x}", 1u32 << bit),
                e,
                format!("{} to {}", was & flag != 0, is & flag != 0),
            );
            call!(
                s.layer,
                AEGP_SetLayerFlag(solid, flag, (was & flag != 0).into())
            );
        }
        let alpha = ae::AEGP_TrackMatte_ALPHA as ae::AEGP_TrackMatte;
        note(
            "AEGP_SetTrackMatte",
            call!(s.layer, AEGP_SetTrackMatte(solid, text, alpha)),
        );
        let (mut has, mut matte) = (9, none());
        call!(s.layer, AEGP_DoesLayerHaveTrackMatte(solid, &mut has));
        call!(s.layer, AEGP_GetTrackMatteLayer(solid, &mut matte));
        a.note(L, "its matte", 0, format!("{has} {}", matte == text));
        note(
            "AEGP_RemoveTrackMatte",
            call!(s.layer, AEGP_RemoveTrackMatte(solid)),
        );
        let mut copy = none();
        let e = call!(s.layer, AEGP_DuplicateLayer(solid, &mut copy));
        a.note(L, "AEGP_DuplicateLayer", e, !copy.is_null());
        list(a, s, comp, "with a copy");
        if !copy.is_null() {
            note("AEGP_DeleteLayer", call!(s.layer, AEGP_DeleteLayer(copy)));
        }
        solid
    }
}

/// The transform and its expressions.
unsafe fn streams(a: &Ask, s: &Suites, layer: ae::AEGP_LayerH) {
    // SAFETY: as in `about`.
    unsafe {
        for (name, which, new) in [
            (
                "anchor",
                ae::AEGP_LayerStream_ANCHORPOINT,
                [10.0, 20.0, 0.0],
            ),
            ("position", ae::AEGP_LayerStream_POSITION, [50.0, 60.0, 0.0]),
            ("scale", ae::AEGP_LayerStream_SCALE, [150.0, 50.0, 100.0]),
            ("rotation", ae::AEGP_LayerStream_ROTATION, [30.0, 0.0, 0.0]),
            ("opacity", ae::AEGP_LayerStream_OPACITY, [40.0, 0.0, 0.0]),
            (
                "too much opacity",
                ae::AEGP_LayerStream_OPACITY,
                [250.0, 0.0, 0.0],
            ),
        ] {
            let mut stream = std::ptr::null_mut();
            let e = call!(
                s.stream,
                AEGP_GetNewLayerStream(a.id(), layer, which as _, &mut stream)
            );
            a.note(S, &format!("the {name}"), e, !stream.is_null());
            if stream.is_null() {
                continue;
            }
            let value = |when: &str| {
                let mut v: ae::AEGP_StreamValue2 = zeroed();
                let mode = ae::AEGP_LTimeMode_CompTime as ae::AEGP_LTimeMode;
                let e = call!(
                    s.stream,
                    AEGP_GetNewStreamValue(a.id(), stream, mode, &t(3, 2), 0, &mut v)
                );
                let d = v.val.three_d;
                a.note(
                    S,
                    &format!("the {name} {when}"),
                    e,
                    format!("{:.3} {:.3} {:.3}", d.x, d.y, d.z),
                );
                v
            };
            let mut v = value("at first");
            v.val.three_d = ae::AEGP_ThreeDVal {
                x: new[0],
                y: new[1],
                z: new[2],
            };
            let e = call!(s.stream, AEGP_SetStreamValue(a.id(), stream, &mut v));
            a.note(S, &format!("AEGP_SetStreamValue {name}"), e, "");
            value("set");
            if name == "rotation" {
                let text = wide("time * 10");
                let e = call!(s.stream, AEGP_SetExpression(a.id(), stream, text.as_ptr()));
                a.note(S, "AEGP_SetExpression", e, "");
                value("with an expression");
                let mut on = 9;
                let e = call!(s.stream, AEGP_GetExpressionState(a.id(), stream, &mut on));
                a.note(S, "AEGP_GetExpressionState", e, on);
                let e = call!(s.stream, AEGP_SetExpressionState(a.id(), stream, 0));
                a.note(S, "AEGP_SetExpressionState off", e, "");
                value("with it off");
                let mut said = std::ptr::null_mut();
                let e = call!(s.stream, AEGP_GetExpression(a.id(), stream, &mut said));
                a.note(S, "AEGP_GetExpression", e, a.text(said));
            }
            call!(s.stream, AEGP_DisposeStream(stream));
        }
    }
}

unsafe fn masks(a: &Ask, s: &Suites, layer: ae::AEGP_LayerH) {
    // SAFETY: as in `about`.
    unsafe {
        let (mut mask, mut at) = (std::ptr::null_mut(), -7);
        let e = call!(s.mask, AEGP_CreateNewMask(layer, &mut mask, &mut at));
        a.note(
            M,
            "AEGP_CreateNewMask",
            e,
            format!("{} {at}", !mask.is_null()),
        );
        if mask.is_null() {
            return;
        }
        let about = |when: &str| {
            let (mut inverted, mut mode, mut blur, mut locked) = (9, -7, 99, 9);
            call!(s.mask, AEGP_GetMaskInvert(mask, &mut inverted));
            call!(s.mask, AEGP_GetMaskMode(mask, &mut mode));
            call!(s.mask, AEGP_GetMaskMotionBlurState(mask, &mut blur));
            call!(s.mask, AEGP_GetMaskLockState(mask, &mut locked));
            let mut color: ae::AEGP_ColorVal = zeroed();
            call!(s.mask, AEGP_GetMaskColor(mask, &mut color));
            let mut roto = 9;
            call!(s.mask, AEGP_GetMaskIsRotoBezier(mask, &mut roto));
            a.note(
                M,
                &format!("the mask {when}"),
                0,
                format!("inverted {inverted} mode {mode} blur {blur} locked {locked} roto {roto} color {:.2} {:.2} {:.2}", color.redF, color.greenF, color.blueF),
            );
        };
        about("at first");
        let blue = ae::AEGP_ColorVal {
            alphaF: 1.0,
            redF: 0.0,
            greenF: 0.2,
            blueF: 1.0,
        };
        let set = [
            (
                "AEGP_SetMaskInvert",
                call!(s.mask, AEGP_SetMaskInvert(mask, 1)),
            ),
            (
                "AEGP_SetMaskMode",
                call!(
                    s.mask,
                    AEGP_SetMaskMode(mask, ae::PF_MaskMode_SUBTRACT as _)
                ),
            ),
            (
                "AEGP_SetMaskMotionBlurState",
                call!(
                    s.mask,
                    AEGP_SetMaskMotionBlurState(mask, ae::AEGP_MaskMBlur_ON as _)
                ),
            ),
            (
                "AEGP_SetMaskColor",
                call!(s.mask, AEGP_SetMaskColor(mask, &blue)),
            ),
            (
                "AEGP_SetMaskIsRotoBezier",
                call!(s.mask, AEGP_SetMaskIsRotoBezier(mask, 1)),
            ),
            (
                "AEGP_SetMaskLockState",
                call!(s.mask, AEGP_SetMaskLockState(mask, 1)),
            ),
        ];
        for (what, e) in set {
            a.note(M, what, e, "");
        }
        about("changed");
        call!(s.mask, AEGP_SetMaskLockState(mask, 0));
        let mut stream = std::ptr::null_mut();
        let which = ae::AEGP_MaskStream_OPACITY as _;
        let e = call!(
            s.stream,
            AEGP_GetNewMaskStream(a.id(), mask, which, &mut stream)
        );
        a.note(S, "the mask's opacity", e, !stream.is_null());
        if !stream.is_null() {
            let mode = ae::AEGP_LTimeMode_CompTime as ae::AEGP_LTimeMode;
            let mut v: ae::AEGP_StreamValue2 = zeroed();
            let get = |v: &mut ae::AEGP_StreamValue2| {
                call!(
                    s.stream,
                    AEGP_GetNewStreamValue(a.id(), stream, mode, &t(3, 2), 0, v)
                )
            };
            let e = get(&mut v);
            a.note(S, "the mask's opacity at first", e, v.val.one_d);
            v.val.one_d = 35.0;
            let e = call!(s.stream, AEGP_SetStreamValue(a.id(), stream, &mut v));
            a.note(S, "AEGP_SetStreamValue mask's opacity", e, "");
            let e = get(&mut v);
            a.note(S, "the mask's opacity set", e, v.val.one_d);
            call!(s.stream, AEGP_DisposeStream(stream));
        }
        let mut copy = std::ptr::null_mut();
        let e = call!(s.mask, AEGP_DuplicateMask(mask, &mut copy));
        a.note(M, "AEGP_DuplicateMask", e, !copy.is_null());
        let mut n = -7;
        call!(s.mask, AEGP_GetLayerNumMasks(layer, &mut n));
        a.note(M, "how many masks then", 0, n);
        if !copy.is_null() {
            let e = call!(s.mask, AEGP_DeleteMaskFromLayer(copy));
            a.note(M, "AEGP_DeleteMaskFromLayer", e, "");
        }
        call!(s.mask, AEGP_DisposeMask(mask));
    }
}

unsafe fn effects(a: &Ask, s: &Suites, layer: ae::AEGP_LayerH) {
    // SAFETY: as in `about`.
    unsafe {
        // Fill, which both have.
        let mut key = 0;
        let mut found = None;
        loop {
            let e = call!(s.effect, AEGP_GetNextInstalledEffect(key, &mut key));
            if e != 0 || key == 0 {
                break;
            }
            let mut name = [0 as std::ffi::c_char; 64];
            call!(s.effect, AEGP_GetEffectMatchName(key, name.as_mut_ptr()));
            if std::ffi::CStr::from_ptr(name.as_ptr()) == c"ADBE Fill" {
                found = Some(key);
                break;
            }
        }
        a.note(F, "Fill is installed", 0, found.is_some());
        let Some(key) = found else { return };
        let (mut one, mut two) = (std::ptr::null_mut(), std::ptr::null_mut());
        let e = call!(s.effect, AEGP_ApplyEffect(a.id(), layer, key, &mut one));
        a.note(F, "AEGP_ApplyEffect", e, !one.is_null());
        if one.is_null() {
            return;
        }
        let e = call!(s.effect, AEGP_DuplicateEffect(one, &mut two));
        a.note(F, "AEGP_DuplicateEffect", e, !two.is_null());
        let count = |when: &str| {
            let mut n = -7;
            call!(s.effect, AEGP_GetLayerNumEffects(layer, &mut n));
            a.note(F, &format!("how many effects {when}"), 0, n);
        };
        count("with a copy");
        let active = ae::AEGP_EffectFlags_ACTIVE as ae::AEGP_EffectFlags;
        let e = call!(s.effect, AEGP_SetEffectFlags(one, active, 0));
        let mut flags = 0;
        call!(s.effect, AEGP_GetEffectFlags(one, &mut flags));
        a.note(F, "AEGP_SetEffectFlags off", e, flags & active != 0);
        let e = call!(s.effect, AEGP_ReorderEffect(one, 1));
        a.note(F, "AEGP_ReorderEffect", e, "");
        let mut stream = std::ptr::null_mut();
        let e = call!(
            s.stream,
            AEGP_GetNewEffectStreamByIndex(a.id(), one, 3, &mut stream)
        );
        a.note(S, "a parameter of Fill", e, !stream.is_null());
        if !stream.is_null() {
            let (mut kind, mut name) = (-7, std::ptr::null_mut());
            call!(s.stream, AEGP_GetStreamType(stream, &mut kind));
            call!(s.stream, AEGP_GetStreamName(a.id(), stream, 1, &mut name));
            a.note(S, "what it is", 0, format!("{kind} {}", a.text(name)));
            call!(s.stream, AEGP_DisposeStream(stream));
        }
        if !two.is_null() {
            let e = call!(s.effect, AEGP_DeleteLayerEffect(two));
            a.note(F, "AEGP_DeleteLayerEffect", e, "");
            count("without it");
        }
        call!(s.effect, AEGP_DisposeEffect(one));
    }
}

/// The masks an effect is limited to (Compositing Options), and whose effects are the host's.
unsafe fn limits(a: &Ask, s: &Suites, layer: ae::AEGP_LayerH) {
    // SAFETY: as in `about`.
    unsafe {
        let known = [c"ADBE Fill", c"CC Toner", c"Keylight 906", c"BAE Examiner"];
        for name in known {
            let (mut key, mut own) = (0, 9);
            loop {
                let e = call!(s.effect, AEGP_GetNextInstalledEffect(key, &mut key));
                let mut is = [0 as std::ffi::c_char; 64];
                call!(s.effect, AEGP_GetEffectMatchName(key, is.as_mut_ptr()));
                if e != 0 || key == 0 || std::ffi::CStr::from_ptr(is.as_ptr()) == name {
                    break;
                }
            }
            let e = call!(s.effect, AEGP_GetIsInternalEffect(key, &mut own));
            let about = format!("AEGP_GetIsInternalEffect {}", name.to_string_lossy());
            a.note(F, &about, e, own);
        }
        let (mut effect, mut ids) = (std::ptr::null_mut(), Vec::new());
        call!(
            s.effect,
            AEGP_GetLayerEffectByIndex(a.id(), layer, 0, &mut effect)
        );
        for i in 0..2 {
            let (mut mask, mut id, mut at) = (std::ptr::null_mut(), -7, -7);
            if i == 0 {
                call!(s.mask, AEGP_GetLayerMaskByIndex(layer, 0, &mut mask));
            } else {
                call!(s.mask, AEGP_CreateNewMask(layer, &mut mask, &mut at));
            }
            if mask.is_null() {
                return;
            }
            call!(s.mask, AEGP_GetMaskID(mask, &mut id));
            call!(s.mask, AEGP_DisposeMask(mask));
            ids.push(id);
        }
        if effect.is_null() {
            return;
        }
        let about = |when: &str| {
            let mut n = 77;
            let e = call!(s.effect, AEGP_NumEffectMask(effect, &mut n));
            a.note(F, &format!("AEGP_NumEffectMask {when}"), e, n);
            for i in 0..=n.min(3) {
                let mut id = -7;
                let e = call!(s.effect, AEGP_GetEffectMaskID(effect, i, &mut id));
                let which = ids.iter().position(|known| *known == id);
                let about = format!("AEGP_GetEffectMaskID {i} {when}");
                a.note(F, &about, e, format!("{which:?}"));
            }
        };
        about("at first");
        let mut stream = std::ptr::null_mut();
        let e = call!(s.effect, AEGP_AddEffectMask(effect, ids[0], &mut stream));
        a.note(F, "AEGP_AddEffectMask", e, !stream.is_null());
        if !stream.is_null() {
            let mut kind = -7;
            call!(s.stream, AEGP_GetStreamType(stream, &mut kind));
            a.note(F, "the stream of an effect's mask", 0, kind);
            call!(s.stream, AEGP_DisposeStream(stream));
        }
        about("with one");
        let none = std::ptr::null_mut();
        let e = call!(s.effect, AEGP_SetEffectMask(effect, 0, ids[1], none));
        a.note(F, "AEGP_SetEffectMask", e, "");
        about("with another");
        let e = call!(s.effect, AEGP_AddEffectMask(effect, ids[0], none));
        a.note(F, "AEGP_AddEffectMask again", e, "");
        about("with two");
        for id in &ids {
            let e = call!(s.effect, AEGP_RemoveEffectMask(effect, *id));
            a.note(F, "AEGP_RemoveEffectMask", e, "");
            about("with one less");
        }
        let e = call!(s.effect, AEGP_RemoveEffectMask(effect, ids[0]));
        a.note(F, "AEGP_RemoveEffectMask that is not there", e, "");
        call!(s.effect, AEGP_DisposeEffect(effect));
    }
}

/// The layer's properties by name: found, named, turned off, added, moved and removed.
unsafe fn tree_of(a: &Ask, s: &Suites, layer: ae::AEGP_LayerH) {
    // SAFETY: as in `about`.
    unsafe {
        let mut root = std::ptr::null_mut();
        let e = call!(
            s.tree,
            AEGP_GetNewStreamRefForLayer(a.id(), layer, &mut root)
        );
        a.note(D, "AEGP_GetNewStreamRefForLayer 22", e, !root.is_null());
        if root.is_null() {
            return;
        }
        let find = |of: ae::AEGP_StreamRefH, name: &std::ffi::CStr| {
            let mut found = std::ptr::null_mut();
            let e = call!(
                s.tree,
                AEGP_GetNewStreamRefByMatchname(a.id(), of, name.as_ptr(), &mut found)
            );
            a.note(
                D,
                &format!("by the name {}", name.to_string_lossy()),
                e,
                !found.is_null(),
            );
            found
        };
        let count = |of: ae::AEGP_StreamRefH, when: &str| {
            let mut n = -7;
            let e = call!(s.tree, AEGP_GetNumStreamsInGroup(of, &mut n));
            a.note(D, &format!("how many {when}"), e, n);
        };
        let effects = find(root, c"ADBE Effect Parade");
        if effects.is_null() {
            return;
        }
        count(effects, "effects");
        let mut can = 9;
        let e = call!(
            s.tree,
            AEGP_CanAddStream(effects, c"ADBE Tint".as_ptr(), &mut can)
        );
        a.note(D, "AEGP_CanAddStream", e, can);
        let mut added = std::ptr::null_mut();
        let e = call!(
            s.tree,
            AEGP_AddStream(a.id(), effects, c"ADBE Tint".as_ptr(), &mut added)
        );
        a.note(D, "AEGP_AddStream", e, !added.is_null());
        count(effects, "effects with Tint");
        if added.is_null() {
            return;
        }
        let name = wide("a tint 色调");
        let e = call!(s.tree, AEGP_SetStreamName(added, name.as_ptr()));
        a.note(D, "AEGP_SetStreamName", e, "");
        let mut said = std::ptr::null_mut();
        call!(s.stream, AEGP_GetStreamName(a.id(), added, 0, &mut said));
        a.note(D, "its name", 0, a.text(said));
        let eye = ae::AEGP_DynStreamFlag_ACTIVE_EYEBALL as ae::AEGP_DynStreamFlags;
        let e = call!(s.tree, AEGP_SetDynamicStreamFlag(added, eye, 1, 0));
        let mut flags = 0;
        call!(s.tree, AEGP_GetDynamicStreamFlags(added, &mut flags));
        a.note(D, "AEGP_SetDynamicStreamFlag off", e, flags & eye != 0);
        let mut at = -7;
        let e = call!(s.tree, AEGP_DuplicateStream(a.id(), added, &mut at));
        a.note(D, "AEGP_DuplicateStream", e, at);
        count(effects, "effects with two");
        let e = call!(s.tree, AEGP_ReorderStream(added, 0));
        let mut place = -7;
        call!(s.tree, AEGP_GetStreamIndexInParent(added, &mut place));
        a.note(D, "AEGP_ReorderStream", e, place);
        let e = call!(s.tree, AEGP_DeleteStream(added));
        a.note(D, "AEGP_DeleteStream", e, "");
        count(effects, "effects without it");
        let transform = find(root, c"ADBE Transform Group");
        let position = match transform.is_null() {
            true => std::ptr::null_mut(),
            false => find(transform, c"ADBE Position"),
        };
        if !position.is_null() {
            let e = call!(s.tree, AEGP_SetDimensionsSeparated(position, 1));
            let mut is = 9;
            call!(s.tree, AEGP_AreDimensionsSeparated(position, &mut is));
            a.note(D, "AEGP_SetDimensionsSeparated", e, is);
        }
    }
}
