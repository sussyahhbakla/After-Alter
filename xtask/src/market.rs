//! `cargo xtask market`: makes the catalog of the plug-in market and signs it
//! (docs/spec/plugin-market.md). BAE reads it from the branch `market-catalog`, where [`publish`] puts it.

mod publish;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail, ensure};
use serde_json::{Value, json};

use crate::sign;
use crate::sign::signature::{Statement, measure, public_key, to_hex};

/// The keys BAE has for it.
const KEYS: &str = include_str!("../../crates/bae-market/src/market.rs");
const KEY: &str = ".config/bae-release/market-ed25519";
/// As in `bae_market::catalog`.
const PRODUCT: &str = "BAE-MARKET";
const FILE: &str = "catalog.json";

const USAGE: &str = "\
Usage: cargo xtask market --publish [--look] [--bae <program>] [--remote <name>] [--key <file>]
       cargo xtask market --check [--dir <folder>]
       cargo xtask market [--dir <folder>] [--key <file>]

--publish  what is listed on `dev`, and the new versions GitHub's job found, are the catalog on
           the branch `market-catalog`: every new version is downloaded and looked at again, by a
           BAE of 0.2.7 or later (/Applications/BAE.app without --bae), none is installed. What
           carries code becomes a pull request. Stops if the branch has another catalog than the
           one that was pushed from here. With --look nothing is pushed
--check    the entries in the folder, and that the files beside them are theirs
otherwise  <folder>/catalog.signed from what is in it, to try it

Signed with ~/.config/bae-release/market-ed25519 or the --key, and only when something is new.
";

pub fn run(args: Vec<String>) -> Result<()> {
    let (mut key, mut check, mut dir) = (None, false, PathBuf::from("market"));
    let (mut publish, mut only_look) = (false, false);
    let mut bae = PathBuf::from("/Applications/BAE.app/Contents/MacOS/bae");
    let mut remote = "origin".to_owned();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(());
            }
            "--check" => check = true,
            "--publish" => publish = true,
            "--look" => only_look = true,
            "--bae" => bae = args.next().context("--bae needs a program")?.into(),
            "--remote" => remote = args.next().context("--remote needs a name")?,
            "--key" => key = Some(PathBuf::from(args.next().context("--key needs a file")?)),
            "--dir" => dir = args.next().context("--dir needs a folder")?.into(),
            other => bail!("unknown option `{other}`\n\n{USAGE}"),
        }
    }
    if publish {
        return publish::run(&publish::Options {
            key,
            bae,
            remote,
            only_look,
        });
    }
    let plugins = entries(&dir)?;
    let withdrawn = read_withdrawn(&dir)?;
    let groups = read_groups(&dir, &plugins)?;
    println!("{} plug-ins", plugins.len());
    if check {
        return Ok(());
    }
    let to = dir.join("catalog.signed");
    let before = fs::read_to_string(&to).ok().and_then(|text| read(&text));
    if let Some(text) = compose(before.as_ref(), groups, plugins, withdrawn, key.as_deref())? {
        fs::write(&to, text)?;
        println!("{}", to.display());
    }
    Ok(())
}

fn read_withdrawn(dir: &Path) -> Result<Value> {
    match fs::read(dir.join("withdrawn.json")) {
        Ok(text) => serde_json::from_slice(&text).context("withdrawn.json"),
        Err(_) => Ok(json!({})),
    }
}

/// The kinds and categories (`kinds.json`), and that every plug-in is listed where there are any.
fn read_groups(dir: &Path, plugins: &[Value]) -> Result<Value> {
    let Ok(text) = fs::read(dir.join("kinds.json")) else {
        return Ok(json!([]));
    };
    let groups: Value = serde_json::from_slice(&text).context("kinds.json")?;
    let mut there = BTreeSet::new();
    let array = |value: &Value| value.as_array().cloned().unwrap_or_default();
    for kind in array(&groups)
        .iter()
        .flat_map(|group| array(&group["kinds"]))
    {
        let id = kind["id"]
            .as_str()
            .context("kinds.json: a kind without an id")?;
        there.insert(id.to_owned());
        for category in array(&kind["categories"]) {
            let category = category["id"].as_str().context("kinds.json: no id")?;
            there.insert(format!("{id}/{category}"));
        }
    }
    for plugin in plugins {
        let shelves = array(&plugin["shelves"]);
        ensure!(
            shelves.len() <= 4,
            "{}: it is listed at more than 4 places",
            plugin["id"]
        );
        for shelf in &shelves {
            ensure!(
                shelf.as_str().is_some_and(|shelf| there.contains(shelf)),
                "{}: there is no place {shelf} (market/kinds.json)",
                plugin["id"]
            );
        }
    }
    Ok(groups)
}

