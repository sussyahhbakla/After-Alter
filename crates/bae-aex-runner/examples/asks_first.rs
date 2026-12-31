//! An effect for tests (`tests/hears.rs`, `tools/windows/plugin_asks.py`) that needs its options
//! dialog when it is added, has a control of its own that takes the A key, and halves the sound
//! of its layer (or makes one, where there is none). In the dialog it asks a question in a message
//! box (Windows only; elsewhere it is as if it was answered with OK). Its control opens another
//! such box when the button is let go, as some open their editor, if there is a file
//! `BAE_TEST_ASKS`.editor; what happens with it is written into the file `BAE_TEST_ASKS`. No code
//! of Adobe's.

// (The bindings' constants are signed on Windows.)
#![allow(clippy::unnecessary_cast)]

use std::ffi::{c_char, c_void};
use std::io::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};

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
            c"Asks First".as_ptr().cast(),
            c"BAE Asks First".as_ptr().cast(),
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

/// Whether the press the button was let go of began in this process.
static PRESSED: AtomicBool = AtomicBool::new(false);

/// Writes `what` down, with the process it was in.
fn say(what: &str) {
    if let Some(log) = std::env::var_os("BAE_TEST_ASKS") {
        let log = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(log);
        let _ = log.map(|mut log| writeln!(log, "{} {what}", std::process::id()));
    }
}

/// The button was let go over the control: whether the user says OK in the editor it opens.
fn edits() -> bool {
    let opens = std::env::var_os("BAE_TEST_ASKS").is_some_and(|log| {
        let opens = std::path::PathBuf::from(log).with_extension("editor");
        opens.exists()
    });
    if !opens {
        return false;
    }
    if !PRESSED.swap(false, Ordering::Relaxed) {
        say("let go of nothing");
        return false;
    }
    say("opens");
    let ok = asks();
    say(if ok { "OK" } else { "Cancel" });
    ok
}

/// Whether the user says yes.
fn asks() -> bool {
    #[cfg(windows)]
    // SAFETY: texts that end with a 0; the window belongs to nobody.
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            IDOK, MB_OKCANCEL, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW,
        };
        let text = windows_sys::core::w!("Which way?");
        let title = windows_sys::core::w!("BAE Asks First");
        let how = MB_OKCANCEL | MB_SETFOREGROUND | MB_TOPMOST;
        MessageBoxW(std::ptr::null_mut(), text, title, how) == IDOK
    }
    #[cfg(not(windows))]
    true
}

/// A number the host keeps.
///
/// # Safety
/// `i` is the host's.
unsafe fn kept(i: &ae::PF_InData, number: i32) -> ae::PF_Handle {
    // SAFETY: the host's functions for handles.
    unsafe {
        let u = &*i.utils;
        let handle = u.host_new_handle.expect("there")(4);
        *u.host_lock_handle.expect("there")(handle).cast::<i32>() = number;
        u.host_unlock_handle.expect("there")(handle);
        handle
    }
}

