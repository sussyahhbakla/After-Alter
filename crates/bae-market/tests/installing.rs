//! Plug-ins are installed, updated, disabled and removed: the files, and what the host loads.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use bae_app::{App, AppBuilder};
use bae_market::{MarketModule, Origin, Problem, Store, pack};
use bae_platform::AppDirs;
use bae_plugin::{PluginModule, PluginRuntime, plugin_dirs};

const SHADER: &str =
    "fn tint(c: vec4<f32>, px: BaePixel) -> vec4<f32> { return c * params.amount; }\n";
const TINT: &str = "org.test.tint";

fn manifest(id: &str, version: &str, more: &str) -> String {
    format!(
        "schema_version = 1\n[plugin]\nid = \"{id}\"\nversion = \"{version}\"\napi = \"1.0\"\nname = \"Tint\"\n{more}\n"
    )
}

const EFFECT: &str = "[[effect]]\nid = \"tint\"\nname = \"Tint of a test\"\nimplementation = \"wgsl\"\nshader = \"tint.wgsl\"\n[[effect.param]]\nid = 1\nkey = \"amount\"\ntype = \"float\"\nname = \"Amount\"\ndefault = 0.5\n[[preset]]\nid = \"soft\"\nname = \"Soft\"\nfile = \"presets/soft.baepreset\"";
const SCRIPT: &str = "[script]\nentry = \"main.js\"\n[permissions]\nproject = \"write\"\n[[automation]]\nid = \"go\"\nname = \"Go\"\nentry = \"go\"";

struct Place {
    root: tempfile::TempDir,
    dirs: AppDirs,
    store: Store,
}

impl Place {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let mut dirs = AppDirs::under_root(root.path().join("home"));
        dirs.bundled_plugins = None;
        dirs.create_all().unwrap();
        let store = Store::new(&dirs);
        Self { root, dirs, store }
    }

    fn folder(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let folder = self.root.path().join(name);
        for (name, text) in files {
            let path = folder.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        folder
    }

    fn tint(&self, version: &str) -> PathBuf {
        self.folder(
            &format!("tint-{version}"),
            &[
                ("bae-plugin.toml", &manifest(TINT, version, EFFECT)),
                ("tint.wgsl", SHADER),
                ("presets/soft.baepreset", "{}"),
                ("locales/zh-CN.toml", "[effect.tint]\nname = \"测试染色\"\n"),
                (".DS_Store", "litter"),
            ],
        )
    }

    fn zip(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let path = self.root.path().join(name);
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (name, text) in files {
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file(*name, options).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    fn install(&self, from: &Path) -> Result<bae_market::Done, Problem> {
        (self.store).install(self.store.stage(from)?, Origin::File, None)
    }

    /// What is in the folder of the plug-ins, but for the lock.
    fn there(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.dirs.user_plugins).unwrap();
        let mut names: Vec<_> = entries
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n != ".lock")
            .collect();
        names.sort();
        names
    }

    fn app(&self) -> App {
        let mut builder = AppBuilder::new();
        builder.insert_resource(self.dirs.clone());
        builder.add_module(bae_platform::PlatformModule);
        builder.add_module(PluginModule);
        builder.add_module(MarketModule);
        builder.build()
    }
}

