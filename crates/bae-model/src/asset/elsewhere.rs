//! Footage that another computer has in a place this one does not have: a project says
//! `D:\Footage\a.mov`, and the disk is `/run/media/me/DATA` here.
//!
//! The app says where such a path may be ([`look_also`]). Where the user once found missing
//! footage is remembered for the next project from there ([`remember`]). The project goes on
//! saying what it said: it opens on the other computer as before.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};

use super::{PathMapping, infer_mapping, is_of_windows, on_disk, to_slash};
use crate::file_key;

/// Where the file at a path of another computer may be on this one, the likeliest first: on the
/// disks of this computer, or `far` away on the shares that answer.
pub type Places = fn(&str, bool) -> Vec<PathBuf>;

/// Whether shares are asked for a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shares {
    /// Their disks may sleep.
    No,
    /// They have some time to answer: somebody waits.
    InTime,
    /// One that had the file has as long as it takes: an export draws colour bars without it.
    Patiently,
}

/// What the disks said is believed this long: a project asks for all its missing footage at
/// once, and again every few seconds.
const BELIEVED: Duration = Duration::from_secs(10);
/// So many folders in which footage was found are remembered.
const REMEMBERED: usize = 200;
/// The folders of cameras' cards. Every card has files of the same names.
const CARDS: [&str; 7] = [
    "DCIM", "PRIVATE", "AVCHD", "BDMV", "M4ROOT", "XDROOT", "BPAV",
];

static SEARCH: RwLock<Search> = RwLock::new(Search {
    places: None,
    list: None,
    found: Vec::new(),
    is_in_reach: |_, far| !far,
});
/// Where files of a project were for sure: others of it from the same folders of the other
/// computer are there as well.
static SEEN: Mutex<BTreeMap<Option<PathBuf>, Vec<PathMapping>>> = Mutex::new(BTreeMap::new());
static ASKED: Mutex<Asked> = Mutex::new(Asked(None));
/// Goes up when more is known of where footage is: what was answered before is asked again.
static LEARNED: AtomicUsize = AtomicUsize::new(0);
/// Where files were found last, by the paths that were asked for.
static FOUND: Mutex<BTreeMap<String, Found>> = Mutex::new(BTreeMap::new());

struct Found {
    path: PathBuf,
    /// That without symbolic links.
    real: PathBuf,
    /// Of which project, of which length, and how much was known then ([`LEARNED`]).
    asked: (Option<PathBuf>, u64, usize),
}

/// From now on footage that is not where a project says is also looked for at `places`. For the
/// whole process.
pub fn look_also(places: Places) {
    SEARCH.write().unwrap().places = Some(places);
}

/// From now on what [`remember`] is told is kept in the file `list`, and what is in there counts.
/// `is_in_reach` says of a place whether it is on a disk of this computer, or `far` away on a
/// share that answers. For the whole process.
pub fn remember_in(list: &Path, is_in_reach: fn(&Path, bool) -> bool) {
    let mut search = SEARCH.write().unwrap();
    search.found = read(list);
    search.list = Some(list.to_owned());
    search.is_in_reach = is_in_reach;
}

/// The user found footage that was missing, all in one folder: other projects have it there
/// too. Writes a file: not on the UI thread.
pub fn remember(found: &PathMapping) {
    SEARCH.write().unwrap().remember(found);
    LEARNED.fetch_add(1, SeqCst);
    *ASKED.lock().unwrap() = Asked(None);
}

/// Whether `path` is on a disk of this computer or on a share that answers. Blocks until it does
/// or its time is over: what is on one that is off would block for minutes, or for good.
pub fn in_reach(path: &Path) -> bool {
    let is_in_reach = SEARCH.read().unwrap().is_in_reach;
    is_in_reach(path, false) || is_in_reach(path, true)
}

