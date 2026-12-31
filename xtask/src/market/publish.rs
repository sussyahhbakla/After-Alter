//! `cargo xtask market --publish`: makes what `dev` lists and what GitHub's job found
//! (`.github/workflows/market-follow.yml`) the catalog on the branch `market-catalog`, which BAE reads.
//!
//! The job is not believed. A version it found is downloaded here again and entered again from
//! the package alone, and only where the result is the job's to the letter is it signed. Nothing
//! of a package is installed or run for that: `bae plugin release-entry` unpacks it, reads its
//! manifest and counts its files.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, bail, ensure};
use serde_json::Value;

use super::{compose, entries, here, read, read_groups, read_withdrawn, same, today};
use crate::sign::signature::measure;

/// What was pushed the last time, beside the key.
const LAST: &str = ".config/bae-release/market-last.signed";
/// (Not `market`: git has no branch of that name beside `market/new-…`.)
const BRANCH: &str = "market-catalog";
const LARGEST: &str = "67108864";
/// What only a person changes in an entry: another one waits for them.
const FIXED: [&str; 5] = ["id", "kind", "license", "name", "category"];

pub struct Options {
    pub key: Option<PathBuf>,
    pub bae: PathBuf,
    pub remote: String,
    /// Everything but the push and the pull requests.
    pub only_look: bool,
}

pub fn run(options: &Options) -> Result<()> {
    // (GitHub's job may push in between: then all of it once more.)
    for _ in 0..3 {
        if attempt(options)? {
            return Ok(());
        }
        println!("something else was pushed meanwhile: again");
    }
    bail!("the branch {BRANCH} changes all the time")
}

fn attempt(options: &Options) -> Result<bool> {
    let remote = options.remote.as_str();
    let folder = tempfile::tempdir()?;
    let (dev, out) = (folder.path().join("dev"), folder.path().join("out"));
    git(&["fetch", "--quiet", remote, "dev"])?;
    unpack("FETCH_HEAD:market", &dev)?;
    let there = git(&["ls-remote", remote, &format!("refs/heads/{BRANCH}")])?;
    let there = there.split_whitespace().next().map(str::to_owned);
    match &there {
        Some(commit) => {
            git(&["fetch", "--quiet", remote, commit])?;
            unpack(commit, &out)?;
        }
        None => fs::create_dir_all(&out)?,
    }
    let home = PathBuf::from(std::env::var_os("HOME").context("no home folder")?);
    let last = home.join(LAST);
    let note = last.with_extension("next");
    let before = known(&[&last, &note], &out.join("catalog.signed"))?;

    let mut listed = Vec::new();
    let mut found = 0;
    for ours in entries(&dev)? {
        let id = ours["id"].as_str().context("an entry without an id")?;
        let file = out.join("entries").join(format!("{id}.json"));
        let served = fs::read(&file).ok();
        let served = served.and_then(|text| serde_json::from_slice::<Value>(&text).ok());
        let signed = before.as_ref().and_then(|(_, c)| listing(c, id));
        let (entry, new) = merge(&ours, served.as_ref(), signed, |served, version, entry| {
            let work = tempfile::tempdir()?;
            let again = enter(options, served, version, entry, work.path())?;
            check(&again, served, version, &ours, &out)
        });
        for (version, done) in new {
            match done {
                Ok(()) => found += 1,
                Err(why) => println!("{id} {version} is not taken: {why:#}"),
            }
        }
        listed.push(entry);
    }
    // (One that `dev` has no more is not served any more.)
    let _ = fs::remove_dir_all(out.join("entries"));
    for entry in &listed {
        put(&dev, &out, entry)?;
    }
    println!(
        "{} plug-ins, {found} new versions from repositories",
        listed.len()
    );

    let withdrawn = read_withdrawn(&dev)?;
    let groups = read_groups(&dev, &listed)?;
    if options.only_look {
        // (Nothing is signed: the key is not needed.)
        let listed = Value::from(listed);
        let old = before.is_some_and(|(_, before)| same(&before, &groups, &listed, &withdrawn));
        println!(
            "{}",
            if old {
                "nothing new"
            } else {
                "there is something to publish"
            }
        );
        return Ok(true);
    }
    let text = compose(
        before.as_ref(),
        groups,
        listed,
        withdrawn,
        options.key.as_deref(),
    )?;
    if let Some(text) = &text {
        fs::write(out.join("catalog.signed"), text)?;
        // (Written down before it is pushed: whatever ends this in between, it is known as ours.)
        fs::create_dir_all(last.parent().context("no folder")?)?;
        fs::write(&note, text)?;
    }
    // (Without a new one, too: what was not taken goes, and is not looked at every hour.)
    if !push(&out, remote, there.as_deref())? {
        return Ok(false);
    }
    if text.is_some() {
        fs::rename(&note, &last)?;
        println!("published on the branch {BRANCH}");
    }
    waiting(options, &dev, &out)?;
    Ok(true)
}