#[test]
fn a_running_bae_has_what_is_installed_updated_disabled_and_removed() {
    let place = Place::new();
    let app = place.app();
    let runtime = app.resource::<PluginRuntime>().unwrap();
    let effects = &runtime.registries().definitions;
    let dirs = plugin_dirs(&place.dirs);
    let effect = "org.test.tint/tint";

    assert_eq!(
        place.install(&place.tint("1.0.0")),
        Ok(bae_market::Done::Installed)
    );
    assert_eq!(place.there(), [TINT]);
    assert_eq!(runtime.search_again(&dirs), (1, 0));
    assert!(effects.get(effect).is_some());
    let zh = bae_i18n::translation("Tint of a test");
    assert_eq!(zh, Some("测试染色"));
    let presets = runtime.presets();
    assert_eq!((presets.len(), presets[0].name.as_str()), (1, "Soft"));
    assert!(presets[0].path.is_file());
    // Nothing changed: nothing is loaded again.
    assert_eq!(
        place.install(&place.tint("1.0.0")),
        Ok(bae_market::Done::AlreadyThere)
    );
    assert_eq!(runtime.search_again(&dirs), (0, 0));

    let before = semver::Version::new(1, 0, 0);
    let newer = place.tint("1.1.0");
    assert_eq!(place.install(&newer), Ok(bae_market::Done::Instead(before)));
    let home = place.dirs.user_plugins.join(TINT);
    assert!(home.join("1.1.0").is_dir() && !home.join("1.0.0").exists());
    assert!(!home.join("1.1.0/.DS_Store").exists());
    assert_eq!(runtime.search_again(&dirs), (1, 1));
    let version =
        |r: &PluginRuntime| r.with_host(|h| h.get(TINT).unwrap().package.version().clone());
    assert_eq!(version(runtime), semver::Version::new(1, 1, 0));
    // The same version with other files (its author tries something) counts, too.
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(newer.join("README.md"), "More").unwrap();
    assert!(matches!(
        place.install(&newer),
        Ok(bae_market::Done::Instead(_))
    ));
    assert_eq!(runtime.search_again(&dirs), (1, 1));

    assert_eq!(place.store.enable(TINT, false), Ok(true));
    assert!(!place.store.get(TINT).unwrap().enabled);
    assert_eq!(runtime.search_again(&dirs), (0, 1));
    assert!(effects.get(effect).is_none());
    assert_eq!(place.store.enable(TINT, true), Ok(true));
    assert_eq!(runtime.search_again(&dirs), (1, 0));

    assert_eq!(place.store.remove(TINT).unwrap().id(), TINT);
    assert_eq!(runtime.search_again(&dirs), (0, 1));
    assert!(place.there().is_empty() && place.store.all().is_empty());
    assert_eq!(
        place.store.remove(TINT).unwrap_err(),
        Problem::NotInstalled(TINT.into())
    );
}

#[test]
fn an_effect_that_may_never_end_is_not_installed() {
    let place = Place::new();
    let shader = "fn tint(c: vec4<f32>, px: BaePixel) -> vec4<f32> {
    var x = c.r;
    while (x < params.amount) { x = x + c.g; }
    return c * x;
}";
    let folder = place.folder(
        "endless",
        &[
            ("bae-plugin.toml", &manifest(TINT, "1.0.0", EFFECT)),
            ("tint.wgsl", shader),
            ("presets/soft.baepreset", "{}"),
        ],
    );
    let Err(problem @ Problem::Loops(_)) = place.store.stage(&folder) else {
        panic!("it was taken");
    };
    // (Where it is, for its author.)
    assert!(problem.sentence().contains("tint.wgsl:3:5"), "{problem:?}");
    assert_eq!(problem.code(), "loop_without_limit");
    assert!(place.there().is_empty());
}

#[test]
fn nothing_is_installed_that_the_fingerprint_does_not_have() {
    let place = Place::new();
    let toml = manifest(TINT, "1.0.0", EFFECT);
    let files = [
        ("bae-plugin.toml", toml.as_str()),
        ("tint.wgsl", SHADER),
        ("presets/soft.baepreset", "{}"),
        (".hidden/more.js", "export function go() {}"),
        ("presets/.more.js", "export function go() {}"),
        ("bae-plugin.json", "{}"),
        ("org.test.tint-0.9.0.baeplugin", "packed before"),
    ];
    let staged = place
        .store
        .stage(&place.zip("a.baeplugin", &files))
        .unwrap();
    let plain = place
        .store
        .stage(&place.zip("b.baeplugin", &files[..3]))
        .unwrap();
    assert_eq!(staged.fingerprint, plain.fingerprint);
    place.store.install(staged, Origin::File, None).unwrap();
    let there = place.store.get(TINT).unwrap().path;
    for (name, _) in &files[3..] {
        assert!(!there.join(name).exists(), "{name}");
    }
    assert!(there.join("presets/soft.baepreset").is_file());
}

