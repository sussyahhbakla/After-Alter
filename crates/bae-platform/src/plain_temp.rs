//! The folder for temporary files under a name plug-ins get along with.
//!
//! Some take a path apart as they should not: Sapphire makes a dot of every `-` in it and
//! then crashes for want of its file (S_ColorFuse). `TEMP` has one where the user's name has
//! one. They get a link to the very same folder instead: what they keep there, and what other
//! programs keep there, is found by either name, and there is nothing to clear away.

use std::path::{Path, PathBuf};

/// The folder for temporary files by a plain name, for a process that starts now; `None`: it
/// has one, or there can be no link (nor does anything but Windows' need any).
///
/// The link is in a folder all users of the computer have: every time it is looked at whether
/// it still leads to this user's.
pub fn plain_temp() -> Option<PathBuf> {
    static LINK: std::sync::OnceLock<Option<(PathBuf, PathBuf)>> = std::sync::OnceLock::new();
    let (link, to) = LINK.get_or_init(make).as_ref()?;
    if leads(link, to) {
        return Some(link.clone());
    }
    tracing::warn!("the link to the folder of temporary files leads elsewhere: it is not used");
    None
}

/// The link, made if it is not there, and the folder it leads to.
fn make() -> Option<(PathBuf, PathBuf)> {
    let temp = std::env::temp_dir();
    if !cfg!(windows) || is_plain(&temp) {
        return None;
    }
    let folder = PathBuf::from(std::env::var_os("ProgramData")?).join("BAE\\Temp");
    if !is_plain(&folder) {
        return None;
    }
    match link_in(&folder, &temp) {
        Ok(link) => Some((link, temp)),
        Err(e) => {
            tracing::warn!("no plain name for the folder of temporary files: {e}");
            None
        }
    }
}

/// Whether `link` is a link to `to`.
fn leads(link: &Path, to: &Path) -> bool {
    // (Windows' own names of folders end in a `\` or not.)
    std::fs::read_link(link).is_ok_and(|on| on.components().eq(to.components()))
}

/// Whether plug-ins get along with `path`.
fn is_plain(path: &Path) -> bool {
    path.to_str().is_some_and(|p| !p.contains('-'))
}

/// The link in `folder` to `to`, which is made if it is not there.
fn link_in(folder: &Path, to: &Path) -> std::io::Result<PathBuf> {
    use std::hash::{BuildHasher as _, BuildHasherDefault, DefaultHasher};
    let number = BuildHasherDefault::<DefaultHasher>::default().hash_one(to);
    let link = folder.join(format!("{number:016x}"));
    if leads(&link, to) {
        return Ok(link);
    }
    std::fs::create_dir_all(folder)?;
    // (One that leads elsewhere: only the link goes. Not a folder with something in it.)
    let _ = std::fs::remove_dir(&link);
    if let Err(e) = junction(&link, to) {
        // (Another BAE that starts at the same time may have made it.)
        return if leads(&link, to) { Ok(link) } else { Err(e) };
    }
    match leads(&link, to) {
        true => Ok(link),
        false => Err(std::io::ErrorKind::NotFound.into()),
    }
}

/// Makes the folder `link` a junction to `to`: a link anybody may make.
#[cfg(windows)]
fn junction(link: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt as _;
    use std::os::windows::fs::OpenOptionsExt as _;
    use std::os::windows::io::AsRawHandle as _;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    const SET_REPARSE_POINT: u32 = 0x0009_00A4;
    const MOUNT_POINT: u32 = 0xA000_0003;

    let to: Vec<u16> = to.as_os_str().encode_wide().collect();
    let native: Vec<u16> = "\\??\\".encode_utf16().chain(to.iter().copied()).collect();
    let bytes = |text: &[u16]| (2 * text.len()) as u16;
    // Where the two names are, then the names, each with its zero.
    let places = [0, bytes(&native), bytes(&native) + 2, bytes(&to)];
    let names = native.iter().chain(&[0]).chain(&to).chain(&[0]);
    let body: Vec<u16> = places.iter().chain(names).copied().collect();
    let mut data = Vec::with_capacity(8 + 2 * body.len());
    data.extend(MOUNT_POINT.to_ne_bytes());
    data.extend(bytes(&body).to_ne_bytes());
    data.extend([0, 0]);
    data.extend(body.iter().flat_map(|unit| unit.to_ne_bytes()));

    std::fs::create_dir(link)?;
    let folder = std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(link)?;
    let mut written = 0;
    // SAFETY: an open folder, and `data` as long as it says, for the length of the call.
    let done = unsafe {
        DeviceIoControl(
            folder.as_raw_handle(),
            SET_REPARSE_POINT,
            data.as_ptr().cast(),
            data.len() as u32,
            std::ptr::null_mut(),
            0,
            &mut written,
            std::ptr::null_mut(),
        )
    };
    if done == 0 {
        let e = std::io::Error::last_os_error();
        drop(folder);
        let _ = std::fs::remove_dir(link);
        return Err(e);
    }
    Ok(())
}

#[cfg(unix)]
fn junction(link: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(to, link)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The link leads to the same folder, is found again, and is put right when it leads
    /// elsewhere; what is in the folders stays.
    #[test]
    fn the_link_leads_to_the_same_folder() {
        let all = tempfile::tempdir().unwrap();
        let (to, folder) = (all.path().join("Jean-Luc 张三"), all.path().join("links"));
        std::fs::create_dir(&to).unwrap();
        std::fs::write(to.join("a licence"), "kept").unwrap();
        assert!(!is_plain(&to));

        let link = link_in(&folder, &to).unwrap();
        assert_eq!(std::fs::read(link.join("a licence")).unwrap(), b"kept");
        std::fs::write(link.join("new"), "there").unwrap();
        assert_eq!(std::fs::read(to.join("new")).unwrap(), b"there");
        assert_eq!(link_in(&folder, &to).unwrap(), link);

        // (As when somebody else made it lead to a folder of theirs.)
        let old = all.path().join("old");
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("theirs"), "kept").unwrap();
        assert!(leads(&link, &to));
        if cfg!(windows) {
            std::fs::remove_dir(&link).unwrap();
        } else {
            std::fs::remove_file(&link).unwrap();
        }
        assert!(!leads(&link, &to), "gone");
        junction(&link, &old).unwrap();
        assert!(!leads(&link, &to), "to another one");
        if cfg!(windows) {
            assert_eq!(link_in(&folder, &to).unwrap(), link);
            assert!(leads(&link, &to) && link.join("a licence").exists());
        }
        assert!(old.join("theirs").exists() && to.join("a licence").exists());
        // (Nor is a folder that is no link at all.)
        assert!(!leads(&old, &to));
    }
}
