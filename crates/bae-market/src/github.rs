//! Plug-ins straight out of somebody's repository on GitHub, without the market.
//!
//! Only its web pages are asked, never its API: that answers sixty questions an hour, and a
//! whole office counts as one. Nobody signs in, so a repository has to be public. Which release
//! is the newest and what a repository is called now is in the address one ends up at.
//!
//! A release has the package and beside it [`NOTE`], which says what the package is before it is
//! downloaded. Without one the source of that tag is the package, if `bae-plugin.toml` is at its
//! top.

use std::fmt;
use std::sync::atomic::AtomicBool;

use bae_i18n::tr;
use bae_update::{Problem as Fetching, fetch};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::{Catalog, Release, Words};
use crate::market::UpdateFrom;
use crate::{Installed, Market, Origin, Problem, Staged, Update, files};

/// What whoever has an effect out of a repository should know before it is drawn.
pub const MAY_HANG: &str = "An effect nobody has checked could hang the graphics card when it is \
                            drawn for the first time. Save your project before.";
/// What `bae plugin pack` writes beside a package. It has the same name in every release.
pub const NOTE: &str = bae_plugin::contents::NOTE;
const LARGEST_NOTE: u64 = 64 << 10;
/// The number of its format.
const FORMAT: u32 = 1;

/// `owner/name`. In upper or lower case it is the same one, as on GitHub.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Repository(String);

impl Repository {
    pub fn parse(text: &str) -> Option<Self> {
        let (owner, name) = text.split_once('/')?;
        let good = |c: char| c.is_ascii_alphanumeric() || c == '-';
        let owner_is = (1..=39).contains(&owner.len())
            && owner.chars().all(good)
            && !owner.starts_with('-')
            && !owner.ends_with('-');
        let name_is = (1..=100).contains(&name.len())
            && name.chars().all(|c| good(c) || c == '_' || c == '.')
            && name.chars().any(|c| c != '.');
        (owner_is && name_is).then(|| Self(text.to_owned()))
    }

    pub fn owner(&self) -> &str {
        self.0.split('/').next().expect("has one")
    }

    /// Whether both are the same person's.
    pub fn same_owner(&self, other: &Self) -> bool {
        self.owner().eq_ignore_ascii_case(other.owner())
    }

    /// How a list of what was withdrawn has it: `github:owner/name`.
    pub fn key(&self) -> String {
        format!("github:{}", self.0.to_ascii_lowercase())
    }

    pub fn page(&self) -> String {
        format!("https://github.com/{}", self.0)
    }
}

impl PartialEq for Repository {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl Eq for Repository {}

impl fmt::Display for Repository {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for Repository {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        Self::parse(&text).ok_or_else(|| format!("{text}: no owner/name of a repository"))
    }
}

impl From<Repository> for String {
    fn from(repository: Repository) -> Self {
        repository.0
    }
}

/// A plug-in as people write down where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub repository: Repository,
    /// The newest release if there is none.
    pub tag: Option<String>,
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.tag {
            Some(tag) => write!(f, "{}@{tag}", self.repository),
            None => write!(f, "{}", self.repository),
        }
    }
}

impl Address {
    /// `owner/name`, `owner/name@1.2.0`, or the address of a page of the repository. `None`:
    /// `text` is nothing like it. An error: it is, and is not taken.
    pub fn parse(text: &str) -> Result<Option<Self>, Problem> {
        let text = text.trim();
        let refused = || Problem::Address(text.to_owned());
        let lower = text.to_ascii_lowercase();
        let rest = ["https://", "http://"]
            .iter()
            .find_map(|scheme| lower.starts_with(scheme).then(|| &text[scheme.len()..]));
        let is_url = rest.is_some();
        let rest = rest.unwrap_or(text);
        // (What GitHub offers to copy for git.)
        let rest = match rest.strip_prefix("git@github.com:") {
            Some(path) if !is_url => format!("github.com/{path}"),
            _ => rest.to_owned(),
        };
        let (site, path) = rest.split_once('/').unwrap_or((&rest, ""));
        let site = site.to_ascii_lowercase();
        if site != "github.com" && site != "www.github.com" {
            // (A name and a password before the site: not on the way to anybody's log.)
            return match is_url {
                true if site.contains('@') => Err(Problem::Address(String::new())),
                true => Err(refused()),
                false => Ok(Self::short(text)),
            };
        }
        let path = path.split(['?', '#']).next().unwrap_or_default();
        let mut parts = path.split('/').filter(|p| !p.is_empty());
        let (owner, name) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let name = name.strip_suffix(".git").unwrap_or(name);
        let repository = Repository::parse(&format!("{owner}/{name}")).ok_or_else(refused)?;
        let rest: Vec<&str> = parts.collect();
        let tag = match rest.as_slice() {
            ["releases", "tag", tag @ ..] | ["tree", tag @ ..] => Some(tag.join("/")),
            // (A file of a release: the release is what counts.)
            ["releases", "download", tag @ .., _] => Some(tag.join("/")),
            _ => None,
        };
        let tag = match tag {
            Some(tag) => Some(plain(&tag).ok_or_else(refused)?),
            None => None,
        };
        Ok(Some(Self { repository, tag }))
    }

