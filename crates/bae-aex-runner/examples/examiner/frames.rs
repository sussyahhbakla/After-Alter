//! What a command is told: the fields of `PF_InData`, how much of a frame is asked for, what
//! a layer nobody chose looks like, and the shutter.

use std::ffi::c_void;

use after_effects_sys as ae;

use crate::{Ask, call, project};

const I: &str = "in_data";
const P: &str = "extra";
const C: &str = "AEGP Comp Suite";

fn rect(r: &ae::PF_LRect) -> String {
    format!("{} {} {} {}", r.left, r.top, r.right, r.bottom)
}

fn ratio(r: &ae::PF_RationalScale) -> String {
    format!("{}/{}", r.num, r.den)
}

pub fn ask(a: &Ask) {
    // SAFETY: the host's structs and suites, as their bindings say.
    unsafe {
        let Some(i) = a.i.as_ref() else { return };
        let part = |v: ae::PF_Fixed| format!("{:.5}", f64::from(v) / 65536.0);
        let there = |p: *const c_void| (!p.is_null()).to_string();
        let fields = [
            ("quality", i.quality.to_string()),
            ("num_params", i.num_params.to_string()),
            ("current_time", i.current_time.to_string()),
            ("time_step", i.time_step.to_string()),
            ("total_time", i.total_time.to_string()),
            ("local_time_step", i.local_time_step.to_string()),
            ("time_scale", i.time_scale.to_string()),
            ("field", i.field.to_string()),
            ("shutter_angle", part(i.shutter_angle)),
            ("shutter_phase", part(i.shutter_phase)),
            ("size", format!("{} {}", i.width, i.height)),
            ("extent_hint", rect(&i.extent_hint)),
            (
                "output_origin",
                format!("{} {}", i.output_origin_x, i.output_origin_y),
            ),
            (
                "pre_effect_source_origin",
                format!(
                    "{} {}",
                    i.pre_effect_source_origin_x, i.pre_effect_source_origin_y
                ),
            ),
            ("downsample_x", ratio(&i.downsample_x)),
            ("downsample_y", ratio(&i.downsample_y)),
            ("pixel_aspect_ratio", ratio(&i.pixel_aspect_ratio)),
            ("in_flags", i.in_flags.to_string()),
            ("sequence_data", there(i.sequence_data.cast())),
            ("frame_data", there(i.frame_data.cast())),
            (
                "sound",
                format!("{} {} {}", i.start_sampL, i.dur_sampL, i.total_sampL),
            ),
        ];
        for (name, value) in fields {
            a.note(I, name, 0, value);
        }
        // (The first questions about a comp may be asked before it is there.)
        if !a.is("SEQUENCE_SETUP") {
            shutter(a, i);
        }
    }
}

/// The shutter of the effect's comp.
unsafe fn shutter(a: &Ask, i: &ae::PF_InData) {
    // SAFETY: as in `ask`.
    unsafe {
        let comp = project::comp(a);
        let comps: Option<&ae::AEGP_CompSuite12> =
            a.suite(ae::kAEGPCompSuite, ae::kAEGPCompSuiteVersion12 as u32);
        let (Some(comps), false) = (comps, comp.is_null()) else {
            return;
        };
        let (mut angle, mut phase): (ae::A_Ratio, ae::A_Ratio) = std::mem::zeroed();
        let e = call!(
            comps,
            AEGP_GetCompShutterAnglePhase(comp, &mut angle, &mut phase)
        );
        a.note(
            C,
            "AEGP_GetCompShutterAnglePhase",
            e,
            format!("{}/{} {}/{}", angle.num, angle.den, phase.num, phase.den),
        );
        let now = ae::A_Time {
            value: i.current_time,
            scale: i.time_scale.max(1),
        };
        let (mut start, mut long): (ae::A_Time, ae::A_Time) = std::mem::zeroed();
        let e = call!(
            comps,
            AEGP_GetCompShutterFrameRange(comp, &now, &mut start, &mut long)
        );
        let seconds = |t: &ae::A_Time| f64::from(t.value) / f64::from(t.scale.max(1));
        a.note(
            C,
            "AEGP_GetCompShutterFrameRange",
            e,
            format!("{:.5} {:.5}", seconds(&start), seconds(&long)),
        );
        let mut n = -7;
        let e = call!(comps, AEGP_GetCompSuggestedMotionBlurSamples(comp, &mut n));
        a.note(C, "AEGP_GetCompSuggestedMotionBlurSamples", e, n);
        n = -7;
        let e = call!(
            comps,
            AEGP_GetCompMotionBlurAdaptiveSampleLimit(comp, &mut n)
        );
        a.note(C, "AEGP_GetCompMotionBlurAdaptiveSampleLimit", e, n);
    }
}

