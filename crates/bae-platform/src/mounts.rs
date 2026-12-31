//! The disks and shares of a Linux computer, and where a file that another computer wrote down
//! may be here.
//!
//! A project of a Windows or a Mac names its footage by that computer's drives (`D:\Footage`),
//! shares (`\\nas\film`, `/Volumes/film`) and home folders (`C:\Users\Joe\Videos`). The same
//! disk is mounted under its label here, a share wherever the user wanted it.
//! [`seen_from_here`] says where that is; whoever asks looks whether the file is there.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long the list of what is mounted is believed.
const LIST_FOR: Duration = Duration::from_secs(2);
/// How long a share has to answer before it counts as away, and how long that is believed. Disks
/// that sleep take ten seconds to start.
const WAKE_UP_IN: Duration = Duration::from_secs(20);
const AWAY_FOR: Duration = Duration::from_secs(30);
/// How long the server of one has, and the desktop for the list of its shares.
const ANSWER_IN: Duration = Duration::from_millis(1500);
/// More disks than this are not looked at.
const MOST: usize = 32;
/// Where a server of SMB shares listens.
const SMB: u16 = 445;

/// A disk or a share of the user's: not what the system itself is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    /// The folder it is mounted on.
    pub path: PathBuf,
    /// Of a share: the server and the way to the folder that is mounted, `film/2024`.
    share: Option<(String, String)>,
    /// Where that server listens, if it is one of the user's own network (SMB, NFS).
    port: Option<u16>,
    /// It is on another computer, which may be away.
    pub remote: bool,
    /// How long that has to answer.
    time: Duration,
}

impl Mount {
    /// What it is called: a disk by its label, where the desktop mounted it.
    pub fn name(&self) -> String {
        let name = self.path.file_name().unwrap_or(self.path.as_os_str());
        name.to_string_lossy().into_owned()
    }
}

/// What is mounted now, in the order of their names. May wait a moment for the desktop's shares:
/// not on the UI thread.
pub fn mounted() -> Arc<[Mount]> {
    static LIST: List = Mutex::new(None);
    for_a_while(&LIST, || {
        let mut all = of_the_system().to_vec();
        all.extend(desktops_shares());
        all.truncate(MOST);
        all
    })
}

/// What the system itself has mounted, without the desktop's shares: known at once.
fn of_the_system() -> Arc<[Mount]> {
    static LIST: List = Mutex::new(None);
    for_a_while(&LIST, || {
        let table = std::fs::read("/proc/self/mountinfo").unwrap_or_default();
        let home = crate::dirs::home_dir().unwrap_or_default();
        let fstab = std::fs::read("/etc/fstab").unwrap_or_default();
        let [table, fstab] = [&table, &fstab].map(|t| String::from_utf8_lossy(t));
        parse(&table, &fstab, &home)
    })
}

/// What was mounted, and when.
type List = Mutex<Option<(Instant, Arc<[Mount]>)>>;

/// What is mounted `now`, or was a moment ago.
fn for_a_while(list: &List, now: impl FnOnce() -> Vec<Mount>) -> Arc<[Mount]> {
    let known = lock(list).clone();
    if let Some((at, known)) = known
        && at.elapsed() < LIST_FOR
    {
        return known;
    }
    let now: Arc<[Mount]> = now().into();
    *lock(list) = Some((Instant::now(), now.clone()));
    now
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waits for the answer to a question until its time is over, which `until` says (`None`: it was
/// answered). Several threads look for files at once, and all want to know.
fn wait<'a, T>(
    told: &Condvar,
    mut known: MutexGuard<'a, T>,
    until: impl Fn(&T) -> Option<Instant>,
) -> MutexGuard<'a, T> {
    while let Some(until) = until(&known) {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let waited = told.wait_timeout(known, left);
        known = waited.unwrap_or_else(PoisonError::into_inner).0;
    }
    known
}

/// The user's disks and shares in a `/proc/self/mountinfo` (`man 5 proc_pid_mountinfo`), and what
/// `fstab` says of those that are only mounted at the first look at them.
fn parse(table: &str, fstab: &str, home: &Path) -> Vec<Mount> {
    struct Line {
        at: String,
        kind: String,
        source: String,
    }
    let lines: Vec<Line> = (table.lines())
        .filter_map(|line| {
            // (Any number of fields stand before the dash.)
            let (first, last) = line.split_once(" - ")?;
            let mut last = last.split(' ');
            Some(Line {
                at: unescaped(first.split(' ').nth(4)?),
                kind: last.next()?.to_owned(),
                source: unescaped(last.next()?),
            })
        })
        .collect();
    // What the system is on: with Btrfs it is mounted in several places, a part in each.
    let of_system = |source: &str| {
        let system = |line: &Line| matches!(&*line.at, "/" | "/home" | "/boot" | "/efi");
        lines.iter().any(|l| system(l) && l.source == source)
    };
    let later: Vec<Line> = (fstab.lines().map(str::trim_start))
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut words = line.split_whitespace().map(unescaped);
            Some(Line {
                source: words.next()?,
                at: words.next()?,
                kind: words.next()?,
            })
        })
        .collect();
    let mut found: Vec<Mount> = Vec::new();
    for line in &lines {
        let at = Path::new(&line.at);
        // (Mounted at the first look.)
        let waits = line.kind == "autofs";
        let planned = later.iter().find(|l| waits && Path::new(&l.at) == at);
        let what = planned.unwrap_or(line);
        let port = match &*what.kind {
            "cifs" | "smb3" => Some(SMB),
            "nfs" | "nfs4" => Some(2049),
            _ => None,
        };
        let others = ["fuse.sshfs", "fuse.rclone", "autofs", "ceph"];
        let remote = port.is_some() || others.contains(&&*line.kind);
        let disk = line.source.starts_with("/dev/") && !line.source.starts_with("/dev/loop")
            || matches!(&*line.kind, "zfs" | "9p" | "virtiofs" | "vboxsf")
            || line.kind.starts_with("fuse.");
        let users = match for_the_user(at) {
            Some(true) => true,
            Some(false) => false,
            None => (disk || remote) && !home.starts_with(at) && !of_system(&line.source),
        };
        if users && !line.at.contains("/.") {
            // (Mounted over another: the last one is seen.)
            found.retain(|m| m.path != at);
            found.push(Mount {
                path: at.to_owned(),
                share: remote.then(|| server_and_way(&what.source)).flatten(),
                port,
                remote,
                // (It can be a disk that is not plugged in: systemd waits 90 seconds for one.)
                time: match waits && port.is_none() {
                    true => ANSWER_IN,
                    false => WAKE_UP_IN,
                },
            });
        }
    }
    found.sort_by_cached_key(|m| (m.name().to_lowercase(), m.path.clone()));
    found
}

