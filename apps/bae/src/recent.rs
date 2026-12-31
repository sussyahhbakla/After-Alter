//! Recent projects, newest first: the Home screen's Recent list. Kept in
//! `<state>/recent-projects.json` on every platform (macOS also tells
//! NSDocumentController, for the Dock menu).

use std::path::{Path, PathBuf};
use std::sync::{OnceLock, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bae_model::ColdSort as _;
use serde::{Deserialize, Serialize};

/// How many projects the list keeps.
pub(crate) const KEPT: usize = 20;
const FILE_NAME: &str = "recent-projects.json";

/// One project of the list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecentProject {
    pub path: PathBuf,
    /// When it was last opened or saved (seconds since 1970).
    pub opened: u64,
}

fn file(dirs: &bae_platform::AppDirs) -> PathBuf {
    dirs.state_file(FILE_NAME)
}

/// The list as saved (projects that no longer exist left out).
pub fn load(dirs: &bae_platform::AppDirs) -> Vec<RecentProject> {
    read(&file(dirs))
        .into_iter()
        // One BAE was turning from a folder into a file when it ended is there
        // under another, hidden name: back first (nobody else would do it, as
        // it is nowhere to be seen).
        .filter(|r| r.path.exists() || bae_model::project::recover_upgrade(&r.path))
        .collect()
}

/// Open Project on the newest project of the list (AE's Open Most Recent
/// Project); `None` when the list is empty.
pub fn open_most_recent(dirs: &bae_platform::AppDirs) -> Option<bae_ui::Invocation> {
    let path = paths(dirs).into_iter().next()?;
    crate::shell::open_files_invocation(&[path])
}

/// The paths of [`load`] (File ▸ Open Recent).
pub fn paths(dirs: &bae_platform::AppDirs) -> Vec<PathBuf> {
    load(dirs).into_iter().map(|r| r.path).collect()
}

fn read(file: &Path) -> Vec<RecentProject> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// `path` was opened or saved: it moves to the top.
pub fn note(dirs: &bae_platform::AppDirs, path: &Path) {
    let file = file(dirs);
    let opened = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let list = noted(read(&file), path, opened);
    if let Err(error) = write(dirs, &list) {
        tracing::debug!("recent projects: {error}");
    }
}

/// [`note`] of `path`, then `listed` gets [`paths`], both on a thread of
/// their own, in the order asked for: a project of the list may be on a
/// share that takes its time to answer.
pub fn note_aside(
    dirs: &bae_platform::AppDirs,
    path: Option<&Path>,
    listed: impl FnOnce(Vec<PathBuf>) + Send + 'static,
) {
    let (dirs, path) = (dirs.clone(), path.map(Path::to_owned));
    aside(move || {
        if let Some(path) = path {
            note(&dirs, &path);
        }
        listed(paths(&dirs));
    });
}

/// Adds `more` to the list, each where its time puts it; the paths that were not there.
pub fn add(dirs: &bae_platform::AppDirs, more: &[(PathBuf, u64)]) -> std::io::Result<Vec<PathBuf>> {
    let mut list = read(&file(dirs));
    let mut new = Vec::new();
    for (path, opened) in more {
        if list.iter().all(|r| r.path != *path) {
            new.push(path.clone());
            list.push(RecentProject {
                path: path.clone(),
                opened: *opened,
            });
        }
    }
    list.cold_sort_by(|a, b| b.opened.cmp(&a.opened));
    list.truncate(KEPT);
    write(dirs, &list)?;
    new.retain(|path| list.iter().any(|r| r.path == *path));
    Ok(new)
}

/// Takes `paths` off the list.
pub fn remove(dirs: &bae_platform::AppDirs, paths: &[PathBuf]) -> std::io::Result<()> {
    let mut list = read(&file(dirs));
    list.retain(|r| !paths.contains(&r.path));
    write(dirs, &list)
}

fn write(dirs: &bae_platform::AppDirs, list: &[RecentProject]) -> std::io::Result<()> {
    std::fs::create_dir_all(dirs.state.as_path())?;
    std::fs::write(file(dirs), serde_json::to_string(list)?)
}

