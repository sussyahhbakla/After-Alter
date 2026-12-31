//! What is installed: `<user plug-ins>/<id>/<version>/`, and beside the versions
//! `installed.json`, which says where it came from and what was approved. What a user puts
//! into the folder by hand has no such file and is never touched.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bae_platform::AppDirs;
use bae_platform::settings::{SettingsFile, write_atomic};
use bae_plugin::manifest::MANIFEST_FILE;
use bae_plugin::{DirSource, PluginManifest, PluginSettings, locale::Locale};
use bae_update::patience::patiently;
use serde::{Deserialize, Serialize};

use crate::files;
use crate::staged::{COMING, GOING, passing};
use crate::{Problem, Repository, Staged};

const RECORD: &str = "installed.json";
/// In the folder of a plug-in: the version before this one. (The host passes over it.)
const BEFORE: &str = ".before";
/// Two BAEs do not install at the same time.
const LOCK: &str = ".lock";
const TURN_WITHIN: Duration = Duration::from_secs(20);
/// What was on its way that long ago was left by a BAE that ended.
const FORGOTTEN: Duration = Duration::from_secs(24 * 60 * 60);

/// Where an installed plug-in came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// A file or a folder the user gave.
    File,
    /// The catalog of this name ([`crate::Source::name`]).
    Catalog(String),
    /// Somebody's repository: the release with this tag.
    #[serde(rename = "github")]
    GitHub { repository: Repository, tag: String },
}

impl Origin {
    pub fn repository(&self) -> Option<&Repository> {
        match self {
            Origin::GitHub { repository, .. } => Some(repository),
            _ => None,
        }
    }
}

/// What is known of an installed plug-in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub version: semver::Version,
    /// What was installed ([`Staged::fingerprint`]).
    pub fingerprint: String,
    pub origin: Origin,
    /// What the user approved ([`crate::Ask::approval`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<String>,
    /// Seconds since 1970.
    #[serde(default)]
    pub at: u64,
    /// BAE brought it up to date by itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_itself: bool,
    /// The version before it. It is kept to go back to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Box<Record>>,
    /// The user went back from this version: it does not come by itself again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unwanted: Option<semver::Version>,
}

/// An installed plug-in.
#[derive(Clone, Debug)]
pub struct Installed {
    pub manifest: Arc<PluginManifest>,
    pub locale: Arc<Locale>,
    pub record: Record,
    pub path: PathBuf,
    /// The user has it loaded.
    pub enabled: bool,
    /// It comes with BAE, in this version or an older one: it cannot be removed.
    pub built_in: bool,
    /// BAE switched it off itself: an effect of it is too slow for the graphics card.
    pub too_slow: bool,
}

impl Installed {
    pub fn id(&self) -> &str {
        &self.manifest.plugin.id
    }

    /// Whether its files are not those any more that were installed. Reads them all.
    pub fn changed(&self) -> bool {
        // (Nobody installed what is only part of BAE.)
        if self.record.fingerprint.is_empty() {
            return false;
        }
        let now = files::list(&self.path).and_then(|files| Ok(files::fingerprint(&files)?.0));
        now.as_ref() != Ok(&self.record.fingerprint)
    }
}

/// What [`Store::install`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    Installed,
    /// It takes the place of this version.
    Instead(semver::Version),
    /// The very same is installed.
    AlreadyThere,
}

/// The plug-ins installed for this user.
#[derive(Clone, Debug)]
pub struct Store {
    root: PathBuf,
    /// What comes with BAE ([`bae_plugin::built_in`]). Nothing is written there.
    built_in: Option<PathBuf>,
    settings: SettingsFile<PluginSettings>,
}

