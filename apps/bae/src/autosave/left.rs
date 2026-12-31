//! Copies with changes that no project got (`<state>/unsaved-copies.json`): noted when a copy
//! is made and forgotten when its project is saved, or its changes are given up. A session that
//! ends otherwise (Force Quit, a crash of a plug-in, a power cut) runs no code and leaves the
//! note: the next one asks about the copy, as After Effects 27 does, and until the user has
//! opened it or does not want it, no newer copy takes its place. It also knows which copies are
//! of the last session ([`LeftBy`]): an older one is not told as what was done last.

use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant, SystemTime};

use bae_model::ColdSort as _;
use serde::{Deserialize, Serialize};

/// The file's name in the state folder.
pub const FILE_NAME: &str = "unsaved-copies.json";

/// How long a disk may take to say whether a copy is there. After that it counts as away.
const ANSWERS_WITHIN: Duration = Duration::from_secs(3);

/// The same while the window waits.
const ANSWERS_AT_ONCE: Duration = Duration::from_secs(1);

/// Which session left a copy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeftBy {
    /// The last one, which did not end normally.
    #[default]
    Last,
    /// The last one, which something else ended ([`crate::emergency::closed`]).
    Closed,
    /// One before that. The user was asked about it already, or a newer one came first.
    Earlier,
}

/// A copy with changes its project does not have.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left {
    /// `None`: a project without a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<PathBuf>,
    pub copy: PathBuf,
    /// (Every session notes those it found as [`LeftBy::Earlier`].)
    #[serde(default, skip_serializing_if = "is_the_last")]
    pub by: LeftBy,
}

fn is_the_last(by: &LeftBy) -> bool {
    *by == LeftBy::Last
}

/// The note.
#[derive(Default)]
pub struct LeftCopies {
    file: Option<PathBuf>,
    /// Of the sessions before this one, the newest last.
    before: Vec<Left>,
    /// Theirs too, in folders that are not there now: not asked about before their project is
    /// opened, or the next session finds them.
    away: Vec<Left>,
    /// Of the open project (`Document::generation`).
    now: Option<(u64, Left)>,
    /// `before` once it was looked at: a copy may be on a share that takes its time.
    looking: Option<mpsc::Receiver<Vec<(Left, bool)>>>,
}

