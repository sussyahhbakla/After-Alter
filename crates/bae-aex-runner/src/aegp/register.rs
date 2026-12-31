//! What a plug-in sets up for later when it starts: its hooks (the Register suite), and what it
//! asks about itself then. AE takes all of it from general plug-ins and effects alike. BAE
//! does too, so that they start; of the hooks it runs the idle ones ([`super::script`]), those
//! for menus ([`super::menus`]) and, when the runner ends, those for the end.

use std::ffi::{c_char, c_void};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};

use after_effects_sys as ae;

use super::menus::{command_hook, menu_hook};
use super::script::{register_idle_hook, utf16_handle};
use super::{STUB_SLOTS, Stub, bad, fresh, ok, stubs_of, table};
use crate::gaps::not_yet;
use crate::general;

/// The hooks for AE's end: whose, the hook, what it is handed.
static DEATHS: Mutex<Vec<(ae::AEGP_PluginID, usize, usize)>> = Mutex::new(Vec::new());

/// The plug-ins' hooks for AE's end: this process ends.
pub fn over() {
    let hooks = std::mem::take(&mut *DEATHS.lock().unwrap_or_else(PoisonError::into_inner));
    let _doing = crate::crash::doing("a hook for the end");
    for (id, hook, refcon) in hooks {
        // SAFETY: a hook the plug-in registered, with what it gave for it.
        unsafe {
            let hook: ae::AEGP_DeathHook = std::mem::transmute(hook);
            if let Some(hook) = hook {
                hook(general::refcon(id) as _, refcon as _);
            }
        }
    }
}

unsafe extern "C" fn death_hook(
    id: ae::AEGP_PluginID,
    hook: ae::AEGP_DeathHook,
    refcon: ae::AEGP_DeathRefcon,
) -> ae::A_Err {
    let Some(hook) = hook else {
        return bad();
    };
    DEATHS.lock().unwrap_or_else(PoisonError::into_inner).push((
        id,
        hook as usize,
        refcon as usize,
    ));
    ok()
}

/// What AE asks for its About box and its versions: BAE has neither.
unsafe extern "C" fn about_hook(
    _: ae::AEGP_PluginID,
    hook: *const c_void,
    _: *const c_void,
) -> ae::A_Err {
    if hook.is_null() { bad() } else { ok() }
}

/// A 3D renderer.
unsafe extern "C" fn artisan(
    _: ae::A_Version,
    _: ae::A_Version,
    _: ae::AEGP_PluginID,
    _: *mut c_void,
    _: *const c_char,
    _: *const c_char,
    entries: *mut ae::PR_ArtisanEntryPoints,
) -> ae::A_Err {
    if entries.is_null() {
        return bad();
    }
    not_yet("3D renderers");
    ok()
}

/// A kind of file it reads or writes, or (Stardust) a way to be asked at the start. (AE 26.2.1
/// has two later versions of the suite, with another function here: Cineware's kind of file
/// registers with that. What it hands over is not looked at but for whether it is there.)
unsafe extern "C" fn file_kind(
    _: ae::AEGP_PluginID,
    _: ae::AEGP_IORefcon,
    info: *const ae::AEIO_ModuleInfo,
    functions: *const ae::AEIO_FunctionBlock4,
) -> ae::A_Err {
    if info.is_null() || functions.is_null() {
        return bad();
    }
    not_yet("kinds of files");
    ok()
}

unsafe extern "C" fn tracker(
    _: ae::A_Version,
    _: ae::A_Version,
    _: ae::AEGP_PluginID,
    _: *const c_void,
    _: *const c_char,
    _: *const c_char,
    entries: *const c_void,
) -> ae::A_Err {
    if entries.is_null() {
        return bad();
    }
    not_yet("trackers");
    ok()
}

unsafe extern "C" fn preset_text(english: *const c_char, own: *const c_char) -> ae::A_Err {
    if english.is_null() || own.is_null() {
        bad()
    } else {
        ok()
    }
}