#[test]
fn a_panel_alone_requires_approval() {
    let text = manifest(
        TINT,
        "1.0.0",
        "host='>=0.2.14'\n[[panel]]\nid='graph'\nname='Graph'\npage='index.html'",
    )
    .replace("api = \"1.0\"", "api = \"1.1\"");
    let m = bae_plugin::PluginManifest::parse(&text).unwrap();
    assert_eq!(bae_market::Level::of(&m), bae_market::Level::Script);
}

#[test]
fn panel_package_preserves_web_files_and_requests_grants() {
    let place = Place::new();
    let text = manifest(TINT, "1.0.0", "host='>=0.2.14'\n[permissions]\nproject='write'\nrender=true\nnetwork=['https://example.com']\n[[panel]]\nid='graph'\nname='Graph'\npage='panel/index.html'").replace("api = \"1.0\"", "api = \"1.1\"");
    let folder = place.folder(
        "panel",
        &[
            ("bae-plugin.toml", &text),
            ("panel/index.html", "<script src='a.js'></script>"),
            ("panel/a.js", "void 0"),
            ("panel/a.css", "body{}"),
            ("panel/a.css.txt", "notes"),
        ],
    );
    let staged = place.store.stage(&folder).unwrap();
    let ask = staged.ask().unwrap();
    let grants: Vec<_> = ask.grants.iter().map(|g| g.key.as_str()).collect();
    assert_eq!(
        grants,
        ["project:write", "network:https://example.com", "render"]
    );
    let packed = pack(&staged, place.root.path()).unwrap();
    let archive = bae_model::project::open_zip(fs::File::open(&packed.file).unwrap()).unwrap();
    let names: Vec<_> = archive.file_names().map(Result::unwrap).collect();
    assert!(names.iter().any(|name| name == "panel/index.html"));
    assert!(names.iter().any(|name| name == "panel/a.css"));
    let from_file = place.store.stage(&packed.file).unwrap();
    assert_eq!(staged.fingerprint, from_file.fingerprint);
    assert_eq!(from_file.ask().unwrap().approval, ask.approval);
    fs::remove_file(folder.join("panel/index.html")).unwrap();
    assert!(matches!(
        place.store.stage(&folder),
        Err(Problem::Invalid(_))
    ));
}

#[test]
fn a_package_is_the_same_as_folder_and_as_file() {
    let place = Place::new();
    let folder = place.tint("1.0.0");
    let staged = place.store.stage(&folder).unwrap();
    let out = place.root.path().join("out");
    fs::create_dir(&out).unwrap();
    let packed = pack(&staged, &out).unwrap();
    assert_eq!(packed.file, out.join("org.test.tint-1.0.0.baeplugin"));
    let note = fs::read_to_string(out.join("bae-plugin.json")).unwrap();
    let note: serde_json::Value = serde_json::from_str(&note).unwrap();
    assert_eq!(
        (&note["id"], &note["version"]),
        (&TINT.into(), &"1.0.0".into())
    );
    assert_eq!(note["package"]["url"], "org.test.tint-1.0.0.baeplugin");
    assert_eq!(note["package"]["sha256"], packed.sha256.as_str());
    let again = pack(&staged, &out.join("again.baeplugin")).unwrap();
    assert_eq!((packed.size, &packed.sha256), (again.size, &again.sha256));
    let unpacked = place.store.stage(&packed.file).unwrap();
    assert_eq!(unpacked.fingerprint, staged.fingerprint);
    // As the Finder makes one: in a folder, with its own beside it.
    let text = manifest(TINT, "1.0.0", EFFECT);
    let zipped = place.zip(
        "finder.zip",
        &[
            ("Tint/bae-plugin.toml", &text),
            ("Tint/tint.wgsl", SHADER),
            ("Tint/presets/soft.baepreset", "{}"),
            (
                "Tint/locales/zh-CN.toml",
                "[effect.tint]\nname = \"测试染色\"\n",
            ),
            ("__MACOSX/Tint/._tint.wgsl", "litter"),
        ],
    );
    assert_eq!(
        place.store.stage(&zipped).unwrap().fingerprint,
        staged.fingerprint
    );
    drop((staged, unpacked));
    // Nothing of what was only looked at stays.
    assert!(place.there().is_empty(), "{:?}", place.there());
}