/// Whether what is mounted at `at` is the user's, as far as the place says.
fn for_the_user(at: &Path) -> Option<bool> {
    let mut parts = at.iter().skip(1).filter_map(|p| p.to_str());
    match (parts.next()?, parts.next()) {
        // Where desktops mount disks, and where people do by hand.
        ("run", Some("media")) => Some(parts.next().is_some()),
        ("media" | "mnt", _) => Some(true),
        // (Btrfs has parts of the system's disk there, and programs mount themselves.)
        (
            "proc" | "sys" | "dev" | "run" | "boot" | "efi" | "usr" | "var" | "opt" | "etc"
            | "root" | "tmp" | "snap" | "nix" | "srv",
            _,
        ) => Some(false),
        _ => None,
    }
}

/// `\040` and the like in the table are characters.
fn unescaped(text: &str) -> String {
    let mut out = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let code = after.get(..3).filter(|_| first == b'\\');
        let code = code.and_then(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 8).ok());
        out.push(code.unwrap_or(first));
        rest = if code.is_some() { &after[3..] } else { after };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `//nas/film/2024`, `nas:/volume1/film` or `me@nas:/film`: the server and the rest.
fn server_and_way(source: &str) -> Option<(String, String)> {
    let source = source.replace('\\', "/");
    let (server, way) = match source.strip_prefix("//") {
        Some(share) => share.split_once('/')?,
        None => source.split_once(':')?,
    };
    let way = way.trim_matches('/');
    (!way.is_empty()).then(|| (without_user(server).to_owned(), way.to_owned()))
}

/// `nas` of `me@nas`.
fn without_user(server: &str) -> &str {
    server.rsplit('@').next().unwrap_or(server)
}

/// The shares that file managers have open without mounting them for everybody: GNOME's under
/// `gvfs`, KDE's under `kio-fuse`.
fn desktops_shares() -> Vec<Mount> {
    static SHARES: Shares = (Mutex::new((Vec::new(), None)), Condvar::new());
    desktops_folder().map_or_else(Vec::new, |run| {
        shares_now(&SHARES, move || shares_under(&run))
    })
}

fn desktops_folder() -> Option<PathBuf> {
    let run = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty());
    run.map(PathBuf::from)
}

/// What they were when the desktop last said so, and until when it has time to say it again.
type Shares = (Mutex<(Vec<Mount>, Option<Instant>)>, Condvar);

/// What `ask` says on a thread, or said the last time: the programs of the desktop can hang. It
/// is not asked again before it answered.
fn shares_now(
    (known, told): &'static Shares,
    ask: impl FnOnce() -> Vec<Mount> + Send + 'static,
) -> Vec<Mount> {
    let mut now = lock(known);
    if now.1.is_none() {
        let thread = std::thread::Builder::new().name("bae-shares".into());
        let asked = thread.spawn(move || {
            let found = ask();
            *lock(known) = (found, None);
            told.notify_all();
        });
        now.1 = asked.is_ok().then(|| Instant::now() + ANSWER_IN);
    }
    let own = now.1;
    now = wait(told, now, |now| now.1.filter(|_| now.1 == own));
    now.0.clone()
}

/// A program that looks into shares. BAE could not end while a thread of its own waits there: where
/// another program makes the share (Dolphin's, sshfs) nothing stops one before that answers.
fn looks(program: &str) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stderr(Stdio::null());
    command
}

fn shares_under(run: &Path) -> Vec<Mount> {
    const LIST: &str = r"printf '%s\0' gvfs/smb-share:* kio-fuse-*/smb/*/*";
    let list = looks("sh").args(["-c", LIST]).current_dir(run).output();
    let list = list.map(|out| out.stdout).unwrap_or_default();
    let paths = list.split(|byte| *byte == 0);
    let paths = paths.filter_map(|path| std::str::from_utf8(path).ok());
    // (Where there is none the shell gives back what it was to look for.)
    let paths = paths.filter(|path| !path.contains('*'));
    let shares = paths.filter_map(|path| share_at(run, &run.join(path)));
    shares.take(MOST).collect()
}

/// How the folders are called in which KDE has the shares that its programs have open: another one
/// after every login.
const KDE: &str = "kio-fuse-";

/// The share of a file manager's that `path` is on, as the folders are called that those have in
/// `run`: `gvfs/smb-share:server=nas,share=film`, `kio-fuse-abcdef/smb/me@nas/film`. Whether there
/// is one does not matter.
fn share_at(run: &Path, path: &Path) -> Option<Mount> {
    let inside = path.strip_prefix(run).ok()?.iter();
    let inside: Vec<&str> = inside.map_while(|part| part.to_str()).collect();
    let (server, way, depth) = match inside[..] {
        [kde, "smb", server, way, ..] if kde.starts_with(KDE) => {
            (server.to_owned(), way.to_owned(), 4)
        }
        ["gvfs", facts, ..] => {
            let facts = facts.strip_prefix("smb-share:")?.split(',');
            let facts = facts.filter_map(|fact| fact.split_once('='));
            let mut facts: BTreeMap<_, _> = facts.map(|(k, v)| (k, percent(v))).collect();
            (facts.remove("server")?, facts.remove("share")?, 2)
        }
        _ => return None,
    };
    Some(Mount {
        path: run.join(inside[..depth].join("/")),
        share: Some((without_user(&server).to_owned(), way)),
        port: Some(SMB),
        remote: true,
        time: WAKE_UP_IN,
    })
}

/// The shares that KDE had open with footage on them, as it calls their folders
/// (`smb/me@nas/film`), and the file they are kept in.
static USED: Mutex<(Option<PathBuf>, Vec<String>)> = Mutex::new((None, Vec::new()));

/// From now on the shares of KDE's file windows that had footage are kept in the file `list`.
/// After the next login none of them is there until a program asks for it, which BAE does when a
/// project has footage on one. It never asks for others: a project can be anybody's and name any
/// server. For the whole process.
pub fn remember_in(list: &Path) {
    let used = std::fs::read(list).ok();
    let used = used.and_then(|text| serde_json::from_slice(&text).ok());
    *lock(&USED) = (Some(list.to_owned()), used.unwrap_or_default());
}

/// The share at `path` is open.
fn remember(path: &Path) {
    let mut used = lock(&USED);
    let (Some(list), shares) = &mut *used else {
        return;
    };
    let Some(share) = as_kde_calls(path).filter(|s| shares.iter().all(|share| !same(share, s)))
    else {
        return;
    };
    shares.insert(0, share.to_owned());
    shares.truncate(MOST);
    let written = serde_json::to_vec_pretty(&shares)
        .map_err(std::io::Error::from)
        .and_then(|text| {
            let new = list.with_extension("new");
            std::fs::create_dir_all(list.parent().unwrap_or(Path::new("/")))?;
            std::fs::write(&new, text)?;
            std::fs::rename(new, &*list)
        });
    if let Err(error) = written {
        tracing::warn!("{}: {error}", list.display());
    }
}