    fn short(text: &str) -> Option<Self> {
        let (repository, tag) = match text.split_once('@') {
            Some((repository, tag)) => (repository, Some(plain(tag)?)),
            None => (text, None),
        };
        let repository = Repository::parse(repository)?;
        Some(Self { repository, tag })
    }
}

/// A tag out of an address, if git could have one of that name.
fn plain(tag: &str) -> Option<String> {
    let tag = decoded(tag)?;
    let bad = |c: char| c.is_control() || " \\~^:?*[".contains(c);
    let good = (1..=200).contains(&tag.len()) && !tag.contains(bad) && !tag.contains("..");
    good.then_some(tag)
}

/// `%2F` and the like as what they stand for.
fn decoded(text: &str) -> Option<String> {
    let mut bytes = text.bytes();
    let mut out = Vec::with_capacity(text.len());
    while let Some(byte) = bytes.next() {
        out.push(match byte {
            b'%' => {
                let mut digit = || char::from(bytes.next()?).to_digit(16);
                (digit()? * 16 + digit()?) as u8
            }
            byte => byte,
        });
    }
    String::from_utf8(out).ok()
}

/// `text` as a part of an address. What separates folders stays.
fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(char::from(byte));
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The version a tag names: `v1.2.0`, `1.2.0`, `v1.2`.
fn version_of(tag: &str) -> Option<semver::Version> {
    let text = tag.strip_prefix(['v', 'V']).unwrap_or(tag);
    let numbers = text.split('.').all(|n| n.parse::<u64>().is_ok());
    let full = match (numbers, text.matches('.').count()) {
        (true, 0) => format!("{text}.0.0"),
        (true, 1) => format!("{text}.0"),
        _ => text.to_owned(),
    };
    semver::Version::parse(&full).ok()
}

/// What [`NOTE`] says: what the package beside it is. Nobody signs it; it is as good as the
/// repository it is in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Note {
    pub format: u32,
    pub id: String,
    pub name: Words,
    /// Its package is a file of the same release.
    #[serde(flatten)]
    pub release: Release,
}

impl Note {
    pub(crate) fn new(staged: &Staged, release: Release) -> Self {
        let others = staged.package.locale.all(&["plugin", "name"]);
        Self {
            format: FORMAT,
            id: staged.id().to_owned(),
            name: Words::new(&staged.manifest().plugin.name, others),
            release,
        }
    }

    fn read(text: &str) -> Result<Self, Problem> {
        let wrong = |why: &dyn fmt::Display| Problem::Unreadable(format!("{NOTE}: {why}"));
        let value: Value = bae_model::read_json(text.as_bytes()).map_err(|e| wrong(&e))?;
        if value["format"].as_u64() != Some(FORMAT.into()) {
            return Err(Problem::NewerPackage);
        }
        let (id, name) = (
            value["id"].as_str().map(str::to_owned),
            value["name"].clone(),
        );
        let id = id.ok_or_else(|| wrong(&"no id"))?;
        let name = serde_json::from_value(name).map_err(|e| wrong(&e))?;
        let release: Release = serde_json::from_value(value).map_err(|e| wrong(&e))?;
        // (GitHub gives a file with other letters in it another name.)
        let file = &release.package.url;
        let good = |c: char| c.is_ascii_alphanumeric() || "-_.+".contains(c);
        match file.chars().all(good) && file.starts_with(|c: char| c.is_ascii_alphanumeric()) {
            true => Ok(Self {
                format: FORMAT,
                id,
                name,
                release,
            }),
            false => Err(wrong(&format!("“{file}” is not a file of the release"))),
        }
    }
}

