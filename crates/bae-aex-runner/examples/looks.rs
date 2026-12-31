//! An effect for tests (`tests/sees_layer.rs`) that looks at its layer when its own control is
//! clicked, as an editor does that opens there, and when its second number changes: its first
//! number is then how red the layer is. No code of Adobe's.

// (The bindings' constants are signed on Windows.)
#![allow(clippy::unnecessary_cast)]

use std::ffi::{c_char, c_void};

use after_effects_sys as ae;

/// # Safety
/// Called by an AE host.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn PluginDataEntryFunction2(
    to: ae::PF_PluginDataPtr,
    has_effect: ae::PF_PluginDataCB2,
    _suites: *mut ae::SPBasicSuite,
    _host: *const c_char,
    _version: *const c_char,
) -> ae::PF_Err {
    let has_effect = has_effect.expect("a host has it");
    // SAFETY: the host's callback, with texts that stay.
    let err = unsafe {
        has_effect(
            to,
            c"Looks".as_ptr().cast(),
            c"BAE Looks".as_ptr().cast(),
            c"BAE".as_ptr().cast(),
            c"EffectMain".as_ptr().cast(),
            i32::from_be_bytes(*b"eFKT") as ae::A_long,
            13,
            28,
            0,
            c"".as_ptr().cast(),
        )
    };
    err as ae::PF_Err
}

/// How red the layer is at this time, in percent; -1: there is no picture of it.
///
/// # Safety
/// `i` is the host's.
unsafe fn red(i: &ae::PF_InData) -> f64 {
    // SAFETY: the host's functions, and a definition of our own for its answer.
    unsafe {
        let mut seen: ae::PF_ParamDef = std::mem::zeroed();
        let (at, step, scale) = (i.current_time, i.time_step, i.time_scale);
        let checkout = i.inter.checkout_param.expect("there");
        let err = checkout(i.effect_ref, 0, at, step, scale, &mut seen);
        let layer = &seen.u.ld;
        let red = match err == 0 && !layer.data.is_null() {
            true => (f64::from((*layer.data).red) / 2.55).round(),
            false => -1.0,
        };
        i.inter.checkin_param.expect("there")(i.effect_ref, &mut seen);
        red
    }
}

/// Sets the first number.
///
/// # Safety
/// The host's parameters.
unsafe fn set(params: ae::PF_ParamList, to: f64) {
    // SAFETY: as the caller says.
    unsafe {
        let seen = &mut **params.add(1);
        seen.u.fs_d.value = to as _;
        seen.uu.change_flags |= ae::PF_ChangeFlag_CHANGED_VALUE as ae::A_long;
    }
}

/// # Safety
/// The host's pointers of each command.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EffectMain(
    cmd: ae::PF_Cmd,
    in_data: *mut ae::PF_InData,
    out_data: *mut ae::PF_OutData,
    params: ae::PF_ParamList,
    output: *mut ae::PF_LayerDef,
    extra: *mut c_void,
) -> ae::PF_Err {
    // SAFETY: as the caller says.
    unsafe {
        let (i, o) = (&*in_data, &mut *out_data);
        match cmd as u32 {
            c if c == ae::PF_Cmd_GLOBAL_SETUP as u32 => {
                o.my_version = 1 << 19;
                o.out_flags = ae::PF_OutFlag_CUSTOM_UI as _;
            }
            c if c == ae::PF_Cmd_PARAMS_SETUP as u32 => {
                for (name, id) in [(b"Seen", 1), (b"Asks", 2)] {
                    let mut number: ae::PF_ParamDef = std::mem::zeroed();
                    number.param_type = ae::PF_Param_FLOAT_SLIDER;
                    number.uu.id = id;
                    for (to, from) in number.name_do_not_use_directly.iter_mut().zip(name) {
                        *to = *from as c_char;
                    }
                    if id == 1 {
                        number.ui_flags = ae::PF_PUI_CONTROL as _;
                        (number.ui_width, number.ui_height) = (160, 40);
                    } else {
                        number.flags = ae::PF_ParamFlag_SUPERVISE as _;
                    }
                    let values = &mut number.u.fs_d;
                    (values.valid_min, values.valid_max) = (-1.0, 200.0);
                    (values.slider_min, values.slider_max) = (0.0, 100.0);
                    i.inter.add_param.expect("there")(i.effect_ref, -1, &mut number);
                }
                let mut ui: ae::PF_CustomUIInfo = std::mem::zeroed();
                ui.events = ae::PF_CustomEFlag_EFFECT as _;
                i.inter.register_ui.expect("there")(i.effect_ref, &mut ui);
                o.num_params = 3;
            }
            c if c == ae::PF_Cmd_USER_CHANGED_PARAM as u32 => set(params, red(i) + 1.0),
            c if c == ae::PF_Cmd_EVENT as u32 => {
                let e = &mut *extra.cast::<ae::PF_EventExtra>();
                match e.e_type {
                    t if t == ae::PF_Event_DO_CLICK as ae::PF_EventType => {
                        set(params, red(i));
                        e.evt_out_flags |= ae::PF_EO_HANDLED_EVENT as ae::PF_EventOutFlags;
                    }
                    // As a control does that shows the layer.
                    t if t == ae::PF_Event_DRAW as ae::PF_EventType => _ = red(i),
                    _ => {}
                }
            }
            c if c == ae::PF_Cmd_RENDER as u32 => {
                let input = &mut (**params).u.ld;
                let none = std::ptr::null_mut();
                (*i.utils).copy.expect("there")(i.effect_ref, input, output, none, none);
            }
            _ => {}
        }
    }
    0
}
