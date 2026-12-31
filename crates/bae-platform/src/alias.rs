//! Aliases: the files that Finder makes to stand for a file or folder somewhere else (macOS).
//! (A symbolic link is none: the system follows those by itself.)

use std::cell::OnceCell;
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The aliases in a folder. The system is asked for those of the whole folder at once, when the
/// first of its files is looked at: asked for each of thousands of files, that takes long.
pub struct Aliases<'a> {
    folder: &'a Path,
    /// `None`: the system does not say it of this folder at once, each file is asked for.
    names: OnceCell<Option<HashSet<OsString>>>,
}

impl<'a> Aliases<'a> {
    pub fn of(folder: &'a Path) -> Self {
        let names = OnceCell::new();
        Aliases { folder, names }
    }

    /// Whether the file at `path`, which is in the folder, is one.
    pub fn has(&self, path: &Path) -> bool {
        match self.names.get_or_init(|| names_in(self.folder)) {
            Some(names) => path.file_name().is_some_and(|name| names.contains(name)),
            None => is_one(path),
        }
    }
}

/// The names of the aliases in `folder`; `None` where the system does not say it of all of them.
///
/// Only disks of Apple's kinds are asked. On an ExFAT or MS-DOS disk (macOS 27) the system says
/// that it tells Finder's flags of each file, and they are none, also of an alias: they are in
/// a file beside it there. What a server says is not known.
#[cfg(target_os = "macos")]
fn names_in(folder: &Path) -> Option<HashSet<OsString>> {
    use std::os::fd::AsRawFd;
    use std::os::unix::ffi::OsStringExt;

    // What is said of a file, all of it whether it has it or not, so that each is at its place:
    // the length of it all, which of these it has (five numbers), where its name is from there
    // and how long, its kind, and what Finder keeps of it.
    const ASKED: u32 = libc::ATTR_CMN_RETURNED_ATTRS
        | libc::ATTR_CMN_NAME
        | libc::ATTR_CMN_OBJTYPE
        | libc::ATTR_CMN_FNDRINFO;
    const TOLD: usize = 4;
    const NAME: usize = 24;
    const KIND: usize = 32;
    const FINDER: usize = 36;
    const A_FILE: u32 = 1;

    let open = std::fs::File::open(folder).ok()?;
    // SAFETY: numbers, and an open folder.
    let disk = unsafe {
        let mut disk: libc::statfs = std::mem::zeroed();
        (libc::fstatfs(open.as_raw_fd(), &raw mut disk) == 0).then_some(disk)
    }?;
    let kind = disk.f_fstypename.map(|c| c as u8);
    if !kind.starts_with(b"apfs\0") && !kind.starts_with(b"hfs\0") {
        return None;
    }
    // SAFETY: numbers.
    let mut asked: libc::attrlist = unsafe { std::mem::zeroed() };
    (asked.bitmapcount, asked.commonattr) = (libc::ATTR_BIT_MAP_COUNT, ASKED);
    let (mut names, mut room) = (HashSet::new(), vec![0u8; 1 << 16]);
    loop {
        // SAFETY: an open folder, what is asked of it, and a buffer of `room.len()` bytes.
        let count = unsafe {
            libc::getattrlistbulk(
                open.as_raw_fd(),
                (&raw mut asked).cast(),
                room.as_mut_ptr().cast(),
                room.len(),
                libc::FSOPT_PACK_INVAL_ATTRS.into(),
            )
        };
        if count <= 0 {
            return (count == 0).then_some(names);
        }
        let mut rest = &room[..];
        for _ in 0..count {
            let number = |of: &[u8], at: usize| {
                let bytes = of.get(at..at + 4)?.try_into().ok()?;
                Some(u32::from_ne_bytes(bytes))
            };
            let (one, others) = rest.split_at_checked(number(rest, 0)? as usize)?;
            rest = others;
            if number(one, KIND)? != A_FILE {
                continue;
            }
            let told = number(one, TOLD)? & libc::ATTR_CMN_FNDRINFO != 0;
            let flags = one.get(FINDER..FINDER + 32)?[FLAGS];
            if told && flags & IS_ALIAS == 0 {
                continue;
            }
            let from = NAME + number(one, NAME)? as usize;
            let name = one.get(from..from + number(one, NAME + 4)? as usize)?;
            let name = OsString::from_vec(name.strip_suffix(b"\0")?.to_vec());
            if told || is_one(&folder.join(&name)) {
                names.insert(name);
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn names_in(_: &Path) -> Option<HashSet<OsString>> {
    Some(HashSet::new())
}

/// Finder's flags of a file are in the ninth and tenth byte of what it keeps of it; this one
/// says that it is an alias.
#[cfg(target_os = "macos")]
const FLAGS: usize = 8;
#[cfg(target_os = "macos")]
const IS_ALIAS: u8 = 0x80;

/// Whether the file at `path` is an alias. (Of a whole folder: [`Aliases`].)
#[cfg(target_os = "macos")]
pub fn is_one(path: &Path) -> bool {
    let Some(path) = c_path(path) else {
        return false;
    };
    let mut info = [0u8; 32];
    // SAFETY: NUL-terminated path and name; `info` holds `info.len()` bytes.
    let read = unsafe {
        libc::getxattr(
            path.as_ptr(),
            c"com.apple.FinderInfo".as_ptr(),
            info.as_mut_ptr().cast(),
            info.len(),
            0,
            libc::XATTR_NOFOLLOW,
        )
    };
    read == info.len() as isize && info[FLAGS] & IS_ALIAS != 0
}

/// See the one of macOS.
#[cfg(not(target_os = "macos"))]
pub fn is_one(_: &Path) -> bool {
    false
}

/// What the alias at `path` stands for, by its real path; `None` where that is not there now.
/// A disk or a server that is away is left alone: nothing is attached and nobody is asked for
/// a password. One that is attached and does not answer within `patience` is as good as away.
pub fn leads_to(path: &Path, patience: Duration) -> Option<PathBuf> {
    let (tell, told) = std::sync::mpsc::channel();
    let alias = path.to_owned();
    // (Nobody can call back a thread that asks a server which is gone.)
    let look = move || drop(tell.send(resolved(&alias).and_then(|to| to.canonicalize().ok())));
    let thread = std::thread::Builder::new().name("bae-alias".into());
    thread.spawn(look).ok()?;
    told.recv_timeout(patience).ok()?
}

#[cfg(target_os = "macos")]
fn c_path(path: &Path) -> Option<std::ffi::CString> {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(path.as_os_str().as_bytes()).ok()
}

/// Where the alias at `path` says that what it stands for is.
#[cfg(target_os = "macos")]
fn resolved(path: &Path) -> Option<PathBuf> {
    use std::ffi::{CStr, c_void};
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::ptr::{null, null_mut};

    type Ref = *const c_void;
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFURLCreateFromFileSystemRepresentation(
            allocator: Ref,
            path: *const u8,
            length: isize,
            is_directory: u8,
        ) -> Ref;
        fn CFURLCreateBookmarkDataFromFile(allocator: Ref, url: Ref, error: *mut Ref) -> Ref;
        fn CFURLCreateByResolvingBookmarkData(
            allocator: Ref,
            bookmark: Ref,
            options: usize,
            relative_to: Ref,
            properties: Ref,
            is_stale: *mut u8,
            error: *mut Ref,
        ) -> Ref;
        fn CFURLGetFileSystemRepresentation(
            url: Ref,
            resolve_against_base: u8,
            path: *mut u8,
            length: isize,
        ) -> u8;
        fn CFRelease(what: Ref);
    }
    const WITHOUT_UI: usize = 1 << 8;
    const WITHOUT_MOUNTING: usize = 1 << 9;

    /// What a function gave us to release.
    struct Ours(Ref);
    impl Ours {
        fn new(it: Ref) -> Option<Self> {
            // (Not `then_some`: that would release what is not there.)
            (!it.is_null()).then(|| Ours(it))
        }
    }
    impl Drop for Ours {
        fn drop(&mut self) {
            // SAFETY: ours, once.
            unsafe { CFRelease(self.0) }
        }
    }

    let bytes = path.as_os_str().as_bytes();
    let mut to = vec![0u8; libc::PATH_MAX as usize];
    // SAFETY: each is given what the one before returned, which is there until the end; the
    // buffer has the length that is said. Without a place for it no error is made.
    unsafe {
        let url = CFURLCreateFromFileSystemRepresentation(
            null(),
            bytes.as_ptr(),
            bytes.len() as isize,
            0,
        );
        let url = Ours::new(url)?;
        let bookmark = CFURLCreateBookmarkDataFromFile(null(), url.0, null_mut());
        let bookmark = Ours::new(bookmark)?;
        let options = WITHOUT_UI | WITHOUT_MOUNTING;
        let found = CFURLCreateByResolvingBookmarkData(
            null(),
            bookmark.0,
            options,
            null(),
            null(),
            null_mut(),
            null_mut(),
        );
        let found = Ours::new(found)?;
        let room = to.len() as isize;
        if CFURLGetFileSystemRepresentation(found.0, 1, to.as_mut_ptr(), room) == 0 {
            return None;
        }
    }
    let to = CStr::from_bytes_until_nul(&to).ok()?;
    Some(std::ffi::OsString::from_vec(to.to_bytes().to_vec()).into())
}

#[cfg(not(target_os = "macos"))]
fn resolved(_: &Path) -> Option<PathBuf> {
    None
}

/// Makes aliases for tests, as Finder makes them (no program is asked for it): each at the first
/// path to the second one.
#[cfg(target_os = "macos")]
#[doc(hidden)]
pub fn make(aliases: &[(PathBuf, PathBuf)]) {
    const MAKE: &str = r#"function run(a) { ObjC.import("Foundation"); for (let i = 0; i < a.length; i += 2) {
        const to = $.NSURL.fileURLWithPath(a[i + 1]), at = $.NSURL.fileURLWithPath(a[i]);
        const mark = to.bookmarkDataWithOptionsIncludingResourceValuesForKeysRelativeToURLError(1 << 10, $(), $(), $());
        if (!$.NSURL.writeBookmarkDataToURLOptionsError(mark, at, 1 << 10, $())) throw new Error(a[i]); } }"#;
    let mut run = std::process::Command::new("osascript");
    run.args(["-l", "JavaScript", "-e", MAKE]);
    run.args(aliases.iter().flat_map(|(at, to)| [at, to]));
    let made = run.status().is_ok_and(|status| status.success());
    assert!(made, "{aliases:?}");
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(20);

    #[test]
    fn an_alias_leads_to_what_it_stands_for_while_that_is_there() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let at = |name: &str| root.join(name);
        std::fs::create_dir(at("folder 辉光")).unwrap();
        std::fs::write(at("file"), "it").unwrap();
        make(&[
            (at("to folder"), at("folder 辉光")),
            (at("to file"), at("file")),
            (at("to nothing"), at("file")),
        ]);
        std::os::unix::fs::symlink(at("folder 辉光"), at("link")).unwrap();
        for (name, is) in [
            ("to folder", true),
            ("to file", true),
            ("file", false),
            ("link", false),
            ("none", false),
        ] {
            assert_eq!(is_one(&at(name)), is, "{name}");
        }
        // Of the folder at once, too, however many are in it.
        for n in 0..1500 {
            std::fs::write(at(&format!("one of many files {n}")), "").unwrap();
        }
        let aliases = Aliases::of(&root);
        for name in std::fs::read_dir(&root).unwrap() {
            let path = name.unwrap().path();
            assert_eq!(aliases.has(&path), is_one(&path), "{path:?}");
        }
        assert_eq!(names_in(&root).unwrap().len(), 3);
        assert_eq!(names_in(&at("none")), None);
        assert_eq!(leads_to(&at("to folder"), LONG), Some(at("folder 辉光")));
        assert_eq!(leads_to(&at("to file"), LONG), Some(at("file")));
        // It goes with what it stands for, and says when that is gone.
        std::fs::rename(at("file"), at("moved")).unwrap();
        assert_eq!(leads_to(&at("to file"), LONG), Some(at("moved")));
        std::fs::remove_file(at("moved")).unwrap();
        assert_eq!(leads_to(&at("to nothing"), LONG), None);
        assert_eq!(leads_to(&at("folder 辉光"), LONG), None);
    }
}