/// A release of a plug-in in a repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// As it is called now.
    pub repository: Repository,
    pub tag: String,
    pub note: Option<Note>,
}

impl Found {
    pub fn origin(&self) -> Origin {
        Origin::GitHub {
            repository: self.repository.clone(),
            tag: self.tag.clone(),
        }
    }

    /// This very release, whichever is the newest later.
    pub fn address(&self) -> Address {
        Address {
            repository: self.repository.clone(),
            tag: Some(self.tag.clone()),
        }
    }

    /// As far as it is known before the package is.
    pub fn version(&self) -> Option<semver::Version> {
        match &self.note {
            Some(note) => Some(note.release.version.clone()),
            None => version_of(&self.tag),
        }
    }

    /// How large the download is, if somebody says.
    pub fn size(&self) -> Option<u64> {
        self.note.as_ref().map(|n| n.release.package.size)
    }
}

impl Market {
    /// The release `address` is about, the newest one if it names none.
    pub fn find(&self, address: &Address) -> Result<Found, Problem> {
        let asked = &address.repository;
        let missing = || Problem::NotOnGitHub(address.to_string());
        let (repository, tag) = match &address.tag {
            None => self.newest(asked)?,
            Some(tag) => {
                // (`1.2.0` or `v1.2.0`: whichever its author writes.)
                let other = match tag.strip_prefix('v') {
                    Some(plain) => plain.to_owned(),
                    None => format!("v{tag}"),
                };
                let page =
                    |tag: &str| self.leads(&format!("{asked}/releases/tag/{}", encoded(tag)));
                let end = match page(tag)? {
                    Some(end) => Some(end),
                    None => page(&other)?,
                };
                end.and_then(|end| self.release(&end)).ok_or_else(missing)?
            }
        };
        self.found(repository, tag)
    }

    /// The newest release of `repository`, by its tag, and what the repository is called now.
    fn newest(&self, repository: &Repository) -> Result<(Repository, String), Problem> {
        let end = self.leads(&format!("{repository}/releases/latest"))?;
        let end = end.ok_or_else(|| Problem::NotOnGitHub(repository.to_string()))?;
        // (Without one it is the empty list of them.)
        let release = self.release(&end);
        release.ok_or_else(|| Problem::NoRelease(repository.to_string()))
    }

    /// Where a page leads. `None`: there is none.
    fn leads(&self, page: &str) -> Result<Option<String>, Problem> {
        match fetch::leads_to(&format!("{}/{page}", self.source.github)) {
            Ok(end) => Ok(Some(end)),
            Err(Fetching::NoPackage) => Ok(None),
            Err(problem) => Err(Problem::GitHub(problem)),
        }
    }

    /// The repository and the tag in the address of a release's page.
    fn release(&self, end: &str) -> Option<(Repository, String)> {
        let path = end
            .strip_prefix(&self.source.github)?
            .trim_start_matches('/');
        let (repository, tag) = path.split_once("/releases/tag/")?;
        Some((Repository::parse(repository)?, plain(tag)?))
    }

    fn found(&self, repository: Repository, tag: String) -> Result<Found, Problem> {
        let url = format!("{}/{NOTE}", self.files_of(&repository, &tag));
        let note = match fetch::text(&url, LARGEST_NOTE) {
            Ok(text) => Some(Note::read(&text)?),
            Err(Fetching::NoPackage) => None,
            Err(problem) => return Err(Problem::GitHub(problem)),
        };
        Ok(Found {
            repository,
            tag,
            note,
        })
    }

    fn files_of(&self, repository: &Repository, tag: &str) -> String {
        let site = &self.source.github;
        format!("{site}/{repository}/releases/download/{}", encoded(tag))
    }