/// Slots of AEGP_RegisterSuite5 (version 6).
pub(super) static REGISTER_SUITE5: LazyLock<[Stub; STUB_SLOTS]> = LazyLock::new(|| {
    type Command = unsafe extern "C" fn(
        ae::AEGP_PluginID,
        ae::AEGP_HookPriority,
        ae::AEGP_Command,
        ae::AEGP_CommandHook,
        ae::AEGP_CommandRefcon,
    ) -> ae::A_Err;
    type Menu = unsafe extern "C" fn(
        ae::AEGP_PluginID,
        ae::AEGP_UpdateMenuHook,
        ae::AEGP_UpdateMenuRefcon,
    ) -> ae::A_Err;
    type Death = unsafe extern "C" fn(
        ae::AEGP_PluginID,
        ae::AEGP_DeathHook,
        ae::AEGP_DeathRefcon,
    ) -> ae::A_Err;
    type Idle = unsafe extern "C" fn(
        ae::AEGP_PluginID,
        ae::AEGP_IdleHook,
        ae::AEGP_IdleRefcon,
    ) -> ae::A_Err;
    type About = unsafe extern "C" fn(ae::AEGP_PluginID, *const c_void, *const c_void) -> ae::A_Err;
    type Artisan = unsafe extern "C" fn(
        ae::A_Version,
        ae::A_Version,
        ae::AEGP_PluginID,
        *mut c_void,
        *const c_char,
        *const c_char,
        *mut ae::PR_ArtisanEntryPoints,
    ) -> ae::A_Err;
    type FileKind = unsafe extern "C" fn(
        ae::AEGP_PluginID,
        ae::AEGP_IORefcon,
        *const ae::AEIO_ModuleInfo,
        *const ae::AEIO_FunctionBlock4,
    ) -> ae::A_Err;
    type Tracker = unsafe extern "C" fn(
        ae::A_Version,
        ae::A_Version,
        ae::AEGP_PluginID,
        *const c_void,
        *const c_char,
        *const c_char,
        *const c_void,
    ) -> ae::A_Err;
    type Text = unsafe extern "C" fn(*const c_char, *const c_char) -> ae::A_Err;
    table(
        stubs_of(ae::kAEGPRegisterSuite),
        &[
            (0, slot!(command_hook, Command)),
            (1, slot!(menu_hook, Menu)),
            (2, slot!(death_hook, Death)),
            (3, slot!(about_hook, About)),
            (4, slot!(about_hook, About)),
            (5, slot!(about_hook, About)),
            (6, slot!(artisan, Artisan)),
            (7, slot!(file_kind, FileKind)),
            (8, slot!(register_idle_hook, Idle)),
            (9, slot!(tracker, Tracker)),
            (10, slot!(artisan, Artisan)),
            (11, slot!(preset_text, Text)),
        ],
    )
});

/// AEGP_RegisterImportFlavor: a kind of file it imports by itself, by a number from 1.
unsafe extern "C" fn import_flavor(
    name: *const c_char,
    out: *mut ae::AE_FIM_ImportFlavorRef,
) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    match (name.is_null(), unsafe { fresh(out) }) {
        (false, Some(out)) => {
            not_yet("kinds of files");
            *out = FLAVORS.fetch_add(1, Ordering::Relaxed) + 1;
            ok()
        }
        _ => bad(),
    }
}

/// How many kinds of files plug-ins said they import.
static FLAVORS: AtomicI32 = AtomicI32::new(0);

fn is_flavor(flavor: ae::AE_FIM_ImportFlavorRef) -> bool {
    (1..=FLAVORS.load(Ordering::Relaxed)).contains(&flavor)
}

unsafe extern "C" fn flavor_types(
    flavor: ae::AE_FIM_ImportFlavorRef,
    _: ae::A_long,
    _: *const ae::AEIO_FileKind,
    _: ae::A_long,
    _: *const ae::AEIO_FileKind,
) -> ae::A_Err {
    if is_flavor(flavor) { ok() } else { bad() }
}

unsafe extern "C" fn flavor_callbacks(
    flavor: ae::AE_FIM_ImportFlavorRef,
    _: ae::AE_FIM_ImportFlags,
    callbacks: *const ae::AE_FIM_ImportCallbacks,
) -> ae::A_Err {
    if is_flavor(flavor) && !callbacks.is_null() {
        ok()
    } else {
        bad()
    }
}

