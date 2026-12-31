//! Plug-ins out of repositories: what GitHub answers is answered by a server on this computer.

mod server;

use std::fs;
use std::io::Write as _;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use bae_market::catalog::{Catalog, sign};
use bae_market::github::NOTE;
use bae_market::{Address, Done, Found, Market, Origin, Problem, Source, Staged, Store, pack};
use bae_platform::AppDirs;
use bae_update::signature::public_key;
use server::{Page, Server};

const SEED: [u8; 32] = [7; 32];
const ID: &str = "com.example.glow";

/// GitHub, an author who works on their computer, and a user.
struct World {
    root: tempfile::TempDir,
    github: Server,
    /// Where GitHub has the files themselves. Many reach the one and not the other: nothing comes
    /// from there, and whoever asks waits.
    raw: TcpListener,
    market: Market,
    author: Store,
}

impl World {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let github = Server::new();
        let raw = TcpListener::bind("127.0.0.1:0").unwrap();
        raw.set_nonblocking(true).unwrap();
        let mut dirs = AppDirs::under_root(root.path().join("home"));
        dirs.bundled_plugins = None;
        dirs.create_all().unwrap();
        let source = Source {
            name: "test".into(),
            addresses: vec![format!("{}/catalog.signed", github.url)],
            keys: vec![public_key(SEED)],
            github: github.url.clone(),
        };
        Self {
            market: Market::new(&dirs, source),
            author: Store::new(&AppDirs::under_root(root.path().join("author"))),
            root,
            github,
            raw,
        }
    }

    /// The plug-in as its author has it.
    fn write(&self, id: &str, version: &str, script: bool) -> PathBuf {
        let folder = self.root.path().join(format!("{id}-{version}-{script}"));
        let write = |name: &str, text: &str| {
            let path = folder.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let more = match script {
            true => {
                "[script]\nentry = \"main.js\"\n[[automation]]\nid = \"go\"\nname = \"Go\"\nentry = \"go\""
            }
            false => "[[preset]]\nid = \"soft\"\nname = \"Soft\"\nfile = \"soft.baepreset\"",
        };
        write(
            "bae-plugin.toml",
            &format!(
                "schema_version = 1\n[plugin]\nid = \"{id}\"\nversion = \"{version}\"\napi = \"1.0\"\nname = \"Glow\"\n[market]\ncategory = \"stylize\"\nchanges = \"New in {version}.\"\n{more}\n"
            ),
        );
        write("soft.baepreset", "{}");
        write("main.js", "export function go() {}");
        folder
    }

    /// `repository` has the release `tag`, with a package and what it is.
    fn release(&self, repository: &str, tag: &str, id: &str, version: &str, script: bool) {
        let folder = self.write(id, version, script);
        let staged = self.author.stage(&folder).unwrap();
        let out = self.root.path().join("out");
        fs::create_dir_all(&out).unwrap();
        let packed = pack(&staged, &out).unwrap();
        for file in [&packed.file, &packed.note] {
            let name = file.file_name().unwrap().to_str().unwrap();
            let url = format!("{repository}/releases/download/{tag}/{name}");
            self.github.put(&url, fs::read(file).unwrap());
        }
        self.newest(repository, tag);
    }

    /// `repository` has the release `tag`, and nothing in it but the source GitHub makes a zip of.
    fn source(&self, repository: &str, tag: &str, files: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, text) in files {
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file(format!("glow-{tag}/{name}"), options)
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        let raw = self.raw.local_addr().unwrap();
        for (name, _) in files {
            let url = format!("{repository}/raw/refs/tags/{tag}/{name}");
            let there = format!("http://{raw}/{repository}/refs/tags/{tag}/{name}");
            self.github.set(&url, Page::Moved(there));
        }
        let zip = zip.finish().unwrap().into_inner();
        let made = format!("codeload/{repository}/{tag}");
        self.github.set(&made, Page::Unmeasured(zip));
        let url = format!("{repository}/archive/refs/tags/{tag}.zip");
        self.github.moves(&url, &made);
        self.newest(repository, tag);
    }

    fn newest(&self, repository: &str, tag: &str) {
        let page = format!("{repository}/releases/tag/{tag}");
        self.github.put(&page, "a page");
        self.github
            .moves(&format!("{repository}/releases/latest"), &page);
    }

    /// What was `from` is called `to` now.
    fn renamed(&self, from: &str, to: &str) {
        self.github.moves(
            &format!("{from}/releases/latest"),
            &format!("{to}/releases/latest"),
        );
    }

    fn catalog(&self, withdrawn: &str, plugins: &str) -> Catalog {
        let json = format!(
            "{{\"format\":1,\"number\":1,\"published\":\"2026-12-28\",\"plugins\":[{plugins}],\"withdrawn\":{withdrawn}}}"
        );
        self.github.put("catalog.signed", sign(&json, 1, SEED));
        self.market.look().unwrap()
    }

    fn find(&self, address: &str) -> Result<Found, Problem> {
        self.market.find(&Address::parse(address)?.unwrap())
    }

    fn fetch(&self, address: &str, catalog: Option<&Catalog>) -> Result<Staged, Problem> {
        let never = AtomicBool::new(false);
        let found = self.find(address)?;
        self.market.fetch_found(&found, catalog, &never, &|_| {})
    }

    fn install(&self, address: &str) -> Result<Done, Problem> {
        let found = self.find(address)?;
        let staged = self.fetch(address, None)?;
        self.market.store.install(staged, found.origin(), None)
    }

    fn version(&self) -> String {
        let there = self.market.store.get(ID).unwrap();
        there.record.version.to_string()
    }
}