fn same(before: &Value, groups: &Value, plugins: &Value, withdrawn: &Value) -> bool {
    // (`null` in a catalog from before there were any.)
    before["groups"].as_array().map_or(&[][..], Vec::as_slice)
        == groups.as_array().map_or(&[][..], Vec::as_slice)
        && before["plugins"] == *plugins
        && before["withdrawn"] == *withdrawn
}

/// The signed catalog that follows `before`. `None`: it would be the same.
fn compose(
    before: Option<&(u64, Value)>,
    groups: Value,
    plugins: Vec<Value>,
    withdrawn: Value,
    key: Option<&Path>,
) -> Result<Option<String>> {
    let plugins = Value::from(plugins);
    if let Some((number, _)) = before.filter(|(_, b)| same(b, &groups, &plugins, &withdrawn)) {
        println!("nothing new since number {number}");
        return Ok(None);
    }
    let number = before.map_or(1, |(n, _)| n + 1);
    let catalog = json!({
        "format": 1,
        "number": number,
        "published": today()?,
        "groups": groups,
        "plugins": plugins,
        "withdrawn": withdrawn,
    });
    let key = match key {
        Some(key) => key.to_owned(),
        None => PathBuf::from(std::env::var_os("HOME").context("no home folder: name the --key")?)
            .join(KEY),
    };
    let seed = sign::read(&key)?;
    let public = to_hex(&public_key(seed));
    let trying = std::env::var("BAE_MARKET_KEY").unwrap_or_default();
    ensure!(
        KEYS.contains(&format!("\"{public}\"")) || public == trying,
        "BAE does not know this key: put {public} into crates/bae-market/src/market.rs, or name the right --key"
    );
    println!("number {number}");
    signed(&(serde_json::to_string(&catalog)? + "\n"), number, seed).map(Some)
}

/// `json` after a signed statement of it (`bae_market::Catalog::read`).
fn signed(json: &str, number: u64, seed: [u8; 32]) -> Result<String> {
    let body = tempfile::NamedTempFile::new()?;
    fs::write(body.path(), json)?;
    let (size, sha256) = measure(body.path())?;
    let statement = Statement {
        product: PRODUCT.into(),
        version: number.to_string(),
        file: FILE.into(),
        size,
        sha256,
    };
    Ok(statement.sign(seed) + json)
}

/// The number and the catalog in what was published before.
pub(crate) fn read(text: &str) -> Option<(u64, Value)> {
    let json = &text[text.find("\n{")? + 1..];
    let catalog: Value = serde_json::from_str(json).ok()?;
    Some((catalog["number"].as_u64()?, catalog))
}

/// Every entry, by id, looked at. A version of which nobody says how it was looked at was read
/// by whoever merged it.
fn entries(dir: &Path) -> Result<Vec<Value>> {
    let folder = dir.join("entries");
    let mut files: Vec<_> = (fs::read_dir(&folder)
        .with_context(|| folder.display().to_string())?)
    .map(|e| Ok(e?.path()))
    .collect::<Result<_>>()?;
    files.retain(|f| f.extension().is_some_and(|e| e == "json"));
    files.sort();
    let mut names = BTreeMap::new();
    let mut all = Vec::new();
    for file in files {
        let shown = file.display().to_string();
        let mut entry: Value =
            serde_json::from_slice(&fs::read(&file)?).with_context(|| shown.clone())?;
        for version in entry["versions"].as_array_mut().into_iter().flatten() {
            if let Some(version) = version.as_object_mut() {
                let review = version.entry("review");
                review.or_insert_with(|| "person".into());
            }
        }
        let id = entry["id"]
            .as_str()
            .with_context(|| format!("{shown}: no id"))?;
        ensure!(
            file.file_stem().is_some_and(|s| s == id),
            "{shown} is about {id}: the file has to be called {id}.json"
        );
        // (In every language it has a name in: people search in all of them.)
        let called = entry["name"]
            .as_object()
            .into_iter()
            .flat_map(|all| all.values());
        for name in called.filter_map(Value::as_str) {
            let other = names.insert(name.to_lowercase(), id.to_owned());
            if let Some(other) = other.filter(|o| o != id) {
                bail!("{shown}: {other} is called “{name}”, too");
            }
        }
        let versions = entry["versions"].as_array();
        let versions = versions.with_context(|| format!("{shown}: no versions"))?;
        // (One that is had from its own page only has none.)
        ensure!(
            !versions.is_empty() || entry["site"].is_string(),
            "{shown}: no versions"
        );
        let pictures = (entry.get("cover").into_iter())
            .chain(entry["screenshots"].as_array().into_iter().flatten());
        for remote in versions.iter().map(|v| &v["package"]).chain(pictures) {
            here(dir, remote).with_context(|| shown.clone())?;
        }
        all.push(entry);
    }
    Ok(all)
}