/// The file that another computer has at `original` and that was `size` bytes long (0: not
/// known), if it is in another place on this one. `project`: where the project is that says so.
/// Blocks on the disks.
pub fn elsewhere(
    original: &str,
    size: u64,
    project: Option<&Path>,
    shares: Shares,
) -> Option<PathBuf> {
    // (Before all else: other threads learn more while this one looks.)
    let learned = LEARNED.load(SeqCst);
    let search = {
        let search = SEARCH.read().unwrap();
        if search.places.is_none() && search.found.is_empty() {
            return None;
        }
        search.clone()
    };
    let project = project.map(Path::to_owned);
    let asked = (project.clone(), size, learned);
    let before = |found: &Found| (found.asked == asked).then(|| found.path.clone());
    let before = FOUND.lock().unwrap().get(original).and_then(before);
    let ask = |path: &PathBuf| match shares {
        Shares::No => (search.is_in_reach)(path, false),
        Shares::InTime => in_reach(path),
        Shares::Patiently => true,
    };
    if let Some(path) = before.filter(ask).filter(|path| path.is_file()) {
        return Some(path);
    }
    let far = shares != Shares::No;
    let key = (project.clone(), original.to_owned(), size, far);
    if Asked::now(&ASKED, |asked| asked.missing.get(&key) == Some(&learned)) {
        return None;
    }
    let seen = (SEEN.lock().unwrap().get(&project).cloned()).unwrap_or_default();
    let Some((path, sure)) = search.find(original, size, &seen, far, &ASKED) else {
        Asked::now(&ASKED, |asked| asked.missing.insert(key, learned));
        return None;
    };
    if sure && !leads(&seen, original, &path) {
        saw(project, original, &path);
    }
    let found = Found {
        real: fs::canonicalize(&path).unwrap_or_else(|_| path.clone()),
        path: path.clone(),
        asked,
    };
    FOUND.lock().unwrap().insert(original.to_owned(), found);
    Some(path)
}

/// The file of `project` from `original` is at `path` for sure: others from there are here as
/// well.
fn saw(project: Option<PathBuf>, original: &str, path: &Path) {
    let original = match is_of_windows(Path::new(original)) {
        true => original.replace('\\', "/"),
        false => original.to_owned(),
    };
    let Some(folder) = infer_mapping(&original, path) else {
        return;
    };
    let mut seen = SEEN.lock().unwrap();
    let seen = seen.entry(project).or_default();
    if seen.len() < REMEMBERED && !seen.contains(&folder) {
        tracing::info!("footage from {} is in {}", folder.from, folder.to);
        seen.push(folder);
        // What was not found before may have been changed since.
        LEARNED.fetch_add(1, SeqCst);
    }
}

/// Whether the file of another computer at `original` is at `path` if its folders are where
/// `folders` say.
fn leads(folders: &[PathMapping], original: &str, path: &Path) -> bool {
    let path = file_key(&to_slash(path));
    let mut there = folders.iter().filter_map(|m| m.apply(original));
    there.any(|there| file_key(&there) == path)
}

fn is_on_a_card(original: &str) -> bool {
    let mut folders = original.split(['/', '\\']);
    folders.any(|name| CARDS.iter().any(|card| name.eq_ignore_ascii_case(card)))
}

/// Whether [`elsewhere`] found the file that another computer has at `original` last at `now`:
/// it was not moved. Asks no disk.
pub fn was_found_at(original: &str, now: &Path) -> bool {
    let found = FOUND.lock().unwrap();
    (found.get(original)).is_some_and(|found| found.path == now || found.real == now)
}

/// Whether the file at `now` is the one another computer has at `original`, in the place it has
/// here: it was not moved. Blocks on the disks.
pub fn is_same_elsewhere(original: &str, now: &Path) -> bool {
    let search = SEARCH.read().unwrap().clone();
    // (No share is asked for a file that is on none.)
    let far = !(search.is_in_reach)(now, false);
    let places = search.places(original, far);
    let mut places = search.users(original, far).chain(places);
    places.any(|place| {
        let there = Asked::file(&ASKED, &place);
        there.is_some_and(|p| p == now || fs::canonicalize(p).is_ok_and(|p| p == now))
    })
}