/// The catalog that is out there. It has to be the one that was pushed from here, or was about to
/// be: one of `ours`.
fn known(ours: &[&Path], theirs: &Path) -> Result<Option<(u64, Value)>> {
    let read_text = |path: &Path| fs::read_to_string(path).ok();
    let pushed = read_text(ours[0]);
    match read_text(theirs) {
        // (Nothing was ever pushed, or did not get there.)
        None if pushed.is_none() => Ok(None),
        Some(theirs) if ours.iter().any(|o| read_text(o).as_ref() == Some(&theirs)) => {
            let known = read(&theirs).context("the last catalog cannot be read")?;
            Ok(Some(known))
        }
        _ => bail!(
            "the catalog on the branch {BRANCH} is not the one that was published from this computer{}. \
             Nothing was signed. Somebody has to look at it.",
            if pushed.is_none() {
                " (nothing was, as far as it knows)"
            } else {
                ""
            }
        ),
    }
}

fn listing<'a>(catalog: &'a Value, id: &str) -> Option<&'a Value> {
    let all = catalog["plugins"].as_array()?;
    all.iter().find(|p| p["id"].as_str() == Some(id))
}

fn versions(entry: &Value) -> &[Value] {
    entry["versions"].as_array().map_or(&[], Vec::as_slice)
}

fn version_in<'a>(entry: &'a Value, version: &str) -> Option<&'a Value> {
    versions(entry)
        .iter()
        .find(|v| v["version"].as_str() == Some(version))
}

type Looked = Vec<(String, Result<()>)>;

/// `ours`, which people read, with the versions the job found (`served`). One that is in
/// `before`, the last catalog, was looked at then; another is by `look`, given the entry as it is
/// without it.
fn merge(
    ours: &Value,
    served: Option<&Value>,
    before: Option<&Value>,
    look: impl Fn(&Value, &Value, &Value) -> Result<()>,
) -> (Value, Looked) {
    let mut entry = ours.clone();
    let mut looked = Looked::new();
    let mut found: Vec<&Value> = (served.map_or(&[][..], versions).iter())
        .filter(|v| {
            v["version"]
                .as_str()
                .is_some_and(|name| version_in(ours, name).is_none())
        })
        .collect();
    found.sort_by(|a, b| order(a, b));
    for version in found {
        let name = version["version"].as_str().unwrap_or_default();
        let served = served.expect("it has versions");
        let known = before.filter(|b| version_in(b, name) == Some(version));
        if known.is_none() {
            let done = look(served, version, &entry);
            let refused = done.is_err();
            looked.push((name.to_owned(), done));
            if refused {
                continue;
            }
        }
        let newest = versions(&entry)
            .iter()
            .all(|v| order(v, version) == Ordering::Less);
        // (What it says of itself is the newest version's, but for what only people change.)
        let words = known.unwrap_or(served);
        let is_words = |of: &Value| {
            versions(of)
                .iter()
                .all(|v| order(v, version) != Ordering::Greater)
        };
        if newest && is_words(words) {
            for key in ["summary", "about", "tags", "cover", "screenshots"] {
                match words.get(key) {
                    Some(value) => entry[key] = value.clone(),
                    None => {
                        entry.as_object_mut().map(|e| e.remove(key));
                    }
                }
            }
        }
        if let Some(all) = entry["versions"].as_array_mut() {
            all.push(version.clone());
            all.sort_by(|a, b| order(b, a));
        }
    }
    (entry, looked)
}

fn order(a: &Value, b: &Value) -> Ordering {
    let number = |v: &Value| {
        v["version"]
            .as_str()
            .and_then(|v| semver::Version::parse(v).ok())
    };
    number(a).cmp(&number(b))
}