/// Held while something is changed.
struct Turn(#[allow(dead_code)] fs::File);

impl Store {
    pub fn new(dirs: &AppDirs) -> Self {
        Self {
            root: dirs.user_plugins.clone(),
            built_in: bae_plugin::built_in(dirs),
            settings: PluginSettings::file(&dirs.config),
        }
    }

    /// Unpacks a `.baeplugin` or a folder to be looked at ([`Staged`]).
    pub fn stage(&self, from: &Path) -> Result<Staged, Problem> {
        Staged::new(from, &self.root)
    }

    /// The same with the source of a repository, as GitHub makes a zip of it. What a plug-in has
    /// no use for is left out: it is there for whoever works on it.
    pub(crate) fn stage_source(&self, zip: &Path) -> Result<Staged, Problem> {
        Staged::of_source(zip, &self.root)
    }

    /// Installs what was looked at. What carries code needs its `approval`.
    pub fn install(
        &self,
        staged: Staged,
        origin: Origin,
        approval: Option<&str>,
    ) -> Result<Done, Problem> {
        self.install_as(staged, origin, approval, false)
    }

    /// The same; `by_itself`: nobody clicked anything.
    pub fn install_as(
        &self,
        staged: Staged,
        origin: Origin,
        approval: Option<&str>,
        by_itself: bool,
    ) -> Result<Done, Problem> {
        staged.fits()?;
        let ask = staged.ask();
        if let Some(ask) = &ask
            && approval != Some(ask.approval.as_str())
        {
            return Err(Problem::Approval(Box::new(ask.clone())));
        }
        self.put(staged, origin, ask.map(|a| a.approval), by_itself)
            .map_err(|p| p.at(&self.root))
    }

    fn put(
        &self,
        staged: Staged,
        origin: Origin,
        approval: Option<String>,
        by_itself: bool,
    ) -> Result<Done, Problem> {
        let _turn = self.turn()?;
        let version = staged.package.version().clone();
        let home = self.root.join(staged.id());
        let place = home.join(version.to_string());
        let there = self.record(&home).filter(|b| {
            home.join(b.version.to_string())
                .join(MANIFEST_FILE)
                .is_file()
        });
        let there = match there {
            None => self.keep_built_in(staged.id(), &home, &version)?,
            there => there,
        };
        // (The same version again: what was before it still is.)
        let (before, unwanted) = match &there {
            Some(there) if there.version == version => {
                (there.before.clone(), there.unwanted.clone())
            }
            Some(there) => (Some(there.alone()), None),
            None => (None, None),
        };
        let record = Record {
            version: version.clone(),
            fingerprint: staged.fingerprint.clone(),
            origin,
            approval,
            at: (SystemTime::now().duration_since(UNIX_EPOCH)).map_or(0, |t| t.as_secs()),
            by_itself,
            before,
            unwanted,
        };
        let same = there
            .as_ref()
            .is_some_and(|b| b.version == version && b.fingerprint == record.fingerprint);
        // (Unless somebody changed it since.)
        if same && self.get(staged.id()).is_ok_and(|i| !i.changed()) {
            self.write(&home, &record)?;
            return Ok(Done::AlreadyThere);
        }
        fs::create_dir_all(&home)?;
        if place.exists() {
            self.discard(&place)?;
        }
        patiently(|| fs::rename(staged.folder(), &place))?;
        self.write(&home, &record)?;
        let kept = there.as_ref().map(|t| home.join(t.version.to_string()));
        for old in versions(&home)? {
            if Some(&old) == kept.as_ref() && old != place {
                self.keep(&home, &old)?;
            } else if old != place {
                self.discard(&old)?;
            }
        }
        Ok(match there {
            Some(before) => Done::Instead(before.version),
            None => Done::Installed,
        })
    }

    /// Copies the one that came with BAE to `home` when a newer `version` takes its place: it is the
    /// version before that one, to go back to, also when a later BAE comes with another.
    fn keep_built_in(
        &self,
        id: &str,
        home: &Path,
        version: &semver::Version,
    ) -> Result<Option<Record>, Problem> {
        let ours = self.of_bae(id, &PluginSettings::default());
        let Some(ours) = ours.filter(|ours| ours.record.version < *version) else {
            return Ok(None);
        };
        let place = home.join(ours.record.version.to_string());
        if place.exists() {
            self.discard(&place)?;
        }
        crate::staged::copy(&ours.path, &place)?;
        Ok(Some(Record {
            fingerprint: files::fingerprint(&files::list(&place)?)?.0,
            ..ours.record
        }))
    }

    /// Puts the folder of a version where the one before is kept, instead of what is there.
    fn keep(&self, home: &Path, old: &Path) -> Result<(), Problem> {
        let kept = home.join(BEFORE);
        if kept.exists() {
            self.discard(&kept)?;
        }
        fs::create_dir_all(&kept)?;
        let name = old.file_name().expect("the folder of a version");
        Ok(patiently(|| fs::rename(old, kept.join(name)))?)
    }

    /// The version before takes the place of this one, which is kept in turn. Nothing is asked of
    /// the net. The version it was is not installed by itself any more.
    pub fn go_back(&self, id: &str) -> Result<Installed, Problem> {
        let now = self.get(id)?;
        self.swap(&now).map_err(|p| p.at(&self.root))?;
        self.get(id)
    }

    fn swap(&self, now: &Installed) -> Result<(), Problem> {
        let nothing = || Problem::NothingBefore(now.id().to_owned());
        let _turn = self.turn()?;
        let home = self.root.join(now.id());
        let mut record = *now.record.before.clone().ok_or_else(nothing)?;
        let name = record.version.to_string();
        let kept = home.join(BEFORE).join(&name);
        // (Only as it was when it was installed: that is what was approved.)
        let is = files::list(&kept).and_then(|files| Ok(files::fingerprint(&files)?.0));
        if is.as_ref() != Ok(&record.fingerprint) {
            return Err(nothing());
        }
        let place = home.join(&name);
        if place.exists() {
            self.discard(&place)?;
        }
        patiently(|| fs::rename(&kept, &place))?;
        let left = &now.record.version;
        record.unwanted = (*left > record.version).then(|| left.clone());
        record.before = Some(now.record.alone());
        self.write(&home, &record)?;
        self.keep(&home, &now.path)
    }

    /// Removes an installed plug-in. What projects have of it stays in them. One that comes with
    /// BAE is not loaded any more.
    pub fn remove(&self, id: &str) -> Result<Installed, Problem> {
        let installed = self.get(id)?;
        let done = self.turn().and_then(|_turn| {
            let home = self.root.join(id);
            if home.exists() {
                self.discard(&home)?;
            }
            // (Whoever installs it again wants it.)
            self.set(id, !installed.built_in)
        });
        done.map(|_| installed).map_err(|p| p.at(&self.root))
    }

    /// Whether BAE loads the plug-in `id`, one put there by hand, too. `false`: it was so.
    pub fn enable(&self, id: &str, enabled: bool) -> Result<bool, Problem> {
        let _turn = self.turn()?;
        self.set(id, enabled)
    }

    fn set(&self, id: &str, enabled: bool) -> Result<bool, Problem> {
        Ok(PluginSettings::enable(&self.settings, id, enabled)?)
    }

    /// The plug-ins that are not loaded because the user does not want them.
    pub fn disabled(&self) -> BTreeSet<String> {
        self.settings.load().value.disabled
    }

    /// Everything that is installed or comes with BAE, by id.
    pub fn all(&self) -> Vec<Installed> {
        let settings = self.settings.load().value;
        let folders = [Some(&self.root), self.built_in.as_ref()];
        let folders = folders.into_iter().flatten();
        let entries = folders.flat_map(|f| fs::read_dir(f).into_iter().flatten().flatten());
        // (A folder is called by the id of what is in it.)
        let names: BTreeSet<_> = entries.map(|e| e.file_name()).collect();
        let names = names.iter().filter_map(|name| name.to_str());
        names.filter_map(|id| self.find(id, &settings)).collect()
    }

    /// The plug-in `id`, as BAE loads it: of what is installed and what came with BAE the newer
    /// one, and the installed one if they are the same.
    fn find(&self, id: &str, settings: &PluginSettings) -> Option<Installed> {
        let ours = self.of_bae(id, settings);
        match self.read(&self.root.join(id), settings) {
            Some(mut there) => match ours {
                Some(ours) if ours.record.version > there.record.version => Some(ours),
                ours => {
                    there.built_in = ours.is_some();
                    Some(there)
                }
            },
            None => ours,
        }
    }

    /// Where the plug-ins are that come with BAE.
    pub(crate) fn built_in_folders(&self) -> Vec<PathBuf> {
        let entries = self.built_in.iter().flat_map(fs::read_dir).flatten();
        entries.flatten().map(|e| e.path()).collect()
    }

    /// What came with BAE as `id`.
    fn of_bae(&self, id: &str, settings: &PluginSettings) -> Option<Installed> {
        let path = self.built_in.as_ref()?.join(id);
        let text = fs::read_to_string(path.join(MANIFEST_FILE)).ok()?;
        let manifest = PluginManifest::parse(&text).ok()?;
        let record = Record {
            version: manifest.plugin.version.clone(),
            fingerprint: String::new(),
            origin: Origin::Catalog(crate::market::OURS.into()),
            approval: None,
            at: 0,
            by_itself: false,
            before: None,
            unwanted: None,
        };
        let mut ours = Self::installed(id, path, manifest, record, settings)?;
        ours.built_in = true;
        Some(ours)
    }

    /// The installed plug-in `id`.
    pub fn get(&self, id: &str) -> Result<Installed, Problem> {
        // (It becomes the name of a folder.)
        if bae_plugin::id::check_plugin_id(id).is_err() {
            return Err(Problem::NotInstalled(id.to_owned()));
        }
        if let Some(installed) = self.find(id, &self.settings.load().value) {
            return Ok(installed);
        }
        let dirs = [bae_plugin::PluginDir::new(
            &self.root,
            bae_plugin::Scope::User,
        )];
        let found = bae_plugin::PluginHost::scan(&dirs);
        let by_hand = (found.candidates.into_iter()).find(|c| c.manifest.plugin.id == id);
        Err(match by_hand {
            Some(there) => Problem::ByHand(there.path),
            None => Problem::NotInstalled(id.to_owned()),
        })
    }

    fn read(&self, home: &Path, settings: &PluginSettings) -> Option<Installed> {
        let record = self.record(home)?;
        let path = home.join(record.version.to_string());
        let text = fs::read_to_string(path.join(MANIFEST_FILE)).ok()?;
        let manifest = PluginManifest::parse(&text).ok()?;
        Self::installed(
            home.file_name()?.to_str()?,
            path,
            manifest,
            record,
            settings,
        )
    }

    fn installed(
        folder: &str,
        path: PathBuf,
        manifest: PluginManifest,
        record: Record,
        settings: &PluginSettings,
    ) -> Option<Installed> {
        // (A folder somebody copied under another name is not what was installed.)
        if folder != manifest.plugin.id {
            return None;
        }
        Some(Installed {
            enabled: !settings.disabled.contains(folder),
            too_slow: settings.too_slow(folder),
            built_in: false,
            locale: Arc::new(Locale::read(&DirSource::new(&path)).unwrap_or_default()),
            manifest: Arc::new(manifest),
            record,
            path,
        })
    }

    fn record(&self, home: &Path) -> Option<Record> {
        crate::from_json(&fs::read(home.join(RECORD)).ok()?).ok()
    }

    fn write(&self, home: &Path, record: &Record) -> Result<(), Problem> {
        let text = serde_json::to_vec_pretty(record).map_err(io::Error::other)?;
        Ok(patiently(|| write_atomic(&home.join(RECORD), &text))?)
    }

    /// Takes a folder away in one step, and then deletes it.
    fn discard(&self, folder: &Path) -> Result<(), Problem> {
        let going = passing(&self.root, GOING);
        patiently(|| fs::rename(folder, &going))?;
        // (Else it is deleted some other time: nobody looks there.)
        if let Err(error) = fs::remove_dir_all(&going) {
            tracing::info!("{}: {error}", going.display());
        }
        Ok(())
    }

    fn turn(&self) -> Result<Turn, Problem> {
        fs::create_dir_all(&self.root)?;
        let file = (fs::File::options().create(true).truncate(false).write(true))
            .open(self.root.join(LOCK))?;
        let until = Instant::now() + TURN_WITHIN;
        loop {
            match file.try_lock() {
                Ok(()) => break,
                Err(fs::TryLockError::WouldBlock) if Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(fs::TryLockError::WouldBlock) => return Err(Problem::Busy),
                // (A folder on a server that knows no locks.)
                Err(fs::TryLockError::Error(_)) => break,
            }
        }
        self.sweep();
        Ok(Turn(file))
    }

    /// Deletes what a BAE left that ended in the middle.
    fn sweep(&self) {
        for entry in fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let old = |t: SystemTime| t.elapsed().is_ok_and(|t| t > FORGOTTEN);
            if (name.starts_with(COMING) || name.starts_with(GOING))
                && entry.metadata().and_then(|m| m.modified()).is_ok_and(old)
            {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

impl Record {
    /// Without what was before it: one is kept, not all there ever were.
    fn alone(&self) -> Box<Self> {
        Box::new(Self {
            before: None,
            unwanted: None,
            ..self.clone()
        })
    }
}

/// The folders of the versions in `home`.
fn versions(home: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(home)? {
        let path = entry?.path();
        if path.join(MANIFEST_FILE).is_file() {
            found.push(path);
        }
    }
    Ok(found)
}
