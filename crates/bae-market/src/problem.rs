//! What can go wrong, in the user's words.

use std::io;
use std::path::PathBuf;

use bae_i18n::tr;
use bae_plugin::Diagnostic;
use bae_plugin::manifest::Misfit;

use crate::catalog::Words;
use crate::{Ask, Repository};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// There is no `bae-plugin.toml`.
    NotAPackage,
    /// Not a zip, or a broken one.
    Unreadable(String),
    /// A file no plug-in has a use for: a program, say.
    File(String),
    /// Not every system can have a file of that name.
    Name(String),
    TooLarge,
    /// It does not load. (What is wrong is for its author.)
    Invalid(Vec<Diagnostic>),
    /// An effect of it could keep the graphics card for ever, or for too long.
    Loops(Vec<Diagnostic>),
    /// For another version of BAE or another system.
    Misfit(Misfit),
    /// The id is one of BAE's own.
    Reserved(String),
    /// It is a program: those are not installed yet.
    Native,
    /// It carries code, and the user was not asked, or approved something else.
    Approval(Box<Ask>),
    /// No plug-in of that id is installed.
    NotInstalled(String),
    /// No version before this one was kept.
    NothingBefore(String),
    /// It was not installed: somebody put it there.
    ByHand(PathBuf),
    /// There is no catalog where it should be.
    NoCatalog,
    /// The catalog has nothing of that id for this BAE.
    NotInCatalog(String),
    /// The catalog is not signed by who should have.
    NotSigned,
    /// It is signed, and cannot be read.
    Catalog(String),
    /// It is for a newer BAE.
    NewerCatalog,
    /// Something the catalog needs is not in the package.
    Listing(String),
    /// It would work, and is not as the market has it ([`bae_plugin::advice`]: what and how to
    /// mend it).
    Rules(String),
    /// On the way here.
    Fetching(bae_update::Problem),
    /// The address of something BAE cannot install from. (Empty: it has a password in it.)
    Address(String),
    /// GitHub has no such repository or release for everybody.
    NotOnGitHub(String),
    /// Nothing was released there yet.
    NoRelease(String),
    /// On the way from there.
    GitHub(bae_update::Problem),
    /// A tag that names another version than the plug-in does.
    Tag(String, String),
    /// The package of a release is not what the release says it is.
    NotAsNoted,
    /// What the package says of itself is for a newer BAE.
    NewerPackage,
    /// It is in the market, and is had there.
    InTheMarket(String),
    /// It is installed from somewhere else. (Empty: from a file.)
    FromElsewhere(String, String),
    /// Nobody is to install it any more.
    Withdrawn(Box<Words>),
    /// The repository is somebody else's by now.
    Moved(Repository, Repository),
    /// Another BAE is installing something.
    Busy,
    NoSpace,
    NoPermission(PathBuf),
    Other(String),
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Problem::NoSpace,
            io::ErrorKind::PermissionDenied => Problem::NoPermission(PathBuf::new()),
            _ => Problem::Other(error.to_string()),
        }
    }
}

impl Problem {
    /// The same with the folder nothing could be written into.
    pub(crate) fn at(self, folder: &std::path::Path) -> Self {
        match self {
            Problem::NoPermission(at) if at.as_os_str().is_empty() => {
                Problem::NoPermission(folder.to_owned())
            }
            other => other,
        }
    }

    /// What is wrong with a package that does not load.
    pub(crate) fn unloadable(all: Vec<Diagnostic>) -> Self {
        match all.iter().find_map(|d| d.newer.clone()) {
            Some(needs) if needs.is_empty() => Problem::NewerPackage,
            Some(needs) => Problem::Misfit(Misfit::Version(needs)),
            None => Problem::Invalid(all),
        }
    }

