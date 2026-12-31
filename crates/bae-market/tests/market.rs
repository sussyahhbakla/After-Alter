//! From an author's folder to a user's BAE: listed, signed, found, fetched, updated, withdrawn.
//! The server is one on this computer, curl is the system's.

mod server;

use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use bae_market::catalog::sign;
use bae_market::{Done, Level, Market, Origin, Problem, Source, Store, enter, pack};
use bae_platform::AppDirs;
use bae_update::signature::public_key;
use server::Server;

const SEED: [u8; 32] = [7; 32];
const ID: &str = "org.test.dots";

/// An author, the folder `market` of the repository, a server with it, and a user.
struct World {
    root: tempfile::TempDir,
    server: Server,
    market: Market,
}

impl World {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let server = Server::new();
        let mut dirs = AppDirs::under_root(root.path().join("home"));
        dirs.bundled_plugins = None;
        dirs.create_all().unwrap();
        let source = Source {
            name: "test".into(),
            // (Nobody is at the first address: the next one is asked.)
            addresses: vec![
                "http://127.0.0.1:9/catalog.signed".into(),
                format!("{}/catalog.signed", server.url),
            ],
            keys: vec![public_key(SEED)],
            github: "http://127.0.0.1:9".into(),
        };
        Self {
            market: Market::new(&dirs, source),
            root,
            server,
        }
    }

    fn folder(&self) -> PathBuf {
        self.root.path().join("market")
    }

    /// A version by its author, listed in the repository.
    fn enter(&self, version: &str, script: bool) {
        let plugin = self.root.path().join(format!("plugin-{version}"));
        let write = |name: &str, text: &str| {
            let path = plugin.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let more = match script {
            true => {
                "[script]\nentry = \"main.js\"\n[permissions]\nproject = \"write\"\n[[automation]]\nid = \"go\"\nname = \"Go\"\nentry = \"go\""
            }
            false => "[[preset]]\nid = \"soft\"\nname = \"Soft\"\nfile = \"soft.baepreset\"",
        };
        write(
            "bae-plugin.toml",
            &format!(
                "schema_version = 1\n[plugin]\nid = \"{ID}\"\nversion = \"{version}\"\napi = \"1.0\"\nname = \"Dots\"\ndescription = \"Prints dots.\"\nauthors = [\"Somebody <a@example.com>\"]\nlicense = \"MIT\"\n[market]\ncategory = \"stylize\"\ntags = [\"print\"]\nrepository = \"https://github.com/somebody/dots\"\ncover = \"cover.png\"\nchanges = \"New in {version}.\"\n{more}\n"
            ),
        );
        write(
            "locales/zh-CN.toml",
            "[plugin]\nname = \"网点\"\n[market]\ntags = [\"印刷\"]\n[preset.soft]\nname = \"柔\"\n[automation.go]\nname = \"走\"\n",
        );
        write("soft.baepreset", "{}");
        write("main.js", "export function go() {}");
        write("cover.png", "a picture");
        write("LICENSE", "MIT");
        let author = Store::new(&AppDirs::under_root(self.root.path().join("author")));
        let staged = author.stage(&plugin).unwrap();
        let packed = pack(&staged, &plugin.with_extension("baeplugin")).unwrap();
        let staged = author.stage(&packed.file).unwrap();
        enter(
            &staged,
            &packed.file,
            None,
            true,
            &[],
            &self.folder(),
            "2026-12-28",
        )
        .unwrap();
    }

    /// What `cargo xtask market` does, and the push.
    fn publish(&self, number: u64, withdrawn: &str) {
        let entry = fs::read_to_string(self.folder().join(format!("entries/{ID}.json"))).unwrap();
        let json = format!(
            "{{\"format\":1,\"number\":{number},\"published\":\"2026-12-28\",\"plugins\":[{entry}],\"withdrawn\":{withdrawn}}}"
        );
        self.server.put("catalog.signed", sign(&json, number, SEED));
        for folder in ["packages", "pictures"] {
            for file in fs::read_dir(self.folder().join(folder)).unwrap() {
                let path = file.unwrap().path();
                let name = path.file_name().unwrap().to_str().unwrap();
                self.server
                    .put(&format!("{folder}/{name}"), fs::read(&path).unwrap());
            }
        }
    }

    fn install(&self) -> Result<Done, Problem> {
        let catalog = self.market.look()?;
        let listing = catalog.get(ID).unwrap();
        let never = AtomicBool::new(false);
        let staged = (self.market).fetch(listing, listing.newest().unwrap(), &never, &|_| {})?;
        self.market.install(staged, None)
    }
}

