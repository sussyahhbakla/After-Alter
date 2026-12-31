use super::*;
use std::os::unix::fs::PermissionsExt;

/// A `wine` and a `wineserver` in `folder` that do what `boots` says and note what they got.
fn wine(folder: &Path, boots: &str) -> Wine {
    std::fs::create_dir_all(folder).unwrap();
    let said = folder.join("said").display().to_string();
    let program = |name: &str, does: &str| {
        let file = folder.join(name);
        let text = format!("#!/bin/sh\necho \"{name} $*\" >>'{said}'\n{does}\n");
        std::fs::write(&file, text).unwrap();
        std::fs::set_permissions(&file, PermissionsExt::from_mode(0o755)).unwrap();
        file
    };
    program(
        "wineserver",
        "[ -d \"$WINEPREFIX/drive_c\" ] && echo '#arch=win64' >\"$WINEPREFIX/system.reg\"
[ \"$1\" = -k ] && : >\"$WINEPREFIX/ended\"; :",
    );
    let program = program("wine", boots);
    Wine { program }
}

fn said(folder: &Path) -> Vec<String> {
    let said = std::fs::read_to_string(folder.join("said")).unwrap_or_default();
    said.lines().map(str::to_owned).collect()
}

const MAKES: &str = "sleep 0.1; mkdir -p \"$WINEPREFIX/drive_c/users/me\" \"$WINEPREFIX/../home\"
ln -s \"$WINEPREFIX/../home\" \"$WINEPREFIX/drive_c/users/me/Desktop\"
echo \"$WINEDLLOVERRIDES|$DISPLAY$WAYLAND_DISPLAY|$TMPDIR\" >\"$WINEPREFIX/env\"";

/// It gets its name when it is complete; what an interrupted attempt left does not matter, and
/// several who need it at once make it once.
#[test]
fn a_prefix_is_made_once_and_is_whole_when_it_is_there() {
    let there = tempfile::tempdir().unwrap();
    let tools = there.path().join("bin");
    let wine = wine(&tools, MAKES);
    let folder = there.path().join("data/wine");
    std::fs::create_dir_all(there.path().join("data/wine.new/drive_c")).unwrap();
    let prefix = Prefix {
        folder: folder.clone(),
        own: true,
    };
    assert!(!prefix.is_made());
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| prefix.make(&wine).unwrap());
        }
    });
    assert!(prefix.is_made());
    assert_eq!(said(&tools), ["wine wineboot --init", "wineserver -w"]);
    // Without questions, a window or what Wine 9 crashes with.
    let env = std::fs::read_to_string(folder.join("env")).unwrap();
    assert_eq!(env.trim_end(), format!("{LEFT_OUT};{NO_QUESTIONS}||"));
    // What a program puts on the desktop is not on the user's.
    let desktop = folder.join("drive_c/users/me/Desktop");
    assert!(desktop.is_dir() && !desktop.is_symlink());
    let left: Vec<_> = std::fs::read_dir(there.path().join("data"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| !["wine", "wine.lock", "home"].contains(&name.as_str()))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

/// After an update Wine puts the folder in order when the next program starts, and asks the user
/// whether to download Mono. BAE has that done before, once, without a window or a question.
#[test]
fn another_wine_puts_the_prefix_in_order_first() {
    let there = tempfile::tempdir().unwrap();
    let tools = there.path().join("bin");
    let prefix = Prefix {
        folder: there.path().join("data/wine"),
        own: true,
    };
    let boots = || {
        let said = said(&tools).into_iter();
        said.filter(|line| line.contains("wineboot")).count()
    };
    let first = wine(&tools, MAKES);
    for _ in 0..2 {
        prefix.make(&first).unwrap();
        assert_eq!(boots(), 1);
    }
    let env = prefix.folder.join("env");
    std::fs::remove_file(&env).unwrap();
    let updated = wine(
        &tools,
        "echo \"$WINEDLLOVERRIDES|$DISPLAY$WAYLAND_DISPLAY\" >\"$WINEPREFIX/env\"",
    );
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| prefix.make(&updated).unwrap());
        }
    });
    assert_eq!(boots(), 2);
    let env = std::fs::read_to_string(env).unwrap();
    assert_eq!(env.trim_end(), format!("{LEFT_OUT};{NO_QUESTIONS}|"));
    // While programs of the one before still run, its server is in the way.
    let other = there.path().join("other");
    let newer = wine(&other, "[ -e \"$WINEPREFIX/ended\" ]");
    prefix.make(&newer).unwrap();
    let boot = "wine wineboot --init";
    assert_eq!(said(&other), [boot, "wineserver -k", boot, "wineserver -w"]);
    // What goes wrong is tried once: a hundred plug-ins do not each wait for it.
    let broken = there.path().join("broken");
    let fails = wine(&broken, "exit 1");
    prefix.make(&fails).unwrap();
    let tried = said(&broken).len();
    prefix.make(&fails).unwrap();
    assert_eq!(said(&broken).len(), tried);
    // Nothing of that in a prefix of the user's.
    let theirs = Prefix {
        own: false,
        ..prefix
    };
    theirs.make(&first).unwrap();
    assert_eq!(boots(), 2);
}