/// The File Import Manager suite: BAE imports nothing through a plug-in, but those that say
/// they could do more than that (Cineware's exporter and OpenEXR have menu commands).
pub(super) fn import_suite(version: i32) -> Option<*const c_void> {
    static TABLES: Mutex<Vec<(i32, &'static [Stub; STUB_SLOTS])>> = Mutex::new(Vec::new());
    type Flavor = unsafe extern "C" fn(*const c_char, *mut ae::AE_FIM_ImportFlavorRef) -> ae::A_Err;
    type Types = unsafe extern "C" fn(
        ae::AE_FIM_ImportFlavorRef,
        ae::A_long,
        *const ae::AEIO_FileKind,
        ae::A_long,
        *const ae::AEIO_FileKind,
    ) -> ae::A_Err;
    type Callbacks = unsafe extern "C" fn(
        ae::AE_FIM_ImportFlavorRef,
        ae::AE_FIM_ImportFlags,
        *const ae::AE_FIM_ImportCallbacks,
    ) -> ae::A_Err;
    let given = [
        ("AEGP_RegisterImportFlavor", slot!(import_flavor, Flavor)),
        (
            "AEGP_RegisterImportFlavorFileTypes",
            slot!(flavor_types, Types),
        ),
        (
            "AEGP_RegisterImportFlavorImportCallbacks",
            slot!(flavor_callbacks, Callbacks),
        ),
    ];
    super::by_name(ae::kAEGPFIMSuite, version, &given, &TABLES)
}

/// AEGP_GetPluginPaths: where AE keeps plug-ins, and where it is itself (asked of AE 26.2.1;
/// for the plug-in's own path it stops with an error).
pub(super) unsafe extern "C" fn plugin_paths(
    _: ae::AEGP_PluginID,
    which: ae::AEGP_GetPathTypes,
    out: *mut ae::AEGP_MemHandle,
) -> ae::A_Err {
    let folders = bae_aex_host::scan::common_folders();
    let path = match which as u32 {
        x if x == ae::AEGP_GetPathTypes_USER_PLUGIN as u32 => {
            let of_the_user = folders.get(1).filter(|_| cfg!(target_os = "macos"));
            of_the_user.or(folders.first()).cloned()
        }
        x if x == ae::AEGP_GetPathTypes_ALLUSER_PLUGIN as u32 => folders.first().cloned(),
        x if x == ae::AEGP_GetPathTypes_APP as u32 => app_folder(),
        _ => None,
    };
    // SAFETY: the plug-in's out value.
    match (path, unsafe { fresh(out) }) {
        (Some(path), Some(out)) => {
            *out = utf16_handle(&path.to_string_lossy());
            ok()
        }
        _ => bad(),
    }
}

fn app_folder() -> Option<PathBuf> {
    let app = bae_aex_host::scan::newest_ae()?;
    Some(match cfg!(windows) {
        true => app.join("Support Files"),
        false => app,
    })
}

/// AEGP_GetPluginPlatformRef: the module of a general plug-in (null for an effect, as in
/// AE); on macOS its bundle.
pub(super) unsafe extern "C" fn platform_ref(
    id: ae::AEGP_PluginID,
    out: *mut *mut c_void,
) -> ae::A_Err {
    let library = general::library_of(id);
    #[cfg(windows)]
    let module = library.map(|path| crate::host::module_of(&path));
    #[cfg(target_os = "macos")]
    let module = library.and_then(|path| crate::bundle::folder_of(&path).map(crate::bundle::of));
    #[cfg(not(any(windows, target_os = "macos")))]
    let module = library.map(|_| std::ptr::null_mut::<c_void>());
    // SAFETY: the plug-in's out value.
    match unsafe { fresh(out) } {
        Some(out) => {
            *out = module.unwrap_or(std::ptr::null_mut());
            ok()
        }
        None => bad(),
    }
}

/// AEGP_GetSuppressInteractiveUI: AE does not while somebody uses it.
pub(super) unsafe extern "C" fn no_windows(out: *mut ae::A_Boolean) -> ae::A_Err {
    // SAFETY: the plug-in's out value.
    match unsafe { fresh(out) } {
        Some(out) => {
            *out = 0;
            ok()
        }
        None => bad(),
    }
}