    /// Fetches what was found and unpacks it to be looked at. `catalog`: what the market has is
    /// installed from there, and what it stopped is not.
    pub fn fetch_found(
        &self,
        found: &Found,
        catalog: Option<&Catalog>,
        stop: &AtomicBool,
        at: &dyn Fn(u64),
    ) -> Result<Staged, Problem> {
        let repository = &found.repository;
        let staged = match &found.note {
            Some(note) => {
                self.may(&note.id, &note.release.version, repository, catalog)?;
                let beside = [self.files_of(repository, &found.tag)];
                self.bring(&note.id, &note.release, &beside, stop, at)
                    .map_err(|problem| match problem {
                        Problem::Fetching(Fetching::Damaged) => Problem::NotAsNoted,
                        Problem::Fetching(problem) => Problem::GitHub(problem),
                        problem => problem,
                    })?
            }
            None => self.source_of(found, stop, at)?,
        };
        let version = staged.package.version();
        if version_of(&found.tag).is_some_and(|tag| tag != *version) {
            return Err(Problem::Tag(found.tag.clone(), version.to_string()));
        }
        self.may(staged.id(), version, repository, catalog)?;
        Ok(staged.from(repository.clone()))
    }

    /// The source of a release as the package.
    fn source_of(
        &self,
        found: &Found,
        stop: &AtomicBool,
        at: &dyn Fn(u64),
    ) -> Result<Staged, Problem> {
        let (site, repository) = (&self.source.github, &found.repository);
        let tag = encoded(&found.tag);
        // (Asked before all of it is fetched: a repository can be large, and no plug-in at all.)
        let manifest = bae_plugin::manifest::MANIFEST_FILE;
        let manifest = format!("{site}/{repository}/raw/refs/tags/{tag}/{manifest}");
        if fetch::is_missing(&manifest) {
            return Err(Problem::NotAPackage);
        }
        let url = format!("{site}/{repository}/archive/refs/tags/{tag}.zip");
        let folder = self.folder.join("packages");
        std::fs::create_dir_all(&folder)?;
        let zip = folder.join(format!("{}.zip", repository.0.replace('/', " ")));
        let fetched = fetch::unmeasured(&url, &zip, files::MOST_BYTES, stop, at);
        let staged = match fetched {
            Ok(()) => self.store.stage_source(&zip),
            Err(Fetching::Damaged) => Err(Problem::TooLarge),
            Err(problem) => Err(Problem::GitHub(problem)),
        };
        let _ = std::fs::remove_file(&zip);
        staged
    }

    /// Whether version `version` of `id` may come from `repository`.
    fn may(
        &self,
        id: &str,
        version: &semver::Version,
        repository: &Repository,
        catalog: Option<&Catalog>,
    ) -> Result<(), Problem> {
        if let Some(catalog) = catalog {
            if let Some(stopped) = catalog.stopped(id, version, Some(repository)) {
                return Err(Problem::Withdrawn(Box::new(stopped.why.clone())));
            }
            if catalog.get(id).is_some() {
                return Err(Problem::InTheMarket(id.to_owned()));
            }
        }
        // (Those are BAE's own, and none of them comes this way.)
        if id.starts_with("org.bae.") {
            return Err(Problem::Reserved(id.to_owned()));
        }
        let Ok(there) = self.store.get(id) else {
            return Ok(());
        };
        let from = match &there.record.origin {
            Origin::GitHub { repository: r, .. } if r == repository => return Ok(()),
            // The same one that is called otherwise now: whoever asks for it by that name wants it.
            Origin::GitHub { repository: r, .. } => match self.newest(r) {
                Ok((now, _)) if now == *repository => return Ok(()),
                _ => r.to_string(),
            },
            Origin::File => String::new(),
            Origin::Catalog(_) => tr("the plug-in market").to_owned(),
        };
        Err(Problem::FromElsewhere(id.to_owned(), from))
    }

    /// Newer versions of what came from a repository: each of them is asked once, those the
    /// market has by now are not.
    pub fn follow(&self, catalog: Option<&Catalog>) -> Vec<(Installed, Result<Update, Problem>)> {
        let mut found = Vec::new();
        for installed in self.store.all() {
            let Origin::GitHub { repository, tag } = &installed.record.origin else {
                continue;
            };
            if catalog.is_some_and(|c| c.has_from(installed.id(), repository)) {
                continue;
            }
            match self.newer(&installed, repository, tag) {
                Ok(None) => {}
                Ok(Some(update)) => found.push((installed, Ok(update))),
                Err(problem) => found.push((installed, Err(problem))),
            }
        }
        found
    }