impl LeftCopies {
    /// What `file` notes. `crash`: what the end of the last session left ([`LeftBy::Last`] or
    /// [`LeftBy::Closed`]), newer than the copy auto-save made of the same project. `older`: a copy
    /// a version left that noted nothing. `wake` is called on another thread when
    /// [`LeftCopies::looked`] can tell what is there.
    pub fn read(
        file: PathBuf,
        crash: Option<Left>,
        older: Option<PathBuf>,
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Self {
        let mut before: Vec<Left> = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        before.extend(older.map(|copy| Left {
            project: None,
            copy,
            by: LeftBy::Last,
        }));
        let is_new = crash.is_some();
        if let Some(mut crash) = crash {
            before.retain(|l| l.copy != crash.copy);
            // (That of the last session. What the user did not open before that holds other
            // changes.)
            let last = before.iter().rposition(|l| l.by == LeftBy::Last);
            if let Some(i) = last.filter(|i| is_of_the_same(&before[*i], &crash)) {
                let project = before.remove(i).project;
                crash.project = crash.project.or(project);
            }
            before.push(crash);
        }
        let (tx, rx) = mpsc::channel();
        let look = before.clone();
        let looking = (!before.is_empty()).then_some(rx);
        if looking.is_some() {
            let looked = move || {
                let _ = tx.send(look_at(look, ANSWERS_WITHIN, made));
                if let Some(wake) = wake {
                    wake();
                }
            };
            let thread = std::thread::Builder::new().name("bae-left-copies".into());
            if let Err(error) = thread.spawn(looked) {
                tracing::warn!("copies of the last session are not looked for: {error}");
            }
        }
        let copies = LeftCopies {
            file: Some(file),
            before,
            away: Vec::new(),
            now: None,
            looking,
        };
        if is_new {
            // (Nothing else names it any more, and this session may end before it asks about it.)
            copies.write();
        }
        copies
    }

    #[cfg(test)]
    pub fn with(before: Vec<Left>, away: Vec<Left>) -> Self {
        LeftCopies {
            before,
            away,
            ..Self::default()
        }
    }

    /// Whether it is known by now which copies are there; true once, and only if there are any.
    pub fn looked(&mut self) -> bool {
        let Some(found) = self.looking.as_ref().and_then(|rx| rx.try_recv().ok()) else {
            return false;
        };
        self.looking = None;
        // (What was opened or saved meanwhile is out already.)
        let known = std::mem::take(&mut self.before);
        for (left, there) in found {
            if known.contains(&left) {
                let list = if there {
                    &mut self.before
                } else {
                    &mut self.away
                };
                list.push(left);
            }
        }
        self.write();
        !self.before.is_empty() || !self.away.is_empty()
    }

    /// The newest copy of the sessions before, one of the last session if that left any.
    pub fn newest(&self) -> Option<&Left> {
        self.before.last()
    }

    /// The same of those that are not there now.
    pub fn newest_away(&self) -> Option<&Left> {
        self.away.last()
    }

    /// The newest copy that is there of those they left of the project at `location` and that are
    /// `wanted`. (Its folder may have come back.)
    pub fn of(&self, location: &Path, wanted: impl Fn(&Left) -> bool) -> Option<Left> {
        let all = self.away.iter().chain(&self.before);
        let of = all.filter(|l| l.project.as_deref() == Some(location) && wanted(l));
        let found = look_at(of.cloned().collect(), ANSWERS_AT_ONCE, made);
        let there = found.into_iter().rev().find(|(_, there)| *there)?;
        Some(there.0)
    }

    /// The copies that stay until the user has them.
    pub fn kept(&self) -> Vec<PathBuf> {
        let all = self.before.iter().chain(&self.away);
        all.map(|l| l.copy.clone()).collect()
    }

    /// The open project (`generation`) has a new copy.
    pub fn note(&mut self, generation: u64, left: Left) {
        // (What had its name once is gone.)
        self.before.retain(|l| l.copy != left.copy);
        self.away.retain(|l| l.copy != left.copy);
        self.now = Some((generation, left));
        self.write();
    }

    /// Another project is open, or this one has everything (`settled`).
    pub fn settle(&mut self, generation: u64, settled: impl FnOnce() -> bool) {
        let Some((of, _)) = &self.now else {
            return;
        };
        if *of != generation || settled() {
            self.now = None;
            self.write();
        }
    }

    /// The copy is the open project now (`generation`): what is in it still has no file.
    /// Returns the project it is of, if that is known.
    pub fn opened(&mut self, copy: &Path, generation: u64) -> Option<PathBuf> {
        let mut all = self.before.iter().chain(&self.away);
        let of = all.find(|l| l.copy == copy);
        let of = of.and_then(|l| l.project.clone());
        let copy = copy.to_owned();
        self.note(
            generation,
            Left {
                project: None,
                copy,
                by: LeftBy::Last,
            },
        );
        of
    }

    /// The project at `location` got its changes back from its own folder: all but those of copies
    /// `not_in` that.
    pub fn back(&mut self, location: &Path, not_in: Option<&Path>) {
        let is_out = |l: &Left| not_in.is_some_and(|folder| l.copy.starts_with(folder));
        self.drop_if(|l| l.project.as_deref() == Some(location) && !is_out(l));
    }

    /// The user does not want to be asked about `copy` again.
    pub fn forget(&mut self, copy: &Path) {
        self.drop_if(|l| l.copy == copy);
    }

    fn drop_if(&mut self, drop: impl Fn(&Left) -> bool) {
        let count = self.before.len() + self.away.len();
        self.before.retain(|l| !drop(l));
        self.away.retain(|l| !drop(l));
        if self.before.len() + self.away.len() != count {
            self.write();
        }
    }

    fn write(&self) {
        let Some(file) = &self.file else {
            return;
        };
        let now = self.now.iter().map(|(_, left)| left.clone());
        let before = self.away.iter().chain(&self.before).map(|left| Left {
            by: LeftBy::Earlier,
            ..left.clone()
        });
        let all: Vec<Left> = before.chain(now).collect();
        let written = if all.is_empty() {
            match std::fs::remove_file(file) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                other => other,
            }
        } else {
            let json = serde_json::to_vec(&all).expect("serializes");
            file.parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(file, json))
        };
        if let Err(error) = written {
            tracing::warn!("{}: {error}", file.display());
        }
    }
}