/// `smb/me@nas/film`, if `path` is that of a share in KDE's folder.
fn as_kde_calls(path: &Path) -> Option<&str> {
    let mut parts = path.iter();
    parts.find(|part| part.to_str().is_some_and(|part| part.starts_with(KDE)))?;
    parts.as_path().to_str()
}

/// The address of the share that KDE calls `smb/me@nas/My Films`.
fn address(share: &str) -> Option<String> {
    let (kind, rest) = share.split_once('/')?;
    // (That is written as in an address already.)
    let (server, way) = rest.split_once('/')?;
    let way = way.bytes().map(|byte| match byte {
        _ if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) => char::from(byte).into(),
        _ => format!("%{byte:02X}"),
    });
    Some(format!("{kind}://{server}/{}", way.collect::<String>()))
}

/// Those of the shares that were `used` which the path `recorded` can mean by their names, without
/// those in `mounts`. There is nothing in their folders.
fn meant(recorded: &str, used: &[String], mounts: &[Mount]) -> Vec<Mount> {
    // (The letter of a drive says nothing about a share.)
    let named = !matches!(Origin::of(recorded), Some((Origin::Drive(_), _)));
    let run = Path::new("/run/user/0");
    let used = used.iter().filter(|_| named);
    let used = used.filter_map(|share| share_at(run, &run.join(KDE).join(share)));
    let name = |m: &Mount| {
        let share = m.share.as_ref();
        share.map(|(server, way)| (short(server), way.to_lowercase()))
    };
    let mounted: Vec<_> = mounts.iter().filter_map(name).collect();
    let used = used.filter(|share| name(share).is_some_and(|name| !mounted.contains(&name)));
    let used: Vec<Mount> = used.collect();
    let here = Here {
        home: PathBuf::new(),
        folders: &|_| None,
        mounts: &used,
        drive: &|_| None,
    };
    let places = here.places(recorded).into_iter();
    places.filter_map(|(_, on)| on.cloned()).collect()
}

/// The shares that [`meant`] says, if KDE has them again.
fn mounted_again(recorded: &str, mounts: &[Mount]) -> Vec<Mount> {
    static ASKED: (Mutex<Asked>, Condvar) = (Mutex::new(BTreeMap::new()), Condvar::new());
    let Some(run) = desktops_folder() else {
        return Vec::new();
    };
    let used = lock(&USED).1.clone();
    let meant = meant(recorded, &used, mounts);
    let away = away(&ASKED, meant.iter(), mount, is_off);
    let there = meant.iter().filter(|share| !away.contains(&&*share.path));
    let there = there.filter_map(|share| match lock(&KDES).get(&share.path)? {
        Ok(path) => share_at(&run, path),
        Err(_) => None,
    });
    there.collect()
}

/// Where KDE mounted a share that it was asked for, or when it last did not, and how long it is not
/// asked again.
type Place = Result<PathBuf, (Instant, Duration)>;
static KDES: Mutex<BTreeMap<PathBuf, Place>> = Mutex::new(BTreeMap::new());

/// Has KDE mount the share that it had at `path` in an earlier login. It asks nobody for a
/// password: it has one if the user opened the share in the file manager since, or had it
/// remembered.
fn mount(path: &Path) -> bool {
    const ASK: [&str; 6] = [
        "--session",
        "--print-reply=literal",
        "--reply-timeout=60000",
        "--dest=org.kde.KIOFuse",
        "/org/kde/KIOFuse",
        "org.kde.KIOFuse.VFS.mountUrl",
    ];
    let refused = match lock(&KDES).get(path) {
        Some(Err(refused)) => Some(*refused),
        _ => None,
    };
    if refused.is_some_and(|(at, pause)| at.elapsed() < pause) {
        return false;
    }
    let Some(address) = as_kde_calls(path).and_then(address) else {
        return false;
    };
    let mut kde = looks("dbus-send");
    let said = kde.args(ASK).arg(format!("string:{address}")).output();
    let said = said.ok().filter(|said| said.status.success());
    let place = said.and_then(|said| String::from_utf8(said.stdout).ok());
    let place = place.map(|place| PathBuf::from(place.trim_start().trim_end_matches('\n')));
    let place = place.filter(|place| place.is_absolute());
    match &place {
        Some(place) => tracing::info!("{address} is at {} again", place.display()),
        None => tracing::info!("KDE does not mount {address}"),
    }
    // (A server can lock out who comes too often without the password.)
    let pause = refused.map_or(AWAY_FOR, |(_, pause)| (2 * pause).min(10 * AWAY_FOR));
    let mounted = place.is_some();
    let place = place.ok_or_else(|| (Instant::now(), pause));
    lock(&KDES).insert(path.to_owned(), place);
    mounted
}

/// `nas` of `NAS.local`.
fn short(server: &str) -> String {
    let address = server.parse::<std::net::IpAddr>().is_ok();
    let name = server.split('.').next().filter(|_| !address);
    name.unwrap_or(server).to_lowercase()
}

/// Whether two names are one to Windows and macOS.
fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// `%20` and the like are characters.
fn percent(text: &str) -> String {
    let mut out = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let code = after.get(..2).filter(|_| first == b'%');
        let code = code.and_then(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok());
        out.push(code.unwrap_or(first));
        rest = if code.is_some() { &after[2..] } else { after };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Until when each share has time to answer, or when it did, and what (`None`: nothing yet).
type Asked = BTreeMap<PathBuf, (Instant, Option<bool>)>;
static ASKED: (Mutex<Asked>, Condvar) = (Mutex::new(BTreeMap::new()), Condvar::new());

/// Those of `shares` that are not `there`. Each is asked on a thread of its own, all at once: one
/// whose server is gone lets everybody wait who asks, some for good. `is_off` says of a server and
/// where it listens whether that is so.
fn away<'a>(
    (state, told): &'static (Mutex<Asked>, Condvar),
    shares: impl Iterator<Item = &'a Mount>,
    there: fn(&Path) -> bool,
    is_off: fn(&str, u16) -> bool,
) -> Vec<&'a Path> {
    let thread = || std::thread::Builder::new().name("bae-share".into());
    let (shares, mut own) = (shares.collect::<Vec<_>>(), Vec::new());
    let mut asked = lock(state);
    for share in &shares {
        let known = asked.get(&share.path);
        // (Still being asked: no second one.)
        if known.is_some_and(|(at, said)| said.is_none() || at.elapsed() < AWAY_FOR) {
            continue;
        }
        let was_there = known.is_some_and(|(_, said)| *said == Some(true));
        let path = share.path.clone();
        let spawned = thread().spawn(move || {
            let there = there(&path);
            lock(state).insert(path, (Instant::now(), Some(there)));
            told.notify_all();
        });
        let now = Instant::now();
        let answer = spawned.map_or((now, Some(false)), |_| (now + share.time, None));
        asked.insert(share.path.clone(), answer);
        own.push(&share.path);
        // One that was there has its time whatever the server does: a network can stumble.
        if let (false, Some((server, _)), Some(port)) = (was_there, share.share.clone(), share.port)
        {
            let path = share.path.clone();
            // (Without this thread it has all its time.)
            _ = thread().spawn(move || {
                // Most have answered by then, and nobody has to knock.
                std::thread::sleep(ANSWER_IN / 5);
                let open = || matches!(lock(state).get(&path), Some((_, None)));
                if open()
                    && is_off(&server, port)
                    && let Some((until, None)) = lock(state).get_mut(&path)
                {
                    *until = Instant::now();
                    told.notify_all();
                }
            });
        }
    }
    let mut away = Vec::new();
    for Mount { path, .. } in shares {
        asked = wait(told, asked, |asked| match asked.get(path)? {
            (until, None) => Some(*until),
            _ => None,
        });
        let said = asked.get(path).and_then(|(_, said)| *said);
        if said.is_none() && own.contains(&path) {
            tracing::warn!("{} does not answer: not looked at", path.display());
        }
        away.extend((said != Some(true)).then_some(&**path));
    }
    away
}

