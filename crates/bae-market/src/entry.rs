//! What an author hands in: a package as the catalog lists it (`bae plugin release-entry`), one
//! file for each plug-in in `market/entries`, its pictures in `market/pictures`.

use std::fs;
use std::path::{Path, PathBuf};

use bae_model::ColdSort as _;
use bae_plugin::{PluginManifest, advice};
use bae_update::signature::measure;

use crate::catalog::{Author, Kind, Listing, MOST_SHELVES, Remote, Shelf, Words};
use crate::github::Address;
use crate::{Level, Problem, Staged, files};

/// Where the files of one plug-in go, in the folder of the market.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub file: PathBuf,
    pub listing: Listing,
}

fn kind(manifest: &PluginManifest) -> Kind {
    match () {
        () if Level::of(manifest) != Level::Content => Kind::Script,
        () if !manifest.effects.is_empty() => Kind::Effect,
        () if !manifest.templates.is_empty() => Kind::Template,
        () => Kind::Preset,
    }
}

/// What the catalog needs and the package does not say.
fn missing(what: &str) -> Problem {
    Problem::Listing(what.to_owned())
}

/// Lists `package`, which is what `staged` was unpacked from, in the market's folder `market`.
/// `url` is where the package can be downloaded; without one it is copied into the folder. Is it
/// in a release on GitHub and `follow` set, the versions after it are taken from there.
/// `today` is `2026-12-28`. A version that is listed already is written anew. `shelves`: where it
/// is listed; none given are those it has, or what its manifest says.
pub fn enter(
    staged: &Staged,
    package: &Path,
    url: Option<&str>,
    follow: bool,
    shelves: &[Shelf],
    market: &Path,
    today: &str,
) -> Result<Entry, Problem> {
    staged.fits_catalog()?;
    let (manifest, locale) = (staged.manifest(), &staged.package.locale);
    let (plugin, id) = (&manifest.plugin, staged.id());
    let about = manifest.market.as_ref();
    let about = about.ok_or_else(|| missing("[market]"))?;
    let words = |en: &str, path: &[&str]| Words::new(en, locale.all(path));
    let (size, sha256) = measure(package)?;
    let follow = match url {
        Some(url) if follow && url.contains("/releases/download/") => {
            Address::parse(url)?.map(|address| address.repository)
        }
        _ => None,
    };
    let url = match url {
        Some(url) if url.starts_with("https://") => url.to_owned(),
        Some(_) => return Err(missing("an address that begins with https://")),
        None => {
            let name = format!("{id}-{}.{}", plugin.version, crate::pack::EXTENSION);
            let folder = market.join("packages");
            fs::create_dir_all(&folder)?;
            fs::copy(package, folder.join(&name))?;
            format!("packages/{name}")
        }
    };
    let picture = |path: &String| -> Result<Remote, Problem> {
        let file = path
            .split('/')
            .fold(staged.folder().to_owned(), |p, s| p.join(s));
        let (size, sha256) = measure(&file)?;
        if size > advice::LARGEST_PICTURE {
            return Err(missing(&format!("{path} with at most 400 KB")));
        }
        let ext = path.rsplit_once('.').map_or("", |(_, ext)| ext);
        // (By what is in it: a new picture is another file, wherever it is kept.)
        let name = format!("{id}-{}.{ext}", &sha256[..8]);
        let folder = market.join("pictures");
        fs::create_dir_all(&folder)?;
        fs::copy(&file, folder.join(&name))?;
        Ok(Remote {
            url: format!("pictures/{name}"),
            size,
            sha256,
        })
    };
    let author = plugin.authors.first();
    let author = author.ok_or_else(|| missing("authors"))?;
    let release = crate::pack::release(staged, Remote { url, size, sha256 }, today);
    let file = market.join("entries").join(format!("{id}.json"));
    let listed = match fs::read(&file) {
        Ok(text) => {
            let read = crate::from_json::<Listing>(&text);
            Some(read.map_err(|e| Problem::Catalog(format!("{}: {e}", file.display())))?)
        }
        Err(_) => None,
    };
    let (before, had, sealed, site) = listed.map_or_else(Default::default, |l| {
        (l.versions, l.shelves, l.sealed, l.site)
    });
    let shelves = match shelves {
        [] if had.is_empty() => {
            let places = manifest.shelves().into_iter().take(MOST_SHELVES);
            places
                .map(|(kind, category)| Shelf::new(kind, category.as_deref()))
                .collect()
        }
        [] => had,
        given => given.to_vec(),
    };
    if shelves.len() > MOST_SHELVES {
        return Err(missing(&format!("at most {MOST_SHELVES} --shelf")));
    }
    let mut versions = vec![release];
    versions.extend(before.into_iter().filter(|r| r.version != plugin.version));
    versions.cold_sort_by(|a, b| b.version.cmp(&a.version));
    let listing = Listing {
        id: id.to_owned(),
        kind: kind(manifest),
        name: words(&plugin.name, &["plugin", "name"]),
        summary: words(&plugin.description, &["plugin", "description"]),
        about: words(&about.about, &["market", "about"]),
        author: Author {
            // (Without the address: it is on every page of the catalog.)
            name: author.split('<').next().unwrap_or(author).trim().to_owned(),
            url: plugin.homepage.clone(),
        },
        license: plugin.license.clone().ok_or_else(|| missing("license"))?,
        repository: about.repository.clone(),
        category: about.category.clone(),
        shelves,
        sealed,
        site,
        tags: tags(about, locale),
        cover: Some(picture(
            about.cover.as_ref().ok_or_else(|| missing("cover"))?,
        )?),
        screenshots: about
            .screenshots
            .iter()
            .map(picture)
            .collect::<Result<_, _>>()?,
        follow,
        versions,
    };
    if listing.summary.is_empty() {
        return Err(missing("description"));
    }
    let advice = advice::advise(&staged.package);
    if let Some(advice) = advice.into_iter().find(|advice| advice.for_market) {
        return Err(Problem::Rules(advice.text));
    }
    fs::create_dir_all(market.join("entries"))?;
    let mut text = serde_json::to_vec_pretty(&listing).map_err(std::io::Error::other)?;
    text.push(b'\n');
    fs::write(&file, text)?;
    Ok(Entry { file, listing })
}

/// The words it is found by, of both languages.
fn tags(
    about: &bae_plugin::manifest::MarketInfo,
    locale: &bae_plugin::locale::Locale,
) -> Vec<String> {
    let mut tags = about.tags.clone();
    tags.extend(locale.list(&["market", "tags"]));
    tags
}

impl Staged {
    /// Whether it may be in a catalog, whatever BAE this one is.
    fn fits_catalog(&self) -> Result<(), Problem> {
        match self.fits() {
            Err(Problem::Misfit(_)) | Ok(()) => {}
            Err(problem) => return Err(problem),
        }
        // (`files::list` looked at the rest.)
        let mut names = self.files.iter().map(|(name, _)| name);
        let license = names.any(|name| bae_plugin::contents::is_license(name));
        if !license {
            return Err(missing("LICENSE"));
        }
        debug_assert!(self.size <= files::MOST_BYTES);
        Ok(())
    }
}