#[test]
fn a_plug_in_is_listed_found_installed_and_updated() {
    let world = World::new();
    world.enter("1.0.0", false);
    world.publish(1, "{}");
    let catalog = world.market.look().unwrap();
    let found = catalog.search("印刷", None);
    let listing = found[0];
    assert_eq!(
        (listing.name.of("en"), listing.name.of("zh-CN")),
        (Some("Dots"), Some("网点"))
    );
    // (The author's address is not on the page.)
    assert_eq!(listing.author.name, "Somebody");
    let newest = listing.newest().unwrap();
    assert_eq!(
        (newest.level, newest.permissions.len()),
        (Level::Content, 0)
    );
    let never = AtomicBool::new(false);
    let cover = world
        .market
        .picture(listing.cover.as_ref().unwrap(), &never)
        .unwrap();
    assert_eq!(fs::read(cover).unwrap(), b"a picture");

    assert_eq!(world.install(), Ok(Done::Installed));
    assert!(world.market.updates(&catalog).is_empty());
    let there = world.market.store.get(ID).unwrap();
    assert!(matches!(there.record.origin, Origin::Catalog(_)));

    world.enter("1.1.0", false);
    world.publish(2, "{}");
    let catalog = world.market.look().unwrap();
    let versions = &catalog.get(ID).unwrap().versions;
    assert_eq!(versions.len(), 2, "the older one stays listed");
    let updates = world.market.updates(&catalog);
    assert_eq!(updates[0].changes.of("en"), Some("New in 1.1.0."));
    assert_eq!(
        world.install(),
        Ok(Done::Instead(semver::Version::new(1, 0, 0)))
    );
    assert!(world.market.updates(&catalog).is_empty());

    // A server that has an old catalog is not believed, one that is away is no loss.
    world.publish(1, "{}");
    assert_eq!(world.market.look().unwrap().number, 2);
    world.server.files.lock().unwrap().clear();
    let away = world.market.look();
    assert!(matches!(
        away,
        Err(Problem::Fetching(_) | Problem::NoCatalog)
    ));
    assert_eq!(world.market.known().unwrap().number, 2);
}

#[test]
fn what_draws_the_same_comes_by_itself_until_the_user_goes_back() {
    let world = World::new();
    world.enter("1.0.0", false);
    world.publish(1, "{}");
    world.install().unwrap();
    let store = &world.market.store;
    assert!(matches!(store.go_back(ID), Err(Problem::NothingBefore(_))));

    // 2.0.0 may draw otherwise: the one before that is what is offered.
    world.enter("1.1.0", false);
    world.enter("2.0.0", false);
    world.publish(2, "{}");
    let catalog = world.market.look().unwrap();
    let update = world.market.updates(&catalog).remove(0);
    assert_eq!(update.version.to_string(), "1.1.0");
    assert!(update.comes_by_itself() && !update.is_major());
    let never = AtomicBool::new(false);
    let bring = |update: &bae_market::Update| {
        let fetched = world.market.fetch_update(update, None, &never, &|_| {});
        let (staged, origin) = fetched.unwrap();
        store.install_as(staged, origin, None, true).unwrap();
        store.get(ID).unwrap().record
    };
    let record = bring(&update);
    assert!(record.by_itself && record.version.to_string() == "1.1.0");
    assert_eq!(record.before.unwrap().version.to_string(), "1.0.0");
    let later = world.market.updates(&catalog).remove(0);
    assert!(later.is_major() && !later.comes_by_itself());

    // Only one of them is loaded, and going back needs nobody.
    let loaded = || -> Vec<String> {
        let dirs = AppDirs::under_root(world.root.path().join("home"));
        let user = bae_plugin::PluginDir::new(&dirs.user_plugins, bae_plugin::Scope::User);
        let found = bae_plugin::PluginHost::scan(&[user]).candidates.into_iter();
        found
            .map(|c| c.manifest.plugin.version.to_string())
            .collect()
    };
    assert_eq!(loaded(), ["1.1.0"]);
    world.server.files.lock().unwrap().clear();
    let there = store.go_back(ID).unwrap();
    assert_eq!(
        (there.record.version.to_string(), loaded()),
        ("1.0.0".into(), vec!["1.0.0".into()])
    );
    assert!(!there.changed() && there.enabled);
    let again = world.market.updates(&catalog).remove(0);
    assert!(again.version.to_string() == "1.1.0" && !again.comes_by_itself());
    // One after that does again, and going back once more is going forward.
    world.enter("1.2.0", false);
    world.publish(3, "{}");
    let catalog = world.market.look().unwrap();
    assert!(world.market.updates(&catalog).remove(0).comes_by_itself());
    let there = store.go_back(ID).unwrap();
    assert_eq!(
        (there.record.version.to_string(), there.record.unwanted),
        ("1.1.0".into(), None)
    );
}

