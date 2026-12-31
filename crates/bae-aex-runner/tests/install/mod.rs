//! The test plug-ins (`examples/`) as installed ones.

use std::path::{Path, PathBuf};

use bae_aex_host::testing::{
    effect_pipl, effect_pipl_windows, pascal_bytes, pipl_props, pipl_props_windows, rsrc,
};

pub const RUNNER: &str = env!("CARGO_BIN_EXE_bae-aex-runner");

/// Puts the code of the test plug-in `example` into `folder`, as a plug-in called `name`.
fn copy(folder: &Path, example: &str, name: &str) -> PathBuf {
    let library = Path::new(RUNNER)
        .with_file_name("examples")
        .join(libloading::library_filename(example));
    let plugin = folder.join(name).with_extension(match cfg!(windows) {
        true => "aex",
        false => "plugin",
    });
    let code = match cfg!(windows) {
        true => plugin.clone(),
        false => plugin.join("Contents/MacOS").join(name),
    };
    std::fs::create_dir_all(code.parent().unwrap()).unwrap();
    std::fs::copy(&library, &code).unwrap_or_else(|e| {
        let build = "`cargo test -p bae-aex-runner` builds it, `--test` does not";
        panic!("{}: {e} ({build})", library.display())
    });
    plugin
}

/// Puts the test plug-in `example`, an effect, into `folder` as `name`, which says in a PiPL that
/// it is the effect `match_name`: as most do, so BAE knows that before it is started.
#[allow(dead_code)]
pub fn install_as(folder: &Path, example: &str, name: &str, match_name: &str) {
    let plugin = copy(folder, example, name);
    if cfg!(windows) {
        say(&plugin, &effect_pipl_windows(match_name, name, 1));
    } else {
        let resources = plugin.join("Contents/Resources");
        std::fs::create_dir_all(&resources).unwrap();
        let pipl = effect_pipl(match_name, name, 1);
        std::fs::write(resources.join("it.rsrc"), rsrc(&pipl)).unwrap();
    }
}

/// Puts the test plug-in `example` into `folder`; a general one says so in its PiPL.
#[allow(dead_code)]
pub fn install(folder: &Path, example: &str, general: bool) -> PathBuf {
    let plugin = copy(folder, example, example);
    if general {
        let entry = pascal_bytes("GeneralMain");
        let props = [
            (b"kind", b"AEgx".to_vec()),
            (b"name", pascal_bytes(example)),
            (b"catg", pascal_bytes("General Plugin")),
            (b"ma64", entry.clone()),
            (b"mi64", entry),
        ];
        if cfg!(windows) {
            let kind = (b"kind", b"xgEA".to_vec());
            let code = (b"8664", b"GeneralMain\0".to_vec());
            let [_, name, category, ..] = props;
            say(&plugin, &pipl_props_windows(&[kind, name, category, code]));
        } else {
            let resources = plugin.join("Contents/Resources");
            std::fs::create_dir_all(&resources).unwrap();
            std::fs::write(resources.join("it.rsrc"), rsrc(&pipl_props(&props))).unwrap();
        }
    }
    plugin
}

/// Puts `pipl` into the resources of the library `file`.
#[cfg(windows)]
fn say(file: &Path, pipl: &[u8]) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{
        BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW,
    };
    let name: Vec<u16> = file.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: NUL-terminated names, and `pipl` for as long as the calls take.
    unsafe {
        let update = BeginUpdateResourceW(name.as_ptr(), 0);
        assert!(!update.is_null());
        let kind = windows_sys::core::w!("PIPL");
        let id = 16000 as *const u16;
        let len = pipl.len() as u32;
        assert_ne!(
            UpdateResourceW(update, kind, id, 1033, pipl.as_ptr().cast(), len),
            0
        );
        assert_ne!(EndUpdateResourceW(update, 0), 0);
    }
}

#[cfg(not(windows))]
fn say(_: &Path, _: &[u8]) {}