#[test]
fn what_does_not_belong_into_a_plug_in_is_not_installed() {
    let place = Place::new();
    let text = manifest(TINT, "1.0.0", EFFECT);
    let good = [
        ("bae-plugin.toml", text.as_str()),
        ("tint.wgsl", SHADER),
        ("presets/soft.baepreset", "{}"),
    ];
    let with = |name: &str, more: (&'static str, &'static str)| {
        let mut files = good.to_vec();
        files.push(more);
        place.install(&place.zip(name, &files)).unwrap_err()
    };
    assert_eq!(
        with("a.zip", ("run.exe", "MZ")),
        Problem::File("run.exe".into())
    );
    assert_eq!(
        with("b.zip", ("nul.txt", "")),
        Problem::Name("nul.txt".into())
    );
    assert!(matches!(
        with("c.zip", ("../../out.txt", "")),
        Problem::Unreadable(_)
    ));
    assert!(!place.root.path().join("out.txt").exists());
    let none = place.zip("d.zip", &[("readme.txt", "")]);
    assert_eq!(place.install(&none).unwrap_err(), Problem::NotAPackage);
    let broken = place.root.path().join("e.baeplugin");
    fs::write(&broken, "no zip").unwrap();
    assert!(matches!(
        place.install(&broken).unwrap_err(),
        Problem::Unreadable(_)
    ));

    let as_id = |id: &str, more: &str| {
        let name = format!("{id}{}", more.len());
        let text = manifest(id, "1.0.0", more);
        let files = [
            ("bae-plugin.toml", text.as_str()),
            ("tint.wgsl", SHADER),
            ("presets/soft.baepreset", "{}"),
        ];
        place.install(&place.folder(&name, &files)).unwrap_err()
    };
    assert_eq!(
        as_id("bae.effects", EFFECT),
        Problem::Reserved("bae.effects".into())
    );
    let native = format!(
        "{EFFECT}\n[[effect]]\nid = \"fast\"\nname = \"Fast\"\nimplementation = \"native\"\n[native.libraries]\nmacos-aarch64 = \"a.dylib\""
    );
    assert_eq!(as_id(TINT, &native), Problem::Native);
    let newer = format!("host = \">=99\"\n{EFFECT}");
    assert!(matches!(as_id(TINT, &newer), Problem::Misfit(_)));
    // What only a later BAE knows is no mistake: it says which one it is for.
    let later = format!("host = \">=99.1\"\n[[skin]]\nid = \"dusk\"\n{EFFECT}");
    let problem = as_id(TINT, &later);
    assert!(problem.sentence().contains("needs BAE 99.1 or newer"));
    assert!(matches!(problem, Problem::Misfit(_)));
    let later = manifest(TINT, "1.0.0", "[[skin]]\nid = \"dusk\"");
    let later = later.replace("api = \"1.0\"", "api = \"1.99\"");
    let later = place.folder("later", &[("bae-plugin.toml", &later)]);
    assert_eq!(place.install(&later), Err(Problem::NewerPackage));
    let wrong = place.folder(
        "wrong",
        &[(
            "bae-plugin.toml",
            &manifest(TINT, "1.0.0", "[[skin]]\nid = \"dusk\""),
        )],
    );
    assert!(matches!(place.install(&wrong), Err(Problem::Invalid(_))));
    let elsewhere = format!("platforms = [\"ios-aarch64\"]\n{EFFECT}");
    assert!(matches!(as_id(TINT, &elsewhere), Problem::Misfit(_)));
    assert!(place.there().is_empty(), "{:?}", place.there());
}