/// Whether a share answers. It may never return.
fn answers(share: &Path) -> bool {
    // (That reads no more of a long list than its beginning.)
    let mut look = looks("find");
    let look = look.arg(share).args(["-maxdepth", "0", "-empty"]);
    let look = look.stdout(Stdio::null()).stderr(Stdio::piped());
    let said = look.env("LC_ALL", "C").output();
    said.is_ok_and(|said| {
        // (Some show nobody what else they have.)
        let refused = || String::from_utf8_lossy(&said.stderr).contains("Permission denied");
        said.status.success() || refused()
    })
}

/// Whether the computer `server` is off or out of reach: it does not even refuse to talk at `port`.
/// Of one whose name means nothing here nobody knows.
fn is_off(server: &str, port: u16) -> bool {
    use std::io::ErrorKind::{HostUnreachable, NetworkUnreachable, TimedOut};
    use std::net::{SocketAddr, TcpStream, ToSocketAddrs as _};
    let places = (server, port).to_socket_addrs().into_iter().flatten();
    let places: Vec<SocketAddr> = places.collect();
    let silent = |at: &SocketAddr| {
        let tried = TcpStream::connect_timeout(at, ANSWER_IN);
        tried.is_err_and(|e| matches!(e.kind(), HostUnreachable | NetworkUnreachable | TimedOut))
    };
    !places.is_empty() && places.iter().all(silent)
}

/// What a path of another computer is compared with.
struct Here<'a> {
    home: PathBuf,
    /// `Videos` and the others by the names Windows and macOS have for them, and where they are.
    folders: &'a dyn Fn(&str) -> Option<PathBuf>,
    mounts: &'a [Mount],
    /// The folder that stands for a drive in the user's Wine.
    drive: &'a dyn Fn(char) -> Option<PathBuf>,
}

/// Where the file at `recorded`, a path of another computer, may be on this one, the likeliest
/// first: on the disks of this computer, or `far` away on the shares that answer. Nothing for a
/// path that can be one of this computer only. Not on the UI thread.
pub fn seen_from_here(recorded: &str, far: bool) -> Vec<PathBuf> {
    let Some(home) = crate::dirs::home_dir() else {
        return Vec::new();
    };
    // (Most are paths of this computer.)
    if Origin::of(recorded).is_none() {
        return Vec::new();
    }
    let mut mounts = match far {
        true => mounted().to_vec(),
        false => of_the_system().to_vec(),
    };
    if far {
        mounts.extend(mounted_again(recorded, &mounts));
    }
    let drive = |letter: char| {
        let prefix = std::env::var_os("WINEPREFIX").filter(|v| !v.is_empty());
        let prefix = prefix.map_or_else(|| home.join(".wine"), PathBuf::from);
        let link = prefix.join(format!("dosdevices/{letter}:"));
        // (`c:` leads to `../drive_c`. What another one leads to is not touched: a share may be
        // away.)
        match std::fs::read_link(&link).ok()? {
            to if to.is_absolute() => Some(to),
            _ => std::fs::canonicalize(link).ok(),
        }
    };
    let here = Here {
        home: home.clone(),
        folders: &crate::dirs::user_folder,
        mounts: &mounts,
        drive: &drive,
    };
    let places = here.places(recorded).into_iter();
    if !far {
        let places = places.map(|(path, _)| path);
        return places.filter(|path| is_in_reach(path, false)).collect();
    }
    let places = places.filter_map(|(path, on)| Some((path, on.filter(|m| m.remote)?)));
    let places: Vec<(PathBuf, &Mount)> = places.collect();
    let away = away(&ASKED, places.iter().map(|(_, on)| *on), answers, is_off);
    let there = places.into_iter();
    let there = there.filter(|(_, on)| !away.contains(&&*on.path));
    there.map(|(path, _)| path).collect()
}

/// Whether `path` is on a disk of this computer, or `far` away on a share that answers. Not on the
/// UI thread.
pub fn is_in_reach(path: &Path, far: bool) -> bool {
    let mounts = of_the_system();
    let desktops = desktops_folder().and_then(|run| share_at(&run, path));
    let others = || mount_of(&mounts, path).filter(|m| m.remote);
    let Some(share) = desktops.as_ref().or_else(others) else {
        return !far;
    };
    // (Also for a disk that is mounted at the first look: the file is said to be on this one.)
    let share = Mount {
        time: WAKE_UP_IN,
        ..share.clone()
    };
    let there = far && away(&ASKED, [&share].into_iter(), answers, is_off).is_empty();
    if there {
        remember(&share.path);
    }
    there
}

/// The disk or share `folder` is on: a drive in Wine and the user's Videos can be, too.
fn mount_of<'a>(mounts: &'a [Mount], folder: &Path) -> Option<&'a Mount> {
    let around = mounts.iter().filter(|m| folder.starts_with(&m.path));
    around.max_by_key(|m| m.path.as_os_str().len())
}

