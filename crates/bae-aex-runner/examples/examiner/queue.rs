//! The render queue, while the user works (USER_CHANGED_PARAM 25): a comp put into it, all that
//! is said of the item and its output module, and all that can be changed.

use std::mem::zeroed;

use after_effects_sys as ae;

use crate::{Ask, call, library};

const Q: &str = "AEGP Render Queue Suite";
const I: &str = "AEGP Render Queue Item Suite";
const O: &str = "AEGP Output Module Suite";

struct Suites {
    queue: &'static ae::AEGP_RenderQueueSuite1,
    item: &'static ae::AEGP_RQItemSuite4,
    module: &'static ae::AEGP_OutputModuleSuite4,
}

/// # Safety
/// Called in a command of an AE host.
pub unsafe fn ask(a: &Ask) {
    // SAFETY: as the caller says; the suites' structs at those versions.
    unsafe {
        let (Some(queue), Some(item), Some(module)) = (
            a.suite(
                ae::kAEGPRenderQueueSuite,
                ae::kAEGPRenderQueueSuiteVersion1 as u32,
            ),
            a.suite(ae::kAEGPRQItemSuite, ae::kAEGPRQItemSuiteVersion4 as u32),
            a.suite(
                ae::kAEGPOutputModuleSuite,
                ae::kAEGPOutputModuleSuiteVersion4 as u32,
            ),
        ) else {
            a.note(Q, "the suites", 0, "not all");
            return;
        };
        let s = Suites {
            queue,
            item,
            module,
        };
        let Some(comp) = library::comp_called(a, "trees") else {
            return;
        };
        let count = |when: &str| {
            let mut n = -7;
            let e = call!(s.item, AEGP_GetNumRQItems(&mut n));
            a.note(I, &format!("how many items {when}"), e, n);
        };
        count("at first");
        let mut state = 9;
        let e = call!(s.queue, AEGP_GetRenderQueueState(&mut state));
        a.note(Q, "AEGP_GetRenderQueueState", e, state);
        let path = c"/private/tmp/bae-examiner.mov";
        let e = call!(s.queue, AEGP_AddCompToRenderQueue(comp, path.as_ptr()));
        a.note(Q, "AEGP_AddCompToRenderQueue", e, "");
        count("then");
        let [mut first, mut none] = [std::ptr::null_mut(); 2];
        let e = call!(s.item, AEGP_GetRQItemByIndex(0, &mut none));
        a.note(I, "AEGP_GetRQItemByIndex 0", e, !none.is_null());
        let e = call!(s.item, AEGP_GetRQItemByIndex(1, &mut first));
        a.note(I, "AEGP_GetRQItemByIndex 1", e, !first.is_null());
        let e = call!(s.item, AEGP_GetRQItemByIndex(9, &mut none));
        a.note(I, "AEGP_GetRQItemByIndex 9", e, !none.is_null());
        if first.is_null() {
            return;
        }
        // (After Effects 26.2.1 without a window ends at the first question to the item.)
        if !crate::log::is_bae() {
            return;
        }
        about(a, &s, first, "at first");
        let text = "a note 备注";
        let wide: Vec<_> = text.encode_utf16().chain([0]).map(|u| u as _).collect();
        let e = call!(s.item, AEGP_SetComment(first, wide.as_ptr()));
        a.note(I, "AEGP_SetComment", e, "");
        for kind in [2, 1, 5] {
            let e = call!(s.item, AEGP_SetLogType(first, kind));
            a.note(I, &format!("AEGP_SetLogType {kind}"), e, "");
        }
        for to in [1, 6, 2] {
            let e = call!(s.item, AEGP_SetRenderState(first, to));
            let mut is = -7;
            call!(s.item, AEGP_GetRenderState(first, &mut is));
            a.note(I, &format!("AEGP_SetRenderState {to}"), e, is);
        }
        about(a, &s, first, "changed");
        let mut n = -7;
        let e = call!(s.item, AEGP_GetNumOutputModulesForRQItem(first, &mut n));
        a.note(I, "how many output modules", e, n);
        let mut module: ae::AEGP_OutputModuleRefH = std::ptr::null_mut();
        for place in [0, 1, 4] {
            let mut one = std::ptr::null_mut();
            let e = call!(
                s.module,
                AEGP_GetOutputModuleByIndex(first, place, &mut one)
            );
            a.note(
                O,
                &format!("AEGP_GetOutputModuleByIndex {place}"),
                e,
                !one.is_null(),
            );
            if module.is_null() {
                module = one;
            }
        }
        if !module.is_null() {
            output(a, &s, first, module, "at first");
            let crop = ae::A_Rect {
                left: 10,
                top: 20,
                right: 30,
                bottom: 40,
            };
            let format = ae::AEGP_SoundDataFormat {
                sample_rateF: 48000.0,
                encoding: ae::AEGP_SoundEncoding_SIGNED_PCM as _,
                bytes_per_sampleL: 2,
                num_channelsL: 1,
            };
            let path = "/private/tmp/bae-examiner-二.mov".encode_utf16().chain([0]);
            let path: Vec<ae::A_UTF16Char> = path.map(|u| u as _).collect();
            let set = [
                (
                    "embed 1",
                    call!(s.module, AEGP_SetEmbedOptions(first, module, 1)),
                ),
                (
                    "after 1",
                    call!(s.module, AEGP_SetPostRenderAction(first, module, 1)),
                ),
                (
                    "outputs 3",
                    call!(s.module, AEGP_SetEnabledOutputs(first, module, 3)),
                ),
                (
                    "channels 1",
                    call!(s.module, AEGP_SetOutputChannels(first, module, 1)),
                ),
                (
                    "stretch",
                    call!(s.module, AEGP_SetStretchInfo(first, module, 1, 0)),
                ),
                (
                    "crop",
                    call!(s.module, AEGP_SetCropInfo(first, module, 1, crop)),
                ),
                (
                    "sound",
                    call!(s.module, AEGP_SetSoundFormatInfo(first, module, format, 1)),
                ),
                (
                    "path",
                    call!(
                        s.module,
                        AEGP_SetOutputFilePath(first, module, path.as_ptr())
                    ),
                ),
            ];
            for (what, e) in set {
                a.note(O, &format!("set: {what}"), e, "");
            }
            output(a, &s, first, module, "changed");
            let mut second = std::ptr::null_mut();
            let e = call!(s.module, AEGP_AddDefaultOutputModule(first, &mut second));
            a.note(O, "AEGP_AddDefaultOutputModule", e, !second.is_null());
            call!(s.item, AEGP_GetNumOutputModulesForRQItem(first, &mut n));
            a.note(I, "how many output modules with another", 0, n);
            if !second.is_null() {
                let e = call!(s.item, AEGP_RemoveOutputModule(first, second));
                a.note(I, "AEGP_RemoveOutputModule", e, "");
            }
            call!(s.item, AEGP_GetNumOutputModulesForRQItem(first, &mut n));
            a.note(I, "how many output modules without it", 0, n);
        }
        let e = call!(s.item, AEGP_DeleteRQItem(first));
        a.note(I, "AEGP_DeleteRQItem", e, "");
        count("at last");
    }
}

