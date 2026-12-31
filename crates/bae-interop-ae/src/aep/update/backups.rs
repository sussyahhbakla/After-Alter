//! An exact backup first, then (only once the save succeeded) retention.
use super::write_new;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub(super) struct Backup {
    path: PathBuf,
    created_folder: bool,
    stamp: Option<String>,
}

impl Backup {
    pub(super) fn write(project: &Path, old: &[u8], micros: u128) -> io::Result<Self> {
        let stem = project
            .file_stem()
            .ok_or_else(|| io::Error::other("missing file name"))?;
        // Continue the same history after a change of UI language.
        const FOLDER: &str = "BAE Backups";
        let folder = std::iter::once(FOLDER)
            .chain(bae_i18n::translation(FOLDER))
            .map(|name| project.with_file_name(name))
            .find(|dir| fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()))
            .unwrap_or_else(|| project.with_file_name(bae_i18n::tr(FOLDER)));
        let created_folder = fs::create_dir(&folder).is_ok();
        if fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir() && !m.permissions().readonly()) {
            let date = chrono::Local::now().format("%Y-%m-%d %H-%M-%S").to_string();
            for n in 1..=1000 {
                let stamp = if n == 1 {
                    date.clone()
                } else {
                    format!("{date} ({n})")
                };
                let path = name(&folder, project, &stamp);
                match write_new(&path, old) {
                    Ok(()) => {
                        return Ok(Self {
                            path,
                            created_folder,
                            stamp: Some(stamp),
                        });
                    }
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(e) if e.kind() == io::ErrorKind::PermissionDenied => break,
                    Err(e) => {
                        if created_folder {
                            let _ = fs::remove_dir(&folder);
                        }
                        return Err(e);
                    }
                }
            }
        }
        if created_folder {
            let _ = fs::remove_dir(&folder);
        }
        // Same as before on a share that allows files but no subdirectories.
        let mut file = stem.to_owned();
        file.push(format!(" BAE 备份 {micros}.{}", kind(project)));
        let path = project.with_file_name(file);
        write_new(&path, old)?;
        Ok(Self {
            path,
            created_folder: false,
            stamp: None,
        })
    }

    pub(super) fn keep(mut self, project: &Path) -> PathBuf {
        let path = std::mem::take(&mut self.path);
        if let Some(stamp) = self.stamp.take() {
            // A missing or damaged index may leave extra copies. It must never
            // turn an already committed save into a failure.
            let _ = rotate(project, &path, stamp);
        }
        path
    }
}

impl Drop for Backup {
    fn drop(&mut self) {
        if !self.path.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.path);
            if self.created_folder
                && let Some(parent) = self.path.parent()
            {
                let _ = fs::remove_dir(parent);
            }
        }
    }
}

/// The extension of the copies of `project`: they are the same kind of file.
fn kind(project: &Path) -> &'static str {
    match crate::has_extension(project, crate::AEPX_EXTENSION) {
        true => crate::AEPX_EXTENSION,
        false => crate::AEP_EXTENSION,
    }
}

fn name(folder: &Path, project: &Path, stamp: &str) -> PathBuf {
    let mut file = project.file_stem().unwrap_or_default().to_owned();
    file.push(format!(" {stamp}.{}", kind(project)));
    folder.join(file)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    bae_aep_backups: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    stamp: String,
    size: u64,
    modified: SystemTime,
}

// A date in a file name does not prove that BAE wrote it. Remember only
// successful saves in order, even when the clock changes or names collide.
fn rotate(project: &Path, saved: &Path, stamp: String) -> io::Result<()> {
    let folder = saved.parent().unwrap();
    let mut id = std::ffi::OsString::from(".");
    id.push(project.file_name().unwrap());
    id.push(".bae-backups");
    let path = folder.join(id);
    let (mut file, mut index) = match File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(file) => {
            file.try_lock()?;
            (
                file,
                Index {
                    bae_aep_backups: Vec::new(),
                },
            )
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let meta = fs::symlink_metadata(&path)?;
            if !meta.is_file() || meta.len() > 16384 {
                return Ok(());
            }
            let mut file = File::options().read(true).write(true).open(&path)?;
            file.try_lock()?;
            let mut bytes = Vec::new();
            (&mut file).take(16385).read_to_end(&mut bytes)?;
            let index: Index = serde_json::from_slice(&bytes)?;
            if !(1..=11).contains(&index.bae_aep_backups.len()) {
                return Ok(());
            }
            (file, index)
        }
        Err(e) => return Err(e),
    };
    let meta = fs::symlink_metadata(saved)?;
    let entries = &mut index.bae_aep_backups;
    entries.push(Entry {
        stamp,
        size: meta.len(),
        modified: meta.modified()?,
    });
    // Slot zero is the original, regardless of modification time.
    if entries.len() > 11 {
        let old = entries.remove(1);
        if valid(&old.stamp) && !entries.iter().any(|e| e.stamp == old.stamp) {
            let path = name(folder, project, &old.stamp);
            if let Ok(m) = fs::symlink_metadata(&path)
                && m.is_file()
                && m.len() == old.size
                // FAT and some shares round to a two-second boundary.
                && let Ok(time) = m.modified()
                && time.max(old.modified).duration_since(time.min(old.modified))
                    .is_ok_and(|d| d <= std::time::Duration::from_secs(2))
            {
                let _ = fs::remove_file(path);
            }
        }
    }
    file.rewind()?;
    let bytes = serde_json::to_vec(&index)?;
    file.write_all(&bytes)?;
    file.set_len(bytes.len() as u64)
}

fn valid(stamp: &str) -> bool {
    let (date, suffix) = match stamp.split_once(" (") {
        Some((date, n)) => (
            date,
            n.strip_suffix(')').and_then(|n| n.parse::<u16>().ok()),
        ),
        None => (stamp, Some(1)),
    };
    matches!(suffix, Some(1..=1000))
        && date.len() == 19
        && date.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 | 13 | 16 => b == b'-',
            10 => b == b' ',
            _ => b.is_ascii_digit(),
        })
}
