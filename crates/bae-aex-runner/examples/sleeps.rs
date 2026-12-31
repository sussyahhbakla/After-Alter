//! An AE effect for tests (`tests/asleep.rs`) that sleeps for a minute when it is started, as one
//! does that waits for a service which does not answer. No code of Adobe's.

use std::ffi::c_void;

use after_effects_sys as ae;

/// # Safety
/// Called by an AE host, with the structs of command `cmd`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EffectMain(
    cmd: ae::PF_Cmd,
    _in_data: *mut ae::PF_InData,
    out_data: *mut ae::PF_OutData,
    _params: ae::PF_ParamList,
    _output: *mut ae::PF_LayerDef,
    _extra: *mut c_void,
) -> ae::PF_Err {
    if cmd as i64 == ae::PF_Cmd_GLOBAL_SETUP as i64 {
        std::thread::sleep(std::time::Duration::from_secs(60));
    } else if cmd as i64 == ae::PF_Cmd_PARAMS_SETUP as i64 {
        // SAFETY: the host's struct for this command.
        unsafe { (*out_data).num_params = 1 };
    }
    ae::PF_Err_NONE as ae::PF_Err
}