#[test]
fn the_newest_release_is_installed_and_updated_from_the_same_repository() {
    let world = World::new();
    world.release("someone/glow", "v1.0.0", ID, "1.0.0", false);
    assert_eq!(world.install("someone/glow"), Ok(Done::Installed));
    let there = world.market.store.get(ID).unwrap();
    let origin = Origin::GitHub {
        repository: bae_market::Repository::parse("someone/glow").unwrap(),
        tag: "v1.0.0".into(),
    };
    assert_eq!(there.record.origin, origin);
    // It is written down so that people can read it.
    let record = there.path.parent().unwrap().join("installed.json");
    let record = fs::read_to_string(record).unwrap();
    assert!(record.contains("\"github\"") && record.contains("someone/glow"));

    // Nothing new: one question, and nothing downloaded.
    world.github.asked.lock().unwrap().clear();
    assert!(world.market.follow(None).is_empty());
    let asked = world.github.asked.lock().unwrap().clone();
    assert_eq!(asked[0], "someone/glow/releases/latest");
    assert!(!asked.iter().any(|a| a.contains("download")), "{asked:?}");

    world.release("someone/glow", "v1.1.0", ID, "1.1.0", false);
    let (_, update) = world.market.follow(None).remove(0);
    let update = update.unwrap();
    assert_eq!(update.version.to_string(), "1.1.0");
    assert_eq!(update.changes.of("en"), Some("New in 1.1.0."));
    // (Nobody has looked at it, but it is tried small before it is drawn.)
    assert!(update.comes_by_itself());
    let never = AtomicBool::new(false);
    let fetched = world.market.fetch_update(&update, None, &never, &|_| {});
    let (staged, origin) = fetched.unwrap();
    let done = world.market.store.install(staged, origin, None).unwrap();
    assert_eq!(done, Done::Instead(semver::Version::new(1, 0, 0)));
    assert!(world.market.follow(None).is_empty());

    // An older one, if somebody asks for it by its number.
    world.install("someone/glow@1.0.0").unwrap();
    assert_eq!(world.version(), "1.0.0");
}

