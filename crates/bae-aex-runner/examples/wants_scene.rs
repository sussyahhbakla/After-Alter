//! An AE effect for tests (`tests/wants_scene.rs`) that says it uses the comp's camera, and wants
//! to know in each frame what else is on its layer. Where BAE does not tell it that, it asks the
//! user what to do and waits, as Element 3D does. What happens goes into the file
//! `BAE_TEST_SCENE`. No code of Adobe's.

// (The bindings' constants are signed on Windows.)
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;
use std::io::Write as _;

use after_effects_sys as ae;

/// Writes `what` down.
fn say(what: &str) {
    let log = std::env::var_os("BAE_TEST_SCENE").expect("set");
    let log = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(log);
    writeln!(log.unwrap(), "{what}").unwrap();
}

/// Asks the user, whoever that is.
fn asks() {
    #[cfg(windows)]
    // SAFETY: texts that end with a 0; the window belongs to nobody.
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
        let text = windows_sys::core::w!("There is no scene.");
        let title = windows_sys::core::w!("BAE Wants Scene");
        MessageBoxW(std::ptr::null_mut(), text, title, MB_ICONERROR);
    }
    #[cfg(not(windows))]
    std::thread::sleep(std::time::Duration::from_secs(60));
}

/// Whether BAE says what is on the effect's layer.
///
/// # Safety
/// `i` is the host's, in a frame.
unsafe fn has_scene(i: &ae::PF_InData) -> bool {
    // SAFETY: suites as they are documented.
    unsafe {
        let suite = |name: *const std::ffi::c_char, version: u32| {
            let mut suite = std::ptr::null();
            let acquire = (*i.pica_basicP).AcquireSuite.expect("there");
            assert_eq!(acquire(name, version as _, &mut suite), 0);
            suite
        };
        let name = ae::kAEGPPFInterfaceSuite.as_ptr().cast();
        let here = suite(name, ae::kAEGPPFInterfaceSuiteVersion1 as u32);
        let here = &*here.cast::<ae::AEGP_PFInterfaceSuite1>();
        let effects = suite(c"AEGP Effect Suite".as_ptr(), 4);
        let effects = &*effects.cast::<ae::AEGP_EffectSuite4>();
        let (mut layer, mut count) = (std::ptr::null_mut(), 0);
        here.AEGP_GetEffectLayer.expect("there")(i.effect_ref, &mut layer) == 0
            && effects.AEGP_GetLayerNumEffects.expect("there")(layer, &mut count) == 0
            && count > 0
    }
}

/// # Safety
/// Called by an AE host, with the structs of command `cmd`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EffectMain(
    cmd: ae::PF_Cmd,
    in_data: *mut ae::PF_InData,
    out_data: *mut ae::PF_OutData,
    params: ae::PF_ParamList,
    output: *mut ae::PF_LayerDef,
    _: *mut c_void,
) -> ae::PF_Err {
    // SAFETY: as the caller says.
    unsafe {
        match cmd as u32 {
            c if c == ae::PF_Cmd_GLOBAL_SETUP as u32 => {
                (*out_data).my_version = 1 << 19;
                (*out_data).out_flags2 = ae::PF_OutFlag2_I_USE_3D_CAMERA as _;
                say("starts");
            }
            c if c == ae::PF_Cmd_PARAMS_SETUP as u32 => (*out_data).num_params = 1,
            c if c == ae::PF_Cmd_RENDER as u32 => {
                let i = &*in_data;
                if !has_scene(i) {
                    say("no scene");
                    asks();
                }
                let (input, none) = (&mut (**params).u.ld, std::ptr::null_mut());
                (*i.utils).copy.expect("there")(i.effect_ref, input, output, none, none);
                say("drew");
            }
            _ => {}
        }
    }
    ae::PF_Err_NONE as ae::PF_Err
}
