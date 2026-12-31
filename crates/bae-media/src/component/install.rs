//! Component installation is opt-in. Verify the entire archive before
//! parsing it, stage only the four shared libraries and legal notice,
//! then publish the directory in one rename.
use super::download::{self, Progress};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    path::Path,
    time::Duration,
};

// BtbN's retained 2026-11-30 shared LGPL release, FFmpeg 8.1.3.
// Pin the asset itself, never the rotating "latest" build.
// (Not over GitHub's API: that answers an address 60 times an hour, and going on after a
// broken line is a request.)
macro_rules! release {
    ($file:literal) => {
        concat!(
            "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/",
            "autobuild-2026-11-30-12-45/ffmpeg-n8.1.3-1018-g945159fc5b-",
            $file,
        )
    };
}
#[cfg(windows)]
mod archive {
    pub const URL: &str = release!("win64-lgpl-shared-8.1.zip");
    pub const LENGTH: u64 = 81_589_449;
    pub const DIGEST: &str = "ee25bbe9f737686b2184ff119cada3f3db3371e73d9a5839c63feaee84537d4e";
}
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod archive {
    pub const URL: &str = release!("linux64-lgpl-shared-8.1.tar.xz");
    pub const LENGTH: u64 = 48_784_172;
    pub const DIGEST: &str = "179ac9ed630bb93420b17fd21a4c790cf32e10e6a171ea40decff096d103f727";
}
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
mod archive {
    pub const URL: &str = release!("linuxarm64-lgpl-shared-8.1.tar.xz");
    pub const LENGTH: u64 = 42_190_804;
    pub const DIGEST: &str = "beee96a1bfa055d68367d582e1d260b81c74ae3b9cdc2685d97f47df89e50cc9";
}
use archive::{DIGEST, LENGTH, URL};
#[cfg(windows)]
const FILES: &[&str] = &[
    "bin/avcodec-62.dll",
    "bin/avutil-60.dll",
    "bin/avformat-62.dll",
    "bin/swresample-6.dll",
    "LICENSE.txt",
];

fn verify(path: &Path) -> io::Result<()> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 16384];
    if file.metadata()?.len() != LENGTH {
        return Err(io::Error::other("Incomplete decoder download"));
    }
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let mut digest = String::with_capacity(64);
    for b in hasher.finalize() {
        use std::fmt::Write as _;
        write!(digest, "{b:02x}").unwrap();
    }
    if digest != DIGEST {
        return Err(io::Error::other("Decoder archive integrity check failed"));
    }
    Ok(())
}

#[cfg(windows)]
fn unpack(path: &Path, output: &Path) -> io::Result<()> {
    use std::io::Write as _;
    verify(path)?;
    let archive = bae_model::project::open_zip(fs::File::open(path)?);
    let mut archive = archive.map_err(io::Error::other)?;
    fs::create_dir_all(output.join("bin"))?;
    for &name in FILES {
        let entry = archive
            .file_names()
            .filter_map(Result::ok)
            .find(|s| s.split_once('/').is_some_and(|(_, tail)| tail == name))
            .map(|s| s.into_owned())
            .ok_or_else(|| io::Error::other("Missing decoder file"))?;
        let mut item = archive.by_name(&entry).map_err(io::Error::other)?;
        let mut out = fs::File::create_new(output.join(name))?;
        io::copy(&mut item, &mut out)?;
        out.flush()?;
    }
    Ok(())
}

/// The system's `tar` reads the `.tar.xz`. (`lib…so.62` is a link to the file
/// with the whole version in its name: both come along.)
#[cfg(target_os = "linux")]
fn unpack(path: &Path, output: &Path) -> io::Result<()> {
    verify(path)?;
    fs::create_dir_all(output)?;
    let status = std::process::Command::new("tar")
        .arg("-xJf")
        .arg(path)
        .arg("-C")
        .arg(output)
        .args(["--strip-components=1", "--no-same-owner", "--wildcards"])
        .args(["*/lib/libavutil.so.60*", "*/lib/libswresample.so.6*"])
        .args(["*/lib/libavcodec.so.62*", "*/lib/libavformat.so.62*"])
        .arg("*/LICENSE.txt")
        .status()?;
    match status.success() {
        true => Ok(()),
        false => Err(io::Error::other("Cannot unpack the decoder archive")),
    }
}

