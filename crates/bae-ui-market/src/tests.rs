//! The panel, used as a user does: found, asked, installed, switched off, removed.

use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bae_app::Resources;
use bae_market::catalog::sign;
use bae_market::{Source, Store, enter, pack};
use bae_model::{AuthorId, Stage};
use bae_platform::AppDirs;
use bae_ui::dialog::DialogHost as _;
use bae_ui::panel::PanelRequests;
use bae_ui::{Panel as _, PanelContext, PanelId};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use crate::panel::MarketPanel;
use crate::service::Service;

const SEED: [u8; 32] = [7; 32];

/// Serves the files of `folder`.
fn serve(folder: PathBuf) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut lines = BufReader::new(&stream).lines().map_while(Result::ok);
            let first = lines.next().unwrap_or_default();
            let _ = lines.take_while(|l| !l.is_empty()).count();
            let name = first
                .split(' ')
                .nth(1)
                .unwrap_or("/")
                .trim_start_matches('/');
            // (`a/b.moved` says where `a/b` is.)
            let moved = fs::read_to_string(folder.join(format!("{name}.moved")));
            let (code, body) = match (moved, fs::read(folder.join(name))) {
                (Ok(to), _) => (format!("302 Found\r\nLocation: {to}"), Vec::new()),
                (_, Ok(body)) => ("200 OK".to_owned(), body),
                (_, Err(_)) => ("404 Not Found".to_owned(), Vec::new()),
            };
            let head = format!(
                "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = (&stream).write_all(head.as_bytes());
            let _ = (&stream).write_all(&body);
        }
    });
    url
}

struct App {
    panel: MarketPanel,
    resources: Resources,
    stage: Stage,
    author: AuthorId,
    service: Arc<Service>,
    dirs: AppDirs,
    /// What the panel asked the rest of BAE for.
    asked: Vec<bae_ui::Invocation>,
}

impl App {
    fn ui(&mut self, ui: &mut egui::Ui) {
        let (id, mut requests) = (PanelId::new(crate::PANEL), PanelRequests::default());
        let mut cx = PanelContext::new(
            &id,
            "Plug-in Market",
            &self.stage,
            &self.author,
            &self.resources,
            &mut requests,
        );
        self.panel.ui(ui, &mut cx);
        crate::Host.ui(ui.ctx(), &mut cx);
        self.asked.append(&mut requests.invocations);
    }

    fn store(&self) -> Store {
        Store::new(&self.dirs)
    }
}

/// The market with two of our own plug-ins: one with code, one without.
fn open(root: &Path) -> Harness<'static, App> {
    open_with(root, false, false)
}

/// Where BAE has the one of the two that is `built_in`.
const OURS: &str = "app/market/built-in/org.bae.halftone";
/// Its package, where BAE did not unpack it yet.
const PACKED: &str = "app/market/packages/org.bae.halftone-1.0.0.baeplugin";

/// The same; `shipped`: it is what BAE came with, and nobody has one on the net yet; `built_in`:
/// the one without code is there without being installed.
fn open_with(root: &Path, shipped: bool, built_in: bool) -> Harness<'static, App> {
    let market = root.join("market");
    let author = Store::new(&AppDirs::under_root(root.join("author")));
    for name in ["halftone", "stagger"] {
        let plugin = Path::new(env!("CARGO_MANIFEST_DIR"));
        let staged = author
            .stage(&plugin.join("../../plugins/market").join(name))
            .unwrap();
        let packed = pack(&staged, &root.join(format!("{name}.baeplugin"))).unwrap();
        enter(
            &staged,
            &packed.file,
            None,
            true,
            &[],
            &market,
            "2026-12-28",
        )
        .unwrap();
    }
    publish(&market, 1);
    let mut dirs = AppDirs::under_root(root.join("home"));
    if shipped {
        let app = root.join("app");
        dirs.bundled_plugins = Some(app.join("Plug-ins"));
        fs::create_dir_all(&app).unwrap();
        fs::rename(&market, app.join("market")).unwrap();
        fs::remove_dir_all(app.join("market/pictures")).unwrap();
        fs::create_dir_all(market.join("entries")).unwrap();
    }
    // (Before there is a window: it looks at once.)
    if built_in {
        let staged = author.stage(&root.join(PACKED)).unwrap();
        let ours = root.join(OURS);
        fs::create_dir_all(ours.parent().unwrap()).unwrap();
        (author.install(staged, bae_market::Origin::File, None)).unwrap();
        fs::rename(author.get("org.bae.halftone").unwrap().path, &ours).unwrap();
        fs::remove_file(root.join(PACKED)).unwrap();
    }
    let site = serve(market.clone());
    repository(&author, root, &market);
    let source = Source {
        name: "test".into(),
        addresses: vec![format!("{site}/catalog.signed")],
        keys: vec![bae_update::signature::public_key(SEED)],
        github: site,
    };
    let service = Service::start(&dirs, source, None, |_| {});
    let mut resources = Resources::default();
    resources.insert(service.clone());
    let app = App {
        panel: MarketPanel::new(None),
        resources,
        stage: Stage::new(),
        author: AuthorId::new("user:test").unwrap(),
        service,
        dirs,
        asked: Vec::new(),
    };
    Harness::builder()
        .with_size([1060.0, 720.0])
        .with_max_steps(1)
        .build_ui_state(
            |ui, app: &mut App| {
                if !bae_ui::testing::first_pass_installs_fonts(ui.ctx()) {
                    app.ui(ui);
                }
            },
            app,
        )
}

