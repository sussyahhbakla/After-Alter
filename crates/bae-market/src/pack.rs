//! A folder as one `.baeplugin` file to be given away, and what it is as a small file beside it.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use bae_update::signature::measure;
use zip::write::SimpleFileOptions;

use crate::catalog::{Release, Remote, Words};
use crate::github::{NOTE, Note};
use crate::{Problem, Staged};

/// The extension of a package.
pub const EXTENSION: &str = "baeplugin";

/// A package that was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    pub file: PathBuf,
    /// Goes into the same release: a repository is installed from by what is in it.
    pub note: PathBuf,
    pub size: u64,
    pub sha256: String,
}

/// Writes the package that was looked at to `to`, or into that folder as `<id>-<version>`, and
/// [`NOTE`] beside it. The same files make the same package, byte for byte.
pub fn pack(staged: &Staged, to: &Path) -> Result<Packed, Problem> {
    let to = match to.is_dir() {
        true => to.join(format!(
            "{}-{}.{EXTENSION}",
            staged.id(),
            staged.package.version()
        )),
        false => to.to_owned(),
    };
    let part = to.with_extension("part");
    let written = write(staged, &part).and_then(|()| fs::rename(&part, &to));
    if let Err(error) = written {
        let _ = fs::remove_file(&part);
        return Err(Problem::from(error).at(to.parent().unwrap_or(&to)));
    }
    let (size, sha256) = measure(&to)?;
    let package = Remote {
        url: to.file_name().unwrap_or_default().to_string_lossy().into(),
        size,
        sha256: sha256.clone(),
    };
    let note = Note::new(staged, release(staged, package, ""));
    let mut text = serde_json::to_vec_pretty(&note).map_err(io::Error::other)?;
    text.push(b'\n');
    let beside = to.with_file_name(NOTE);
    fs::write(&beside, text).map_err(|e| Problem::from(e).at(to.parent().unwrap_or(&to)))?;
    Ok(Packed {
        file: to,
        note: beside,
        size,
        sha256,
    })
}

/// The version that was looked at, for a list of versions: `package` is its file.
pub(crate) fn release(staged: &Staged, package: Remote, published: &str) -> Release {
    let (manifest, locale) = (staged.manifest(), &staged.package.locale);
    let changes = (manifest.market.as_ref()).map_or("", |m| m.changes.as_str());
    Release {
        version: manifest.plugin.version.clone(),
        published: published.to_owned(),
        bae: manifest.plugin.host.clone(),
        platforms: manifest.plugin.platforms.clone(),
        package,
        fingerprint: staged.fingerprint.clone(),
        level: staged.level(),
        permissions: (staged.ask().into_iter().flat_map(|ask| ask.grants))
            .map(|grant| grant.key)
            .collect(),
        changes: Words::new(changes, locale.all(&["market", "changes"])),
        review: None,
    }
}

fn write(staged: &Staged, to: &Path) -> io::Result<()> {
    let mut zip = zip::ZipWriter::new(fs::File::create(to)?);
    // (Without a time: it would be another package every time.)
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default())
        .unix_permissions(0o644);
    for (name, path) in &staged.files {
        zip.start_file(name.as_str(), options)
            .map_err(io::Error::other)?;
        zip.write_all(&fs::read(path)?)?;
    }
    zip.finish().map_err(io::Error::other)?.sync_all()
}
