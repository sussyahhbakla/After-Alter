//! FFmpeg's libraries that read movies, for the Linux package: those of the release that BAE
//! itself downloads for whoever has none (`crates/bae-media/src/component/install.rs`; a test
//! compares the two). They are fetched when a package is made and are never in the repository.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, ensure};
use sha2::{Digest as _, Sha256};

use crate::util::{self, Target, Workspace};

const RELEASE: &str = "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/\
                       autobuild-2026-11-30-12-45/";

struct Archive {
    arch: &'static str,
    name: &'static str,
    size: u64,
    sha256: &'static str,
}

const ARCHIVES: [Archive; 2] = [
    Archive {
        arch: "x86_64",
        name: "ffmpeg-n8.1.3-1018-g945159fc5b-linux64-lgpl-shared-8.1.tar.xz",
        size: 48_784_172,
        sha256: "179ac9ed630bb93420b17fd21a4c790cf32e10e6a171ea40decff096d103f727",
    },
    Archive {
        arch: "aarch64",
        name: "ffmpeg-n8.1.3-1018-g945159fc5b-linuxarm64-lgpl-shared-8.1.tar.xz",
        size: 42_190_804,
        sha256: "beee96a1bfa055d68367d582e1d260b81c74ae3b9cdc2685d97f47df89e50cc9",
    },
];

/// What BAE opens (`component/ffi.rs`).
const LIBRARIES: [&str; 4] = [
    "libavutil.so.60",
    "libswresample.so.6",
    "libavcodec.so.62",
    "libavformat.so.62",
];

/// The archive for `target`, whole: the one in `<target-dir>/downloads`, or fetched.
pub fn archive(ws: &Workspace, target: &Target) -> Result<PathBuf> {
    let archive = ARCHIVES.iter().find(|a| a.arch == target.arch());
    let archive = archive.with_context(|| {
        let arch = target.arch();
        format!("no FFmpeg is known for {arch} (--without-ffmpeg packs BAE without it)")
    })?;
    let folder = ws.target_directory.join("downloads");
    fs::create_dir_all(&folder)
        .with_context(|| format!("failed to create {}", folder.display()))?;
    let file = folder.join(archive.name);
    if file.is_file() && archive.check(&file).is_ok() {
        return Ok(file);
    }
    let part = folder.join(format!("{}.part", archive.name));
    let url = format!("{RELEASE}{}", archive.name);
    util::run(
        Command::new("curl")
            .args(["--fail", "--location", "--silent", "--show-error"])
            .args(["--proto", "=https", "--proto-redir", "=https"])
            // (There is no limit for the whole, but for a line that brings nothing.)
            .args(["--connect-timeout", "30", "--retry", "3"])
            .args(["--speed-limit", "1", "--speed-time", "60"])
            .arg("--output")
            .arg(&part)
            .arg(&url),
    )
    .with_context(|| {
        format!(
            "FFmpeg could not be fetched. Download {url} to {} and try again, or pack BAE \
             --without-ffmpeg",
            folder.display()
        )
    })?;
    archive.check(&part)?;
    fs::rename(&part, &file).with_context(|| format!("failed to rename {}", part.display()))?;
    Ok(file)
}

impl Archive {
    /// Whether `file` is the archive that is meant.
    fn check(&self, file: &Path) -> Result<()> {
        let mut content = File::open(file).with_context(|| file.display().to_string())?;
        let size = content.metadata()?.len();
        ensure!(
            size == self.size,
            "{} has {size} bytes in place of {}",
            file.display(),
            self.size
        );
        let mut hash = Sha256::new();
        std::io::copy(&mut content, &mut Hashing(&mut hash))?;
        let hash: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        ensure!(
            hash == self.sha256,
            "{} is not what it was: its SHA-256 is {hash}",
            file.display()
        );
        Ok(())
    }
}

struct Hashing<'a>(&'a mut Sha256);

