//! What a package has in it, written down while it is packed: so BAE knows a copy that somebody
//! changed, or packed, and does not replace it without them. It keeps nobody out: whether a
//! package is to be trusted is what its signature says.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

/// Beside the program; in a bundle with what else it brings.
pub const FILE: &str = "files.json";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Packed {
    /// By who publishes BAE (`cargo xtask dist --official`).
    #[serde(default)]
    pub official: bool,
    /// Every file, from the installation's folder on, with `/`, and what it is ([`sum`]).
    pub files: BTreeMap<String, String>,
}

impl Packed {
    /// Of what is in `root`, about to be packed.
    #[cfg(feature = "make")]
    pub fn of(root: &Path, official: bool) -> io::Result<Self> {
        let mut files = BTreeMap::new();
        for path in below(root)? {
            if !of_the_system(&path) && !is_list(&path) {
                let sum = sum(&root.join(&path))?;
                files.insert(path, sum);
            }
        }
        Ok(Packed { official, files })
    }

    /// [`Self::of`], written where [`Self::read`] finds it.
    #[cfg(feature = "make")]
    pub fn write(root: &Path, official: bool) -> io::Result<()> {
        let list = serde_json::to_vec(&Self::of(root, official)?)?;
        std::fs::write(place_in(root), list)
    }

    /// What was written into the installation `root` when it was packed.
    pub fn read(root: &Path) -> io::Result<Self> {
        Ok(serde_json::from_slice(&std::fs::read(place_in(root))?)?)
    }

    /// The first file of the installation `root` that somebody changed. Not one that is gone: a
    /// virus scanner took it, and the next version brings it back. Not a text: it does nothing.
    /// A bundle is replaced as a whole: there one that was added counts, too.
    pub fn changed(&self, root: &Path) -> Option<String> {
        let other = |(path, packed): &(&String, &String)| {
            !is_text(path) && sum(&root.join(path)).is_ok_and(|now| now != **packed)
        };
        if let Some((path, _)) = self.files.iter().find(other) {
            return Some(path.clone());
        }
        if !is_bundle(root) {
            return None;
        }
        let added = |path: &String| {
            !of_the_system(path) && !is_list(path) && !self.files.contains_key(path)
        };
        below(root).unwrap_or_default().into_iter().find(added)
    }
}

fn is_bundle(root: &Path) -> bool {
    root.join("Contents/Resources").is_dir()
}

fn place_in(root: &Path) -> PathBuf {
    match is_bundle(root) {
        true => root.join("Contents/Resources").join(FILE),
        false => root.join(FILE),
    }
}

fn is_list(path: &str) -> bool {
    path == FILE || path.strip_prefix("Contents/Resources/") == Some(FILE)
}

/// What does nothing, whatever is in it.
fn is_text(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    let names = ["license", "copyright", "notice", "readme"];
    path.contains("ThirdPartyNotices/")
        || name.ends_with(".txt")
        || name.ends_with(".md")
        || names.iter().any(|text| name.starts_with(text))
}

/// What macOS puts into a bundle, or writes when it is signed.
fn of_the_system(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    path.starts_with("Contents/_CodeSignature/")
        || name.starts_with("._")
        || [".DS_Store", ".localized", "Icon\r"].contains(&name)
}

/// Every file below `root`, with `/`. A link is one.
fn below(root: &Path) -> io::Result<Vec<String>> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                folders.push(entry.path());
            } else if let Ok(name) = entry.path().strip_prefix(root) {
                found.push(name.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    Ok(found)
}

/// What a file is: the beginning of its SHA-256, enough to see that it is another one. Of a Mac's
/// program the number its linker gave it: signing changes the file, and is done last.
pub fn sum(file: &Path) -> io::Result<String> {
    let hex = |bytes: &[u8]| -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() };
    let mut file = File::open(file)?;
    if let Some(build) = build(&mut file) {
        return Ok(format!("build {}", hex(&build)));
    }
    file.seek(SeekFrom::Start(0))?;
    let (mut hash, mut buffer) = (Sha256::new(), vec![0; 1 << 17]);
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(hex(&hash.finalize()[..8])),
            read => hash.update(&buffer[..read]),
        }
    }
}

/// `LC_UUID` of a 64-bit Mach-O file.
fn build(file: &mut File) -> Option<[u8; 16]> {
    let mut head = [0; 32];
    file.read_exact(&mut head).ok()?;
    let number = |bytes: &[u8], at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    };
    if number(&head, 0)? != 0xfeed_facf {
        return None;
    }
    let mut commands = vec![0; number(&head, 20)?.min(1 << 20) as usize];
    file.read_exact(&mut commands).ok()?;
    let mut at = 0;
    loop {
        let (command, size) = (number(&commands, at)?, number(&commands, at + 4)?);
        if command == 0x1b {
            return commands.get(at + 8..at + 24)?.try_into().ok();
        }
        // (Each has its own eight bytes at least.)
        at += size.max(8) as usize;
    }
}

#[cfg(all(test, feature = "make"))]
mod tests {
    use super::*;

    fn put(root: &Path, files: &[(&str, &[u8])]) {
        for (path, bytes) in files {
            let to = root.join(path);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::write(to, bytes).unwrap();
        }
    }

