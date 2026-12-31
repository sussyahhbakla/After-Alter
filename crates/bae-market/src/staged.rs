//! A package that was unpacked beside the installed ones, and looked at.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use bae_plugin::{DirSource, Package, PluginManifest, id};

use crate::files;
use crate::{Ask, Level, Problem, Repository};

/// A package that is not installed yet. Its files go when this does.
#[derive(Debug)]
pub struct Staged {
    folder: Folder,
    pub package: Package,
    /// What it is, by its files ([`files::fingerprint`]).
    pub fingerprint: String,
    /// Bytes of all files, unpacked.
    pub size: u64,
    pub(crate) files: Vec<(String, PathBuf)>,
    /// Whose it is, when nobody looked at it but this BAE.
    from: Option<Repository>,
}

/// A folder that is removed again.
#[derive(Debug)]
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        // (After it was installed there is none.)
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// How the names of folders begin that are on their way in or out. (The host passes over them.)
pub(crate) const COMING: &str = ".new-";
pub(crate) const GOING: &str = ".old-";

/// A name nobody else has.
pub(crate) fn passing(root: &Path, kind: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    root.join(format!("{kind}{}-{n}", std::process::id()))
}

impl Staged {
    /// Unpacks `from`, a folder or a `.baeplugin`, into a new folder in `root`, and loads it to
    /// see that it works. Nothing in it is run.
    pub fn new(from: &Path, root: &Path) -> Result<Self, Problem> {
        Self::unpack(from, root, false)
    }

    /// The same with the source of a repository, of which only a part is the plug-in.
    pub fn of_source(zip: &Path, root: &Path) -> Result<Self, Problem> {
        Self::unpack(zip, root, true)
    }

    fn unpack(from: &Path, root: &Path, source: bool) -> Result<Self, Problem> {
        let is_folder = fs::metadata(from)?.is_dir();
        let inside = match is_folder {
            true => None,
            false => files::inside(from)?,
        };
        let folder = passing(root, COMING);
        if folder.exists() {
            // (Of a BAE with the same number that was ended.)
            fs::remove_dir_all(&folder).map_err(|e| Problem::from(e).at(root))?;
        }
        fs::create_dir_all(&folder).map_err(|e| Problem::from(e).at(root))?;
        let folder = Folder(folder);
        if is_folder {
            copy(from, &folder.0)?;
        } else {
            bae_update::unpack::zip(from, &folder.0, inside.as_deref(), files::MOST_BYTES)
                .map_err(|e| match e.kind() {
                    // (What the zip is at fault for comes without a number of the system's.)
                    std::io::ErrorKind::Other if e.raw_os_error().is_none() => {
                        Problem::Unreadable(e.to_string())
                    }
                    _ => Problem::from(e).at(root),
                })?;
        }
        files::sweep(&folder.0, source)?;
        Self::look(folder)
    }

    fn look(folder: Folder) -> Result<Self, Problem> {
        let files = files::list(&folder.0)?;
        let source = DirSource::new(&folder.0);
        if !files
            .iter()
            .any(|(name, _)| name == bae_plugin::manifest::MANIFEST_FILE)
        {
            return Err(Problem::NotAPackage);
        }
        // (A copy on a Mac is as old as its original. The host sees by the time that the same
        // version is another one now.)
        let manifest = folder.0.join(bae_plugin::manifest::MANIFEST_FILE);
        let now = fs::File::options().append(true).open(&manifest);
        if let Err(error) = now.and_then(|f| f.set_modified(std::time::SystemTime::now())) {
            tracing::info!("{}: {error}", manifest.display());
        }
        let package = Package::load(&source).map_err(Problem::unloadable)?;
        // (Loading does not look for them: it is asked once, here.)
        let loops = package.check_loops();
        if !loops.is_empty() {
            return Err(Problem::Loops(loops));
        }
        let (fingerprint, size) = files::fingerprint(&files)?;
        Ok(Self {
            folder,
            package,
            fingerprint,
            size,
            files,
            from: None,
        })
    }

    /// The same as coming from `repository`: an approval is for that one only.
    pub(crate) fn from(mut self, repository: Repository) -> Self {
        self.from = Some(repository);
        self
    }

    /// The repository it is from. (What the market has is not from one.)
    pub fn repository(&self) -> Option<&Repository> {
        self.from.as_ref()
    }

    pub fn manifest(&self) -> &PluginManifest {
        &self.package.manifest
    }

    pub fn id(&self) -> &str {
        self.package.id()
    }

    pub fn level(&self) -> Level {
        Level::of(self.manifest())
    }

    /// What the user has to approve, if anything.
    pub fn ask(&self) -> Option<Ask> {
        Ask::of(self.manifest(), &self.fingerprint, self.repository())
    }

    /// Where it is now.
    pub(crate) fn folder(&self) -> &Path {
        &self.folder.0
    }

    /// Whether this BAE installs it, on this computer.
    pub fn fits(&self) -> Result<(), Problem> {
        if id::is_first_party(self.id()) {
            return Err(Problem::Reserved(self.id().to_owned()));
        }
        if self.level() == Level::Native {
            return Err(Problem::Native);
        }
        let version = semver::Version::parse(bae_platform::VERSION).expect("BAE's own version");
        self.manifest()
            .fits(&version, id::current_platform())
            .map_err(Problem::Misfit)
    }
}

/// The files of the package in `from`, as they are now, into `to`.
pub(crate) fn copy(from: &Path, to: &Path) -> Result<(), Problem> {
    let mut left = files::MOST_BYTES;
    for (name, path) in files::list(from)? {
        let length = fs::metadata(&path)?.len();
        left = left.checked_sub(length).ok_or(Problem::TooLarge)?;
        let to = name.split('/').fold(to.to_owned(), |p, s| p.join(s));
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&path, &to)?;
    }
    Ok(())
}