/// Draws the control: a bar as long as the number.
///
/// # Safety
/// The host's.
unsafe fn draw(i: &ae::PF_InData, e: &ae::PF_EventExtra, long: f32) {
    // SAFETY: suites as they are documented.
    unsafe {
        let suite = |name: &std::ffi::CStr, version| {
            let mut suite = std::ptr::null();
            let acquire = (*i.pica_basicP).AcquireSuite.expect("there");
            assert_eq!(acquire(name.as_ptr(), version, &mut suite), 0, "{name:?}");
            suite
        };
        let ui = &*suite(c"PF Effect Custom UI Suite", 2).cast::<ae::PF_EffectCustomUISuite2>();
        let mut on = std::ptr::null_mut();
        ui.PF_GetDrawingReference.expect("there")(e.contextH, &mut on);
        let bot = &*suite(c"DRAWBOT Draw Suite", 1).cast::<ae::DRAWBOT_DrawbotSuite1>();
        let mut surface = std::ptr::null_mut();
        bot.GetSurface.expect("there")(on, &mut surface);
        let paint = &*suite(c"DRAWBOT Surface Suite", 2).cast::<ae::DRAWBOT_SurfaceSuite2>();
        let color = ae::DRAWBOT_ColorRGBA {
            red: 1.0,
            green: 0.5,
            blue: 0.0,
            alpha: 1.0,
        };
        let frame = e.effect_win.current_frame;
        let rect = ae::DRAWBOT_RectF32 {
            left: frame.left as f32,
            top: frame.top as f32,
            width: long.max(1.0),
            height: (frame.bottom - frame.top) as f32,
        };
        paint.PaintRect.expect("there")(surface, &color, &rect);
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
                o.out_flags = (ae::PF_OutFlag_I_DO_DIALOG as u32
                    | ae::PF_OutFlag_CUSTOM_UI as u32
                    | ae::PF_OutFlag_AUDIO_EFFECT_TOO as u32
                    | ae::PF_OutFlag_I_SYNTHESIZE_AUDIO as u32) as _;
            }
            c if c == ae::PF_Cmd_PARAMS_SETUP as u32 => {
                let mut bar: ae::PF_ParamDef = std::mem::zeroed();
                bar.param_type = ae::PF_Param_FLOAT_SLIDER;
                for (to, from) in bar.name_do_not_use_directly.iter_mut().zip(b"Bar") {
                    *to = *from as c_char;
                }
                bar.ui_flags = ae::PF_PUI_CONTROL as _;
                (bar.ui_width, bar.ui_height) = (160, 40);
                let values = &mut bar.u.fs_d;
                (values.valid_max, values.slider_max) = (100.0, 100.0);
                (values.value, values.dephault) = (10.0, 10.0);
                i.inter.add_param.expect("there")(i.effect_ref, -1, &mut bar);
                let mut ui: ae::PF_CustomUIInfo = std::mem::zeroed();
                ui.events = ae::PF_CustomEFlag_EFFECT as _;
                i.inter.register_ui.expect("there")(i.effect_ref, &mut ui);
                o.num_params = 2;
            }
            c if c == ae::PF_Cmd_SEQUENCE_SETUP as u32 => {
                o.sequence_data = kept(i, 0);
                o.out_flags |= ae::PF_OutFlag_SEND_DO_DIALOG as ae::PF_OutFlags;
            }
            c if c == ae::PF_Cmd_SEQUENCE_RESETUP as u32 => o.sequence_data = i.sequence_data,
            c if c == ae::PF_Cmd_DO_DIALOG as u32 => {
                if !asks() {
                    return ae::PF_Interrupt_CANCEL as ae::PF_Err;
                }
                o.sequence_data = kept(i, 1);
            }
            c if c == ae::PF_Cmd_EVENT as u32 => {
                let e = &mut *extra.cast::<ae::PF_EventExtra>();
                match e.e_type {
                    t if t == ae::PF_Event_DRAW as ae::PF_EventType => {
                        draw(i, e, (**params.add(1)).u.fs_d.value as f32);
                    }
                    t if t == ae::PF_Event_DO_CLICK as ae::PF_EventType => {
                        PRESSED.store(true, Ordering::Relaxed);
                        say("press");
                        e.u.do_click.send_drag = 1;
                        e.evt_out_flags |= ae::PF_EO_HANDLED_EVENT as ae::PF_EventOutFlags;
                    }
                    t if t == ae::PF_Event_DRAG as ae::PF_EventType => {
                        if e.u.do_click.last_time != 0 && edits() {
                            let bar = &mut **params.add(1);
                            bar.u.fs_d.value += 5.0;
                            bar.uu.change_flags |= ae::PF_ChangeFlag_CHANGED_VALUE as ae::A_long;
                        }
                    }
                    t if t == ae::PF_Event_KEYDOWN as ae::PF_EventType => {
                        // (Its own, and no other.)
                        if e.u.key_down.keycode as u32 == 0x8000_0041 {
                            let bar = &mut **params.add(1);
                            bar.u.fs_d.value += 1.0;
                            bar.uu.change_flags |= ae::PF_ChangeFlag_CHANGED_VALUE as ae::A_long;
                            e.evt_out_flags |= ae::PF_EO_HANDLED_EVENT as ae::PF_EventOutFlags;
                        }
                    }
                    _ => {}
                }
            }
            c if c == ae::PF_Cmd_AUDIO_RENDER as u32 => {
                let (from, to) = (&i.src_snd, &o.dest_snd);
                let count = to.num_samples as usize * 2;
                let made = std::slice::from_raw_parts_mut(to.dataP.cast::<f32>(), count);
                let heard = from.dataP.cast::<f32>();
                let there = from.num_samples as usize * 2;
                for (n, sample) in made.iter_mut().enumerate() {
                    *sample = if n < there { *heard.add(n) / 2.0 } else { 0.0 };
                }
                // Something of its own at the beginning of each stretch, by the bar.
                if let Some(first) = made.first_mut() {
                    *first = (**params.add(1)).u.fs_d.value as f32 / 100.0;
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