fn time(t: &ae::A_Time) -> String {
    format!("{}/{}", t.value, t.scale)
}

unsafe fn about(a: &Ask, s: &Suites, item: ae::AEGP_RQItemRefH, when: &str) {
    // SAFETY: the host's suites and handles; out values are locals.
    unsafe {
        let mut state = -7;
        let e = call!(s.item, AEGP_GetRenderState(item, &mut state));
        a.note(I, &format!("AEGP_GetRenderState {when}"), e, state);
        let (mut began, mut took): (ae::A_Time, ae::A_Time) = (zeroed(), zeroed());
        let e = call!(s.item, AEGP_GetStartedTime(item, &mut began));
        a.note(I, &format!("AEGP_GetStartedTime {when}"), e, time(&began));
        let e = call!(s.item, AEGP_GetElapsedTime(item, &mut took));
        a.note(I, &format!("AEGP_GetElapsedTime {when}"), e, time(&took));
        let mut kind = -7;
        let e = call!(s.item, AEGP_GetLogType(item, &mut kind));
        a.note(I, &format!("AEGP_GetLogType {when}"), e, kind);
        let mut text = std::ptr::null_mut();
        let e = call!(s.item, AEGP_GetComment(item, &mut text));
        a.note(I, &format!("AEGP_GetComment {when}"), e, a.text(text));
    }
}

unsafe fn output(
    a: &Ask,
    s: &Suites,
    item: ae::AEGP_RQItemRefH,
    m: ae::AEGP_OutputModuleRefH,
    when: &str,
) {
    // SAFETY: as in `about`.
    unsafe {
        let note = |what: &str, e: i32, value: String| {
            a.note(O, &format!("{what} {when}"), e, value);
        };
        let mut n = -7;
        let e = call!(s.module, AEGP_GetEmbedOptions(item, m, &mut n));
        note("AEGP_GetEmbedOptions", e, n.to_string());
        n = -7;
        let e = call!(s.module, AEGP_GetPostRenderAction(item, m, &mut n));
        note("AEGP_GetPostRenderAction", e, n.to_string());
        n = -7;
        let e = call!(s.module, AEGP_GetEnabledOutputs(item, m, &mut n));
        note("AEGP_GetEnabledOutputs", e, n.to_string());
        n = -7;
        let e = call!(s.module, AEGP_GetOutputChannels(item, m, &mut n));
        note("AEGP_GetOutputChannels", e, n.to_string());
        let (mut on, mut quality, mut locked) = (9, -7, 9);
        let e = call!(
            s.module,
            AEGP_GetStretchInfo(item, m, &mut on, &mut quality, &mut locked)
        );
        note("AEGP_GetStretchInfo", e, format!("{on} {quality} {locked}"));
        let mut r: ae::A_Rect = zeroed();
        on = 9;
        let e = call!(s.module, AEGP_GetCropInfo(item, m, &mut on, &mut r));
        note(
            "AEGP_GetCropInfo",
            e,
            format!("{on} {} {} {} {}", r.left, r.top, r.right, r.bottom),
        );
        let mut f: ae::AEGP_SoundDataFormat = zeroed();
        on = 9;
        let e = call!(s.module, AEGP_GetSoundFormatInfo(item, m, &mut f, &mut on));
        note(
            "AEGP_GetSoundFormatInfo",
            e,
            format!(
                "{on} {} encoding {} bytes {} channels {}",
                f.sample_rateF, f.encoding as i32, f.bytes_per_sampleL, f.num_channelsL
            ),
        );
        let mut path = std::ptr::null_mut();
        let e = call!(s.module, AEGP_GetOutputFilePath(item, m, &mut path));
        note("AEGP_GetOutputFilePath", e, a.text(path));
        let (mut format, mut info) = (std::ptr::null_mut(), std::ptr::null_mut());
        let (mut sequence, mut several) = (9, 9);
        let e = call!(
            s.module,
            AEGP_GetExtraOutputModuleInfo(
                item,
                m,
                &mut format,
                &mut info,
                &mut sequence,
                &mut several
            )
        );
        note(
            "AEGP_GetExtraOutputModuleInfo",
            e,
            format!(
                "{} {} sequence {sequence} several {several}",
                a.text(format),
                a.text(info)
            ),
        );
    }
}