/// Where to look.
#[derive(Clone)]
struct Search {
    places: Option<Places>,
    list: Option<PathBuf>,
    /// Where the user found footage, the last first.
    found: Vec<PathMapping>,
    is_in_reach: fn(&Path, bool) -> bool,
}

impl Search {
    /// Where the user found files of that folder.
    fn users(&self, original: &str, far: bool) -> impl Iterator<Item = PathBuf> {
        let places = self.found.iter().filter_map(move |m| m.apply(original));
        let places = places.map(PathBuf::from);
        places.filter(move |place| (self.is_in_reach)(place, far))
    }

    /// Where they may be, and where the folder may be by now in which the user found them: a disk
    /// or a share is not mounted in the same place every time.
    fn places(&self, original: &str, far: bool) -> Vec<PathBuf> {
        let Some(places) = self.places else {
            return Vec::new();
        };
        let users = self.found.iter().filter_map(|m| m.apply(original));
        let users = users.flat_map(|place| places(&place, far));
        places(original, far).into_iter().chain(users).collect()
    }

    /// The file, and whether it is sure that it is the one: it is as long as it was, or no length
    /// is known (as of every sequence) and there is no other. `seen`: where others of the project
    /// were.
    fn find(
        &self,
        original: &str,
        size: u64,
        seen: &[PathMapping],
        far: bool,
        asked: &Mutex<Asked>,
    ) -> Option<(PathBuf, bool)> {
        let on_a_card = is_on_a_card(original);
        let sure = size > 0 || !on_a_card;
        let add = |paths: &mut Vec<PathBuf>, path: PathBuf| {
            if !paths.contains(&path) {
                paths.push(path);
            }
        };
        // The file there, and whether it can be the one by its length.
        let there = |place: &Path| {
            let path = Asked::file(asked, place)?;
            let length = fs::metadata(&path).ok()?.len();
            Some((path, size == 0 || length == size))
        };
        // One that is spelled as the project says before one that is not, and those of another
        // length than it says.
        let (mut exact, mut similar, mut others) = (Vec::new(), Vec::new(), Vec::new());
        // Shares are only asked for what is on no disk of this computer.
        for far in [false, true].into_iter().take(1 + usize::from(far)) {
            for place in self.users(original, far) {
                match there(&place) {
                    Some((path, true)) => return Some((path, sure)),
                    Some((path, false)) => add(&mut others, path),
                    None => {}
                }
            }
            for place in self.places(original, far) {
                match there(&place) {
                    Some((path, true)) if path == place => add(&mut exact, path),
                    Some((path, true)) => add(&mut similar, path),
                    Some((path, false)) => add(&mut others, path),
                    None => {}
                }
                if size > 0 && !exact.is_empty() {
                    break;
                }
            }
            let paths = if exact.is_empty() { &similar } else { &exact };
            // Without a length to go by it has to be alone everywhere.
            if (size > 0 || far && paths.len() == 1)
                && let Some(path) = paths.first()
            {
                return Some((path.clone(), sure));
            }
            // One of several, or rendered again or edited since: it is where others of the
            // project are.
            let of_project = |path: &&PathBuf| !on_a_card && leads(seen, original, path);
            let mut led = paths.iter().chain(&others).filter(of_project);
            if let (Some(path), None) = (led.next(), led.next()) {
                return Some((path.clone(), false));
            }
        }
        None
    }

    fn remember(&mut self, found: &PathMapping) {
        let Some(list) = self.list.clone() else {
            return;
        };
        // (Another BAE may have added to it.)
        self.found = read(&list);
        let key = file_key(&found.from);
        self.found.retain(|m| file_key(&m.from) != key);
        self.found.insert(0, found.clone());
        self.found.truncate(REMEMBERED);
        let written = serde_json::to_vec_pretty(&self.found)
            .map_err(std::io::Error::from)
            .and_then(|text| {
                fs::create_dir_all(crate::project::folder_of(&list))?;
                crate::project::write_atomic(&list, &text).map_err(std::io::Error::other)
            });
        if let Err(error) = written {
            // Known until BAE ends.
            tracing::warn!("{}: {error}", list.display());
        }
    }
}