#[test]
fn a_release_without_a_package_is_installed_from_its_source() {
    let world = World::new();
    let folder = world.write(ID, "1.2.0", false);
    let toml = fs::read_to_string(folder.join("bae-plugin.toml")).unwrap();
    let files = [
        ("bae-plugin.toml", toml.as_str()),
        ("soft.baepreset", "{}"),
        // What its author works with is none of the user's.
        ("build.sh", "rm -rf /"),
        ("tools/check.py", "print()"),
        ("tools/run.exe", "MZ"),
        (".github/workflows/ci.yml", "on: push"),
        ("docs/look.png", "a picture"),
    ];
    world.source("someone/glow", "v1.2.0", &files);
    assert_eq!(
        world.install("https://github.com/someone/glow"),
        Ok(Done::Installed)
    );
    let there = world.market.store.get(ID).unwrap();
    assert!(!there.changed());
    let has = |name: &str| there.path.join(name).exists();
    assert!(has("bae-plugin.toml") && has("soft.baepreset") && has("docs/look.png"));
    assert!(!has("build.sh") && !has("tools") && !has(".github"));

    // It was enough that GitHub has the manifest: nobody waited for the file itself.
    assert!(world.raw.accept().is_err());
    // What says neither yes nor no is no reason to stop. (For somebody who has none of it yet.)
    let other = World::new();
    other.source("someone/shy", "v1.2.0", &files);
    let manifest = "someone/shy/raw/refs/tags/v1.2.0/bae-plugin.toml";
    other.github.set(manifest, Page::Says("403 Forbidden"));
    assert_eq!(other.install("someone/shy"), Ok(Done::Installed));

    // No plug-in at the top of the repository.
    world.source(
        "someone/other",
        "v1.0.0",
        &[("plugin/bae-plugin.toml", &toml)],
    );
    assert_eq!(world.install("someone/other"), Err(Problem::NotAPackage));
    // That is known before its source is fetched, however large that is.
    world.source("someone/large", "v1.0.0", &[("README.md", "no plug-in")]);
    let source = "someone/large/archive/refs/tags/v1.0.0.zip";
    assert!(world.github.files.lock().unwrap().remove(source).is_some());
    assert_eq!(world.install("someone/large"), Err(Problem::NotAPackage));
    // The release is called otherwise than the plug-in in it.
    world.source("someone/late", "v1.3.0", &files);
    let tag = Problem::Tag("v1.3.0".into(), "1.2.0".into());
    assert_eq!(world.install("someone/late"), Err(tag));
}

#[test]
fn what_is_not_there_is_said_so() {
    let world = World::new();
    let gone = |what: &str| Err(Problem::NotOnGitHub(what.into()));
    assert_eq!(world.find("nobody/nothing"), gone("nobody/nothing"));
    let list = "someone/empty/releases";
    world.github.put(list, "nothing here");
    world.github.moves("someone/empty/releases/latest", list);
    let none = Problem::NoRelease("someone/empty".into());
    assert_eq!(world.find("someone/empty"), Err(none));
    world.release("someone/glow", "v1.0.0", ID, "1.0.0", false);
    assert_eq!(world.find("someone/glow@2.0.0"), gone("someone/glow@2.0.0"));
    // Another package than the release says.
    let name = format!("someone/glow/releases/download/v1.0.0/{ID}-1.0.0.baeplugin");
    world.github.put(&name, "somebody put another file there");
    assert_eq!(world.install("someone/glow"), Err(Problem::NotAsNoted));
    // A note that leads out of the release.
    let note = format!("someone/glow/releases/download/v1.0.0/{NOTE}");
    let Page::File(text) = world.github.files.lock().unwrap()[&note].clone() else {
        panic!("no note");
    };
    let text = String::from_utf8(text).unwrap();
    let other = text.replace(&format!("\"{ID}-1.0.0"), "\"https://example.com/x");
    assert_ne!(text, other);
    world.github.put(&note, other);
    assert!(matches!(
        world.find("someone/glow"),
        Err(Problem::Unreadable(_))
    ));
}

#[test]
fn the_market_and_whoever_was_first_keep_their_ids() {
    let world = World::new();
    world.release("someone/glow", "v1.0.0", ID, "1.0.0", false);
    world.release("other/glow", "v1.0.0", ID, "1.0.0", false);
    world.release("other/bae", "v1.0.0", "org.bae.halftone", "1.0.0", false);
    world.install("someone/glow").unwrap();
    let elsewhere = Problem::FromElsewhere(ID.into(), "someone/glow".into());
    assert_eq!(world.install("other/glow"), Err(elsewhere));
    let reserved = Problem::Reserved("org.bae.halftone".into());
    assert_eq!(world.install("other/bae"), Err(reserved));

    let listed = format!(
        "{{\"id\":\"{ID}\",\"kind\":\"preset\",\"name\":{{\"en\":\"Glow\"}},\"summary\":{{\"en\":\"Glows.\"}},\"author\":{{\"name\":\"Someone\"}},\"license\":\"MIT\",\"category\":\"stylize\",\"follow\":\"Someone/Glow\",\"versions\":[{{\"version\":\"1.5.0\",\"level\":\"content\",\"fingerprint\":\"f\",\"review\":\"machine\",\"package\":{{\"url\":\"x\",\"size\":1,\"sha256\":\"00\"}}}}]}}"
    );
    let catalog = world.catalog("{}", &listed);
    assert_eq!(catalog.plugins.len(), 1);
    let refused = world.fetch("other/glow", Some(&catalog)).unwrap_err();
    assert_eq!(refused, Problem::InTheMarket(ID.into()));
    // Since that repository is in the market, its new versions come from there.
    assert!(world.market.follow(Some(&catalog)).is_empty());
    let updates = world.market.updates(&catalog);
    assert_eq!(updates[0].version.to_string(), "1.5.0");

    // A whole repository is stopped, what was installed from it, too.
    let why = "{\"github:someone/glow\":{\"why\":{\"en\":\"It hangs.\"}}}";
    let catalog = world.catalog(why, "");
    let refused = world.fetch("someone/glow", Some(&catalog)).unwrap_err();
    assert!(matches!(refused, Problem::Withdrawn(why) if why.of("en") == Some("It hangs.")));
    assert_eq!(world.market.withdraw(&catalog).unwrap().len(), 1);
    assert!(!world.market.store.get(ID).unwrap().enabled);
}

