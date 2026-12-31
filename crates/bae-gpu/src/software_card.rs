//! The software graphics card of Windows (`d3d10warp.dll`, WARP), which draws where there is no
//! real one, on the processor.
//!
//! The one that came with Windows 10 and 11 is wrong in places. It translates the large program for
//! layer styles on one thread, for a minute or two on a fast processor, while nothing else is
//! drawn, and then draws 37 of 197 scenes with layer styles wrong, 27 of them empty (Windows
//! Server 2025, 10.0.26100, BAE 0.2.9). What it draws right, and at once, is drawn; the rest is
//! left out, and said (`bae_model::layer_styles::without_a_card`).
//!
//! It is not even wrong the same way twice (10.0.26100.33648, 30 December 2026, unoptimized
//! programs): the same test on the same computer had 10 wrong pictures of 35, then only pixels
//! that are no numbers, and on another one it never came back. Translating took 81 to 177 seconds.

use std::sync::atomic::{AtomicBool, Ordering};

/// `old` or `new`: tests draw as with that software card, whatever draws.
const PRETEND: &str = "BAE_SOFTWARE_CARD";

/// Only the program asks ([`watch`]): tests draw all there is, on whatever they have.
static WATCHED: AtomicBool = AtomicBool::new(false);
static OLD: AtomicBool = AtomicBool::new(false);

/// From now on [`is_old`] says what draws.
pub(crate) fn watch() {
    WATCHED.store(true, Ordering::Relaxed);
}

/// A device is made; `software`: the processor draws.
pub(crate) fn begin(software: bool) {
    if !WATCHED.load(Ordering::Relaxed) {
        return;
    }
    let old = match std::env::var(PRETEND).as_deref() {
        Ok("old") => true,
        Ok("new") => false,
        _ => software && windows_has_an_old_one(),
    };
    if old && !OLD.swap(old, Ordering::Relaxed) {
        tracing::warn!("no graphics card, and an old software one: most layer styles are left out");
    }
    OLD.store(old, Ordering::Relaxed);
}

/// Whether the old software card draws: layer styles it draws wrong are left out.
pub fn is_old() -> bool {
    OLD.load(Ordering::Relaxed)
}

/// Everything in this process is drawn as with the old software card from now on, whatever draws.
/// (A test program of its own.)
pub fn pretend_old() {
    OLD.store(true, Ordering::Relaxed);
}

#[cfg(not(windows))]
fn windows_has_an_old_one() -> bool {
    false
}

/// Whether Windows' own is one of those known to be wrong.
#[cfg(windows)]
fn windows_has_an_old_one() -> bool {
    /// The build of the last one that was looked at. (Of later ones nobody knows; 1.0.23, which
    /// Microsoft gives out by itself, is newer.)
    const OLD_UNTIL: u32 = 26_299;
    let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let file = std::path::Path::new(&system).join(r"System32\d3d10warp.dll");
    build(&file).is_some_and(|build| build <= OLD_UNTIL)
}

/// The build in a file's version: the third number of 10.0.26100.1.
#[cfg(windows)]
fn build(file: &std::path::Path) -> Option<u32> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
    };
    use windows::core::{PCWSTR, w};
    let name: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    let name = PCWSTR(name.as_ptr());
    // SAFETY: the name ends with a zero; the block is as large as Windows asked for, and lives as
    // long as what is read from it.
    unsafe {
        let size = GetFileVersionInfoSizeW(name, None);
        let mut block = vec![0_u8; size as usize];
        GetFileVersionInfoW(name, None, size, block.as_mut_ptr().cast()).ok()?;
        let (mut at, mut length) = (std::ptr::null_mut(), 0);
        let there = VerQueryValueW(block.as_ptr().cast(), w!("\\"), &mut at, &mut length);
        if !there.as_bool() || (length as usize) < size_of::<VS_FIXEDFILEINFO>() {
            return None;
        }
        let info = at.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        Some(info.dwFileVersionLS >> 16)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn the_build_of_windows_own_is_read() {
        let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        assert!(build(&system.join(r"System32\d3d10warp.dll")).unwrap() > 10_000);
        assert_eq!(build(std::path::Path::new("no such file")), None);
    }
}