/// Signs what is listed in the folder.
fn publish(market: &Path, number: u64) {
    let entries: Vec<serde_json::Value> = (fs::read_dir(market.join("entries")).unwrap())
        .map(|e| serde_json::from_slice(&fs::read(e.unwrap().path()).unwrap()).unwrap())
        .collect();
    let json = serde_json::json!({
        "format": 1, "number": number, "published": "2026-12-28", "plugins": entries, "withdrawn": {},
    });
    let text = sign(&json.to_string(), number, SEED);
    fs::write(market.join("catalog.signed"), text).unwrap();
}

/// A version of a preset, and the catalog with it.
fn soft(root: &Path, version: &str, number: u64) {
    let (market, plugin) = (root.join("market"), root.join(format!("soft-{version}")));
    fs::create_dir_all(&plugin).unwrap();
    let toml = format!(
        "schema_version = 1\n[plugin]\nid = \"com.example.soft\"\nversion = \"{version}\"\napi = \"1.0\"\nname = \"Soft\"\ndescription = \"Softens.\"\nauthors = [\"Someone\"]\nlicense = \"MIT\"\n[market]\ncategory = \"motion\"\nrepository = \"https://github.com/someone/soft\"\ncover = \"cover.png\"\n[[preset]]\nid = \"soft\"\nname = \"Soft\"\nfile = \"soft.baepreset\"\n"
    );
    fs::write(plugin.join("bae-plugin.toml"), toml).unwrap();
    for name in ["cover.png", "LICENSE", "soft.baepreset"] {
        fs::write(plugin.join(name), "{}").unwrap();
    }
    fs::create_dir_all(plugin.join("locales")).unwrap();
    let zh = "[plugin]\nname = \"柔\"\n[preset.soft]\nname = \"柔\"\n";
    fs::write(plugin.join("locales/zh-CN.toml"), zh).unwrap();
    let author = Store::new(&AppDirs::under_root(root.join("author")));
    let staged = author.stage(&plugin).unwrap();
    let packed = pack(&staged, &root.join("soft.baeplugin")).unwrap();
    enter(
        &staged,
        &packed.file,
        None,
        true,
        &[],
        &market,
        "2026-12-28",
    )
    .unwrap();
    publish(&market, number);
}

/// A plug-in with a script in `someone/tidy` that is not in the market.
fn repository(author: &Store, root: &Path, market: &Path) {
    let plugin = root.join("tidy");
    fs::create_dir_all(&plugin).unwrap();
    fs::write(plugin.join("main.js"), "export function go() {}").unwrap();
    let toml = "schema_version = 1\n[plugin]\nid = \"com.example.tidy\"\nversion = \"1.0.0\"\napi = \"1.0\"\nname = \"Tidy\"\n[script]\nentry = \"main.js\"\n[[automation]]\nid = \"go\"\nname = \"Go\"\nentry = \"go\"\n";
    fs::write(plugin.join("bae-plugin.toml"), toml).unwrap();
    let releases = market.join("someone/tidy/releases");
    let files = releases.join("download/v1.0.0");
    fs::create_dir_all(&files).unwrap();
    fs::create_dir_all(releases.join("tag")).unwrap();
    pack(&author.stage(&plugin).unwrap(), &files).unwrap();
    fs::write(releases.join("tag/v1.0.0"), "a page").unwrap();
    let page = "/someone/tidy/releases/tag/v1.0.0";
    fs::write(releases.join("latest.moved"), page).unwrap();
}