/// What went wrong is said, in Wine's words where it has any, and it can be tried again.
#[test]
fn a_prefix_that_cannot_be_made_leaves_nothing_behind() {
    let there = tempfile::tempdir().unwrap();
    let broken = wine(
        &there.path().join("bin"),
        "echo 'wine: could not load kernel32.dll' >&2; exit 3",
    );
    let prefix = Prefix {
        folder: there.path().join("wine"),
        own: true,
    };
    let why = prefix.make(&broken).unwrap_err();
    assert!(why.contains("exit status: 3"), "{why}");
    assert!(why.contains("could not load kernel32.dll"), "{why}");
    assert!(!prefix.folder.exists() && !there.path().join("wine.new").exists());
    // The next plug-in has the same answer at once; another Wine is another matter.
    let tried = said(&there.path().join("bin")).len();
    assert_eq!(prefix.make(&broken), Err(why));
    assert_eq!(said(&there.path().join("bin")).len(), tried);
    let works = wine(&there.path().join("bin2"), MAKES);
    prefix.make(&works).unwrap();
    assert!(prefix.is_made());
}

/// A plug-in runs in the prefix it was installed into, all others in BAE's; not in one for
/// programs of 32 bits, nor in one of Steam's.
#[test]
fn a_file_belongs_to_the_prefix_it_is_in() {
    let there = tempfile::tempdir().unwrap();
    let make = |name: &str, registry: &str| {
        let folder = there.path().join(name);
        let file = folder.join("drive_c/Program Files/Maker/It.aex");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "").unwrap();
        std::fs::write(folder.join("system.reg"), registry).unwrap();
        (folder, file)
    };
    let of = |file: &Path| Prefix::around(file).map(|prefix| prefix.folder);
    let (theirs, file) = make("theirs", "WINE REGISTRY Version 2\n\n#arch=win64\n");
    assert_eq!(of(&file), Some(theirs));
    // What was installed into BAE's own is no more the user's than the rest there.
    let (folder, installed) = make("own", "#arch=win64\n");
    let own = Prefix { folder, own: true };
    let runs_in = |file: &Path| Prefix::of_or(file, Some(own.clone())).unwrap();
    assert_eq!(runs_in(&installed), own);
    assert_eq!(runs_in(&there.path().join("Plug-ins/It.aex")), own);
    assert_eq!(runs_in(&file), Prefix::around(&file).unwrap());
    // Nothing is made there, whatever happens to it.
    let wine = wine(&there.path().join("bin"), MAKES);
    let prefix = Prefix::around(&file).unwrap();
    std::fs::remove_file(prefix.registry()).unwrap();
    assert!(prefix.make(&wine).is_err());
    assert_eq!(of(&file), None);
    assert!(said(&there.path().join("bin")).is_empty());

    let (_, old) = make("old", "WINE REGISTRY Version 2\n\n#arch=win32\n");
    assert_eq!(of(&old), None);
    let (_, game) = make("compatdata/7/pfx", "#arch=win64\n");
    std::fs::write(there.path().join("compatdata/7/version"), "9.0").unwrap();
    assert_eq!(of(&game), None);
    assert_eq!(of(&there.path().join("Plug-ins/It.aex")), None);
    // A link in another folder to what is in theirs.
    let (linked, file) = make("linked", "#arch=win64\n");
    let link = there.path().join("link.aex");
    std::os::unix::fs::symlink(&file, &link).unwrap();
    let linked = std::fs::canonicalize(linked).unwrap();
    assert_eq!(runs_in(&link).folder, linked);
}