/// Whether the copy the last session noted is of the project that was open when it crashed.
fn is_of_the_same(noted: &Left, crash: &Left) -> bool {
    use bae_host::copies::recovered;
    match (&noted.project, &crash.project) {
        // (One of the copies may be beside the project, the other on this computer.)
        (Some(noted), Some(crash)) => noted == crash,
        // (Without a file, or a copy that was opened.)
        (None, None) => true,
        // The report of an earlier version does not say which project it was.
        _ => match (recovered(&noted.copy), recovered(&crash.copy)) {
            (Some(noted), Some(crash)) => {
                noted.dir == crash.dir && noted.name.starts_with(&crash.name)
            }
            _ => false,
        },
    }
}

/// The copies by when they were made (`made`), and whether each is there. One that is not, in a
/// folder with something else, was removed: out. (A folder that is not there, or empty because it
/// waits for its disk, may come back.) Each is asked for on a thread of its own: a share that does
/// not answer holds up only its own.
pub(super) fn look_at(
    copies: Vec<Left>,
    within: Duration,
    made: fn(&Path) -> Option<SystemTime>,
) -> Vec<(Left, bool)> {
    enum Is {
        There(SystemTime),
        Removed,
        Away,
    }
    let (tx, rx) = mpsc::channel();
    for (i, left) in copies.iter().enumerate() {
        let (tx, copy) = (tx.clone(), left.copy.clone());
        let looks = move || {
            let is = match made(&copy) {
                Some(when) => Is::There(when),
                None if copy.parent().is_some_and(has_lost_it) => Is::Removed,
                None => Is::Away,
            };
            let _ = tx.send((i, is));
        };
        let thread = std::thread::Builder::new().name("bae-left-copy".into());
        if let Err(error) = thread.spawn(looks) {
            tracing::warn!("{} is not looked for: {error}", left.copy.display());
        }
    }
    drop(tx);
    let mut found: Vec<Is> = copies.iter().map(|_| Is::Away).collect();
    let until = Instant::now() + within;
    while let Ok((i, is)) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
        found[i] = is;
    }
    let seen = copies.into_iter().zip(found);
    let mut seen: Vec<_> = seen
        .filter_map(|(left, is)| match is {
            Is::There(when) => Some((left, Some(when))),
            Is::Away => Some((left, None)),
            Is::Removed => None,
        })
        .collect();
    // (Those of the last session last: the clock of a share may be another.)
    seen.cold_sort_by_cached_key(|(l, when)| (l.by != LeftBy::Earlier, *when));
    seen.into_iter()
        .map(|(l, when)| (l, when.is_some()))
        .collect()
}

/// Whether what is not in `folder` was removed. (One that is empty may wait for its disk, but not the
/// one BAE makes beside a project.)
fn has_lost_it(folder: &Path) -> bool {
    let is_ours = folder.ends_with(bae_host::copies::FOLDER);
    std::fs::read_dir(folder).is_ok_and(|mut entries| is_ours || entries.next().is_some())
}

/// When the copy was made; `None`: it is not there.
pub fn made(copy: &Path) -> Option<SystemTime> {
    std::fs::metadata(copy).and_then(|m| m.modified()).ok()
}
