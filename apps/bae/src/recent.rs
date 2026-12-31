//! Recent projects, newest first: the Home screen's Recent list. Kept in
//! `<state>/recent-projects.json` on every platform (macOS also tells
//! NSDocumentController, for the Dock menu).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bae_model::ColdSort as _;
use serde::{Deserialize, Serialize};

/// How many projects the list keeps.
pub(crate) const KEPT: usize = 20;
const FILE_NAME: &str = "recent-projects.json";

/// How long the window waits for the disks the projects are on. Those that are awake answer long
/// before.
const WINDOW_WAITS: Duration = Duration::from_millis(150);
/// The same for the thread that lists them in the menu.
const MENU_WAITS: Duration = Duration::from_secs(2);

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

/// What the disk of a project of the list says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Found {
    /// Nothing yet: a share that is away takes minutes, a disk that has to wake up some seconds.
    NotYet,
    Gone,
    /// With its size, if the project is one file.
    There(Option<u64>),
}

/// The projects of the list. Each is looked for on a thread of its own: one on a share that does
/// not answer keeps neither the window waiting nor the others.
pub struct Projects {
    list: Vec<(RecentProject, Found)>,
    said: mpsc::Receiver<(usize, Found)>,
}

impl Projects {
    /// Those of the list as saved, for the window: what is not known yet when this returns is with
    /// the next [`Projects::hear`] after `told` was called.
    pub fn look_for(
        dirs: &bae_platform::AppDirs,
        told: impl Fn() + Clone + Send + 'static,
    ) -> Self {
        let mut projects = Self::looked_for_by(look, read(&file(dirs)), told);
        projects.wait(WINDOW_WAITS);
        projects
    }

    fn looked_for_by(
        look: impl Fn(&Path) -> Found + Clone + Send + 'static,
        list: Vec<RecentProject>,
        told: impl Fn() + Clone + Send + 'static,
    ) -> Self {
        let (tell, said) = mpsc::channel();
        for (n, project) in list.iter().enumerate() {
            let (tell, told) = (tell.clone(), told.clone());
            ask(look.clone(), &project.path, move |found| {
                let _ = tell.send((n, found));
                told();
            });
        }
        let list = list.into_iter().map(|project| (project, Found::NotYet));
        Self {
            list: list.collect(),
            said,
        }
    }

    /// What was said since the last time.
    pub fn hear(&mut self) {
        self.wait(Duration::ZERO);
    }

    /// Until all have said something, but no longer than `at_most`.
    fn wait(&mut self, at_most: Duration) {
        let began = Instant::now();
        let left = || at_most.saturating_sub(began.elapsed());
        while let Ok((n, found)) = self.said.recv_timeout(left()) {
            self.list[n].1 = found;
        }
    }

    /// Without those that are gone, and with the size of those that are one file. (One of which
    /// nobody knows yet is there.)
    pub fn there(&self) -> impl Iterator<Item = (&RecentProject, Option<u64>)> {
        self.list
            .iter()
            .filter_map(|(project, found)| match *found {
                Found::NotYet => Some((project, None)),
                Found::Gone => None,
                Found::There(size) => Some((project, size)),
            })
    }

    fn paths(&self) -> impl Iterator<Item = PathBuf> {
        self.there().map(|(project, _)| project.path.clone())
    }
}

fn look(path: &Path) -> Found {
    // One BAE was turning from a folder into a file when it ended is there
    // under another, hidden name: back first (nobody else would do it, as
    // it is nowhere to be seen).
    let is_back = || bae_model::project::recover_upgrade(path);
    let there = || std::fs::metadata(path).ok();
    match there().or_else(|| is_back().then(there).flatten()) {
        Some(about) => Found::There(about.is_file().then_some(about.len())),
        None => Found::Gone,
    }
}

/// Has a thread `look` for the project at `path` and `tell` what it found. One that is still
/// looked for is not looked for again: what does not answer has one thread waiting for it, not one
/// more each time somebody sees the list.
fn ask(
    look: impl Fn(&Path) -> Found + Send + 'static,
    path: &Path,
    tell: impl FnOnce(Found) + Send + 'static,
) {
    type Listeners = Vec<Box<dyn FnOnce(Found) + Send>>;
    static ASKED: LazyLock<Mutex<HashMap<PathBuf, Listeners>>> = LazyLock::new(Mutex::default);
    let listening = {
        let mut asked = ASKED.lock().unwrap();
        let listening = asked.entry(path.to_owned()).or_default();
        listening.push(Box::new(tell));
        listening.len()
    };
    if listening > 1 {
        return;
    }
    let path = path.to_owned();
    let answered = {
        let path = path.clone();
        move || {
            let found = look(&path);
            let listeners = ASKED.lock().unwrap().remove(&path);
            listeners.into_iter().flatten().for_each(|tell| tell(found));
        }
    };
    let thread = std::thread::Builder::new().name("bae-recent-look".into());
    if thread.spawn(answered).is_err() {
        ASKED.lock().unwrap().remove(&path);
    }
}