/// Downloads the package of `version` and enters it anew after `entry`, in the empty folder
/// `work`. Nothing is installed.
fn enter(
    options: &Options,
    served: &Value,
    version: &Value,
    entry: &Value,
    work: &Path,
) -> Result<Value> {
    let id = served["id"].as_str().context("no id")?;
    let url = version["package"]["url"].as_str().context("no package")?;
    let follow = entry["follow"]
        .as_str()
        .context("its repository is not followed")?;
    let releases = format!("https://github.com/{follow}/releases/download/").to_lowercase();
    ensure!(
        url.to_lowercase().starts_with(&releases),
        "{url} is not in a release of {follow}"
    );
    let file = work.join("package.baeplugin");
    let done = Command::new("curl")
        .args(["-q", "--silent", "--show-error", "--fail", "--location"])
        .args([
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-time",
            "600",
        ])
        .args(["--max-filesize", LARGEST, "--output"])
        .arg(&file)
        .arg(url)
        .output()?;
    ensure!(
        done.status.success(),
        "{url}: {}",
        String::from_utf8_lossy(&done.stderr).trim()
    );
    let (size, sha256) = measure(&file)?;
    let is = &version["package"];
    ensure!(
        is["size"].as_u64() == Some(size) && is["sha256"].as_str() == Some(&sha256),
        "{url} is another file by now"
    );
    let market = work.join("market");
    fs::create_dir_all(market.join("entries"))?;
    let written = market.join("entries").join(format!("{id}.json"));
    fs::write(&written, serde_json::to_vec(entry)?)?;
    let done = Command::new(&options.bae)
        .args([
            "plugin",
            "release-entry",
            "--json",
            "--url",
            url,
            "--market",
        ])
        .args([&market, &file])
        .env("BAE_HOME", work.join("home"))
        .stdin(Stdio::null())
        .output()
        .with_context(|| {
            format!(
                "{}: a BAE of 0.2.7 or later is needed",
                options.bae.display()
            )
        })?;
    ensure!(
        done.status.success() && written.is_file(),
        "{}{}",
        String::from_utf8_lossy(&done.stdout).trim(),
        String::from_utf8_lossy(&done.stderr).trim()
    );
    // (Of another id it would be another file.)
    let again: Value = serde_json::from_slice(&fs::read(&written)?)?;
    for picture in pictures(&again) {
        here(&market, picture)?;
    }
    Ok(again)
}

fn pictures(entry: &Value) -> impl Iterator<Item = &Value> {
    let shots = entry["screenshots"].as_array().into_iter().flatten();
    entry.get("cover").into_iter().chain(shots)
}

/// Whether `version` may be listed without anybody reading it: `again` is what it is, `served`
/// what the job says it is, `ours` what a person last agreed to.
fn check(again: &Value, served: &Value, version: &Value, ours: &Value, out: &Path) -> Result<()> {
    let name = version["version"].as_str().context("no version")?;
    let mine = version_in(again, name).context("the package has another version or id")?;
    let day = version["published"].as_str().context("no day")?;
    let is_day = day.len() == 10 && day.bytes().all(|b| b.is_ascii_digit() || b == b'-');
    ensure!(is_day && day <= today()?.as_str(), "it is of {day}");
    ensure!(
        version["review"].as_str() == Some("machine"),
        "it says that somebody read it"
    );
    let mut same = mine.clone();
    same["published"] = version["published"].clone();
    same["review"] = version["review"].clone();
    ensure!(
        same == *version,
        "GitHub's job wrote something else than is in the package (it uses the newest released BAE: is this one older?)"
    );
    let asks = mine["permissions"]
        .as_array()
        .is_some_and(|p| !p.is_empty());
    ensure!(
        mine["level"].as_str() == Some("content") && !asks,
        "it carries code: somebody has to read it"
    );
    let newer = versions(again)
        .iter()
        .all(|v| order(v, mine) != Ordering::Greater);
    ensure!(newer, "there is a newer one already");
    for key in FIXED {
        ensure!(
            again[key] == ours[key],
            "`{key}` is another one: somebody has to look at it"
        );
    }
    // (Only the newest one's words are listed.)
    if versions(served)
        .iter()
        .all(|v| order(v, version) != Ordering::Greater)
    {
        for key in ["summary", "about", "tags", "cover", "screenshots"] {
            ensure!(
                again.get(key) == served.get(key),
                "GitHub's job wrote another `{key}`"
            );
        }
        for picture in pictures(served) {
            here(out, picture)?;
        }
    }
    Ok(())
}