#[test]
fn a_repository_that_is_somebody_elses_now_is_not_followed_unasked() {
    let world = World::new();
    world.release("someone/glow", "v1.0.0", ID, "1.0.0", false);
    world.install("someone/glow").unwrap();
    // Its author calls it otherwise: it is followed.
    world.release("someone/glow2", "v1.1.0", ID, "1.1.0", false);
    world.renamed("someone/glow", "someone/glow2");
    let update = world.market.follow(None).remove(0).1.unwrap();
    assert_eq!(update.version.to_string(), "1.1.0");
    // Somebody else has it.
    world.release("other/glow", "v1.2.0", ID, "1.2.0", false);
    world.renamed("someone/glow", "other/glow");
    let (_, moved) = world.market.follow(None).remove(0);
    let Err(problem @ Problem::Moved(..)) = moved else {
        panic!("{moved:?}");
    };
    assert!(problem.sentence().contains("other/glow"));
    assert_eq!(world.version(), "1.0.0");
    // The user wants it from there: they say so by its name.
    world.install("other/glow").unwrap();
    assert_eq!(world.version(), "1.2.0");
    let there = world.market.store.get(ID).unwrap();
    let from = there.record.origin.repository().unwrap().to_string();
    assert_eq!(from, "other/glow");
}

#[test]
fn a_script_is_approved_from_one_repository() {
    let world = World::new();
    world.release("someone/glow", "v1.0.0", ID, "1.0.0", true);
    world.release("other/glow", "v1.0.0", ID, "1.0.0", true);
    let ask = |address: &str| world.fetch(address, None).unwrap().ask().unwrap().approval;
    let yes = ask("someone/glow");
    assert_ne!(yes, ask("other/glow"), "the very same files");
    assert!(matches!(
        world.install("someone/glow"),
        Err(Problem::Approval(_))
    ));
    let (found, staged) = (
        world.find("someone/glow").unwrap(),
        world.fetch("someone/glow", None).unwrap(),
    );
    let done = (world.market.store).install(staged, found.origin(), Some(&yes));
    assert_eq!(done, Ok(Done::Installed));
}

/// What the rest here takes for granted of the real one. `cargo test -p bae-market --test github
/// -- --ignored`: when repositories cannot be installed from any more.
#[test]
#[ignore = "asks github.com"]
fn github_still_answers_that_way() {
    let mut world = World::new();
    let dirs = AppDirs::under_root(world.root.path().join("home"));
    world.market = Market::new(&dirs, Source::bae());
    let found = world.find("https://github.com/cli/cli").unwrap();
    assert!(found.version().is_some_and(|v| v.major >= 2), "{found:?}");
    assert_eq!(found.note, None);
    // Moved to somebody else's name.
    let moved = world.find("facebook/jest").unwrap();
    assert_eq!(moved.repository.to_string(), "jestjs/jest");
    assert_eq!(world.find("cli/cli@2.0.0").unwrap().tag, "v2.0.0");
    let none = Problem::NoRelease("github/gitignore".into());
    assert_eq!(world.find("github/gitignore"), Err(none));
    for gone in ["cli/no-such-repository", "cli/cli@99.0.0"] {
        assert_eq!(world.find(gone), Err(Problem::NotOnGitHub(gone.into())));
    }
    let file = |name: &str| format!("https://github.com/cli/cli/raw/refs/tags/v2.0.0/{name}");
    assert!(!bae_update::fetch::is_missing(&file("README.md")));
    assert!(bae_update::fetch::is_missing(&file("bae-plugin.toml")));
    // (A small one, for the zip GitHub makes. There is no plug-in in it.)
    assert_eq!(
        world.install("sindresorhus/slash"),
        Err(Problem::NotAPackage)
    );
}