/// What a frame is asked for (`SMART_PRE_RENDER`), and what is said of the layer in the
/// layer parameter `none`, which has none.
pub unsafe fn asked(a: &Ask, x: &ae::PF_PreRenderExtra, none: usize) {
    // SAFETY: as in `ask`.
    unsafe {
        let (input, i) = (&*x.input, &*a.i);
        let r = &input.output_request;
        a.note(P, "output_request", 0, rect(&r.rect));
        a.note(P, "field", 0, r.field);
        a.note(P, "channel_mask", 0, format!("{:#x}", r.channel_mask));
        a.note(P, "preserve_rgb", 0, r.preserve_rgb_of_zero_alpha);
        a.note(P, "bitdepth", 0, input.bitdepth);
        a.note(P, "gpu_data", 0, !input.gpu_data.is_null());
        for (name, index) in [("the input", 0), ("no layer", none)] {
            let mut result: ae::PF_CheckoutResult = std::mem::zeroed();
            let e = (*x.cb).checkout_layer.expect("there")(
                i.effect_ref,
                index as _,
                10 + index as ae::A_long,
                r,
                i.current_time,
                i.time_step,
                i.time_scale,
                &mut result,
            );
            a.note(
                P,
                &format!("checkout_layer of {name}"),
                e as i32,
                format!(
                    "{} / {} par {} solid {} ref {} {}",
                    rect(&result.result_rect),
                    rect(&result.max_result_rect),
                    ratio(&result.par),
                    result.solid,
                    result.ref_width,
                    result.ref_height
                ),
            );
        }
    }
}

/// What is there of the input and of no layer to draw with (`SMART_RENDER`).
pub unsafe fn drawn(a: &Ask, x: &ae::PF_SmartRenderExtra, none: usize) {
    // SAFETY: as in `ask`.
    unsafe {
        let (input, i) = (&*x.input, &*a.i);
        a.note(P, "output_request", 0, rect(&input.output_request.rect));
        a.note(P, "bitdepth", 0, input.bitdepth);
        let world = |w: *const ae::PF_EffectWorld| match w.as_ref() {
            None => "none".to_owned(),
            Some(w) => format!(
                "{} {} data {} flags {:#x} origin {} {} extent {} par {}",
                w.width,
                w.height,
                !w.data.is_null(),
                w.world_flags,
                w.origin_x,
                w.origin_y,
                rect(&w.extent_hint),
                ratio(&w.pix_aspect_ratio),
            ),
        };
        for (name, index) in [("the input", 0), ("no layer", none)] {
            let mut pixels = std::ptr::null_mut();
            let id = 10 + index as ae::A_long;
            let e = (*x.cb).checkout_layer_pixels.expect("there")(i.effect_ref, id, &mut pixels);
            let about = format!("checkout_layer_pixels of {name}");
            a.note(P, &about, e as i32, world(pixels));
            if !pixels.is_null() {
                (*x.cb).checkin_layer_pixels.expect("there")(i.effect_ref, id);
            }
        }
        let mut output = std::ptr::null_mut();
        let e = (*x.cb).checkout_output.expect("there")(i.effect_ref, &mut output);
        a.note(P, "checkout_output", e as i32, world(output));
        for (name, index) in [("the input", 0), ("no layer", none)] {
            let mut def: ae::PF_ParamDef = std::mem::zeroed();
            let (time, step, scale) = (i.current_time, i.time_step, i.time_scale);
            let e = i.inter.checkout_param.expect("there")(
                i.effect_ref,
                index as _,
                time,
                step,
                scale,
                &mut def,
            );
            let about = format!("checkout_param of {name}");
            a.note(P, &about, e as i32, world(&def.u.ld));
            i.inter.checkin_param.expect("there")(i.effect_ref, &mut def);
        }
    }
}

/// What is left of a handle that was given back: plug-ins look at some all the same. (Asked
/// last: the memory may be gone.)
pub unsafe fn given_back(a: &Ask) {
    // SAFETY: the host's functions; what was given back is only read.
    unsafe {
        let Some(utils) = a.i.as_ref().and_then(|i| i.utils.as_ref()) else {
            return;
        };
        for size in [100_u64, 100_000] {
            let h = utils.host_new_handle.expect("there")(size);
            if h.is_null() {
                continue;
            }
            let at = utils.host_lock_handle.expect("there")(h).cast::<u8>();
            let points = || h.cast::<*mut u8>().read_volatile();
            let about = |what: &str| format!("a handle of {size}: {what}");
            a.note(I, &about("points to its bytes"), 0, points() == at);
            at.write_bytes(0x5a, size as usize);
            utils.host_unlock_handle.expect("there")(h);
            utils.host_dispose_handle.expect("there")(h);
            let left = match points() {
                p if p == at => "the same",
                p if p.is_null() => "nothing",
                _ => "something else",
            };
            a.note(I, &about("points then to"), 0, left);
            let kept = (0..size as usize).filter(|k| at.add(*k).read_volatile() == 0x5a);
            let kept = kept.count() * 100 / size as usize;
            a.note(I, &about("its bytes left"), 0, format!("{kept} %"));
        }
    }
}