impl std::io::Write for Hashing<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Puts the libraries of `archive` into `to/lib`, and their license beside.
pub fn unpack(archive: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).with_context(|| format!("failed to create {}", to.display()))?;
    // (`lib…so.62` is a link to the file with the whole version in its name: both come along.)
    let mut tar = Command::new("tar");
    tar.arg("-xJf").arg(archive).arg("-C").arg(to).args([
        "--strip-components=1",
        "--no-same-owner",
        "--wildcards",
        "*/LICENSE.txt",
    ]);
    util::run(tar.args(LIBRARIES.map(|name| format!("*/lib/{name}*"))))?;
    for name in LIBRARIES {
        let library = to.join("lib").join(name);
        ensure!(library.is_file(), "{} is missing", library.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BAE's own download and the package bring the same libraries.
    #[test]
    fn it_is_the_one_bae_downloads() {
        let code = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../crates/bae-media/src/component/install.rs");
        let code = fs::read_to_string(code).unwrap();
        let (server, release) = RELEASE.split_once("autobuild").unwrap();
        assert!(code.contains(server), "{server}");
        for archive in ARCHIVES {
            // (There, the name is in two parts.)
            let (build, system) = archive.name.split_once("linux").unwrap();
            let size = archive.size.to_string();
            let written = |code: &str| code.replace('_', "").contains(&size);
            assert!(code.contains(&format!("autobuild{release}{build}")));
            let module = code
                .split("mod archive")
                .find(|m| m.contains(archive.sha256));
            let module = module.expect("another SHA-256");
            assert!(module.contains(&format!("\"linux{system}\"")) && written(module));
        }
        for library in LIBRARIES {
            assert!(code.contains(&format!("*/lib/{library}*")), "{library}");
        }
    }

    /// Only the very archive is taken, and of it only what BAE opens.
    #[test]
    #[cfg(target_os = "linux")]
    fn an_archive_is_checked_and_unpacked() {
        let tmp = tempfile::tempdir().unwrap();
        let inner = tmp.path().join("ffmpeg-n8-linux64");
        fs::create_dir_all(inner.join("lib")).unwrap();
        fs::create_dir_all(inner.join("bin")).unwrap();
        for name in LIBRARIES {
            let whole = format!("{name}.1.100");
            fs::write(inner.join("lib").join(&whole), name).unwrap();
            std::os::unix::fs::symlink(whole, inner.join("lib").join(name)).unwrap();
        }
        fs::write(inner.join("lib/libavfilter.so.11"), "not needed").unwrap();
        fs::write(inner.join("bin/ffmpeg"), "not needed").unwrap();
        fs::write(inner.join("LICENSE.txt"), "LGPL").unwrap();
        let file = tmp.path().join("ffmpeg.tar.xz");
        util::run(
            Command::new("tar")
                .arg("-cJf")
                .arg(&file)
                .arg("-C")
                .arg(tmp.path())
                .arg("ffmpeg-n8-linux64"),
        )
        .unwrap();
        let size = fs::metadata(&file).unwrap().len();
        let known = |size, sha256| Archive {
            arch: "x86_64",
            name: "ffmpeg.tar.xz",
            size,
            sha256,
        };
        let sha256 = Sha256::digest(fs::read(&file).unwrap());
        let sha256: String = sha256.iter().map(|b| format!("{b:02x}")).collect();
        known(size, sha256.clone().leak()).check(&file).unwrap();
        known(size + 1, sha256.leak()).check(&file).unwrap_err();
        known(size, ARCHIVES[0].sha256).check(&file).unwrap_err();

        let to = tmp.path().join("package/ffmpeg");
        unpack(&file, &to).unwrap();
        assert_eq!(fs::read_to_string(to.join("LICENSE.txt")).unwrap(), "LGPL");
        for name in LIBRARIES {
            let library = to.join("lib").join(name);
            assert_eq!(fs::read_to_string(&library).unwrap(), name);
            assert!(library.symlink_metadata().unwrap().is_symlink());
        }
        assert!(!to.join("lib/libavfilter.so.11").exists() && !to.join("bin").exists());
    }
}