/// Waits until what [`note_aside`] was asked for is written, but not for a
/// share that does not answer: before BAE ends.
pub fn finish() {
    let (tx, rx) = mpsc::channel::<()>();
    aside(move || drop(tx));
    let _ = rx.recv_timeout(Duration::from_secs(1));
}

fn aside(job: impl FnOnce() + Send + 'static) {
    type Job = Box<dyn FnOnce() + Send>;
    static JOBS: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
    let jobs = JOBS.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        let _ = std::thread::Builder::new()
            .name("bae-recent".into())
            .spawn(move || rx.into_iter().for_each(|job| job()));
        tx
    });
    let _ = jobs.send(Box::new(job));
}

fn noted(mut list: Vec<RecentProject>, path: &Path, opened: u64) -> Vec<RecentProject> {
    list.retain(|r| r.path != path);
    list.insert(
        0,
        RecentProject {
            path: path.to_owned(),
            opened,
        },
    );
    list.truncate(KEPT);
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_are_added_by_their_time_and_removed() {
        let root = tempfile::tempdir().unwrap();
        let dirs = bae_platform::AppDirs::under_root(root.path().to_owned());
        let [one, two, three] = ["/p/1.aep", "/p/2.bae", "/p/3.aep"].map(PathBuf::from);
        add(&dirs, &[(two.clone(), 20)]).unwrap();
        let more = [(one.clone(), 10), (two.clone(), 5), (three.clone(), 30)];
        assert_eq!(add(&dirs, &more).unwrap(), [one.clone(), three.clone()]);
        let list = || -> Vec<_> { read(&file(&dirs)).into_iter().map(|r| r.path).collect() };
        assert_eq!(list(), [three.clone(), two.clone(), one.clone()]);
        remove(&dirs, &[one, three]).unwrap();
        assert_eq!(list(), [two]);
    }

    #[test]
    fn newest_first_once_each_at_most_kept() {
        let mut list = Vec::new();
        for i in 0..25 {
            list = noted(list, Path::new(&format!("/p/{i}.bae")), i);
        }
        list = noted(list, Path::new("/p/10.bae"), 99);
        assert_eq!(list.len(), KEPT);
        assert_eq!(list[0].path, Path::new("/p/10.bae"));
        assert_eq!(list[1].path, Path::new("/p/24.bae"));
        assert_eq!(
            list.iter().filter(|r| r.path.ends_with("10.bae")).count(),
            1
        );
    }

    /// A project folder that was being turned into a file when BAE ended
    /// stays in the list, and is back in its place.
    #[test]
    fn a_project_cut_off_in_its_upgrade_is_back() {
        let dir = tempfile::tempdir().unwrap();
        let dirs = bae_platform::AppDirs::under_root(dir.path().join("state"));
        let path = dir.path().join("Film.bae");
        bae_model::Project::new().save_as_folder(&path).unwrap();
        note(&dirs, &path);
        let hidden = bae_model::project::team_folder(&path);
        std::fs::rename(&path, &hidden).unwrap();
        assert_eq!(paths(&dirs), std::slice::from_ref(&path));
        assert!(path.is_dir() && !hidden.exists());
    }

    /// Open Most Recent Project opens the newest project that still exists.
    #[test]
    fn the_most_recent_project_opens() {
        let dir = tempfile::tempdir().unwrap();
        let dirs = bae_platform::AppDirs::under_root(dir.path());
        assert!(open_most_recent(&dirs).is_none());
        let (old, new) = (dir.path().join("旧.bae"), dir.path().join("新.bae"));
        for p in [&old, &new] {
            std::fs::create_dir(p).unwrap();
            note(&dirs, p);
        }
        let inv = open_most_recent(&dirs).unwrap();
        assert_eq!(inv.id, bae_ui::action::ids::OPEN_PROJECT);
        assert_eq!(inv.params["path"], new.to_string_lossy().as_ref());
        std::fs::remove_dir(&new).unwrap();
        let inv = open_most_recent(&dirs).unwrap();
        assert_eq!(inv.params["path"], old.to_string_lossy().as_ref());
    }
}