#[test]
fn a_package_its_author_has_is_found_beside_the_catalog_when_they_are_away() {
    let world = World::new();
    world.enter("1.0.0", false);
    let entry = world.folder().join(format!("entries/{ID}.json"));
    let text = fs::read_to_string(&entry).unwrap();
    let here = format!("\"packages/{ID}-1.0.0.baeplugin\"");
    // (Nobody is at that address.)
    let away = "\"https://127.0.0.1:9/a/b/releases/download/v1.0.0/x.baeplugin\"";
    assert!(text.contains(&here));
    fs::write(&entry, text.replace(&here, away)).unwrap();
    world.publish(1, "{}");
    // Whoever keeps it there cannot give another one away, of the same size, either.
    let name = format!("packages/{ID}-1.0.0.baeplugin");
    let right = fs::read(world.folder().join(&name)).unwrap();
    let mut other = right.clone();
    *other.last_mut().unwrap() ^= 1;
    world.server.put(&name, other);
    assert!(world.install().is_err() && world.market.store.all().is_empty());
    world.server.put(&name, right);
    assert_eq!(world.install(), Ok(Done::Installed));
}

/// BAE comes with a catalog and packages: a market where nobody answers, until somebody has a
/// newer one.
#[test]
fn what_came_with_bae_needs_no_net() {
    let world = World::new();
    world.enter("1.0.0", false);
    world.publish(5, "{}");
    let app = world.root.path().join("app");
    fs::create_dir_all(app.join("market/packages")).unwrap();
    let package = format!("packages/{ID}-1.0.0.baeplugin");
    for name in ["catalog.signed", package.as_str()] {
        let page = world.server.files.lock().unwrap()[name].clone();
        let server::Page::File(served) = page else {
            panic!("{name}");
        };
        fs::write(app.join("market").join(name), served).unwrap();
    }
    let user = |name: &str, address: String| {
        let mut dirs = AppDirs::under_root(world.root.path().join(name));
        dirs.bundled_plugins = Some(app.join("Plug-ins"));
        dirs.create_all().unwrap();
        let source = Source {
            name: "test".into(),
            addresses: vec![address],
            keys: vec![public_key(SEED)],
            github: "https://127.0.0.1:9".into(),
        };
        Market::new(&dirs, source)
    };
    let never = AtomicBool::new(false);
    let offline = user("offline", "http://127.0.0.1:9/catalog.signed".into());
    assert!(matches!(offline.look(), Err(Problem::Fetching(_))));
    let catalog = offline.known().unwrap();
    assert_eq!(catalog.number, 5);
    let listing = catalog.get(ID).unwrap();
    // (Its picture is in the package alone.)
    let cover = offline.picture(listing.cover.as_ref().unwrap(), &never);
    assert_eq!(fs::read(cover.unwrap()).unwrap(), b"a picture");
    let fetch = || offline.fetch(listing, listing.newest().unwrap(), &never, &|_| {});
    let done = (offline.store).install(fetch().unwrap(), offline.origin(), None);
    assert_eq!(done, Ok(Done::Installed));
    // It is no more believed than a server is.
    let mut other = fs::read(app.join("market").join(&package)).unwrap();
    *other.last_mut().unwrap() ^= 1;
    fs::write(app.join("market").join(&package), other).unwrap();
    assert!(matches!(fetch(), Err(Problem::Fetching(_))));

    // With a connection the newer one counts, whoever has it.
    let online = user("online", format!("{}/catalog.signed", world.server.url));
    world.publish(4, "{}");
    assert_eq!(online.look().unwrap().number, 5);
    world.publish(6, "{}");
    assert_eq!(online.look().unwrap().number, 6);
    assert_eq!(online.known().unwrap().number, 6);
}