/// Draws until `there` holds: what is asked for is done on other threads.
fn until(
    h: &mut Harness<'static, App>,
    what: &str,
    there: impl Fn(&Harness<'static, App>) -> bool,
) {
    let began = Instant::now();
    loop {
        h.step();
        if there(h) {
            h.step();
            return;
        }
        assert!(began.elapsed() < Duration::from_secs(30), "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn click(h: &mut Harness<'static, App>, label: &str) {
    h.get_by_label(label).click();
    h.step();
    // (What it changed is drawn in the next one.)
    h.step();
}

#[test]
fn the_guide_for_authors_is_one_click_away() {
    let root = tempfile::tempdir().unwrap();
    let mut h = open(root.path());
    h.step();
    let button = h.get_by_label("Submit a Plug-in");
    // (Below the kinds, whatever is on the list.)
    assert!(button.rect().top() > h.get_by_label("Installed").rect().bottom());
    button.click();
    let mut opened = Vec::new();
    for _ in 0..3 {
        h.step();
        for command in &h.output().platform_output.commands {
            if let egui::OutputCommand::OpenUrl(open) = command {
                opened.push(open.url.clone());
            }
        }
    }
    assert_eq!(opened, [bae_platform::links::plug_in_guide("en")]);
}

#[test]
fn one_click_installs_and_what_carries_code_is_asked_about() {
    let root = tempfile::tempdir().unwrap();
    let mut h = open(root.path());
    until(&mut h, "the catalog", |h| {
        h.query_by_label("Install Halftone").is_some()
    });
    click(&mut h, "Install Halftone");
    until(&mut h, "Halftone installed", |h| {
        h.query_by_label("Install Halftone").is_none() && h.state().service.state().jobs.is_empty()
    });
    until(&mut h, "where it is", |h| {
        let said = h
            .state()
            .asked
            .iter()
            .filter_map(|a| a.params["text"].as_str());
        said.eq(["“Halftone” is installed: Effect > Stylize."])
    });
    assert!(h.state().store().get("org.bae.halftone").is_ok());

    // A script: what it could do is said first, and nothing is there until then.
    click(&mut h, "Install Stagger Layers");
    until(&mut h, "the question", |h| {
        h.query_by_label("Allow and Install").is_some()
    });
    assert!(
        h.query_by_label_contains("change the open project")
            .is_some()
    );
    assert!(h.state().store().get("org.bae.stagger").is_err());
    click(&mut h, "Cancel");
    until(&mut h, "no question", |h| {
        h.query_by_label("Install Stagger Layers").is_some()
    });
    assert!(h.state().store().get("org.bae.stagger").is_err());
    click(&mut h, "Install Stagger Layers");
    until(&mut h, "the question again", |h| {
        h.query_by_label("Allow and Install").is_some()
    });
    click(&mut h, "Allow and Install");
    until(&mut h, "Stagger Layers installed", |h| {
        h.state().store().get("org.bae.stagger").is_ok()
            && h.state().service.state().jobs.is_empty()
    });

    // Installed: switched off, then removed with a second click.
    click(&mut h, "Installed");
    until(&mut h, "the list", |h| {
        h.query_by_label("Enabled Halftone").is_some()
    });
    click(&mut h, "Enabled Halftone");
    until(&mut h, "switched off", |h| {
        let there = h.state().store().get("org.bae.halftone");
        there.is_ok_and(|p| !p.enabled)
    });
    click(&mut h, "Remove... Halftone");
    assert!(h.state().store().get("org.bae.halftone").is_ok());
    click(&mut h, "Remove Halftone");
    until(&mut h, "removed", |h| {
        h.state().store().get("org.bae.halftone").is_err()
    });
}

#[test]
fn without_a_connection_there_is_what_bae_came_with() {
    let root = tempfile::tempdir().unwrap();
    let mut h = open_with(root.path(), true, false);
    until(&mut h, "how old it is", |h| {
        h.query_by_label_contains("This is the list of 2026-12-28.")
            .is_some()
    });
    assert!(h.query_by_label("Install Halftone").is_some());
    let cover = {
        let state = h.state().service.state();
        let catalog = state.catalog.clone().unwrap();
        catalog.get("org.bae.halftone").unwrap().cover.clone()
    };
    let service = h.state().service.clone();
    until(&mut h, "its picture", |_| {
        let picture = service.picture(cover.as_ref().unwrap());
        assert!(!matches!(picture, crate::service::Picture::Failed));
        matches!(picture, crate::service::Picture::Ready(..))
    });
    click(&mut h, "Install Halftone");
    until(&mut h, "Halftone installed", |h| {
        h.state().store().get("org.bae.halftone").is_ok()
            && h.state().service.state().jobs.is_empty()
    });
    click(&mut h, "Installed");
    until(&mut h, "the list", |h| {
        h.query_by_label("Enabled Halftone").is_some()
    });
    click(&mut h, "Enabled Halftone");
    until(&mut h, "switched off", |h| {
        let there = h.state().store().get("org.bae.halftone");
        there.is_ok_and(|p| !p.enabled)
    });
    click(&mut h, "Remove... Halftone");
    click(&mut h, "Remove Halftone");
    until(&mut h, "removed", |h| {
        h.state().store().get("org.bae.halftone").is_err()
    });

    // Somebody answers again: what they have takes its place.
    soft(root.path(), "1.0.0", 2);
    click(&mut h, "All Plug-ins");
    click(&mut h, "Try Again");
    until(&mut h, "the new one", |h| {
        h.query_by_label("Install Soft").is_some()
    });
    assert!(h.query_by_label_contains("This is the list of").is_none());
}

/// Our own effects are there without a click: each card says where, and goes there.
#[test]
fn what_comes_with_bae_says_where_it_is() {
    let root = tempfile::tempdir().unwrap();
    let mut h = open_with(root.path(), true, true);
    until(&mut h, "the catalog", |h| {
        h.query_by_label("Halftone").is_some()
    });
    assert!(h.query_by_label("Install Halftone").is_none());
    let will = "Will be in Animation > Script Tools";
    assert!(h.query_by_label(will).is_some(), "of what is not installed");
    let service = h.state().service.clone();
    let cover = {
        let catalog = service.state().catalog.clone().unwrap();
        catalog.get("org.bae.halftone").unwrap().cover.clone()
    };
    until(&mut h, "its picture", |_| {
        let picture = service.picture(cover.as_ref().unwrap());
        assert!(!matches!(picture, crate::service::Picture::Failed));
        matches!(picture, crate::service::Picture::Ready(..))
    });
    // (Where BAE was unpacked over an older one, the package that one came with is still there.)
    let packed = root.path().join("halftone.baeplugin");
    fs::copy(packed, root.path().join(PACKED)).unwrap();
    service.check_now();
    until(&mut h, "another look", |h| {
        !h.state().service.state().looking
    });
    assert_eq!(h.query_all_by_label("Halftone").count(), 1);
    assert!(h.query_by_label("Install Halftone").is_none());
    click(&mut h, "Effect > Stylize");
    let asked = h.state_mut().asked.pop().unwrap();
    assert_eq!(asked.id, "window.panel");
    assert_eq!(asked.params["search"], "Halftone");
    // (No layer is selected: that is all that is said.)
    click(&mut h, "Add to Layer Halftone");
    let asked = h.state_mut().asked.pop().unwrap();
    assert_eq!(asked.params["text"], "Select a layer first.");
    assert!(h.query_by_label("Back").is_none());

    // It is switched off and on, and never removed.
    click(&mut h, "Halftone");
    until(&mut h, "its page", |h| h.query_by_label("Back").is_some());
    // (Only of the project's own build: a report of it goes to the project.)
    let reports = h.query_by_label("Report a Problem").is_some();
    assert_eq!(reports, bae_platform::links::TAKES_REPORTS);
    assert!(h.query_by_label("Remove... Halftone").is_none());
    click(&mut h, "Disable Halftone");
    until(&mut h, "switched off", |h| {
        h.query_by_label("Effect > Stylize").is_none()
    });
    assert!(root.path().join(OURS).is_dir());
    click(&mut h, "Back");
    click(&mut h, "Enable Halftone");
    until(&mut h, "on again", |h| {
        h.query_by_label("Effect > Stylize").is_some()
    });
}

#[test]
fn new_versions_come_by_themselves_when_nothing_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let mut h = open(root.path());
    let service = h.state().service.clone();
    let version = |h: &Harness<'static, App>| {
        let there = h.state().store().get("com.example.soft").ok()?;
        Some(there.record.version.to_string())
    };
    // (One look at a time: another is only asked for when that is over.)
    let calm = |h: &mut Harness<'static, App>| {
        until(h, "the look", |h| {
            let service = &h.state().service;
            service.state().catalog.is_some() && !service.state().looking
        });
    };
    calm(&mut h);
    soft(root.path(), "1.0.0", 2);
    service.check_now();
    until(&mut h, "Soft in the list", |h| {
        h.query_by_label("Install Soft").is_some()
    });
    click(&mut h, "Install Soft");
    until(&mut h, "Soft installed", |h| version(h).is_some());

    // While something plays it only waits.
    calm(&mut h);
    soft(root.path(), "1.1.0", 3);
    service.set(true, true);
    service.keep_up();
    until(&mut h, "the update", |h| {
        h.state()
            .service
            .state()
            .update("com.example.soft")
            .is_some()
    });
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(version(&h).unwrap(), "1.0.0");
    service.set(false, true);
    until(&mut h, "Soft updated", |h| version(h).unwrap() == "1.1.0");

    // The user goes back, and stays there.
    click(&mut h, "Installed");
    let back = "Go Back to 1.0.0 Soft";
    until(&mut h, "the way back", |h| h.query_by_label(back).is_some());
    click(&mut h, back);
    until(&mut h, "Soft as it was", |h| version(h).unwrap() == "1.0.0");
    fs::remove_file(h.state().dirs.cache.join("market/looked")).unwrap();
    calm(&mut h);
    service.keep_up();
    let looked = h.state().dirs.cache.join("market/looked");
    until(&mut h, "the next day", |_| looked.exists());
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(version(&h).unwrap(), "1.0.0");
    until(&mut h, "it is offered", |h| {
        h.query_by_label("Update Soft").is_some()
    });
    // (Once, not twice.)
    assert!(h.query_by_label_contains("1.1.0 Soft").is_none());
}