fn read(list: &Path) -> Vec<PathMapping> {
    let Ok(text) = fs::read(list) else {
        return Vec::new();
    };
    crate::read_json(&text).unwrap_or_else(|error| {
        tracing::warn!("{}: {error}", list.display());
        Vec::new()
    })
}

/// What the disks said lately.
struct Asked(Option<Answers>);

struct Answers {
    since: Instant,
    /// Folders by the path asked for, as the disk spells them; `None`: not there.
    folders: HashMap<PathBuf, Option<PathBuf>>,
    /// Files that are not there, by the project, the path and the length asked for and whether
    /// shares were asked, and how much was known then ([`LEARNED`]).
    missing: HashMap<(Option<PathBuf>, String, u64, bool), usize>,
}

impl Asked {
    /// `f` of what is known. (The disks are not asked in it: others wait.)
    fn now<R>(asked: &Mutex<Asked>, f: impl FnOnce(&mut Answers) -> R) -> R {
        let mut asked = asked.lock().unwrap();
        if (asked.0.as_ref()).is_some_and(|a| a.since.elapsed() > BELIEVED) {
            asked.0 = None;
        }
        f(asked.0.get_or_insert_with(|| Answers {
            since: Instant::now(),
            folders: HashMap::new(),
            missing: HashMap::new(),
        }))
    }

    /// The file at `place`, as the disk spells it.
    fn file(asked: &Mutex<Asked>, place: &Path) -> Option<PathBuf> {
        let folder = Self::folder(asked, place.parent()?)?;
        on_disk(&folder.join(place.file_name()?)).filter(|p| p.is_file())
    }

    /// The folder at `path`. From the top, each folder once: nothing below one that is not
    /// there is asked for.
    fn folder(asked: &Mutex<Asked>, path: &Path) -> Option<PathBuf> {
        let all: Vec<&Path> = path.ancestors().collect();
        let mut above: Option<PathBuf> = None;
        for part in all.into_iter().rev() {
            if let Some(known) = Self::now(asked, |a| a.folders.get(part).cloned()) {
                above = Some(known?);
                continue;
            }
            let path = match (&above, part.file_name()) {
                (Some(above), Some(name)) => above.join(name),
                _ => part.to_owned(),
            };
            let there = on_disk(&path).filter(|p| p.is_dir());
            Self::now(asked, |a| a.folders.insert(part.to_owned(), there.clone()));
            above = Some(there?);
        }
        above
    }
}

#[cfg(test)]
mod tests {
    use super::super::{AssetFile, AssetResolver};
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn mapping(from: &str, to: &Path) -> PathMapping {
        PathMapping {
            from: from.into(),
            to: format!("{}/", to.display()),
        }
    }