/// That a file kept in the folder is the one the entry speaks of.
pub(crate) fn here(dir: &Path, remote: &Value) -> Result<()> {
    let url = remote["url"].as_str().context("a file without a url")?;
    if url.starts_with("https://") {
        return Ok(());
    }
    ensure!(
        !url.contains("..") && !url.contains(':') && !url.starts_with('/'),
        "{url}: neither https nor in the folder of the market"
    );
    let (size, sha256) = measure(&dir.join(url)).with_context(|| url.to_owned())?;
    ensure!(
        remote["size"].as_u64() == Some(size) && remote["sha256"].as_str() == Some(&sha256),
        "{url} is another file than the entry says"
    );
    Ok(())
}

fn today() -> Result<String> {
    let said = std::process::Command::new("date")
        .args(["-u", "+%Y-%m-%d"])
        .output()?;
    Ok(String::from_utf8(said.stdout)?.trim().to_owned())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_catalog_is_made_once_for_what_is_new() {
        let folder = tempfile::tempdir().unwrap();
        let (dir, key) = (folder.path().join("market"), folder.path().join("key"));
        fs::create_dir_all(dir.join("entries")).unwrap();
        fs::create_dir_all(dir.join("packages")).unwrap();
        fs::write(dir.join("packages/a.baeplugin"), "a package").unwrap();
        let (size, sha256) = measure(&dir.join("packages/a.baeplugin")).unwrap();
        let entry = |id: &str, name: &str, sha256: &str| {
            let package = json!({"url": "packages/a.baeplugin", "size": size, "sha256": sha256});
            let entry = json!({"id": id, "name": {"en": name}, "versions": [{"package": package}]});
            fs::write(dir.join(format!("entries/{id}.json")), entry.to_string()).unwrap();
        };
        entry("org.test.a", "Dots", &sha256);
        sign::key(vec!["--key".into(), key.to_str().unwrap().into()]).unwrap();
        let options = |more: &[&str]| -> Vec<String> {
            let dir = [
                "--dir",
                dir.to_str().unwrap(),
                "--key",
                key.to_str().unwrap(),
            ];
            dir.iter().chain(more).map(|s| (*s).to_owned()).collect()
        };
        // (Nobody has this key.)
        let refused = run(options(&[])).unwrap_err().to_string();
        assert!(refused.contains("does not know this key"), "{refused}");
        run(options(&["--check"])).unwrap();
        let seed = sign::read(&key).unwrap();
        let text = signed("{\"number\":4,\"plugins\":[]}\n", 4, seed).unwrap();
        let statement =
            Statement::read(&text[..text.find("\n{").unwrap() + 1], &[public_key(seed)]);
        assert_eq!(statement.unwrap().version, "4");
        assert_eq!(read(&text).unwrap().0, 4);
        // It is listed only where there is a place.
        let kinds =
            json!([{"id": "g", "kinds": [{"id": "effect", "categories": [{"id": "stylize"}]}]}]);
        fs::write(dir.join("kinds.json"), kinds.to_string()).unwrap();
        let places = |shelves: Value| read_groups(&dir, &[json!({"id": "a", "shelves": shelves})]);
        assert_eq!(places(json!(["effect/stylize", "effect"])).unwrap(), kinds);
        assert!(places(json!(null)).is_ok());
        assert!(places(json!(["effect/later"])).is_err());
        assert!(places(json!(vec!["effect"; 5])).is_err());
        // Another file than the entry says, another name than the id, the same name twice.
        entry("org.test.a", "Dots", "00");
        assert!(run(options(&["--check"])).is_err());
        entry("org.test.a", "Dots", &sha256);
        entry("org.test.b", "dots", &sha256);
        let twice = run(options(&["--check"])).unwrap_err().to_string();
        assert!(twice.contains("org.test.a is called"), "{twice}");
    }
}