/// BAE's own effects and presets are there without being installed. Nobody can remove them: they
/// are switched off, and stay so. A newer one from the market takes their place.
#[test]
fn what_comes_with_bae_is_there_until_it_is_switched_off() {
    let mut place = Place::new();
    let program = place.root.path().join("app");
    place.dirs.bundled_plugins = Some(program.join("Plug-ins"));
    place.store = Store::new(&place.dirs);
    let ours = program.join("market/built-in").join(TINT);
    fs::create_dir_all(ours.parent().unwrap()).unwrap();
    fs::rename(place.tint("1.0.0"), &ours).unwrap();
    let app = place.app();
    let runtime = app.resource::<PluginRuntime>().unwrap();
    let dirs = plugin_dirs(&place.dirs);
    let effect = "org.test.tint/tint";
    let version = |major, minor| semver::Version::new(major, minor, 0);

    assert_eq!(runtime.search_again(&dirs), (1, 0));
    assert_eq!(runtime.presets().len(), 1);
    let there = place.store.get(TINT).unwrap();
    assert!(there.built_in && there.enabled && !there.changed());
    assert_eq!(there.path, ours);
    assert!(place.there().is_empty(), "nothing was installed");

    place.store.remove(TINT).unwrap();
    assert_eq!(runtime.search_again(&dirs), (0, 1));
    assert_eq!(runtime.search_again(&dirs), (0, 0));
    assert!(ours.is_dir() && !place.store.get(TINT).unwrap().enabled);
    place.store.enable(TINT, true).unwrap();
    assert_eq!(runtime.search_again(&dirs), (1, 0));

    // Too slow for the graphics card: BAE switched it off, and says what is not there and why.
    let settings = bae_plugin::PluginSettings::file(&place.dirs.config);
    let mut slow = settings.load().value;
    slow.disabled.insert(TINT.into());
    slow.tried.insert(
        format!("{effect}#0000000000000000@a card"),
        "too slow".into(),
    );
    settings.save(&slow).unwrap();
    assert_eq!(runtime.search_again(&dirs), (0, 1));
    assert!(place.store.get(TINT).unwrap().too_slow);
    let off = runtime.with_host(|host| host.switched_off().to_vec());
    assert_eq!((off.len(), off[0].effect.as_str()), (1, effect));
    assert_eq!(off[0].name_zh.as_deref(), Some("测试染色"));
    place.store.enable(TINT, true).unwrap();
    assert_eq!(runtime.search_again(&dirs), (1, 0));
    assert!(runtime.with_host(|host| host.switched_off().is_empty()));

    let done = place.install(&place.tint("1.1.0"));
    assert_eq!(done, Ok(bae_market::Done::Instead(version(1, 0))));
    assert_eq!(runtime.search_again(&dirs), (1, 1));
    let there = place.store.get(TINT).unwrap();
    assert!(there.built_in && there.path != ours);
    let back = place.store.go_back(TINT).unwrap();
    assert_eq!(back.record.version, version(1, 0));
    assert_eq!(back.record.unwanted, Some(version(1, 1)));

    // The next BAE comes with a newer one than what is installed.
    fs::remove_dir_all(&ours).unwrap();
    fs::rename(place.tint("1.2.0"), &ours).unwrap();
    let all = place.store.all();
    assert_eq!((all.len(), &all[0].path), (1, &ours));
    place.store.remove(TINT).unwrap();
    assert!(place.there().is_empty() && !place.store.get(TINT).unwrap().enabled);
}

#[test]
fn a_new_version_that_does_not_load_leaves_the_old_one() {
    let place = Place::new();
    place.install(&place.tint("1.0.0")).unwrap();
    let broken = place.tint("2.0.0");
    fs::write(broken.join("tint.wgsl"), "fn tint( {").unwrap();
    assert!(matches!(
        place.install(&broken).unwrap_err(),
        Problem::Invalid(_)
    ));
    let there = place.store.get(TINT).unwrap();
    assert_eq!(there.record.version, semver::Version::new(1, 0, 0));
    assert!(!there.changed());
    // Whoever changes an installed file is told, and installing repairs it.
    fs::write(there.path.join("tint.wgsl"), "// gone").unwrap();
    assert!(place.store.get(TINT).unwrap().changed());
    place.install(&place.tint("1.0.0")).unwrap();
    assert!(!place.store.get(TINT).unwrap().changed());
}