/// The drives as the runner is told of them.
#[test]
fn the_drives_are_where_wine_has_its_links() {
    let there = tempfile::tempdir().unwrap();
    let folder = std::fs::canonicalize(there.path()).unwrap().join("wine");
    let links = folder.join("dosdevices");
    std::fs::create_dir_all(folder.join("drive_c")).unwrap();
    std::fs::create_dir_all(&links).unwrap();
    let link = |to: &str, name: &str| std::os::unix::fs::symlink(to, links.join(name)).unwrap();
    link("../drive_c", "c:");
    link("/", "z:");
    // A disk that is not in, the raw device of one, a serial port.
    link("/media/none", "d:");
    link("/dev/null", "c::");
    link("/dev/null", "com1");
    let prefix = Prefix { folder, own: true };
    let drives = prefix.drives();
    let all: Vec<_> = drives.iter().map(|(c, to)| (*c, to.as_path())).collect();
    assert_eq!(all, [('c', prefix.disk().as_path()), ('z', Path::new("/"))]);
}

/// Only in BAE's own.
#[test]
fn the_server_stays_a_while() {
    let there = tempfile::tempdir().unwrap();
    let wine = wine(there.path(), "");
    for own in [false, true] {
        let folder = there.path().join("prefix");
        Prefix { folder, own }.keep_server(&wine);
    }
    assert_eq!(said(there.path()), ["wineserver -p60"]);
}

#[test]
fn a_program_is_started_without_what_wine_cannot_take() {
    let prefix = Prefix {
        folder: "/there/wine".into(),
        own: true,
    };
    let wine = Wine {
        program: "/usr/bin/wine".into(),
    };
    let command = prefix.command(&wine, "/a b/it.exe");
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(args, ["/a b/it.exe"]);
    let set = |name: &str| {
        let mut all = command.get_envs();
        all.find(|(n, _)| *n == name).map(|(_, value)| value)
    };
    assert_eq!(set("WINEPREFIX"), Some(Some(OsStr::new("/there/wine"))));
    for name in NOT_FOR_WINE {
        assert_eq!(set(name), Some(None), "{name}");
    }
    assert!(set(OVERRIDES).unwrap().is_some());
    assert_eq!(overrides(None), LEFT_OUT);
    let both = format!("d3d11=n;{LEFT_OUT}");
    assert_eq!(overrides(Some("d3d11=n;".into())), both);
}

/// File names are UTF-8, whatever language the user has set.
#[test]
fn file_names_are_utf_8_for_wine() {
    let with = |set: &[(&str, &str)]| {
        utf8(|name| {
            let mut all = set.iter();
            all.find(|(n, _)| *n == name).map(|(_, v)| (*v).to_owned())
        })
    };
    assert_eq!(with(&[("LANG", "de_DE.UTF-8")]), None);
    assert_eq!(with(&[("LANG", "de_DE.utf8@euro")]), None);
    assert_eq!(with(&[("LANG", "C"), ("LC_ALL", "zh_CN.UTF-8")]), None);
    let c = Some(("LC_CTYPE", "C.UTF-8"));
    assert_eq!(with(&[]), c);
    assert_eq!(with(&[("LANG", "de_DE.UTF-8"), ("LC_CTYPE", "C")]), c);
    let all = Some(("LC_ALL", "C.UTF-8"));
    assert_eq!(with(&[("LC_ALL", "POSIX")]), all);
}