/// The second address is for where the first does not answer or does not have something: nobody
/// waits for it otherwise, whether it is away, keeps quiet or has other things there.
#[test]
fn a_second_address_that_is_away_holds_nothing_up() {
    let world = World::new();
    world.enter("1.0.0", false);
    world.publish(1, "{}");
    // Whoever connects to it gets no answer.
    let quiet = TcpListener::bind("127.0.0.1:0").unwrap();
    quiet.set_nonblocking(true).unwrap();
    let port = quiet.local_addr().unwrap().port();
    let user = |name: &str, second: String| {
        let dirs = AppDirs::under_root(world.root.path().join(name));
        dirs.create_all().unwrap();
        let first = format!("{}/catalog.signed", world.server.url);
        let source = Source {
            name: "test".into(),
            addresses: vec![first, format!("{second}/catalog.signed")],
            keys: vec![public_key(SEED)],
            github: "https://127.0.0.1:9".into(),
        };
        Market::new(&dirs, source)
    };
    let never = AtomicBool::new(false);
    for (name, second) in [
        ("quiet", format!("http://127.0.0.1:{port}")),
        ("away", "http://127.0.0.1:9".into()),
        ("other", format!("{}/other", world.server.url)),
    ] {
        let market = user(name, second);
        let catalog = market.look().unwrap();
        let listing = catalog.get(ID).unwrap();
        (market.picture(listing.cover.as_ref().unwrap(), &never)).unwrap();
        (market.fetch(listing, listing.newest().unwrap(), &never, &|_| {})).unwrap();
    }
    assert!(quiet.accept().is_err(), "nobody asked it");

    // What the first does not have is asked for there, and what the first said is what is told.
    let market = user("without", "http://127.0.0.1:9".into());
    let catalog = market.look().unwrap();
    let mut cover = catalog.get(ID).unwrap().cover.clone().unwrap();
    cover.url = "pictures/none.png".into();
    cover.sha256 = "0".repeat(64);
    let said = market.picture(&cover, &never);
    let Err(Problem::Fetching(problem)) = said else {
        panic!("{said:?}");
    };
    assert_eq!(problem, bae_update::Problem::NoPackage);
}

#[test]
fn what_is_not_what_was_listed_is_not_installed() {
    let world = World::new();
    world.enter("1.0.0", false);
    world.publish(1, "{}");
    let name = format!("packages/{ID}-1.0.0.baeplugin");
    let file = world.folder().join(&name);
    let mut other = fs::read(file).unwrap();
    *other.last_mut().unwrap() ^= 1;
    world.server.put(&name, other);
    assert!(matches!(world.install(), Err(Problem::Fetching(_))));
    assert!(world.market.store.all().is_empty());
    // A catalog somebody else signed.
    world
        .server
        .put("catalog.signed", sign("{\"number\":9}", 9, [8; 32]));
    assert!(world.market.look().is_err());
    assert_eq!(world.market.known().unwrap().number, 1);
}

#[test]
fn harmful_ones_are_stopped_where_they_are() {
    let world = World::new();
    world.enter("1.0.0", false);
    world.publish(1, "{}");
    world.install().unwrap();
    world.publish(
        2,
        &format!("{{\"{ID}\":{{\"versions\":\"<1.1\",\"why\":{{\"en\":\"It hangs.\"}}}}}}"),
    );
    let catalog = world.market.look().unwrap();
    let stopped = world.market.withdraw(&catalog).unwrap();
    assert_eq!(stopped[0].1.why.of("en"), Some("It hangs."));
    assert!(!world.market.store.get(ID).unwrap().enabled);
    // It is said once.
    assert!(world.market.withdraw(&catalog).unwrap().is_empty());
}

#[test]
fn a_script_from_the_market_waits_for_the_users_approval() {
    let world = World::new();
    world.enter("1.0.0", true);
    world.publish(1, "{}");
    let catalog = world.market.look().unwrap();
    let release = catalog.get(ID).unwrap().newest().unwrap().clone();
    assert_eq!(release.level, Level::Script);
    assert_eq!(release.permissions, ["project:write"]);
    let Err(Problem::Approval(ask)) = world.install() else {
        panic!("nobody was asked");
    };
    let never = AtomicBool::new(false);
    let listing = catalog.get(ID).unwrap();
    let staged = world
        .market
        .fetch(listing, &release, &never, &|_| {})
        .unwrap();
    let done = world.market.install(staged, Some(&ask.approval));
    assert_eq!(done, Ok(Done::Installed));
}