/// Puts the folder `staged` in the place of `output`. What was there could not be used, or it
/// would not have been downloaded: it goes with the folder `staged` is in.
fn replace(output: &Path, staged: &Path) -> io::Result<()> {
    if crate::mutant("replace") {
        let _ = fs::remove_dir(output);
        return fs::rename(staged, output);
    }
    let old = staged.with_file_name("old");
    // (A link is moved, not what it leads to.)
    let had = output.symlink_metadata().is_ok();
    if had {
        fs::rename(output, &old)?;
    }
    fs::rename(staged, output).inspect_err(|_| {
        if had {
            _ = fs::rename(&old, output);
        }
    })
}

/// The size of the download.
pub const DOWNLOAD: u64 = LENGTH;

/// How long the line may bring nothing at all before a try ends. (There is no limit for
/// the whole: at 100 KB/s, common from China to GitHub, it takes a quarter of an hour.)
const QUIET: Duration = Duration::from_secs(30);

/// Download on a worker thread, after the user asked for it. What came of it before, on a
/// line that broke or until a cancel, is not fetched again.
pub fn install(progress: &Progress) -> io::Result<()> {
    if super::installed() {
        return Ok(());
    }
    let output =
        super::directory().ok_or_else(|| io::Error::other("Missing component directory"))?;
    let parent = output.parent().unwrap();
    fs::create_dir_all(parent)?;
    let archive = parent.join(format!("ffmpeg-{}.part", &DIGEST[..12]));
    // One download at a time writes that file: another import's, or another BAE's, waits.
    let one = fs::File::create(parent.join("download.lock"))?;
    while let Err(error) = one.try_lock() {
        match error {
            fs::TryLockError::Error(error) => return Err(error),
            fs::TryLockError::WouldBlock => progress.follow(&archive)?,
        }
    }
    if super::installed() {
        return Ok(());
    }
    let curl = bae_platform::curl::program();
    let source = download::Source {
        url: URL,
        protocol: "https",
        length: LENGTH,
    };
    download::fetch(&curl, &source, &archive, QUIET, progress)?;
    let tmp = tempfile::tempdir_in(parent)?;
    let staged = tmp.path().join("ffmpeg");
    let unpacked = unpack(&archive, &staged);
    // Used, or not what it should be: the next time begins anew.
    fs::remove_file(&archive)?;
    unpacked?;
    replace(&output, &staged)?;
    if !super::installed() {
        return Err(io::Error::other(
            "Cannot load the installed decoder libraries",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn truncated_component_never_installs() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("invalid.zip");
        fs::write(&file, b"PK").unwrap();
        let output = temp.path().join("ffmpeg");
        assert!(unpack(&file, &output).is_err());
        assert!(!output.exists());
    }
    #[test]
    fn libraries_that_cannot_be_used_are_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("ffmpeg");
        let library = output.join("lib/libavutil.so.60");
        let put = |text: &str| {
            let tmp = tempfile::tempdir_in(dir.path()).unwrap();
            let staged = tmp.path().join("ffmpeg");
            fs::create_dir_all(staged.join("lib")).unwrap();
            fs::write(staged.join("lib/libavutil.so.60"), text).unwrap();
            replace(&output, &staged)
        };
        for text in ["the first", "in the place of something broken"] {
            put(text).unwrap();
            assert_eq!(fs::read_to_string(&library).unwrap(), text);
            // Nothing of the old ones is left.
            assert_eq!(dir.path().read_dir().unwrap().count(), 1);
        }
        // Nothing to put there: what was there stays.
        let tmp = tempfile::tempdir_in(dir.path()).unwrap();
        assert!(replace(&output, &tmp.path().join("ffmpeg")).is_err());
        assert!(library.is_file());
    }
    #[test]
    #[ignore = "downloads the component into BAE_HOME"]
    fn the_component_is_downloaded_and_loads() {
        install(&Progress::default()).unwrap();
        assert!(super::super::installed());
    }
}