#[test]
fn a_repository_that_is_not_in_the_market_is_installed_from() {
    let root = tempfile::tempdir().unwrap();
    let mut h = open(root.path());
    until(&mut h, "the catalog", |h| {
        h.query_by_label("Halftone").is_some()
    });
    h.state_mut().panel.search = "https://github.com/someone/tidy".into();
    h.step();
    assert!(h.query_by_label("Halftone").is_none());
    let whose = "Published by someone. Nobody at BAE has looked at it.";
    assert!(h.query_by_label_contains(whose).is_some());
    assert!(
        h.query_by_label_contains("hang the graphics card")
            .is_some()
    );
    // One that is not there: what went wrong is said of that address, and of no other.
    h.state_mut().panel.search = "someone/tidy@9.9.9".into();
    h.step();
    click(&mut h, "Install someone/tidy@9.9.9");
    let gone = "GitHub has no someone/tidy@9.9.9";
    until(&mut h, "what went wrong", |h| {
        h.query_by_label_contains(gone).is_some()
    });
    assert!(h.query_by_label_contains(whose).is_some());
    h.state_mut().panel.search = "https://github.com/someone/tidy".into();
    h.step();
    assert!(h.query_by_label_contains(gone).is_none());
    click(&mut h, "Install someone/tidy");
    until(&mut h, "the question", |h| {
        h.query_by_label("Allow and Install").is_some()
    });
    assert!(h.query_by_label_contains("It is someone/tidy's").is_some());
    click(&mut h, "Allow and Install");
    until(&mut h, "Tidy installed", |h| {
        h.state().store().get("com.example.tidy").is_ok()
            && h.state().service.state().jobs.is_empty()
    });
    assert!(h.query_by_label("Install someone/tidy").is_none());
    // An address with a password in it is refused, and not shown again.
    h.state_mut().panel.search = "https://me:secret@github.com/someone/tidy".into();
    h.step();
    assert!(h.query_by_label_contains("a password in it").is_some());
}

#[test]
fn a_plug_in_is_searched_for_and_looked_at() {
    let root = tempfile::tempdir().unwrap();
    let mut h = open(root.path());
    until(&mut h, "the catalog", |h| {
        h.query_by_label("Halftone").is_some()
    });
    h.state_mut().panel.search = "newspaper".into();
    h.step();
    assert!(h.query_by_label("Halftone").is_some() && h.query_by_label("Stagger Layers").is_none());
    click(&mut h, "Halftone");
    until(&mut h, "its page", |h| h.query_by_label("Back").is_some());
    assert!(h.query_by_label_contains("it carries no code").is_some());
    click(&mut h, "Back");
    assert!(h.query_by_label("Back").is_none());
    h.state_mut().panel.search = "no such thing".into();
    h.step();
    assert!(h.query_by_label("Halftone").is_none());
}