/// Open Project on the newest project of the list (AE's Open Most Recent
/// Project); `None` when the list is empty.
pub fn open_most_recent(dirs: &bae_platform::AppDirs) -> Option<bae_ui::Invocation> {
    let path = Projects::look_for(dirs, || ()).paths().next()?;
    crate::shell::open_files_invocation(&[path])
}

/// The projects of the list, without those that are gone (File ▸ Open Recent). Not on the
/// window's thread.
pub fn paths(dirs: &bae_platform::AppDirs) -> Vec<PathBuf> {
    let mut projects = Projects::looked_for_by(look, read(&file(dirs)), || ());
    projects.wait(MENU_WAITS);
    projects.paths().collect()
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
/// share that takes its time to answer (not for long: the next ones wait).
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
    std::fs::write(file(dirs), places_as_json(list))
}

/// Entries with places on the disk, as BAE notes them in its files, without those JSON cannot say: a
/// name that is no text, as folders from an old Windows archive have it.
pub fn places_as_json(list: &[impl Serialize]) -> Vec<u8> {
    let list = list.iter().filter_map(|e| serde_json::to_value(e).ok());
    serde_json::Value::from_iter(list).to_string().into_bytes()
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
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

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

    /// A folder's name may be no text, as those unpacked from an old Windows archive: only that
    /// project is not in the list, and nothing ends.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_name_that_is_no_text_is_left_out() {
        use std::os::unix::ffi::OsStringExt as _;
        let root = tempfile::tempdir().unwrap();
        let dirs = bae_platform::AppDirs::under_root(root.path().to_owned());
        note(&dirs, Path::new("/p/1.aep"));
        let odd = std::ffi::OsString::from_vec(b"/f\xfflm/2.bae".to_vec());
        note(&dirs, Path::new(&odd));
        note(&dirs, Path::new("/p/3.aep"));
        let list = read(&file(&dirs)).into_iter().map(|r| r.path);
        assert!(list.eq(["/p/3.aep", "/p/1.aep"].map(PathBuf::from)));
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

    /// A share that does not answer keeps nobody waiting: its project stays in the list, the others
    /// are looked at meanwhile, and nobody asks it a second time.
    #[test]
    fn a_share_that_does_not_answer_holds_up_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let [far, gone, near] =
            ["Far.baez", "Gone.bae", "Near.baez"].map(|name| dir.path().join(name));
        std::fs::write(&near, [0; 3000]).unwrap();
        let (wake_up, asleep) = mpsc::channel::<()>();
        let (asleep, asked) = (Arc::new(Mutex::new(asleep)), Arc::new(AtomicUsize::new(0)));
        let look_at = {
            let (far, asked) = (far.clone(), asked.clone());
            move |path: &Path| {
                if path == far {
                    asked.fetch_add(1, Ordering::SeqCst);
                    let _ = asleep.lock().unwrap().recv();
                    return Found::There(Some(5));
                }
                look(path)
            }
        };
        let told = Arc::new(AtomicUsize::new(0));
        let list = || {
            let list = [&far, &gone, &near].map(|path| RecentProject {
                path: path.clone(),
                opened: 1,
            });
            let told = told.clone();
            Projects::looked_for_by(look_at.clone(), list.into(), move || {
                told.fetch_add(1, Ordering::SeqCst);
            })
        };
        let there = |projects: &Projects| -> Vec<_> {
            let there = projects.there();
            there.map(|(p, size)| (p.path.clone(), size)).collect()
        };
        let in_time = Instant::now() + Duration::from_secs(60);
        let until = |projects: &mut Projects, expected: &[(PathBuf, Option<u64>)]| {
            while there(projects) != expected {
                assert!(Instant::now() < in_time, "{:?}", there(projects));
                projects.wait(Duration::from_millis(10));
            }
        };

        let (mut first, mut second) = (list(), list());
        for projects in [&mut first, &mut second] {
            until(projects, &[(far.clone(), None), (near.clone(), Some(3000))]);
        }
        // (Who is told has the message before.)
        while told.load(Ordering::SeqCst) < 4 {
            assert!(Instant::now() < in_time);
            std::thread::yield_now();
        }
        drop(wake_up);
        for projects in [&mut first, &mut second] {
            until(
                projects,
                &[(far.clone(), Some(5)), (near.clone(), Some(3000))],
            );
        }
        assert_eq!(asked.load(Ordering::SeqCst), 1);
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
        // (A computer that has much to do may not know it in the time a user waits.)
        let mut projects = Projects::looked_for_by(look, read(&file(&dirs)), || {});
        projects.wait(Duration::from_secs(60));
        assert_eq!(projects.paths().next(), Some(old));
    }
}