    /// For programs and agents.
    pub fn code(&self) -> &'static str {
        match self {
            Problem::NotAPackage => "not_a_plugin",
            Problem::Unreadable(_) => "unreadable",
            Problem::File(_) => "file_not_allowed",
            Problem::Name(_) => "bad_file_name",
            Problem::TooLarge => "too_large",
            Problem::Invalid(_) => "invalid",
            Problem::Loops(_) => "loop_without_limit",
            Problem::Misfit(_) => "not_for_this_bae",
            Problem::Reserved(_) => "reserved_id",
            Problem::Native => "native_not_supported",
            Problem::Approval(_) => "approval_required",
            Problem::NotInstalled(_) => "not_installed",
            Problem::NothingBefore(_) => "nothing_before",
            Problem::ByHand(_) => "put_there_by_hand",
            Problem::NoCatalog => "no_catalog",
            Problem::NotInCatalog(_) => "not_in_catalog",
            Problem::NotSigned | Problem::Catalog(_) => "bad_catalog",
            Problem::NewerCatalog => "catalog_needs_newer_bae",
            Problem::Listing(_) => "not_complete",
            Problem::Rules(_) => "against_the_rules",
            Problem::Fetching(bae_update::Problem::Damaged) => "damaged",
            Problem::Fetching(bae_update::Problem::Stopped) => "stopped",
            Problem::Fetching(_) | Problem::GitHub(_) => "no_connection",
            Problem::Address(_) => "bad_address",
            Problem::NotOnGitHub(_) => "not_on_github",
            Problem::NoRelease(_) => "no_release",
            Problem::Tag(..) => "tag_is_not_the_version",
            Problem::NotAsNoted => "damaged",
            Problem::NewerPackage => "package_needs_newer_bae",
            Problem::InTheMarket(_) => "in_the_market",
            Problem::FromElsewhere(..) => "installed_from_elsewhere",
            Problem::Withdrawn(_) => "withdrawn",
            Problem::Moved(..) => "repository_moved",
            Problem::Busy => "busy",
            Problem::NoSpace => "no_space",
            Problem::NoPermission(_) => "no_permission",
            Problem::Other(_) => "failed",
        }
    }

    /// Whether the package is at fault, whatever computer it is on.
    pub fn of_the_package(&self) -> bool {
        matches!(
            self,
            Problem::NotAPackage
                | Problem::Unreadable(_)
                | Problem::File(_)
                | Problem::Name(_)
                | Problem::TooLarge
                | Problem::Invalid(_)
                | Problem::Loops(_)
                | Problem::Reserved(_)
                | Problem::Listing(_)
                | Problem::Rules(_)
                | Problem::Tag(..)
                | Problem::NotAsNoted
        )
    }

    pub fn sentence(&self) -> String {
        let with = |text: &str, what: &str| tr(text).replace("{what}", what);
        let path = |p: &PathBuf| p.display().to_string();
        match self {
            Problem::NotAPackage => tr("This is not a BAE plug-in: there is no bae-plugin.toml in it.").into(),
            Problem::Unreadable(why) => with("The file cannot be read: {what}", why),
            Problem::File(name) => with("Not installed: “{what}” in it is a kind of file no plug-in may have.", name),
            Problem::Name(name) => with("Not installed: not every system can have a file named “{what}”.", name),
            Problem::TooLarge => tr("Not installed: it is larger than a plug-in may be.").into(),
            Problem::Invalid(all) => {
                let first = all.first().map(ToString::to_string).unwrap_or_default();
                with("Not installed: the plug-in does not load. For its author: {what}", &first)
            }
            Problem::Loops(all) => {
                let first = all.first().map(ToString::to_string).unwrap_or_default();
                with("Not installed: an effect of it could go round and round without end, and take the graphics card with it. For its author: {what}", &first)
            }
            Problem::Misfit(Misfit::Version(needs)) => {
                // (`>=0.3.0`, and nothing else, is what nearly all of them say.)
                let least = needs.strip_prefix(">=").map(str::trim).filter(|v| !v.contains(','));
                let needs = match least {
                    Some(least) => with("Not installed: it needs BAE {what} or newer.", least),
                    None => with("Not installed: it is for BAE {what}.", needs),
                };
                needs + &with(" This is {what}.", bae_platform::VERSION)
            }
            Problem::Misfit(Misfit::Platform(needs)) => with("Not installed: it is only for {what}.", needs),
            Problem::Reserved(id) => with("Not installed: “{what}” is an id of BAE's own.", id),
            Problem::Native => tr("Not installed: it is a program of its own (native code), and BAE installs none yet.").into(),
            Problem::Approval(_) => tr("Not installed: it carries code, so you have to approve it first.").into(),
            Problem::NotInstalled(id) => with("“{what}” is not installed.", id),
            Problem::NothingBefore(id) => with("There is no version of “{what}” to go back to.", id),
            Problem::ByHand(folder) => with("Somebody put this plug-in there by hand, BAE does not delete it: {what}", &path(folder)),
            Problem::NoCatalog => tr("The plug-in market is not there right now. Try again later.").into(),
            Problem::NotInCatalog(id) => with("The plug-in market has no “{what}” for this BAE.", id),
            Problem::NotSigned => tr("The list of the plug-in market is not the real one. It was not used.").into(),
            Problem::Catalog(why) => with("The list of the plug-in market cannot be read: {what}", why),
            Problem::NewerCatalog => tr("The plug-in market needs a newer BAE. Update BAE first.").into(),
            Problem::Rules(what) => with("Not listed. {what}", what),
            Problem::Listing(what) => with("For the plug-in market the package still needs: {what}", what),
            Problem::Fetching(bae_update::Problem::Damaged) => tr("Not installed: what was downloaded is not what the plug-in market has. It was deleted.").into(),
            Problem::Fetching(bae_update::Problem::Stopped) => tr("The download was stopped.").into(),
            Problem::Fetching(bae_update::Problem::NoConnection(why)) => with("The plug-in market does not answer. {what}", why).trim_end().to_owned(),
            Problem::Fetching(bae_update::Problem::NoSpace) => tr("There is not enough disk space.").into(),
            Problem::Fetching(bae_update::Problem::NoPackage) => tr("The file is not there any more. Look again later.").into(),
            Problem::Fetching(other) => with("It did not work: {what}", &format!("{other:?}")),
            Problem::Address(url) if url.is_empty() => tr("An address with a name or a password in it is not taken. Only public repositories can be installed from, without signing in.").into(),
            Problem::Address(url) => with("BAE installs only from repositories on github.com: owner/repository. This is not one: {what}", url),
            Problem::NotOnGitHub(what) => with("GitHub has no {what} that everybody can see. Is the name right, is the repository public, is there such a version?", what),
            Problem::NoRelease(what) => with("Nothing was released in {what} yet, so there is nothing to install.", what),
            Problem::GitHub(bae_update::Problem::Stopped) => tr("The download was stopped.").into(),
            Problem::GitHub(bae_update::Problem::NoSpace) => tr("There is not enough disk space.").into(),
            Problem::GitHub(bae_update::Problem::NoConnection(why)) => with("GitHub does not answer. {what}", why).trim_end().to_owned(),
            Problem::GitHub(bae_update::Problem::NoPackage) => tr("Not installed: the release says there is a package, and there is none.").into(),
            Problem::GitHub(other) => with("It did not work: {what}", &format!("{other:?}")),
            Problem::Tag(tag, version) => with("Not installed: the release is called {what}", tag) + &with(", the plug-in in it says it is {what}. Its author has to mend that.", version),
            Problem::NotAsNoted => tr("Not installed: the package is not what its release says it is. It was deleted.").into(),
            Problem::NewerPackage => tr("Not installed: the plug-in is for a newer BAE. Update BAE first.").into(),
            Problem::InTheMarket(id) => with("Not installed: “{what}” is in the plug-in market. Install it from there.", id),
            Problem::FromElsewhere(id, from) => {
                let from = if from.is_empty() { tr("a file") } else { from };
                with("Not installed: “{what}” is installed already, from ", id) + from + tr(". Remove that one first.")
            }
            Problem::Withdrawn(why) => with("Not installed: it was withdrawn. {what}", why.get()),
            Problem::Moved(from, to) => with("Its repository was {what}", &from.to_string()) + &with(" and is {what} now: somebody else's. It is not updated from there unless you want it.", &to.to_string()),
            Problem::Busy => tr("Another BAE is installing something. Try again in a moment.").into(),
            Problem::NoSpace => tr("There is not enough disk space.").into(),
            Problem::NoPermission(folder) => with("BAE may not write into this folder: {what}", &path(folder)),
            Problem::Other(why) => with("It did not work: {what}", why),
        }
    }
}
