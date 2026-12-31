//! Recent imports belong to the user. Both menus take the same snapshot,
//! so a choice always refers to the path the user saw.
use bae_ui::Invocation;
use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct RecentFootage {
    file: PathBuf,
    limit: usize,
    paths: Mutex<Arc<[PathBuf]>>,
}

impl RecentFootage {
    pub fn load(file: PathBuf, limit: usize) -> Self {
        let mut list: Vec<PathBuf> = std::fs::read(&file)
            .ok()
            .and_then(|bytes| bae_model::read_json(&bytes).ok())
            .unwrap_or_default();
        list.truncate(limit);
        Self {
            file,
            limit,
            paths: Mutex::new(list.into()),
        }
    }

    pub fn paths(&self) -> Arc<[PathBuf]> {
        self.paths.lock().clone()
    }

    pub fn invocation(path: &Path) -> Invocation {
        Invocation::with_params(super::ids::IMPORT_FILE, serde_json::json!({"recent": path}))
    }

    /// Called only when the model accepted the import, including imports
    /// that waited for a decoder or a choice of how to interpret the file.
    pub fn imported(&self, inv: &Invocation) {
        let files = match inv.id.as_str() {
            "item.import" => inv.params["files"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|file| file["path"].as_str())
                .collect::<Vec<_>>(),
            "item.import_photoshop" if inv.params["replace"].is_null() => {
                inv.params["file"].as_str().into_iter().collect()
            }
            _ => return,
        };
        let mut paths = self.paths.lock();
        let mut list = paths.to_vec();
        for path in files {
            let path = Path::new(path);
            if path.is_absolute() {
                list.retain(|p| p != path);
                list.insert(0, path.to_owned());
                list.truncate(self.limit);
            }
        }
        if list.as_slice() == paths.as_ref() {
            return;
        }
        let written = serde_json::to_vec(&list)
            .map_err(std::io::Error::from)
            .and_then(|bytes| bae_platform::settings::write_atomic(&self.file, &bytes));
        if let Err(error) = written {
            tracing::warn!("recent footage: {error}");
        }
        *paths = list.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn gaps_recent_footage_keeps_distinct_missing_paths_across_restarts() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("recent.json");
        let [a, b, c] = ["a.png", "b.png", "c.png"].map(|name| dir.path().join(name));
        let recent = RecentFootage::load(file.clone(), 2);
        let import =
            |path: &Path| Invocation::with_params("item.import", json!({"files":[{"path":path}]}));
        for path in [&a, &b, &a, &c] {
            recent.imported(&import(path));
        }
        let before = recent.paths();
        recent.imported(&RecentFootage::invocation(&a));
        assert!(Arc::ptr_eq(&before, &recent.paths()));
        let reopened = RecentFootage::load(file, 2);
        assert_eq!(&*reopened.paths(), &[c, a]);
    }
}