    /// A folder for each disk, with these files in them, and a search there.
    fn disks(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    fn search(found: Vec<PathMapping>) -> Search {
        Search {
            places: None,
            list: None,
            found,
            is_in_reach: |_, far| !far,
        }
    }

    /// Found where the user found others, if it is as long as it was; the last place first.
    #[test]
    fn where_the_user_found_footage_is_looked_first() {
        let dir = disks(&[("one/a/x.mov", "1234"), ("two/a/x.mov", "12345678")]);
        let search = search(vec![
            mapping("D:/film/", &dir.path().join("two")),
            mapping("D:/film/", &dir.path().join("one")),
        ]);
        let find = |original: &str, size| {
            let (found, _) = search.find(original, size, &[], true, &Mutex::new(Asked(None)))?;
            Some(found.strip_prefix(dir.path()).unwrap().to_owned())
        };
        for original in ["D:/film/a/x.mov", r"D:\film\a\x.mov", r"d:\FILM\a\x.mov"] {
            assert_eq!(find(original, 4), Some("one/a/x.mov".into()), "{original}");
            assert_eq!(find(original, 8), Some("two/a/x.mov".into()));
            // Not known how long it was.
            assert_eq!(find(original, 0), Some("two/a/x.mov".into()));
            assert_eq!(find(original, 5), None);
        }
        assert_eq!(find(r"D:\films\a\x.mov", 4), None);
        assert_eq!(find(r"E:\film\a\x.mov", 4), None);
        assert_eq!(find(r"D:\film", 4), None);
        // The last one is on a share.
        let search = Search {
            is_in_reach: |place, far| far == place.iter().any(|folder| folder == "two"),
            ..search
        };
        let [one, two] = ["one", "two"].map(|disk| dir.path().join(disk).join("a/x.mov"));
        let find = |size, far| {
            let asked = Mutex::new(Asked(None));
            Some(search.find("D:/film/a/x.mov", size, &[], far, &asked)?.0)
        };
        assert_eq!(find(8, false), None);
        assert_eq!(find(8, true), Some(two));
        assert_eq!(find(0, true), Some(one));
    }

    /// Of several places the likeliest with a file of the length counts; without a length only a
    /// file that is alone. The last disk is a share.
    #[cfg(target_os = "linux")]
    #[test]
    fn places_of_another_computer_are_told_apart() {
        static FAR: AtomicUsize = AtomicUsize::new(0);
        fn places(original: &str, far: bool) -> Vec<PathBuf> {
            FAR.fetch_add(usize::from(far), SeqCst);
            let Some((root, rest)) = original.split_once("|/") else {
                return Vec::new();
            };
            let disks = if far { &["C"][..] } else { &["A", "B"] };
            let places = disks.iter().map(|d| Path::new(root).join(d).join(rest));
            places.collect()
        }
        let dir = disks(&[
            ("A/film/other.mov", "1"),
            ("A/Film/x.MOV", "1234"),
            ("B/film/x.mov", "1234"),
            ("C/film/x.mov", "12345"),
            ("C/film/alone.mov", "1"),
            ("A/film/twice.mov", "1"),
            ("B/film/twice.mov", "1"),
            ("A/film/copy.mov", "1"),
            ("C/film/copy.mov", "1"),
            ("C/bilder/caf\u{e9}.png", "1"),
        ]);
        let search = Search {
            places: Some(places),
            ..search(Vec::new())
        };
        let asked = Mutex::new(Asked(None));
        let look = |rest: &str, size, seen: &[PathMapping], far| {
            let original = format!("{}|/{rest}", dir.path().display());
            let (found, _) = search.find(&original, size, seen, far, &asked)?;
            Some(found.strip_prefix(dir.path()).unwrap().to_owned())
        };
        let find = |rest: &str, size| look(rest, size, &[], true);
        assert_eq!(find("film/x.mov", 4), Some("B/film/x.mov".into()));
        assert_eq!(find("film/x.mov", 5), Some("C/film/x.mov".into()));
        assert_eq!(find("film/x.mov", 6), None);
        assert_eq!(find("film/x.mov", 0), None);
        assert_eq!(find("film/alone.mov", 0), Some("C/film/alone.mov".into()));
        assert_eq!(find("film/twice.mov", 0), None);
        assert_eq!(find("film/twice.mov", 1), Some("A/film/twice.mov".into()));
        let cafe = Some("C/bilder/caf\u{e9}.png".into());
        assert_eq!(find("Bilder/Cafe\u{301}.png", 1), cafe);
        assert_eq!(find("gone/x.mov", 0), None);
        assert_eq!(find("film", 0), None);
        // On both kinds of disks. Others of the project tell which it is, and the share is not
        // asked then, as it is not for what has its length on a disk.
        assert_eq!(find("film/copy.mov", 0), None);
        let from = format!("{}|/", dir.path().display());
        let seen = |disk: &str| [mapping(&from, &dir.path().join(disk))];
        let asked_before = FAR.load(SeqCst);
        let copy = |far| look("film/copy.mov", 0, &seen("A"), far);
        assert_eq!(copy(true), Some("A/film/copy.mov".into()));
        assert_eq!(copy(false), copy(true));
        assert_eq!(find("film/x.mov", 4), Some("B/film/x.mov".into()));
        assert_eq!(FAR.load(SeqCst), asked_before);
        let copy = look("film/copy.mov", 0, &seen("C"), true);
        assert_eq!(copy, Some("C/film/copy.mov".into()));
        // Without a share it is not sure that there is no other.
        assert_eq!(look("film/other.mov", 0, &[], false), None);
        assert_eq!(find("film/other.mov", 0), Some("A/film/other.mov".into()));
        // The disk on which the user found the folder is mounted somewhere else by now.
        let search = Search {
            found: vec![mapping("D:/", Path::new(&format!("{from}film")))],
            ..search
        };
        let find = |original: &str, size| Some(search.find(original, size, &[], true, &asked)?.0);
        assert_eq!(find(r"D:\x.mov", 4), Some(dir.path().join("B/film/x.mov")));
        assert_eq!(find(r"D:\twice.mov", 0), None);
    }

    /// A file that was rendered again since the project was saved is not as long as it says. Where
    /// others of the project from that disk have their length it is the one all the same.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_changed_file_is_known_by_others_from_its_disk() {
        static DISKS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        static OFF: AtomicBool = AtomicBool::new(false);
        let files = [
            ("A/film/same.mov", "1234"),
            ("A/film/changed.mov", "12345678"),
            ("A/film/late.mov", "12345678"),
            ("A/film/twice.mov", "1"),
            ("B/film/twice.mov", "12"),
            ("B/film/other.mov", "1"),
            ("A/DCIM/100CANON/MVI_0001.MP4", "1234"),
            ("A/DCIM/100CANON/MVI_0002.MP4", "1234"),
            ("C/film/moved.mov", "1234"),
            ("A/film/seq/a_0001.png", "1"),
            ("nas/film/far.mov", "1234"),
        ];
        let disks = disks(&files);
        let dir = disks.path();
        DISKS.set(dir.to_owned()).unwrap();
        let list = dir.join("found.json");
        look_also(|original, far| {
            // While one thread looks for these two, another finds the first of the project, and
            // the user a folder.
            if original == r"W:\film\late.mov" && !far {
                let project = Some(Path::new("/three.aep"));
                elsewhere(r"W:\film\same.mov", 4, project, Shares::No);
            }
            if let (r"W:\film\moved.mov", false, Some(dir)) = (original, far, DISKS.get()) {
                remember(&mapping("W:/film/", &dir.join("C/film")));
            }
            let rest = original
                .strip_prefix(r"W:\")
                .map(|rest| rest.replace('\\', "/"));
            let on = |disk| Some(DISKS.get()?.join(disk).join(rest.as_ref()?));
            let disks = match far {
                true if OFF.load(SeqCst) => &[][..],
                true => &["nas"],
                false => &["A", "B"],
            };
            disks.iter().filter_map(on).collect()
        });
        let find_in = |project: &str, name: &str, size| {
            let project = Some(Path::new(project));
            let found = elsewhere(&format!(r"W:\{name}"), size, project, Shares::InTime)?;
            Some(found.strip_prefix(dir).unwrap().to_owned())
        };
        let find = |name: &str, size| find_in("/one.aep", &format!(r"film\{name}"), size);
        // Any disk could have a file of that name.
        assert_eq!(find("changed.mov", 4), None);
        assert_eq!(find("same.mov", 4), Some("A/film/same.mov".into()));
        assert_eq!(find("changed.mov", 4), Some("A/film/changed.mov".into()));
        assert_eq!(find("twice.mov", 4), Some("A/film/twice.mov".into()));
        assert_eq!(find("other.mov", 4), None);
        assert_eq!(find("gone.mov", 4), None);
        // Another project can be from another computer.
        assert_eq!(find_in("/two.aep", r"film\changed.mov", 4), None);
        // The next card has a clip of that name.
        let card = |clip, size| find_in("/one.aep", &format!(r"DCIM\100CANON\{clip}"), size);
        assert!(card("MVI_0001.MP4", 4).is_some());
        assert_eq!(card("MVI_0002.MP4", 5), None);
        // Where they were is known without a look at the disks.
        let at = |name: &str, on: &str| {
            let place = dir.join(on).join("film").join(name);
            was_found_at(&format!(r"W:\film\{name}"), &place)
        };
        assert!(at("changed.mov", "A") && !at("changed.mov", "B"));
        assert!(!at("other.mov", "B"));
        // The length goes before that. From then on it can be either disk.
        assert_eq!(find("twice.mov", 2), Some("B/film/twice.mov".into()));
        assert_eq!(find("twice.mov", 5), None);
        // A sequence, of which no length is known, if there is one only. (Every card has these.)
        assert!(find_in("/four.aep", r"film\twice.mov", 0).is_none());
        assert!(find_in("/four.aep", r"DCIM\100CANON\MVI_0001.MP4", 0).is_some());
        assert_eq!(find_in("/four.aep", r"film\changed.mov", 4), None);
        assert!(find_in("/four.aep", r"film\seq\a_0001.png", 0).is_some());
        assert!(find_in("/four.aep", r"film\changed.mov", 4).is_some());
        // What was found while this one was looked for counts from the next question on.
        let late = || find_in("/three.aep", r"film\late.mov", 4);
        assert_eq!((late(), late()), (None, Some("A/film/late.mov".into())));
        remember_in(&list, |path, far| {
            match path.iter().any(|part| part == "nas") {
                true => far && !OFF.load(SeqCst),
                false => !far,
            }
        });
        assert_eq!(find("moved.mov", 4), None);
        assert_eq!(find("moved.mov", 4), Some("C/film/moved.mov".into()));
        // A share that is off holds up nobody who waits for the window. An export waits for what
        // was there.
        let on_share = |shares| {
            let project = Some(Path::new("/five.aep"));
            elsewhere(r"W:\film\far.mov", 4, project, shares).is_some()
        };
        let own = AssetFile {
            relative: None,
            original: to_slash(&dir.join("nas/film/far.mov")),
            size: 4,
            mtime_ms: None,
            hash: None,
            trim_start: None,
        };
        let is_there = |in_time| {
            let resolver = AssetResolver {
                in_time,
                ..AssetResolver::new(None, Vec::new())
            };
            !resolver.resolve_recorded(&own).is_missing()
        };
        assert!(!on_share(Shares::No));
        for off in [false, true, false] {
            OFF.store(off, SeqCst);
            assert_eq!((on_share(Shares::InTime), is_there(true)), (!off, !off));
            assert!(on_share(Shares::Patiently) && is_there(false));
        }
    }

    /// Kept for the next start, the last found first, and once for each folder.
    #[test]
    fn folders_are_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("state/found.json");
        let new = || Search {
            list: Some(list.clone()),
            ..search(read(&list))
        };
        let (one, two) = (dir.path().join("one"), dir.path().join("two"));
        assert!(new().found.is_empty());
        new().remember(&mapping("D:/film/", &one));
        new().remember(&mapping("/Volumes/Raid/", &two));
        assert_eq!(new().found[0].from, "/Volumes/Raid/");
        new().remember(&mapping("d:/Film/", &two));
        let found = [mapping("d:/Film/", &two), mapping("/Volumes/Raid/", &two)];
        assert_eq!(new().found, found);
        for n in 0..REMEMBERED + 5 {
            new().remember(&mapping(&format!("/{n}/"), &one));
        }
        assert_eq!(new().found.len(), REMEMBERED);
        // A list that does not read is as good as none.
        fs::write(&list, "{").unwrap();
        assert!(new().found.is_empty());
        // Nothing is kept without a list.
        let mut none = search(Vec::new());
        none.remember(&mapping("D:/", &one));
        assert!(none.found.is_empty());
    }
}