/// What a path of another computer begins with.
#[derive(Debug, PartialEq, Eq)]
enum Origin<'a> {
    /// `\\server\share`
    Share(&'a str),
    /// `D:`
    Drive(char),
    /// `/Volumes/Raid`, or where Linux mounts: the disk's or the share's name.
    Disk(&'a str),
    /// `/Users/joe`, `/home/joe`
    Home,
}

impl<'a> Origin<'a> {
    /// `None`: nothing that is elsewhere on another computer. The parts after it, too.
    fn of(recorded: &'a str) -> Option<(Self, Vec<&'a str>)> {
        let unc = [r"\\?\UNC\", "//?/UNC/", r"\\", "//"];
        if let Some(share) = unc.iter().find_map(|p| recorded.strip_prefix(p)) {
            let (server, rest) = share.split_once(['/', '\\'])?;
            return Some((Origin::Share(server), parts(rest)));
        }
        let bytes = recorded.as_bytes();
        if let [letter, b':', b'/' | b'\\', ..] = bytes
            && letter.is_ascii_alphabetic()
        {
            let letter = char::from(letter.to_ascii_lowercase());
            return Some((Origin::Drive(letter), parts(&recorded[3..])));
        }
        let all = parts(recorded.strip_prefix('/')?);
        let (from, skip) = match all[..] {
            ["Volumes" | "mnt", name, _, ..] => (Origin::Disk(name), 2),
            ["media", _, name, _, ..] => (Origin::Disk(name), 3),
            ["run", "media", _, name, _, ..] => (Origin::Disk(name), 4),
            ["run", "user", _, kde, "smb", server, _, _, ..] if kde.starts_with(KDE) => {
                (Origin::Share(without_user(server)), 6)
            }
            ["Users" | "home", _, _, ..] => (Origin::Home, 2),
            _ => return None,
        };
        Some((from, all[skip..].to_vec()))
    }
}

fn parts(path: &str) -> Vec<&str> {
    let parts = path.split(['/', '\\']).filter(|p| !p.is_empty());
    // (No way out of the folder.)
    let parts: Vec<&str> = parts.collect();
    match parts.iter().any(|p| matches!(*p, "." | "..")) {
        true => Vec::new(),
        false => parts,
    }
}

impl Here<'_> {
    /// [`seen_from_here`], and which disk or share each is on.
    fn places(&self, recorded: &str) -> Vec<(PathBuf, Option<&Mount>)> {
        let Some((from, rest)) = Origin::of(recorded).filter(|(_, rest)| !rest.is_empty()) else {
            return Vec::new();
        };
        let mut found: Vec<(PathBuf, Option<&Mount>)> = Vec::new();
        let mut add = |folder: &Path, rest: &[&str], on| {
            let path = rest.iter().fold(folder.to_owned(), |p, part| p.join(part));
            if path.as_os_str() != recorded && found.iter().all(|(p, _)| *p != path) {
                let on: Option<&Mount> = on;
                found.push((path, on.or_else(|| mount_of(self.mounts, folder))));
            }
        };
        // `users/joe`, on a drive and on a Mac's own disk.
        let home = match rest[..] {
            [users, _, _, ..] if same(users, "users") => Some(&rest[2..]),
            _ => None,
        };
        match from {
            Origin::Share(server) => {
                // The same share of the same server, then any with its name: servers have
                // several names, and an address.
                let mut fits: Vec<(bool, &Mount, usize)> = (self.mounts.iter())
                    .filter_map(|m| {
                        let (its, way) = m.share.as_ref()?;
                        Some((short(its) != short(server), m, skipped(way, &rest)?))
                    })
                    .collect();
                fits.sort_by_key(|(other, ..)| *other);
                for (_, m, skip) in fits {
                    add(&m.path, &rest[skip..], Some(m));
                }
                // One mounted by a name of its own.
                for m in self.mounts.iter().filter(|m| same(&m.name(), rest[0])) {
                    add(&m.path, &rest[1..], Some(m));
                }
            }
            Origin::Drive(letter) => {
                if let Some(folder) = (self.drive)(letter) {
                    add(&folder, &rest, None);
                }
                // `/mnt/d` first, then every other: a letter says nothing about the disk.
                let named = |m: &&Mount| {
                    let name = m.name().to_lowercase();
                    name.trim_end_matches(':') != letter.to_string()
                };
                let mut disks: Vec<&Mount> = self.mounts.iter().collect();
                disks.sort_by_key(|m| (named(m), m.remote));
                for m in disks {
                    add(&m.path, &rest, Some(m));
                }
            }
            Origin::Disk(name) => {
                // (The second of a name is `film-1` on a Mac, `film1` on Linux.)
                let first = name.trim_end_matches(|c: char| c.is_ascii_digit());
                let first = first.trim_end_matches(['-', ' ']);
                let called = |m: &Mount, name: &str| {
                    let share = m.share.as_ref().and_then(|(_, way)| way.rsplit('/').next());
                    same(&m.name(), name) || share.is_some_and(|share| same(share, name))
                };
                let order = |m: &Mount| match () {
                    () if called(m, name) => 0,
                    () if !first.is_empty() && called(m, first) => 1,
                    // The footage copied to another disk.
                    () if !m.remote => 2,
                    () => 3,
                };
                let mut disks: Vec<&Mount> = self.mounts.iter().collect();
                disks.sort_by_key(|m| order(m));
                for m in disks.into_iter().filter(|m| order(m) < 3) {
                    add(&m.path, &rest, Some(m));
                }
            }
            Origin::Home => {}
        }
        // Somebody's home folder: the user's own.
        if let Some(rest) = home.or((from == Origin::Home).then_some(&rest[..])) {
            let cloud = rest[0].to_lowercase().starts_with("onedrive");
            // (Windows moves Desktop and Documents into OneDrive.)
            for rest in [rest, &rest[usize::from(cloud)..]] {
                if let [folder, inside @ ..] = rest
                    && !inside.is_empty()
                    && let Some(folder) = (self.folders)(folder)
                {
                    add(&folder, inside, None);
                }
                if !rest.is_empty() {
                    add(&self.home, rest, None);
                }
            }
        }
        found
    }
}

/// How many parts of `rest`, a path on a server, lead to its folder `way`.
fn skipped(way: &str, rest: &[&str]) -> Option<usize> {
    let way: Vec<&str> = way.split('/').collect();
    let same =
        |a: &[&str], b: &[&str]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b));
    // NFS says where the share's folder is on the server: `/volume1/film`.
    let from = (0..way.len()).find(|&from| {
        let way = &way[from..];
        rest.len() > way.len() && same(way, &rest[..way.len()])
    })?;
    Some(way.len() - from)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A computer with Btrfs, a Windows disk, a USB disk with a space in its name, a share by
    /// SMB and one by NFS; the rest is the system's.
    const TABLE: &str = r"