/// Writes an entry into the folder that is served, and the files of ours it speaks of.
fn put(dev: &Path, out: &Path, entry: &Value) -> Result<()> {
    let id = entry["id"].as_str().context("no id")?;
    let packages = versions(entry).iter().map(|v| &v["package"]);
    for remote in pictures(entry).chain(packages) {
        let url = remote["url"]
            .as_str()
            .context("a file without an address")?;
        if url.starts_with("https://") || here(out, remote).is_ok() {
            continue;
        }
        here(dev, remote).with_context(|| id.to_owned())?;
        let to = out.join(url);
        fs::create_dir_all(to.parent().context("no folder")?)?;
        fs::copy(dev.join(url), to)?;
    }
    fs::create_dir_all(out.join("entries"))?;
    let mut text = serde_json::to_vec_pretty(entry)?;
    text.push(b'\n');
    fs::write(out.join("entries").join(format!("{id}.json")), text)?;
    Ok(())
}

/// `out` as the next commit of the branch, if it is not what is there. `false`: somebody else
/// pushed first.
fn push(out: &Path, remote: &str, parent: Option<&str>) -> Result<bool> {
    // (What the last entries had and these do not is not served any more.)
    let mut used = BTreeMap::new();
    for entry in entries(out)? {
        let packages = versions(&entry).iter().map(|v| v["package"].clone());
        for remote in pictures(&entry).cloned().chain(packages) {
            used.insert(remote["url"].as_str().unwrap_or_default().to_owned(), ());
        }
    }
    for folder in ["pictures", "packages"] {
        for file in fs::read_dir(out.join(folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = format!("{folder}/{}", file.file_name().to_string_lossy());
            if !used.contains_key(&name) {
                fs::remove_file(file.path())?;
            }
        }
    }
    let commit = commit(out, parent, "market: a new catalog")?;
    let tree = |commit: &str| git(&["rev-parse", &format!("{commit}^{{tree}}")]);
    if let Some(parent) = parent
        && tree(parent)? == tree(&commit)?
    {
        return Ok(true);
    }
    // (Not forced: a commit that does not follow the newest one is refused.)
    let done = Command::new("git")
        .args(["push", "--quiet", remote])
        .arg(format!("{commit}:refs/heads/{BRANCH}"))
        .output()?;
    let said = String::from_utf8_lossy(&done.stderr);
    match done.status.success() {
        true => Ok(true),
        false if said.contains("rejected") || said.contains("fetch first") => Ok(false),
        false => bail!("not pushed: {}", said.trim()),
    }
}

/// The files of `folder` as a commit, without touching what is checked out here.
fn commit(folder: &Path, parent: Option<&str>, message: &str) -> Result<String> {
    let index = tempfile::tempdir()?;
    let place = PathBuf::from(git(&["rev-parse", "--absolute-git-dir"])?);
    let git = |args: &[&str]| -> Result<String> {
        let mut command = Command::new("git");
        command
            .arg("--git-dir")
            .arg(&place)
            .arg("--work-tree")
            .arg(folder);
        command
            .args(args)
            .env("GIT_INDEX_FILE", index.path().join("index"));
        said(command.current_dir(folder))
    };
    let mut names: Vec<String> = (fs::read_dir(folder)?.flatten())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mut add = vec!["add", "--force", "--"];
    add.extend(names.iter().map(String::as_str));
    git(&add)?;
    let tree = git(&["write-tree"])?;
    let mut make = vec!["commit-tree", &tree, "-m", message];
    if let Some(parent) = parent {
        make.extend(["-p", parent]);
    }
    git(&make)
}

/// New versions that a person has to read: a pull request for each plug-in, once for a version.
/// What the job says of them is which there are, nothing else.
fn waiting(options: &Options, dev: &Path, out: &Path) -> Result<()> {
    let Ok(text) = fs::read(out.join("waiting.json")) else {
        return Ok(());
    };
    let all: BTreeMap<String, Value> = serde_json::from_slice(&text).context("waiting.json")?;
    let listed = entries(dev)?;
    for (id, version) in &all {
        let Some(ours) = listed.iter().find(|e| e["id"].as_str() == Some(id)) else {
            continue;
        };
        let name = version["version"].as_str().unwrap_or_default();
        if version_in(ours, name).is_some() {
            continue;
        }
        if let Err(why) = ask(options, ours, version, name) {
            println!("{id} {name}: no pull request: {why:#}");
        }
    }
    Ok(())
}

fn ask(options: &Options, ours: &Value, version: &Value, name: &str) -> Result<()> {
    let id = ours["id"].as_str().context("no id")?;
    let remote = options.remote.as_str();
    semver::Version::parse(name).context("not a version")?;
    let (branch, title) = (format!("market/new-{id}"), format!("market: {id} {name}"));
    let there = git(&["ls-remote", remote, &format!("refs/heads/{branch}")])?;
    if let Some(commit) = there.split_whitespace().next() {
        git(&["fetch", "--quiet", remote, commit])?;
        // (Asked already. Whoever closed that does not want it.)
        if git(&["log", "-1", "--format=%s", commit])? == title {
            return Ok(());
        }
    }
    let work = tempfile::tempdir()?;
    let again = enter(options, ours, version, ours, work.path())?;
    let new = version_in(&again, name).context("the package has another version")?;
    let body = letter(ours, &again, new, name);
    println!("{title}: to be read");

    let base = git(&["rev-parse", "FETCH_HEAD"]).and_then(|_| {
        git(&["fetch", "--quiet", remote, "dev"])?;
        git(&["rev-parse", "FETCH_HEAD"])
    })?;
    let index = work.path().join("index");
    let with = |args: &[&str]| said(Command::new("git").args(args).env("GIT_INDEX_FILE", &index));
    with(&["read-tree", &base])?;
    let market = work.path().join("market");
    let entry = format!("entries/{id}.json");
    let files = pictures(&again)
        .filter_map(|p| p["url"].as_str())
        .chain([entry.as_str()]);
    let top = git(&["rev-parse", "--show-toplevel"])?;
    for file in files {
        let path = market.join(file);
        let mut hash = Command::new("git");
        hash.args(["hash-object", "-w", "--no-filters"]).arg(&path);
        let blob = said(hash.current_dir(&top))?;
        with(&[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("100644,{blob},market/{file}"),
        ])?;
    }
    let tree = with(&["write-tree"])?;
    let commit = git(&["commit-tree", &tree, "-p", &base, "-m", &title])?;
    // (Its own branch, which nobody else writes to.)
    git(&[
        "push",
        "--quiet",
        "--force",
        remote,
        &format!("{commit}:refs/heads/{branch}"),
    ])?;
    let text = work.path().join("body.md");
    fs::write(&text, body)?;
    let gh = |args: &[&str]| said(Command::new("gh").args(args).arg("--body-file").arg(&text));
    let made = gh(&[
        "pr", "create", "--base", "dev", "--head", &branch, "--title", &title,
    ]);
    let made = made.or_else(|_| gh(&["pr", "edit", &branch, "--title", &title]))?;
    println!("{made}");
    Ok(())
}

/// What whoever reads it has to know. Everything in it was found out here.
fn letter(ours: &Value, again: &Value, new: &Value, name: &str) -> String {
    let follow = ours["follow"].as_str().unwrap_or_default();
    let before = versions(ours).first().unwrap_or(&Value::Null);
    let list = |v: &Value| -> Vec<String> {
        let all = v["permissions"].as_array().into_iter().flatten();
        all.filter_map(|p| Some(format!("`{}`", p.as_str()?)))
            .collect()
    };
    let (had, has) = (list(before), list(new));
    let more: Vec<_> = has.iter().filter(|p| !had.contains(p)).cloned().collect();
    let or_none = |all: &[String]| match all.is_empty() {
        true => "没有".to_owned(),
        false => all.join("、"),
    };
    let tag = |v: &Value| {
        let url = v["package"]["url"].as_str()?;
        Some(
            url.split("/releases/download/")
                .nth(1)?
                .rsplit_once('/')?
                .0
                .to_owned(),
        )
    };
    let mut text = format!(
        "作者在自己的仓库发了新版，机器不能自己收，要人看过才能上。\n\n- 仓库：https://github.com/{follow}\n- 版本：{} 到 {name}（前一个是上次有人看过的）\n- 权限：原来 {}，现在 {}\n",
        before["version"].as_str().unwrap_or("没有"),
        or_none(&had),
        or_none(&has),
    );
    if !more.is_empty() {
        text += &format!("- **多要了**：{}\n", more.join("、"));
    }
    for key in FIXED {
        if again[key] != ours[key] {
            text += &format!(
                "- **`{key}` 变了**：`{}` 变成 `{}`\n",
                ours[key], again[key]
            );
        }
    }
    if let (Some(from), Some(to)) = (tag(before), tag(new)) {
        text += &format!("- 改了哪些：https://github.com/{follow}/compare/{from}...{to}\n");
    }
    text + "\n合并就是同意：请先把源代码从头到尾看一遍。不要这一版，就把这个 PR 关掉，不会再为它开新的。\n"
}

fn said(command: &mut Command) -> Result<String> {
    let done = command.stdin(Stdio::null()).output()?;
    ensure!(
        done.status.success(),
        "{command:?}: {}",
        String::from_utf8_lossy(&done.stderr).trim()
    );
    Ok(String::from_utf8(done.stdout)?.trim().to_owned())
}

fn git(args: &[&str]) -> Result<String> {
    said(Command::new("git").args(args))
}

/// The files of `tree`, a commit or a folder in one, as the new folder `to`.
fn unpack(tree: &str, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    let packed = tempfile::NamedTempFile::new()?;
    let top = git(&["rev-parse", "--show-toplevel"])?;
    let mut archive = Command::new("git");
    archive
        .args(["archive", "--format=tar", "-o"])
        .arg(packed.path())
        .arg(tree);
    said(archive.current_dir(top))?;
    said(
        Command::new("tar")
            .arg("-xf")
            .arg(packed.path())
            .arg("-C")
            .arg(to),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn version(name: &str, more: Value) -> Value {
        let mut version = json!({"version": name, "level": "content", "package": {"url": name}});
        let all = more.as_object().unwrap().clone();
        version.as_object_mut().unwrap().extend(all);
        version
    }

    #[test]
    fn what_people_read_stands_and_what_was_found_is_looked_at_once() {
        let person = json!({"review": "person"});
        let machine = json!({"review": "machine"});
        let ours = json!({
            "id": "a", "name": {"en": "A"}, "summary": {"en": "old words"},
            "versions": [version("1.0.0", person)],
        });
        let served = json!({
            "id": "a", "name": {"en": "A"}, "summary": {"en": "new words"}, "about": {"en": "more"},
            "versions": [version("1.10.0", machine.clone()), version("1.9.0", machine.clone()),
                         version("1.0.0", json!({"review": "machine"}))],
        });
        let names = |entry: &Value| -> Vec<String> {
            let all = versions(entry).iter();
            all.map(|v| v["version"].as_str().unwrap().to_owned())
                .collect()
        };
        // Both are new. They are looked at from the older to the newer.
        let (entry, looked) = merge(&ours, Some(&served), None, |_, _, _| Ok(()));
        assert_eq!(names(&entry), ["1.10.0", "1.9.0", "1.0.0"]);
        assert_eq!((looked[0].0.as_str(), looked.len()), ("1.9.0", 2));
        assert_eq!(entry["summary"]["en"], "new words");
        assert_eq!(
            versions(&entry)[2]["review"],
            "person",
            "what `dev` says of it"
        );

        // The next time nobody has to.
        let nobody = |_: &Value, _: &Value, _: &Value| -> Result<()> { panic!("looked again") };
        let (again, looked) = merge(&ours, Some(&served), Some(&entry), nobody);
        assert!(looked.is_empty());
        assert_eq!(again, entry);

        // One that is refused holds up no other and is not listed; its words are not, either.
        let only_nine = |_: &Value, v: &Value, _: &Value| match v["version"] == "1.9.0" {
            true => Ok(()),
            false => bail!("no"),
        };
        let (entry, looked) = merge(&ours, Some(&served), None, only_nine);
        assert_eq!(names(&entry), ["1.9.0", "1.0.0"]);
        assert!(looked[1].1.is_err());
        assert_eq!(entry["summary"]["en"], "old words");

        // One that was signed and is another now is looked at again.
        let mut other = served.clone();
        other["versions"][0]["package"]["url"] = "elsewhere".into();
        let (first, _) = merge(&ours, Some(&served), None, |_, _, _| Ok(()));
        let (_, looked) = merge(&ours, Some(&other), Some(&first), |_, _, _| Ok(()));
        assert_eq!(looked.len(), 1);
    }

    #[test]
    fn only_what_carries_no_code_and_stays_what_it_is_is_taken_by_itself() {
        let folder = tempfile::tempdir().unwrap();
        let found = json!({"review": "machine", "published": "2026-12-01", "fingerprint": "f"});
        let served = json!({
            "id": "a", "kind": "effect", "license": "MIT", "name": {"en": "A"}, "category": "color",
            "summary": {"en": "words"}, "versions": [version("1.1.0", found), version("1.0.0", json!({}))],
        });
        // As the package is entered here: today, and nobody says who read it.
        let mut again = served.clone();
        let mine = again["versions"][0].as_object_mut().unwrap();
        mine.remove("review");
        mine.insert("published".into(), "2027-01-01".into());
        let look = |again: &Value, served: &Value, ours: &Value| {
            check(again, served, &served["versions"][0], ours, folder.path())
                .map_err(|e| e.to_string())
        };
        look(&again, &served, &served).unwrap();
        let no = |change: &dyn Fn(&mut Value), says: &str| {
            let mut both = (again.clone(), served.clone());
            change(&mut both.0);
            change(&mut both.1);
            let why = look(&both.0, &both.1, &served).unwrap_err();
            assert!(why.contains(says), "{why}");
        };
        no(
            &|e| e["versions"][0]["level"] = "script".into(),
            "carries code",
        );
        no(
            &|e| e["versions"][0]["permissions"] = json!(["project:write"]),
            "carries code",
        );
        no(&|e| e["license"] = "GPL-3.0-only".into(), "`license`");
        no(&|e| e["name"]["en"] = "After Effects".into(), "`name`");
        // The job said something that is not so.
        let lie = |change: &dyn Fn(&mut Value)| {
            let mut served = served.clone();
            change(&mut served);
            assert!(look(&again, &served, &again).is_err());
        };
        lie(&|e| e["versions"][0]["fingerprint"] = "g".into());
        lie(&|e| e["versions"][0]["review"] = "person".into());
        lie(&|e| e["versions"][0]["published"] = "2999-01-01".into());
        lie(&|e| e["summary"]["en"] = "other words".into());
        // An older one than there is.
        let mut late = again.clone();
        late["versions"]
            .as_array_mut()
            .unwrap()
            .push(version("2.0.0", json!({})));
        assert!(look(&late, &served, &served).unwrap_err().contains("newer"));
    }

    #[test]
    fn only_the_catalog_that_was_pushed_from_here_is_followed_by_another() {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str| folder.path().join(name);
        let (ours, next, theirs) = (file("ours"), file("next"), file("theirs"));
        let known = || known(&[&ours, &next], &theirs);
        let write = |path: &Path, number: u64| {
            fs::write(path, format!("x\n{{\"number\":{number}}}")).unwrap();
        };
        assert!(known().unwrap().is_none());
        write(&theirs, 3);
        assert!(known().is_err(), "somebody else's");
        write(&ours, 3);
        assert_eq!(known().unwrap().unwrap().0, 3);
        // Pushed, and then the power went.
        write(&theirs, 4);
        assert!(known().is_err());
        write(&next, 4);
        assert_eq!(known().unwrap().unwrap().0, 4);
        fs::remove_file(&theirs).unwrap();
        assert!(known().is_err(), "it is gone");
    }

    #[test]
    fn whoever_reads_it_sees_what_is_new() {
        let of = |tag: &str| json!({"url": format!("https://github.com/o/r/releases/download/{tag}/a.baeplugin")});
        let ours = json!({
            "id": "a", "follow": "o/r", "license": "MIT",
            "versions": [{"version": "1.0.0", "permissions": ["project:read"], "package": of("v1.0.0")}],
        });
        let mut again = ours.clone();
        again["license"] = "GPL-3.0-only".into();
        let new = json!({"version": "1.1.0", "permissions": ["project:read", "process"], "package": of("v1.1.0")});
        let text = letter(&ours, &again, &new, "1.1.0");
        for part in [
            "**多要了**：`process`",
            "1.0.0 到 1.1.0",
            "https://github.com/o/r/compare/v1.0.0...v1.1.0",
            "**`license` 变了**",
        ] {
            assert!(text.contains(part), "{part}\n{text}");
        }
    }
}