    /// A program as a Mac's linker makes it, with `number`, and `more` as its signature.
    fn program(number: u8, more: &[u8]) -> Vec<u8> {
        let of = |numbers: &[u32]| numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
        let head: Vec<u8> = of(&[0xfeed_facf, 0x0100_000c, 0, 2, 2, 40, 0, 0]);
        let commands: Vec<u8> = of(&[0x32, 16, 1, 1, 0x1b, 24]);
        [&head, &commands, &[number; 16][..], b"code", more].concat()
    }

    #[test]
    fn a_folder_that_somebody_changed_is_known() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        put(
            root,
            &[
                ("bae.exe", b"program"),
                ("LICENSE", b"text"),
                ("ThirdPartyNotices/a/NOTICE", b"text"),
                ("shaders/a.dxbc", b"shader"),
                ("market/built-in/x/locales/zh-CN.toml", b"words"),
            ],
        );
        assert!(Packed::read(root).is_err());
        Packed::write(root, true).unwrap();
        let packed = Packed::read(root).unwrap();
        assert!(packed.official && packed.files.len() == 5, "{packed:?}");
        assert_eq!(packed.changed(root), None);
        // What the user puts there stays there: that is no reason to ask.
        put(root, &[("Plug-ins/a.aex", b"mine"), ("LICENSE", b"other")]);
        put(root, &[("ThirdPartyNotices/a/NOTICE", b"other")]);
        std::fs::remove_file(root.join("bae.exe")).unwrap();
        assert_eq!(packed.changed(root), None);
        for path in ["shaders/a.dxbc", "market/built-in/x/locales/zh-CN.toml"] {
            let before = std::fs::read(root.join(path)).unwrap();
            put(root, &[(path, b"mine!!")]);
            assert_eq!(packed.changed(root).as_deref(), Some(path));
            put(root, &[(path, &before)]);
        }
        put(root, &[("bae.exe", b"my program")]);
        assert_eq!(packed.changed(root).as_deref(), Some("bae.exe"));
        Packed::write(root, false).unwrap();
        assert!(!Packed::read(root).unwrap().official);
    }

    /// Signing writes into the programs and beside them; the Finder leaves files of its own.
    #[test]
    fn a_bundle_is_the_same_after_it_was_signed() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        put(
            root,
            &[
                ("Contents/MacOS/bae", &program(1, b"")),
                ("Contents/Info.plist", b"plist"),
                ("Contents/Resources/LICENSE", b"text"),
            ],
        );
        Packed::write(root, true).unwrap();
        let packed = Packed::read(root).unwrap();
        put(
            root,
            &[
                ("Contents/MacOS/bae", &program(1, b"signature")),
                ("Contents/_CodeSignature/CodeResources", b"sums"),
                (".DS_Store", b"x"),
                ("Contents/Resources/.DS_Store", b"x"),
                #[cfg(not(windows))]
                ("Icon\r", b""),
            ],
        );
        assert_eq!(packed.changed(root), None);
        put(root, &[("Contents/PlugIns/a.aex", b"mine")]);
        let added = packed.changed(root);
        assert_eq!(added.as_deref(), Some("Contents/PlugIns/a.aex"));
        std::fs::remove_dir_all(root.join("Contents/PlugIns")).unwrap();
        put(root, &[("Contents/MacOS/bae", &program(2, b"signature"))]);
        let other = packed.changed(root);
        assert_eq!(other.as_deref(), Some("Contents/MacOS/bae"));
    }

    /// From a version that had no list yet: it comes along, and is of what is there then.
    #[test]
    fn a_small_package_brings_the_list() {
        let folder = tempfile::tempdir().unwrap();
        let [old, new, out] = ["old", "new", "out"].map(|name| folder.path().join(name));
        let large = |with: u8| vec![with; 9000];
        put(
            &old,
            &[
                ("bae.exe", &large(1)),
                ("same.dxbc", b"same"),
                ("LICENSE", b"a"),
            ],
        );
        put(
            &new,
            &[
                ("bae.exe", &large(2)),
                ("same.dxbc", b"same"),
                ("LICENSE", b"b"),
                ("new.dxbc", b"new"),
            ],
        );
        Packed::write(&new, true).unwrap();
        let zip = folder.path().join("small.zip");
        crate::make(("0.2.11", &old), ("0.2.12", &new), &zip).unwrap();
        let mut zip = zip::ZipArchive::new(File::open(zip).unwrap()).unwrap();
        let mut open = |name: &str, take: &mut dyn FnMut(&mut dyn io::Read) -> io::Result<()>| {
            take(&mut zip.by_name(name).map_err(io::Error::other)?)
        };
        std::fs::create_dir(&out).unwrap();
        crate::build(&mut open, ("0.2.11", "0.2.12"), &old, &out, &|| Ok(())).unwrap();
        let packed = Packed::read(&out).unwrap();
        assert!(packed.official && packed.files.len() == 4, "{packed:?}");
        assert_eq!(packed.changed(&out), None);
    }

    /// Whatever is in a file, it has a sum.
    #[test]
    fn half_a_program_is_a_file_like_others() {
        let folder = tempfile::tempdir().unwrap();
        let whole = program(1, b"");
        for length in [0, 4, 31, 32, 40, 60, 70] {
            put(folder.path(), &[("a", &whole[..length])]);
            let sum = sum(&folder.path().join("a")).unwrap();
            assert_eq!(sum.len(), 16, "{length}: {sum}");
        }
        put(folder.path(), &[("a", &whole)]);
        let sum = sum(&folder.path().join("a")).unwrap();
        assert_eq!(sum, format!("build {}", "01".repeat(16)));
    }
}
