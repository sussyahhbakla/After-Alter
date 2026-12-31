//! Project previews. All filesystem access, including scanning and eviction, runs off the UI thread.
use bae_media::small::Small;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

const MOST: u64 = 256 << 20;
const AFTER: u64 = 192 << 20;
const MAX_FILE: u64 = 2 << 20;

pub(super) struct Store {
    folder: PathBuf,
    most: u64,
    after: u64,
    bytes: AtomicU64,
}

impl Store {
    pub(super) fn in_cache(cache: &Path) -> Option<Self> {
        let folder = cache.join("thumbnails");
        std::fs::create_dir_all(&folder).ok()?;
        let store = Self {
            folder,
            most: MOST,
            after: AFTER,
            bytes: AtomicU64::default(),
        };
        store.make_room();
        Some(store)
    }

    fn path(&self, key: u64) -> PathBuf {
        self.folder.join(format!("{key:016x}.thumb"))
    }

    fn read(&self, key: u64) -> Option<Vec<u8>> {
        let path = self.path(key);
        let mut bytes = Vec::new();
        let file = std::fs::File::open(&path).ok()?;
        file.take(MAX_FILE + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > MAX_FILE {
            return None;
        }
        if let Ok(file) = std::fs::File::options().append(true).open(path) {
            let _ = file.set_modified(SystemTime::now());
        }
        Some(bytes)
    }

    pub(super) fn get(&self, key: u64) -> Option<Small> {
        let small = Small::unpack(self.read(key)?, 2400 * 135)?;
        (small.size[0] <= 2400 && small.size[1] <= 270).then_some(small)
    }

    pub(super) fn put(&self, key: u64, small: &Small) {
        if let Some(bytes) = small.packed() {
            self.write(key, &bytes);
        }
    }

    pub(super) fn peaks(&self, key: u64, columns: u32) -> Option<Vec<[f32; 2]>> {
        let bytes = self.read(key)?;
        let (rows, extra) = bytes.as_chunks::<8>();
        if rows.is_empty() || !extra.is_empty() || rows.len() > columns as usize {
            return None;
        }
        rows.iter()
            .map(|row| {
                let pair = row.as_chunks::<4>().0;
                let peak = [f32::from_le_bytes(pair[0]), f32::from_le_bytes(pair[1])];
                peak.iter().all(|v| v.is_finite()).then_some(peak)
            })
            .collect()
    }

    pub(super) fn save_peaks(&self, key: u64, peaks: &[[f32; 2]]) {
        let bytes: Vec<_> = peaks
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        self.write(key, &bytes);
    }

    fn write(&self, key: u64, bytes: &[u8]) {
        let save = || -> std::io::Result<()> {
            let mut part = tempfile::NamedTempFile::new_in(&self.folder)?;
            part.write_all(bytes)?;
            part.persist(self.path(key))?;
            Ok(())
        };
        if let Err(error) = save() {
            tracing::debug!("could not cache thumbnail: {error}");
            return;
        }
        // Replacements can only overestimate the total, corrected on the next sweep.
        let n = bytes.len() as u64;
        if self.bytes.fetch_add(n, Ordering::Relaxed) + n > self.most {
            self.make_room();
        }
    }

    fn make_room(&self) {
        let entries = std::fs::read_dir(&self.folder).into_iter().flatten();
        let mut files: Vec<(SystemTime, u64, PathBuf)> = (entries.flatten())
            .filter_map(|e| {
                let path = e.path();
                let name = path.file_name()?.to_str()?.strip_suffix(".thumb")?;
                if name.len() != 16 || !name.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                let meta = e.metadata().ok().filter(std::fs::Metadata::is_file)?;
                let at = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                Some((at, meta.len(), path))
            })
            .collect();
        let mut all: u64 = files.iter().map(|(_, size, _)| size).sum();
        if all > self.most {
            files.sort_unstable();
            for (_, size, path) in files {
                if all <= self.after {
                    break;
                }
                if std::fs::remove_file(path).is_ok() {
                    all -= size;
                }
            }
        }
        self.bytes.store(all, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_not_looked_at_for_the_longest_time_makes_room() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::in_cache(dir.path()).unwrap();
        // (Half transparent: they are kept as they are.)
        let small = |n: u8| Small {
            size: [16, 9],
            rgba: (0..16 * 9).flat_map(|i| [n, i as u8, 7, 128]).collect(),
        };
        assert_eq!(store.get(1), None);
        for key in 1..=6 {
            store.put(key, &small(key as u8));
            let old = SystemTime::now() - std::time::Duration::from_secs(1000 - key);
            let path = store.path(key);
            let file = std::fs::File::options().append(true).open(path);
            file.unwrap().set_modified(old).unwrap();
        }
        assert_eq!(store.get(1), Some(small(1)));
        let one = std::fs::metadata(store.path(1)).unwrap().len();
        (store.most, store.after) = (one * 5, one * 3 + one / 2);
        store.make_room();
        let left: Vec<u64> = (1..=6).filter(|key| store.get(*key).is_some()).collect();
        assert_eq!(left, [1, 5, 6]);
    }

    #[test]
    fn waveform_cache_rejects_bad_sample_counts_and_invalid_values() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::in_cache(dir.path()).unwrap();
        let peaks = [[-0.8, 0.6], [-0.5, 0.2]];
        store.save_peaks(7, &peaks);
        assert_eq!(store.peaks(7, 2).unwrap(), peaks);
        assert!(store.peaks(7, 1).is_none());
        store.save_peaks(7, &[[f32::NAN, 1.]]);
        assert!(store.peaks(7, 2).is_none());
    }

    #[test]
    fn icon_cache_respects_the_limit_even_after_one_write() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::in_cache(dir.path()).unwrap();
        (store.most, store.after) = (10, 0);
        let other = store.folder.join("unrelated");
        std::fs::write(&other, b"other").unwrap();
        store.put(
            5,
            &Small {
                size: [10, 10],
                rgba: vec![20; 400],
            },
        );
        assert!(!store.path(5).exists());
        assert_eq!(std::fs::read(other).unwrap(), b"other");
    }
}