#[test]
fn a_script_is_installed_only_as_it_was_approved() {
    let place = Place::new();
    let id = "org.test.go";
    let folder = place.folder(
        "go",
        &[
            ("bae-plugin.toml", &manifest(id, "1.0.0", SCRIPT)),
            ("main.js", "export function go() {}"),
        ],
    );
    let Problem::Approval(ask) = place.install(&folder).unwrap_err() else {
        panic!("nobody was asked");
    };
    assert_eq!(ask.grants[0].key, "project:write");
    assert!(place.store.all().is_empty());
    let with = |approval: &str| {
        let staged = place.store.stage(&folder).unwrap();
        place.store.install(staged, Origin::File, Some(approval))
    };
    assert!(matches!(with("ap1-0"), Err(Problem::Approval(_))));
    fs::write(folder.join("main.js"), "export function go() { return 1; }").unwrap();
    assert!(matches!(with(&ask.approval), Err(Problem::Approval(_))));
    fs::write(folder.join("main.js"), "export function go() {}").unwrap();
    assert_eq!(with(&ask.approval), Ok(bae_market::Done::Installed));
    let there = place.store.get(id).unwrap();
    assert_eq!(there.record.approval.as_ref(), Some(&ask.approval));
}

#[test]
fn what_a_user_put_there_by_hand_is_theirs() {
    let place = Place::new();
    let there = place.dirs.user_plugins.join("my tint");
    fs::rename(place.tint("1.0.0"), &there).unwrap();
    assert_eq!(
        place.store.remove(TINT).unwrap_err(),
        Problem::ByHand(there.clone())
    );
    assert!(there.is_dir());
    for id in ["../..", "", "x", TINT] {
        assert!(place.store.remove(id).is_err(), "{id}");
    }
    assert!(place.store.all().is_empty());
}

#[test]
fn the_command_line_does_the_same() {
    use bae_platform::cli::{CliSubcommand, Invocation, dispatch, parse};
    let place = Place::new();
    let run = |args: &[&str]| {
        let mut app = place.app();
        let registry = app.registry::<CliSubcommand>();
        let all = ["bae", "plugin"].iter().chain(args);
        let Ok(Invocation::Subcommand {
            name,
            matches,
            global,
        }) = parse(all, &registry)
        else {
            panic!("{args:?}");
        };
        format!("{:?}", dispatch(&mut app, &name, &matches, &global))
    };
    let code = |n: u8| format!("{:?}", std::process::ExitCode::from(n));
    let tint = place.tint("1.0.0");
    let tint = tint.to_str().unwrap();
    assert_eq!(run(&["check", tint]), code(0));
    assert_eq!(run(&["info", tint, "--json"]), code(0));
    assert_eq!(run(&["install", tint]), code(0));
    assert_eq!(run(&["info", TINT]), code(0));
    assert_eq!(run(&["disable", TINT]), code(0));
    assert!(place.store.disabled().contains(TINT));
    assert_eq!(run(&["enable", TINT, "--json"]), code(0));
    assert_eq!(run(&["disable", "org.test.nobody"]), code(1));
    assert_eq!(run(&["remove", TINT]), code(0));
    assert_eq!(run(&["uninstall", TINT]), code(1));
    let go = [
        ("bae-plugin.toml", manifest("org.test.go", "1.0.0", SCRIPT)),
        ("main.js", "export function go() {}".into()),
    ];
    let go = go.each_ref().map(|(name, text)| (*name, text.as_str()));
    let go = place.folder("go", &go);
    let go = go.to_str().unwrap();
    assert_eq!(run(&["install", go]), code(3));
    let ask = place.store.stage(Path::new(go)).unwrap().ask().unwrap();
    assert_eq!(run(&["install", go, "--approve", &ask.approval]), code(0));
    let none = place.folder("none", &[("a.txt", "")]);
    assert_eq!(run(&["install", none.to_str().unwrap()]), code(2));
    let out = place.root.path().to_str().unwrap();
    assert_eq!(run(&["pack", tint, "--out", out]), code(0));
    assert!(
        place
            .root
            .path()
            .join("org.test.tint-1.0.0.baeplugin")
            .is_file()
    );
}