22 28 0:21 / /proc rw,relatime shared:5 - proc proc rw
28 1 0:26 /@ / rw,noatime shared:1 - btrfs /dev/nvme0n1p2 rw,compress=zstd:1
40 28 0:26 /@home /home rw,noatime shared:2 - btrfs /dev/nvme0n1p2 rw,compress=zstd:1
41 28 0:26 /@srv /srv rw,noatime shared:3 - btrfs /dev/nvme0n1p2 rw
42 28 0:26 /@log /var/log rw,noatime shared:4 - btrfs /dev/nvme0n1p2 rw
43 28 0:26 /@games /games rw,noatime shared:4 - btrfs /dev/nvme0n1p2 rw
44 28 259:1 / /boot rw,relatime shared:6 - vfat /dev/nvme0n1p1 rw
45 28 7:1 / /snap/core/1 ro - squashfs /dev/loop1 ro
46 28 0:50 / /run/user/1000/doc rw - fuse.portal portal rw,user_id=1000
47 28 0:51 / /run/user/1000/gvfs rw - fuse.gvfsd-fuse gvfsd-fuse rw,user_id=1000
50 28 259:5 / /data rw,relatime - ext4 /dev/nvme1n1p1 rw
51 28 8:17 / /run/media/me/My\040Disk\0401 rw,nosuid shared:9 - exfat /dev/sdb1 rw
52 28 8:33 / /run/media/me/DATA rw master:3 shared:10 - ntfs3 /dev/sdc1 rw
53 28 0:60 / /mnt/nas rw,relatime - cifs //NAS.local/film rw,vers=3.1.1
54 28 0:61 / /mnt/cuts rw,relatime - nfs4 192.168.1.5:/volume1/cuts/2024 rw
55 28 0:62 / /tmp/.mount_App ro - fuse.App.AppImage App.AppImage ro
56 28 0:26 /@snap /home/me/.snap rw - btrfs /dev/nvme2n1p2 rw
57 28 0:63 / /home/me/remote rw - fuse.sshfs me@host:/films rw
broken line
";

    fn mounts() -> Vec<Mount> {
        parse(TABLE, "", Path::new("/home/me"))
    }

    #[test]
    fn the_users_disks_are_told_from_the_systems() {
        let mounts = mounts();
        let paths: Vec<_> = mounts.iter().map(|m| m.path.to_str().unwrap()).collect();
        assert_eq!(
            paths,
            [
                "/mnt/cuts",
                "/data",
                "/run/media/me/DATA",
                "/run/media/me/My Disk 1",
                "/mnt/nas",
                "/home/me/remote",
            ]
        );
        assert_eq!(mounts[3].name(), "My Disk 1");
        let remote: Vec<_> = mounts
            .iter()
            .filter(|m| m.remote)
            .map(Mount::name)
            .collect();
        assert_eq!(remote, ["cuts", "nas", "remote"]);
        // (A server on the internet could take it for an attack if somebody knocks.)
        let ports: Vec<_> = mounts.iter().map(|m| m.port).collect();
        assert_eq!(ports, [Some(2049), None, None, None, Some(445), None]);
        assert_eq!(unescaped(r"a\040b\011c\134d\\e\9"), "a b\tc\\d\\\\e\\9");
        assert!(parse("", "", Path::new("/")).is_empty());
    }

    /// Of one that is mounted at the first look only `/etc/fstab` says what it is until then.
    #[test]
    fn a_share_is_known_before_it_is_mounted() {
        let table = "58 28 0:64 / /mnt/nas rw - autofs systemd-1 rw,fd=57\n\
                     59 28 0:65 / /mnt/usb rw - autofs systemd-1 rw,fd=58\n";
        let fstab = "# //old/film /mnt/nas cifs\n #//old/film /mnt/nas cifs\n\n\
                     //nas/Our\\040Film\t/mnt/nas/  cifs  noauto,x-systemd.automount 0 0\n\
                     UUID=12 /mnt/usb exfat noauto,x-systemd.automount 0 0\n\
                     //nas/data /data cifs defaults";
        let known = |table: &str| -> Vec<_> {
            let mounts = parse(table, fstab, Path::new("/home/me")).into_iter();
            let known = mounts.map(|m| (m.name(), m.share, m.port, m.remote, m.time));
            known.collect()
        };
        let film = |way: &str| {
            let share = Some(("nas".to_owned(), way.to_owned()));
            ("nas".to_owned(), share, Some(SMB), true, WAKE_UP_IN)
        };
        let usb = ("usb".to_owned(), None, None, true, ANSWER_IN);
        assert_eq!(known(table), [film("Our Film"), usb.clone()]);
        // From then on it is there twice.
        let table = format!("{table}60 58 0:66 / /mnt/nas rw - cifs //nas/film/2024 rw\n");
        assert_eq!(known(&table), [film("film/2024"), usb]);
    }

    #[test]
    fn a_file_managers_shares_are_known() {
        let run = tempfile::tempdir().unwrap();
        let there = |path: &str| {
            let path = run.path().join(path);
            std::fs::create_dir_all(&path).unwrap();
            path
        };
        there("systemd/units");
        assert!(shares_under(run.path()).is_empty());
        assert!(shares_under(&run.path().join("gone")).is_empty());
        let gnome = there("gvfs/smb-share:server=nas.local,share=our%20film,user=me");
        there("gvfs/sftp:host=nas");
        let kde = there("kio-fuse-abcdef/smb/me@nas/film");
        let shares = shares_under(run.path());
        let of = |server: &str, way: &str| Some((server.to_owned(), way.to_owned()));
        assert_eq!(shares.len(), 2);
        assert_eq!(
            (&shares[0].path, &shares[0].share),
            (&gnome, &of("nas.local", "our film"))
        );
        assert_eq!(
            (&shares[1].path, &shares[1].share),
            (&kde, &of("nas", "film"))
        );
        // A file tells which it is on without a look at them, also when it is gone.
        let on = |path: &str| share_at(run.path(), &run.path().join(path));
        for share in &shares {
            assert_eq!(
                share_at(run.path(), &share.path.join("x/a.mov")).as_ref(),
                Some(share)
            );
        }
        assert!(on("kio-fuse-abcdef/smb/nas/other/a.mov").is_some());
        for other in [
            "kio-fuse-abcdef/smb/nas",
            "kio-fuse-abcdef/sftp/me@nas/film/a.mov",
            "doc/1/a.mov",
            "gvfs",
        ] {
            assert_eq!(on(other), None, "{other}");
        }
        assert_eq!(share_at(run.path(), Path::new("/mnt/nas/a.mov")), None);
        // KDE's are in another folder after every login.
        let here = Here {
            home: "/home/me".into(),
            folders: &|_| None,
            mounts: &shares,
            drive: &|_| None,
        };
        let places = here.places("/run/user/1000/kio-fuse-ghijkl/smb/you@NAS/film/x/a.mov");
        assert_eq!(places, [(kde.join("x/a.mov"), Some(&shares[1]))]);
    }

    /// Nothing is there after the next login: KDE is asked for those that the user had open, and
    /// for no others.
    #[test]
    fn shares_of_an_earlier_login_are_known() {
        let used = ["smb/me@nas/film", "smb/me@nas/My Films", "smb/nas2/Raw"].map(str::to_owned);
        let mut mounts = mounts();
        let names = |recorded: &str, mounts: &[Mount]| -> Vec<String> {
            let meant = meant(recorded, &used, mounts).into_iter();
            let names = meant.filter_map(|m| as_kde_calls(&m.path).map(str::to_owned));
            names.collect()
        };
        for recorded in [
            "/run/user/1000/kio-fuse-ghijkl/smb/me@nas/my films/x/a.mov",
            r"\\NAS\My Films\a.mov",
            "/Volumes/My Films/a.mov",
        ] {
            assert_eq!(
                names(recorded, &mounts),
                ["smb/me@nas/My Films"],
                "{recorded}"
            );
        }
        for other in [
            // One that nobody opened here.
            "/run/user/1000/kio-fuse-ghijkl/smb/me@far.example/share/a.mov",
            // Mounted already, by a fstab.
            r"\\nas.local\film\a.mov",
            r"D:\My Films\a.mov",
            "/home/joe/My Films/a.mov",
            "/run/user/1000/kio-fuse-ghijkl",
            "",
        ] {
            assert!(names(other, &mounts).is_empty(), "{other}");
        }
        mounts.retain(|m| !m.remote);
        assert_eq!(names(r"\\nas\film\a.mov", &mounts), ["smb/me@nas/film"]);

        for (share, there) in [
            ("smb/me@nas/film", "smb://me@nas/film"),
            (
                "smb/W;a%40b@nas:445/100% für #1",
                "smb://W;a%40b@nas:445/100%25%20f%C3%BCr%20%231",
            ),
        ] {
            assert_eq!(address(share).as_deref(), Some(there));
        }

        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("state/shares.json");
        let kept = || lock(&USED).1.clone();
        remember(Path::new("/run/user/1000/kio-fuse-abcdef/smb/nas/none"));
        assert!(kept().is_empty());
        remember_in(&list);
        for share in [
            "/run/user/1000/kio-fuse-abcdef/smb/me@nas/film",
            "/run/user/1000/kio-fuse-ghijkl/smb/me@nas/FILM",
            "/run/user/1000/gvfs/smb-share:server=nas,share=film",
            "/mnt/nas",
            "/run/user/1000/kio-fuse-abcdef/smb/nas2/Raw",
        ] {
            remember(Path::new(share));
        }
        assert_eq!(kept(), ["smb/nas2/Raw", "smb/me@nas/film"]);
        remember_in(&list);
        assert_eq!(kept(), ["smb/nas2/Raw", "smb/me@nas/film"]);
        std::fs::write(&list, "{").unwrap();
        remember_in(&list);
        assert!(kept().is_empty());
    }

    /// Where paths of other computers are here, the likeliest first.
    #[test]
    fn paths_of_other_computers_have_places_here() {
        let mounts = mounts();
        let folders = |name: &str| match &*name.to_lowercase() {
            "videos" | "movies" => Some(PathBuf::from("/home/me/Filme")),
            "desktop" => Some(PathBuf::from("/home/me/Schreibtisch")),
            "music" => Some(PathBuf::from("/mnt/nas/Musik")),
            _ => None,
        };
        let drive = |letter: char| match letter {
            'e' => Some(PathBuf::from("/srv/e")),
            'n' => Some(PathBuf::from("/mnt/nas/film")),
            _ => None,
        };
        let here = Here {
            home: "/home/me".into(),
            folders: &folders,
            mounts: &mounts,
            drive: &drive,
        };
        let places = |recorded: &str| -> Vec<String> {
            let places = here.places(recorded).into_iter();
            places
                .map(|(p, _)| p.to_str().unwrap().to_owned())
                .collect()
        };
        // Any disk may have been the drive; those that are at hand first.
        let at = |rest: &str, first: &[&str]| -> Vec<String> {
            let all = ["/data", "/run/media/me/DATA", "/run/media/me/My Disk 1"];
            let away = ["/mnt/cuts", "/mnt/nas", "/home/me/remote"];
            (first.iter().map(|p| (*p).to_owned()))
                .chain(all.iter().chain(&away).map(|d| format!("{d}/{rest}")))
                .collect()
        };
        assert_eq!(places(r"D:\Footage\a.mov"), at("Footage/a.mov", &[]));
        assert_eq!(places("d:/Footage/a.mov"), at("Footage/a.mov", &[]));
        assert_eq!(places(r"E:\a.mov"), at("a.mov", &["/srv/e/a.mov"]));
        // Somebody's home folder, on the disk it was on and as the user's own.
        let mut theirs = at("Users/Joe/Videos/x/a.mov", &[]);
        theirs.extend(["/home/me/Filme/x/a.mov", "/home/me/Videos/x/a.mov"].map(str::to_owned));
        assert_eq!(places(r"C:\Users\Joe\Videos\x\a.mov"), theirs);
        let cloud = places(r"C:\Users\Joe\OneDrive\Desktop\a.mov");
        assert_eq!(
            cloud[6..],
            [
                "/home/me/OneDrive/Desktop/a.mov",
                "/home/me/Schreibtisch/a.mov",
                "/home/me/Desktop/a.mov"
            ]
        );
        assert_eq!(
            places("/Users/joe/Movies/a.mov"),
            ["/home/me/Filme/a.mov", "/home/me/Movies/a.mov"]
        );
        assert_eq!(places("/home/joe/film/a.mov"), ["/home/me/film/a.mov"]);
        assert!(places("/home/me/film/a.mov").is_empty());
        // A share, however the server is called; also one of which only a folder is mounted.
        for share in [
            r"\\nas\film\x\a.mov",
            "//NAS/Film/x/a.mov",
            r"\\?\UNC\10.0.0.2\film\x\a.mov",
        ] {
            assert_eq!(places(share), ["/mnt/nas/x/a.mov"], "{share}");
        }
        let cuts = ["/mnt/cuts/a.mov", "/mnt/cuts/2024/a.mov"];
        assert_eq!(places(r"\\nas\cuts\2024\a.mov"), cuts);
        assert!(places(r"\\nas\other\a.mov").is_empty());
        assert!(places(r"\\nas").is_empty());
        // A disk by its name, also one a Mac or a Linux had twice; then the other disks.
        let first = |recorded: &str| places(recorded).into_iter().next();
        for (recorded, here) in [
            (
                "/Volumes/My Disk 1/x/a.mov",
                "/run/media/me/My Disk 1/x/a.mov",
            ),
            ("/Volumes/film/a.mov", "/mnt/nas/a.mov"),
            ("/Volumes/film-1/a.mov", "/mnt/nas/a.mov"),
        ] {
            assert_eq!(first(recorded).as_deref(), Some(here), "{recorded}");
        }
        // (Two are called that.)
        for recorded in ["/run/media/joe/DATA1/a.mov", "/media/joe/data/a.mov"] {
            let both = ["/data/a.mov", "/run/media/me/DATA/a.mov"];
            assert_eq!(places(recorded)[..2], both, "{recorded}");
        }
        let raid = places("/Volumes/Raid/a.mov");
        assert_eq!(raid[..], at("a.mov", &[])[..3]);
        let mac = places("/Volumes/Macintosh HD/Users/joe/Movies/a.mov");
        assert_eq!(mac[3..], ["/home/me/Filme/a.mov", "/home/me/Movies/a.mov"]);
        // Paths of this computer, and none at all.
        for own in [
            "/data/a.mov",
            "/a.mov",
            "a.mov",
            "",
            "/",
            "local:1/a.mov",
            "/Users/joe",
            r"C:\",
        ] {
            assert!(places(own).is_empty(), "{own}");
        }
        assert!(places(r"D:\x\..\..\etc\a.mov").is_empty());
        // What Wine or the user has on a share is there only while that answers.
        let on = |recorded: &str, path: &str| {
            let mut places = here.places(recorded).into_iter();
            let place = places.find(|(p, _)| p == Path::new(path)).unwrap();
            place.1.map(Mount::name)
        };
        let nas = Some("nas".to_owned());
        assert_eq!(on(r"N:\a.mov", "/mnt/nas/film/a.mov"), nas);
        assert_eq!(on("/Users/joe/Music/a.wav", "/mnt/nas/Musik/a.wav"), nas);
        assert_eq!(on(r"E:\a.mov", "/srv/e/a.mov"), None);
        assert_eq!(on("/Users/joe/Movies/a.mov", "/home/me/Filme/a.mov"), None);
    }

    static ASKED: (Mutex<Asked>, Condvar) = (Mutex::new(BTreeMap::new()), Condvar::new());

    /// The share of a server called `server` that is mounted at `path`.
    fn share(path: &Path, server: &str) -> Mount {
        Mount {
            path: path.to_owned(),
            share: Some((server.to_owned(), "film".to_owned())),
            port: Some(SMB),
            remote: true,
            time: WAKE_UP_IN,
        }
    }

    fn off(server: &str, port: u16) -> bool {
        (server, port) == ("off", SMB)
    }

    /// Whoever asks does not wait for a share that is away.
    #[test]
    fn a_share_is_asked_once() {
        let dir = tempfile::tempdir().unwrap();
        let (there, gone) = (dir.path().join("there"), dir.path().join("gone"));
        std::fs::create_dir(&there).unwrap();
        let both = [share(&there, "on"), share(&gone, "on")];
        let ask = || away(&ASKED, both.iter(), answers, off);
        assert_eq!(ask(), [&*gone]);
        // That is believed for a while.
        std::fs::create_dir(&gone).unwrap();
        std::fs::remove_dir(&there).unwrap();
        assert_eq!(ask(), [&*gone]);
    }

    /// What several threads get that ask at once.
    fn at_once<T: Send>(ask: impl Fn() -> T + Sync) -> Vec<T> {
        std::thread::scope(|threads| {
            let asking = [(); 4].map(|()| threads.spawn(&ask));
            asking.map(|thread| thread.join().unwrap()).into()
        })
    }

    /// Several threads look for footage at once: a share that takes a moment is there for all of
    /// them, not only for the first.
    #[test]
    fn everybody_waits_for_the_answer() {
        const MOMENT: Duration = Duration::from_millis(300);
        let dir = tempfile::tempdir().unwrap();
        let slow = |_: &Path| {
            std::thread::sleep(MOMENT);
            true
        };
        let nas = share(dir.path(), "on");
        let gone = at_once(|| away(&ASKED, [&nas].into_iter(), slow, off).len());
        assert_eq!(gone, [0; 4]);
        static SHARES: Shares = (Mutex::new((Vec::new(), None)), Condvar::new());
        let shares = || {
            std::thread::sleep(MOMENT);
            mounts()
        };
        let seen = at_once(|| shares_now(&SHARES, shares).len());
        assert_eq!(seen, [6; 4]);
    }

    /// One that never answers is waited for once, and not for long if its server is off.
    #[test]
    fn nobody_waits_for_long() {
        let dir = tempfile::tempdir().unwrap();
        let never = |_: &Path| {
            std::thread::sleep(Duration::from_secs(600));
            true
        };
        static SHARES: Shares = (Mutex::new((Vec::new(), None)), Condvar::new());
        let nas = share(dir.path(), "off");
        let ask = || {
            let shares = shares_now(&SHARES, || {
                std::thread::sleep(Duration::from_secs(600));
                Vec::new()
            });
            let gone = away(&ASKED, [&nas].into_iter(), never, off);
            (gone.len(), shares.len())
        };
        let start = Instant::now();
        assert_eq!(at_once(ask), [(1, 0); 4]);
        let waited = start.elapsed();
        assert!(waited >= ANSWER_IN && waited < 8 * ANSWER_IN, "{waited:?}");
        let again = Instant::now();
        assert_eq!(at_once(ask), [(1, 0); 4]);
        assert!(again.elapsed() < ANSWER_IN);
    }

    /// Disks that sleep are waited for unless their server is off, and then as well if they were
    /// there before.
    #[test]
    fn sleeping_disks_are_waited_for() {
        let asleep = |_: &Path| {
            std::thread::sleep(ANSWER_IN + Duration::from_millis(500));
            true
        };
        let dirs = [(); 5].map(|()| tempfile::tempdir().unwrap());
        let [one, two, three, four, five] = dirs.each_ref().map(|dir| dir.path());
        let gone = |share: Mount| away(&ASKED, [&share].into_iter(), asleep, off).len();
        assert_eq!(gone(share(one, "off")), 1);
        assert_eq!(at_once(|| gone(share(two, "on"))), [0; 4]);
        // (By now that one has answered as well.)
        assert_eq!(gone(share(one, "off")), 0);
        let unknown = |share, time| Mount {
            port: None,
            time,
            ..share
        };
        assert_eq!(gone(unknown(share(three, "off"), WAKE_UP_IN)), 0);
        assert_eq!(gone(unknown(share(five, "off"), ANSWER_IN)), 1);
        let before = |there| (Instant::now() - AWAY_FOR, Some(there));
        lock(&ASKED.0).insert(four.to_owned(), before(true));
        assert_eq!(gone(share(four, "off")), 0);
        lock(&ASKED.0).insert(four.to_owned(), before(false));
        assert_eq!(gone(share(four, "off")), 1);
    }

    #[test]
    fn a_server_that_is_off_is_known() {
        use std::os::fd::AsRawFd as _;
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        assert!(!is_off("127.0.0.1", port));
        // That one still waits at the door. With no room for more the next gets no answer.
        // SAFETY: the socket is open.
        assert_eq!(unsafe { libc::listen(server.as_raw_fd(), 0) }, 0);
        assert!(is_off("127.0.0.1", port));
        // It refuses.
        drop(server);
        assert!(!is_off("127.0.0.1", port));
        // (Nothing asks the network for such a name.)
        assert!(!is_off("no\0server", port));
    }
}