    fn newer(
        &self,
        installed: &Installed,
        repository: &Repository,
        tag: &str,
    ) -> Result<Option<Update>, Problem> {
        let (now, newest) = self.newest(repository)?;
        if !now.same_owner(repository) {
            return Err(Problem::Moved(repository.clone(), now));
        }
        if newest == tag {
            return Ok(None);
        }
        let found = self.found(now, newest)?;
        let fits = found.note.as_ref().is_none_or(|n| n.release.fits());
        let newer = found.version().filter(|v| *v > installed.record.version);
        let Some(version) = newer.filter(|_| fits) else {
            return Ok(None);
        };
        let note = found.note.as_ref();
        Ok(Some(Update {
            installed: installed.clone(),
            version,
            changes: note.map(|n| n.release.changes.clone()).unwrap_or_default(),
            from: UpdateFrom::GitHub(Box::new(found)),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_write_repositories_in_many_ways() {
        for (text, is) in [
            ("someone/glow", "someone/glow"),
            (" someone/glow@1.2.0 ", "someone/glow@1.2.0"),
            ("someone/glow@v1.2.0", "someone/glow@v1.2.0"),
            ("https://github.com/someone/glow", "someone/glow"),
            ("https://github.com/someone/glow/", "someone/glow"),
            ("http://www.github.com/someone/glow.git", "someone/glow"),
            ("github.com/someone/glow.js", "someone/glow.js"),
            ("git@github.com:someone/glow.git", "someone/glow"),
            (
                "HTTPS://GitHub.com/someone/glow?tab=readme#top",
                "someone/glow",
            ),
            ("https://github.com/someone/glow/releases", "someone/glow"),
            (
                "https://github.com/someone/glow/releases/latest",
                "someone/glow",
            ),
            (
                "https://github.com/someone/glow/blob/main/README.md",
                "someone/glow",
            ),
            (
                "https://github.com/someone/glow/releases/tag/v1.2.0",
                "someone/glow@v1.2.0",
            ),
            (
                "https://github.com/someone/glow/tree/v1.2.0",
                "someone/glow@v1.2.0",
            ),
            (
                "https://github.com/a/b/releases/tag/glow%2Fv1",
                "a/b@glow/v1",
            ),
            (
                "https://github.com/a/b/releases/download/v1/x.baeplugin",
                "a/b@v1",
            ),
        ] {
            let address = Address::parse(text).unwrap();
            assert_eq!(address.unwrap().to_string(), is, "{text}");
        }
        // Words to search for, files, ids.
        for text in [
            "",
            "glow",
            "org.test.dots",
            "a/b/c",
            "半调/网点",
            "-a/b",
            "a/..",
            "a b/c",
        ] {
            assert_eq!(Address::parse(text), Ok(None), "{text}");
        }
        for text in [
            "https://gitlab.com/someone/glow",
            "https://github.com/someone",
            "https://github.com/someone/glow/releases/tag/..%2F..",
            "https://github.com.evil.example/someone/glow",
        ] {
            let refused = Err(Problem::Address(text.to_owned()));
            assert_eq!(Address::parse(text), refused, "{text}");
        }
        // Neither the name nor the password is said again.
        let secret = Address::parse("https://me:ghp_secret@github.com/someone/glow");
        assert_eq!(secret, Err(Problem::Address(String::new())));
    }

    #[test]
    fn a_tag_names_a_version_or_does_not() {
        for (tag, version) in [
            ("v1.2.3", "1.2.3"),
            ("1.2.3-beta.1", "1.2.3-beta.1"),
            ("v2", "2.0.0"),
            ("1.4", "1.4.0"),
        ] {
            assert_eq!(version_of(tag).unwrap().to_string(), version);
        }
        for tag in ["nightly", "glow/v1", "", "v", "1.x"] {
            assert_eq!(version_of(tag), None, "{tag}");
        }
    }

    #[test]
    fn a_repository_is_the_same_in_any_case() {
        let r = |text: &str| Repository::parse(text).unwrap();
        assert_eq!(r("Some-One/Glow"), r("some-one/glow"));
        assert!(r("a/b").same_owner(&r("A/c")) && !r("a/b").same_owner(&r("c/b")));
        assert_eq!(r("Some-One/Glow").key(), "github:some-one/glow");
        assert_eq!(encoded("glow/版本 1+2"), "glow/%E7%89%88%E6%9C%AC%201%2B2");
        assert_eq!(decoded("%E7%89%88%E6%9C%AC").unwrap(), "版本");
        assert!(decoded("%G1").is_none() && decoded("%F").is_none());
    }
}
