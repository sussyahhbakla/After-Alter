//! `cargo xtask dist`: release build and packaging into `<target-dir>/dist/`.
//!
//! - macOS: `BAE.app` (ad-hoc signed, not notarized) and `BAE-<version>-<arch>-macos.dmg` of it.
//!   The bundle has the app icon (`assets/icons/app/bae.icns`) and declares the `.bae`
//!   (project folder, shown as one document) and `.baez` (packed project) document types.
//! - Windows: `BAE-<version>-<arch>-windows/` and a zip of its contents. `bae.exe` must carry
//!   the app icon and version information (linked in by `apps/bae/build.rs`).
//! - Linux: `BAE-<version>-<arch>-linux/` and a `.tar.gz` of it, with the libraries of FFmpeg
//!   that read movies and with the English manual. `packaging/arch` makes the package for pacman of it.
//!
//! Sizes are compared with the `app-bundle` and `installer` budgets; they fail the task only
//! once those budgets are marked `enforced` in `tools/size-budget/budget.toml`.

use std::fs::{self, File};
use std::io::{self, BufWriter, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, bail};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, System, ZipWriter};

use crate::dmg;
use crate::ffmpeg;
use crate::icon;
use crate::manual;
use crate::size::Budgets;
use crate::util::{
    self, AEX_RUNNER_BIN, APP_BIN, APP_PACKAGE, BuildArgs, Target, Verdict, Workspace,
};

const USAGE: &str = "\
Usage: cargo xtask dist [--target <triple>] [--no-build] [--official] [--for-trying-updates]
                        [--without-ffmpeg]

Builds `bae` in release mode and packages it into <target-dir>/dist/:
  macOS    BAE.app (ad-hoc signed, not notarized) and BAE-<version>-<arch>-macos.dmg
  Windows  BAE-<version>-<arch>-windows.zip (bae.exe, LICENSE, README.md)
  Linux    BAE-<version>-<arch>-linux.tar.gz (bae, install.sh, icons, list entry, file types, the
           manual, and FFmpeg's libraries, which it downloads; not with --without-ffmpeg)
All include ThirdPartyNotices/ (licenses of bundled third-party assets).
What is packed is written into files.json. --official says there that it is BAE's own, for whoever
publishes it: such a copy brings itself up to date. Without it, or where somebody changed a file
later, BAE asks first and keeps that copy.
One that was built with BAE_UPDATE_KEY or BAE_UPDATE_RELEASES takes its updates from elsewhere
and is packaged with --for-trying-updates alone.
";

/// Licenses and notices of third-party assets compiled into `bae` (source in the
/// repository, path inside `ThirdPartyNotices/`): Adobe's open-source Spectrum icons
/// (Apache-2.0 section 4: ship the license and the copyright notice) and the
/// open-source color themes the UI skins follow (MIT).
const THIRD_PARTY_NOTICES: &[(&str, &str)] = &[
    ("tools/media/FFmpeg.txt", "FFmpeg.txt"),
    ("assets/icons/spectrum/LICENSE", "Spectrum-Icons/LICENSE"),
    (
        "assets/icons/spectrum/COPYRIGHT",
        "Spectrum-Icons/COPYRIGHT",
    ),
    ("assets/icons/spectrum/NOTICE", "Spectrum-Icons/NOTICE"),
    (
        "assets/icons/spectrum/README.md",
        "Spectrum-Icons/README.md",
    ),
    // The color themes the UI skins follow (MIT notices; docs/ui/skins.md).
    ("assets/skins/NOTICE", "UI-Skins/NOTICE"),
    // The FBX reader (its choice of the MIT license or the public domain).
    ("assets/licenses/ufbx.txt", "ufbx.txt"),
    // The configurations of OCIO color management (crates/bae-color/configs).
    (
        "assets/licenses/OpenColorIO-Configs.txt",
        "OpenColorIO-Configs.txt",
    ),
];

fn copy_third_party_notices(ws: &Workspace, dest: &Path) -> Result<()> {
    for (from, to) in THIRD_PARTY_NOTICES {
        let to = dest.join("ThirdPartyNotices").join(to);
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir)
                .with_context(|| format!("failed to create {}", dir.display()))?;
        }
        copy_file(&ws.workspace_root.join(from), &to)?;
    }
    Ok(())
}

/// The market as it was published last with our plug-ins of it, so that it shows and installs them
/// where nobody answers (`bae_market::Market::known`). Without `market/catalog.signed` there is none.
/// Our effects and presets are there without being installed: unpacked, in `built-in/<id>`
/// (`bae_plugin::built_in`). What runs scripts is for the user to install, and a template is a file.
fn copy_market(ws: &Workspace, dest: &Path) -> Result<()> {
    let from = ws.workspace_root.join("market");
    let Ok(text) = fs::read_to_string(from.join("catalog.signed")) else {
        println!("note: no market/catalog.signed: without a connection there will be no plug-ins");
        return Ok(());
    };
    let (_, catalog) = crate::market::read(&text).context("market/catalog.signed")?;
    let to = dest.join("market");
    fs::create_dir_all(to.join("packages"))?;
    write_file(&to.join("catalog.signed"), text.as_bytes())?;
    for plugin in catalog["plugins"].as_array().into_iter().flatten() {
        // (The newest one. Those of others are with their authors.)
        let package = &plugin["versions"][0]["package"];
        let url = package["url"].as_str().unwrap_or_default();
        if url.starts_with("packages/") {
            crate::market::here(&from, package)
                .context("not what was signed: publish the market, then copy its catalog here")?;
            let is = |key: &str, one_of: &[&str]| {
                let value = plugin[key].as_str().or(plugin["versions"][0][key].as_str());
                value.is_some_and(|value| one_of.contains(&value))
            };
            if is("kind", &["effect", "preset"]) && is("level", &["content"]) {
                let id = plugin["id"].as_str().context("a plug-in without an id")?;
                unpack(&from.join(url), &to.join("built-in").join(id)).context(id.to_owned())?;
            } else {
                copy_file(&from.join(url), &to.join(url))?;
            }
        }
    }
    Ok(())
}

/// Writes what is in the zip `from` into the folder `to`.
fn unpack(from: &Path, to: &Path) -> Result<()> {
    let mut archive = zip::ZipArchive::new(File::open(from)?)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry
            .enclosed_name()
            .context("a file outside of its folder")?;
        let mut content = Vec::new();
        entry.read_to_end(&mut content)?;
        let to = to.join(name);
        fs::create_dir_all(to.parent().unwrap_or(&to))?;
        write_file(&to, &content)?;
    }
    Ok(())
}

const BUNDLE_ID: &str = "io.github.felixdad.bae";
const BUNDLE_NAME: &str = "BAE";
/// The disk image's link to `/Applications`.
const APPLICATIONS: &str = "Applications";
const MIN_MACOS: &str = "12.0";
/// `Contents/Resources/<ICON_NAME>.icns` (`CFBundleIconFile`).
const ICON_NAME: &str = "bae";
/// Uniform type identifiers the bundle exports for its documents.
/// A `.bae` folder, what earlier versions saved.
const PROJECT_UTI: &str = "io.github.felixdad.bae.project";
/// A `.bae` file. macOS tells the two apart by what they are, as with
/// Keynote's documents (a package or one file, both `.key`).
const PROJECT_FILE_UTI: &str = "io.github.felixdad.bae.project-file";
const PACKAGE_UTI: &str = "io.github.felixdad.bae.package";

/// Set while BAE is compiled, it takes its updates from other releases, signed with another key.
const OTHER_RELEASES: [&str; 2] = ["BAE_UPDATE_KEY", "BAE_UPDATE_RELEASES"];
const FOR_TRYING: &str = "that BAE takes its updates from releases of its own, and is for nobody \
                          else. --for-trying-updates packs it all the same";
/// What such a BAE has in it (`TRYING` in bae-update's `keys.rs`).
const TRYING: &[u8] = b"BAE built to try updates: it takes them from releases of its own";

fn takes_other_releases(binary: &[u8]) -> bool {
    binary.windows(TRYING.len()).any(|words| words == TRYING)
}

pub fn run(args: Vec<String>) -> Result<()> {
    let mut build = BuildArgs::default();
    let (mut trying, mut official, mut ffmpeg) = (false, false, true);
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        if build.accept(&arg, &mut it)? {
            continue;
        }
        if arg == "--for-trying-updates" {
            trying = true;
            continue;
        }
        if arg == "--official" {
            official = true;
            continue;
        }
        if arg == "--without-ffmpeg" {
            ffmpeg = false;
            continue;
        }
        if arg == "-h" || arg == "--help" {
            print!("{USAGE}");
            return Ok(());
        }
        bail!("unknown option `{arg}` for `dist`\n\n{USAGE}");
    }

    let ws = Workspace::load()?;
    let budgets = Budgets::load(&ws)?;
    let target = Target::resolve(build.target)?;
    if !target.is_macos() && !target.is_windows() && !target.is_linux() {
        bail!(
            "`dist` packages macOS, Windows and Linux targets only, not `{}`",
            target.triple
        );
    }
    if target.is_macos() && !cfg!(target_os = "macos") {
        // Without the ad-hoc signature the bundle is reported as "damaged" once downloaded.
        bail!("packaging BAE.app needs `codesign`, so it has to run on macOS");
    }
    let version = ws.package(APP_PACKAGE)?.version.clone();

    let set: Vec<_> = OTHER_RELEASES
        .into_iter()
        .filter(|name| std::env::var_os(name).is_some())
        .collect();
    if !trying && !set.is_empty() {
        bail!("{} is set: {FOR_TRYING}", set.join(" and "));
    }
    if !build.no_build {
        ws.build_release_app(&target)?;
    }
    let binary = ws.existing_release_binary(&target)?;
    // (It may have been built before, with them.)
    if !trying && takes_other_releases(&fs::read(&binary)?) {
        bail!("{} was built with them: {FOR_TRYING}", binary.display());
    }
    if target.is_windows() {
        check_exe_resources(&binary)?;
    }
    let dist = ws.target_directory.join("dist");
    fs::create_dir_all(&dist).with_context(|| format!("failed to create {}", dist.display()))?;
    let (unpacked, archive) = if target.is_macos() {
        let runner = ws.existing_release_binary_named(&target, AEX_RUNNER_BIN)?;
        let binaries = Binaries {
            app: &binary,
            runner: &runner,
        };
        let name = format!("{BUNDLE_NAME}-{version}-{}-macos", target.arch());
        let stage = dist.join(&name);
        recreate_dir(&stage)?;
        let app = assemble_macos_bundle(&ws, binaries, &version, build_time(), &stage)?;
        // (Its signature is of that, too.)
        write_list(&app, official)?;
        sign_bundle_ad_hoc(&app)?;
        // The disk image holds BAE.app and a link to /Applications to drag it
        // onto, as Mac installers do, in a window that says so.
        #[cfg(unix)]
        std::os::unix::fs::symlink("/Applications", stage.join(APPLICATIONS))
            .context("failed to link /Applications into the disk image")?;
        dmg::add_layout(
            &ws.workspace_root,
            &stage,
            BUNDLE_NAME,
            &file_name(&app),
            APPLICATIONS,
        )?;
        let dmg = dist.join(format!("{name}.dmg"));
        util::run(
            Command::new("hdiutil")
                .args([
                    "create",
                    "-ov",
                    "-format",
                    "UDZO",
                    "-volname",
                    BUNDLE_NAME,
                    "-srcfolder",
                ])
                .arg(&stage)
                .arg(&dmg),
        )?;
        (app, dmg)
    } else if target.is_linux() {
        let ffmpeg = ffmpeg.then(|| ffmpeg::archive(&ws, &target)).transpose()?;
        package_linux(&ws, &binary, &version, &target, &dist, ffmpeg.as_deref())?
    } else {
        let runner = ws.existing_release_binary_named(&target, AEX_RUNNER_BIN)?;
        let binaries = Binaries {
            app: &binary,
            runner: &runner,
        };
        let shaders = if cfg!(windows) {
            let dir = tempfile::tempdir_in(&dist)?;
            util::run(
                Command::new(&binary)
                    .arg("--bake-fxc")
                    .arg(dir.path())
                    .env_remove("BAE_GPU_DX12_COMPILER"),
            )?;
            Some(dir)
        } else {
            None
        };
        package_windows(
            &ws,
            binaries,
            &version,
            &target,
            &dist,
            dos_datetime(build_time()),
            (shaders.as_ref().map(|dir| dir.path()), official),
        )?
    };

    let unpacked_bytes = util::dir_size(&unpacked)?;
    let archive_bytes = util::dir_size(&archive)?;
    let rows = [
        budgets.get("app-bundle")?.row(
            format!("`{}` (unpacked)", file_name(&unpacked)),
            unpacked_bytes,
            &target.triple,
        ),
        budgets.get("installer")?.row(
            format!("`{}`", file_name(&archive)),
            archive_bytes,
            &target.triple,
        ),
    ];
    println!("\nPackaged {BUNDLE_NAME} {version} for {}:", target.triple);
    println!(
        "  {}  ({})",
        unpacked.display(),
        util::human_size(unpacked_bytes)
    );
    println!(
        "  {}  ({})",
        archive.display(),
        util::human_size(archive_bytes)
    );
    if target.is_macos() {
        println!(
            "  note: BAE.app is ad-hoc signed and not notarized; open it the first time with \
             right-click > Open, or System Settings > Privacy & Security > Open Anyway."
        );
    }
    let markdown = util::size_table(&format!("BAE package: {}", target.triple), &rows);
    println!("\n{markdown}");
    util::append_step_summary(&markdown)?;

    if rows.iter().any(|row| row.verdict() == Verdict::Fail) {
        bail!(
            "package is over an enforced budget in {}",
            crate::size::BUDGET_FILE
        );
    }
    Ok(())
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// Assembles the application before signing and imaging it.
/// The executables a package holds.
#[derive(Clone, Copy)]
struct Binaries<'a> {
    /// `bae`.
    app: &'a Path,
    /// `bae-aex-runner`, the process AE plug-ins run in.
    runner: &'a Path,
}

/// `cargo xtask list <folder> [--official]`: files.json for a program that is packed otherwise.
/// `--check` looks at what is packed, or installed, instead ([`crate::sign::is_official`]).
pub fn list(args: Vec<String>) -> Result<()> {
    if let Some((_, packages)) = args.split_first().filter(|(first, _)| *first == "--check") {
        return packages
            .iter()
            .try_for_each(|package| crate::sign::is_official(Path::new(package)));
    }
    let official = args.iter().any(|arg| arg == "--official");
    let folders: Vec<_> = args.iter().filter(|arg| *arg != "--official").collect();
    match folders[..] {
        [folder] if Path::new(folder).is_dir() => write_list(Path::new(folder), official),
        _ => bail!(
            "Usage: cargo xtask list <folder that is packed> [--official]\n       \
             cargo xtask list --check <package, folder or BAE.app>..."
        ),
    }
}

/// Says in the installation `root` what is in it ([`bae_delta::Packed`]).
fn write_list(root: &Path, official: bool) -> Result<()> {
    bae_delta::Packed::write(root, official)
        .with_context(|| format!("failed to list what is in {}", root.display()))
}

fn assemble_macos_bundle(
    ws: &Workspace,
    binaries: Binaries<'_>,
    version: &str,
    built: u64,
    stage: &Path,
) -> Result<PathBuf> {
    let app = stage.join(format!("{BUNDLE_NAME}.app"));
    let contents = app.join("Contents");
    let macos = contents.join("MacOS");
    let resources = contents.join("Resources");
    for dir in [&macos, &resources] {
        fs::create_dir_all(dir).with_context(|| format!("failed to create {}", dir.display()))?;
    }
    write_file(
        &contents.join("Info.plist"),
        info_plist(version, built).as_bytes(),
    )?;
    copy_file(binaries.app, &macos.join(APP_BIN))?;
    copy_file(binaries.runner, &macos.join(AEX_RUNNER_BIN))?;
    copy_file(
        &icon::icon_file(&ws.workspace_root, "bae.icns"),
        &resources.join(format!("{ICON_NAME}.icns")),
    )?;
    copy_file(
        &ws.workspace_root.join("LICENSE"),
        &resources.join("LICENSE"),
    )?;
    copy_third_party_notices(ws, &resources)?;
    copy_market(ws, &resources)?;
    Ok(app)
}

/// Builds `dist/BAE-<version>-<arch>-windows/` and zips its contents (at the archive root).
fn package_windows(
    ws: &Workspace,
    binaries: Binaries<'_>,
    version: &str,
    target: &Target,
    dist: &Path,
    stamp: DateTime,
    (shaders, official): (Option<&Path>, bool),
) -> Result<(PathBuf, PathBuf)> {
    let name = format!("{BUNDLE_NAME}-{version}-{}-windows", target.arch());
    let stage = dist.join(&name);
    recreate_dir(&stage)?;
    copy_file(binaries.app, &stage.join(target.exe_name(APP_BIN)))?;
    copy_file(
        binaries.runner,
        &stage.join(target.exe_name(AEX_RUNNER_BIN)),
    )?;
    for doc in ["LICENSE", "README.md"] {
        copy_file(&ws.workspace_root.join(doc), &stage.join(doc))?;
    }
    copy_third_party_notices(ws, &stage)?;
    copy_market(ws, &stage)?;
    fs::create_dir_all(stage.join("Scripts/ScriptUI Panels"))?;
    for (folder, name, note) in USER_FOLDERS {
        fs::create_dir_all(stage.join(folder))?;
        // (Notepad reads it as UTF-8 with the mark, and ends lines as Windows does.)
        let note = format!("\u{feff}{note}").replace('\n', "\r\n");
        write_file(&stage.join(folder).join(name), note.as_bytes())?;
    }
    if let Some(shaders) = shaders {
        let destination = stage.join("shaders/fxc/v1");
        fs::create_dir_all(&destination)?;
        let mut count = 0;
        for file in fs::read_dir(shaders.join("v1"))? {
            let file = file?;
            if file.path().extension().is_some_and(|ext| ext == "dxbc") {
                copy_file(&file.path(), &destination.join(file.file_name()))?;
                count += 1;
            }
        }
        if count == 0 {
            bail!("the Windows shader compiler produced no bytecode");
        }
    }
    write_list(&stage, official)?;
    let zip = dist.join(format!("{name}.zip"));
    zip_dir(&stage, &zip, stamp)?;
    Ok((stage, zip))
}

/// What the Linux package has besides the program and its licences: from
/// `assets/`, and where it is in the package.
const LINUX_FILES: &[(&str, &str)] = &[
    ("linux/install.sh", "install.sh"),
    (
        "linux/io.github.felixdad.bae.desktop",
        "share/applications/io.github.felixdad.bae.desktop",
    ),
    (
        "linux/io.github.felixdad.bae.xml",
        "share/mime/packages/io.github.felixdad.bae.xml",
    ),
    (
        "icons/app/bae.svg",
        "share/icons/hicolor/scalable/apps/io.github.felixdad.bae.svg",
    ),
];

/// Builds `dist/BAE-<version>-<arch>-linux/` and archives it as `.tar.gz`. With the libraries of
/// the archive `ffmpeg`, if there is one.
fn package_linux(
    ws: &Workspace,
    app_binary: &Path,
    version: &str,
    target: &Target,
    dist: &Path,
    ffmpeg: Option<&Path>,
) -> Result<(PathBuf, PathBuf)> {
    let name = format!("{BUNDLE_NAME}-{version}-{}-linux", target.arch());
    let stage = dist.join(&name);
    recreate_dir(&stage)?;
    let symbols = dist.join(format!("{name}.debug"));
    let _ = fs::remove_file(&symbols); // (an earlier build's)
    if strip(app_binary, &stage.join(APP_BIN), Some(&symbols))? {
        println!("{} names what a crash report lists", symbols.display());
    } else {
        println!("note: crash reports of this build cannot be read: it has no symbols");
    }
    for doc in ["LICENSE", "README.md"] {
        copy_file(&ws.workspace_root.join(doc), &stage.join(doc))?;
    }
    copy_third_party_notices(ws, &stage)?;
    copy_market(ws, &stage)?;
    manual::make(
        &ws.workspace_root.join(manual::PAGES),
        &stage.join("manual"),
    )?;
    if let Some(archive) = ffmpeg {
        ffmpeg::unpack(archive, &stage.join("ffmpeg"))?;
        // (Its LGPL refers to that and wants it beside itself.)
        copy_file(
            &ws.workspace_root.join("assets/licenses/GPL-3.0.txt"),
            &stage.join("ffmpeg/GPL-3.0.txt"),
        )?;
    }
    let in_a_folder = |to: &str| {
        let to = stage.join(to);
        let folder = to.parent().expect("a file in the package");
        fs::create_dir_all(folder)
            .with_context(|| format!("failed to create {}", folder.display()))?;
        anyhow::Ok(to)
    };
    for (from, to) in LINUX_FILES {
        copy_file(
            &ws.workspace_root.join("assets").join(from),
            &in_a_folder(to)?,
        )?;
    }
    for size in icon::HICOLOR_SIZES {
        let to = format!("share/icons/hicolor/{size}x{size}/apps/{BUNDLE_ID}.png");
        write_file(&in_a_folder(&to)?, &icon::png(size)?)?;
    }
    for program in [APP_BIN, "install.sh"] {
        make_executable(&stage.join(program))?;
    }
    fs::create_dir_all(stage.join("Plug-ins"))?;
    fs::create_dir_all(stage.join("Scripts/ScriptUI Panels"))?;

    let archive = dist.join(format!("{name}.tar.gz"));
    util::run(
        Command::new("tar")
            .args(["--owner=0", "--group=0", "--numeric-owner", "-czf"])
            .arg(&archive)
            .arg("-C")
            .arg(dist)
            .arg(&name),
    )?;
    Ok((stage, archive))
}

/// Copies the Linux program `from` to `to` without its symbols. What names the frames of its crash
/// reports goes into `symbols` (`tools/crash/symbolize.py`). `false` for a program that has none.
pub(crate) fn strip(from: &Path, to: &Path, symbols: Option<&Path>) -> Result<bool> {
    let program = fs::read(from).with_context(|| format!("failed to read {}", from.display()))?;
    if !has_symbols(&program) {
        copy_file(from, to)?;
        return Ok(false);
    }
    let objcopy =
        |option: &str, to: &Path| util::run(Command::new("objcopy").arg(option).arg(from).arg(to));
    if let Some(symbols) = symbols {
        objcopy("--only-keep-debug", symbols)?;
    }
    objcopy("--strip-all", to)?;
    Ok(true)
}

/// Whether the ELF program has the names of its functions in it: a section `.symtab`.
fn has_symbols(elf: &[u8]) -> bool {
    let number = |at: usize, bytes: usize| {
        let bytes = elf.get(at..at + bytes)?.iter().rev();
        Some(bytes.fold(0, |n, byte| n << 8 | usize::from(*byte)))
    };
    let sections = || {
        let (table, size) = (number(0x28, 8)?, number(0x3a, 2)?);
        let (count, names) = (number(0x3c, 2)?, number(0x3e, 2)?);
        let names = number(table + names * size + 0x18, 8)?;
        let name = |section| elf.get(names + number(table + section * size, 4)?..);
        Some((0..count).any(|s| name(s).is_some_and(|n| n.starts_with(b".symtab\0"))))
    };
    elf.starts_with(b"\x7fELF\x02\x01") && sections().unwrap_or(false)
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .with_context(|| format!("failed to make {} executable", path.display()))
}

#[cfg(not(unix))]
fn make_executable(path: &Path) -> Result<()> {
    bail!("{} has to be packed on Linux", path.display())
}

/// In the folder beside `bae.exe` that BAE looks for plug-ins in first
/// (`bae_platform::AppDirs::own_folders`).
const PLUG_INS_NOTE: &str = "\
插件放在这里：AE 的 .aex 文件（连同它自带的文件夹），或者 BAE 的插件文件夹。
直接放在 bae.exe 旁边不行，要放进这个文件夹。放好以后重新打开 BAE，
或者在“首选项 > 插件和脚本文件夹”里点“重新查找”。

升级 BAE：把新的安装包解压到同一个地方、覆盖旧文件，放在这里的插件都还在。
把旧文件夹整个删掉再解压，或者解压到别的地方，这里的插件就没有了。
想升级时完全不用管，请放到你自己的文件夹，换哪个版本的 BAE 都会去那里找：
    C:\\Users\\<你的用户名>\\AppData\\Local\\BAE\\Plug-ins
    （打开方法：把 %LOCALAPPDATA%\\BAE\\Plug-ins 粘贴到文件资源管理器的地址栏，按回车）

名字写在括号里的文件夹，比如“(停用)”，会跳过。
蓝宝石、Red Giant 这类有安装程序的插件，要用它自己的安装程序装。

Put plug-ins here: After Effects .aex files (with the folders they come with), or BAE plug-in
folders. Not beside bae.exe, but in this folder. Then open BAE again, or choose
Search Again in Preferences > Plug-in & Script Folders.

Updating BAE: when the new package is unpacked to the same place, over the old files, the
plug-ins in here stay. They are gone when the old folder is deleted first, and are not there when
the new one is unpacked somewhere else. To never think about it, put them in your own folder,
where every version of BAE looks:
    C:\\Users\\<your name>\\AppData\\Local\\BAE\\Plug-ins
    (paste %LOCALAPPDATA%\\BAE\\Plug-ins into the address bar of File Explorer and press Enter)

A folder with its name in parentheses, such as \"(off)\", is passed over.
Plug-ins that have an installer (Sapphire, Red Giant) have to be installed with it.
";

/// The same for scripts.
const SCRIPTS_NOTE: &str = "\
脚本放在这里（.jsx、.jsxbin）：出现在“文件 > 脚本”里。
面板脚本放进这里的 ScriptUI Panels：出现在“窗口”菜单里。
直接放在 bae.exe 旁边不行，要放进这个文件夹。放好以后重新打开 BAE，
或者在“首选项 > 插件和脚本文件夹”里点“重新查找”。
装给 AE 的脚本不用拷过来，BAE 会在原处找到。

升级 BAE：把新的安装包解压到同一个地方、覆盖旧文件，放在这里的脚本都还在。
把旧文件夹整个删掉再解压，或者解压到别的地方，这里的脚本就没有了。
想升级时完全不用管，请放到你自己的文件夹，换哪个版本的 BAE 都会去那里找：
    C:\\Users\\<你的用户名>\\AppData\\Local\\BAE\\Scripts
    （打开方法：把 %LOCALAPPDATA%\\BAE\\Scripts 粘贴到文件资源管理器的地址栏，按回车）

Put scripts here (.jsx, .jsxbin): they are in File > Scripts.
Scripts with a panel go into ScriptUI Panels in here: they are in the Window menu.
Not beside bae.exe, but in this folder. Then open BAE again, or choose
Search Again in Preferences > Plug-in & Script Folders.
Scripts installed for After Effects are found where they are.

Updating BAE: when the new package is unpacked to the same place, over the old files, the scripts
in here stay. They are gone when the old folder is deleted first, and are not there when the new
one is unpacked somewhere else. To never think about it, put them in your own folder, where every
version of BAE looks:
    C:\\Users\\<your name>\\AppData\\Local\\BAE\\Scripts
    (paste %LOCALAPPDATA%\\BAE\\Scripts into the address bar of File Explorer and press Enter)
";

/// The folders for what the user adds, beside `bae.exe`: in each only its note, with a name that
/// nothing of the user's has. So a package unpacked over an older one takes nothing away.
const USER_FOLDERS: [(&str, &str, &str); 2] = [
    ("Plug-ins", "BAE - put plug-ins here.txt", PLUG_INS_NOTE),
    ("Scripts", "BAE - put scripts here.txt", SCRIPTS_NOTE),
];

/// Verify the resources Explorer uses for the icon and file properties.
fn check_exe_resources(exe: &Path) -> Result<()> {
    const RT_VERSION: u16 = 16;
    let bytes = fs::read(exe).with_context(|| format!("failed to read {}", exe.display()))?;
    let has = |kind| {
        icon::pe_has_resource(&bytes, kind).with_context(|| format!("reading {}", exe.display()))
    };
    if !has(icon::RT_GROUP_ICON)? {
        bail!(
            "{} has no icon resource; apps/bae/build.rs should link {}/bae.res",
            exe.display(),
            icon::ICON_DIR
        );
    }
    if !has(RT_VERSION)? {
        bail!(
            "{} has no VERSIONINFO resource; rebuild bae with apps/bae/build.rs",
            exe.display()
        );
    }
    Ok(())
}

/// Ad-hoc signs the assembled bundle and verifies it.
///
/// On Apple Silicon the linker already gives the executable an ad-hoc signature, but that
/// signature does not seal `Info.plist` or `Resources/`. Inside a bundle it is therefore
/// invalid ("code has no resources but signature indicates they must be present"), and
/// Gatekeeper reports a downloaded copy as damaged with no way to open it (#105).
///
/// Signs inside out without `--deep`: every executable in `Contents/MacOS` first, then the
/// bundle itself (which re-signs the main executable with the bundle identifier and writes
/// `Contents/_CodeSignature/CodeResources`). No hardened runtime: it would turn on library
/// validation, and BAE loads unsigned plugin libraries. A Developer ID signature and
/// notarization replace this once there is an Apple developer account.
fn sign_bundle_ad_hoc(app: &Path) -> Result<()> {
    let macos = app.join("Contents").join("MacOS");
    let mut executables = fs::read_dir(&macos)
        .with_context(|| format!("failed to read {}", macos.display()))?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<io::Result<Vec<_>>>()?;
    executables.sort();
    for code in executables.iter().map(PathBuf::as_path).chain([app]) {
        sign_ad_hoc(code)?;
    }
    verify_bundle_signature(app)
}

/// Signs one executable or bundle as a package has it.
pub(crate) fn sign_ad_hoc(code: &Path) -> Result<()> {
    // Match the shipped arm64 bundle even on macOS 15, where codesign defaults to 4 KiB.
    util::run(
        Command::new("codesign")
            .args(["--force", "--sign", "-", "--pagesize", "16384"])
            .arg(code),
    )
}

/// `codesign --verify --deep --strict`: the check Gatekeeper's "damaged" verdict comes from.
fn verify_bundle_signature(app: &Path) -> Result<()> {
    util::run(
        Command::new("codesign")
            .args(["--verify", "--deep", "--strict", "--verbose=2"])
            .arg(app),
    )
    .context("BAE.app does not have a valid code signature")
}

fn recreate_dir(dir: &Path) -> Result<()> {
    if dir.exists() {
        fs::remove_dir_all(dir).with_context(|| format!("failed to remove {}", dir.display()))?;
    }
    fs::create_dir_all(dir).with_context(|| format!("failed to create {}", dir.display()))
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).with_context(|| format!("failed to write {}", path.display()))
}

fn copy_file(from: &Path, to: &Path) -> Result<()> {
    fs::copy(from, to)
        .with_context(|| format!("failed to copy {} to {}", from.display(), to.display()))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Info.plist
// ---------------------------------------------------------------------------

enum Plist<'a> {
    String(&'a str),
    Bool(bool),
    Array(Vec<Plist<'a>>),
    Dict(Vec<(&'a str, Plist<'a>)>),
}

fn strings<'a>(items: &[&'a str]) -> Plist<'a> {
    Plist::Array(items.iter().map(|s| Plist::String(s)).collect())
}

/// One `CFBundleDocumentTypes` entry: BAE is the owner and editor of `uti`. The document
/// icon is composed by macOS from the app icon (`CFBundleTypeIconSystemGenerated`).
fn document_type<'a>(name: &'a str, uti: &'a str, package: bool) -> Plist<'a> {
    use Plist::{Bool, Dict, String as Str};
    let mut entries = vec![
        ("CFBundleTypeName", Str(name)),
        ("CFBundleTypeRole", Str("Editor")),
        ("LSHandlerRank", Str("Owner")),
        ("LSItemContentTypes", strings(&[uti])),
        ("CFBundleTypeIconSystemGenerated", Bool(true)),
    ];
    if package {
        entries.push(("LSTypeIsPackage", Bool(true)));
    }
    Dict(entries)
}

/// One `UTExportedTypeDeclarations` entry for a file name extension.
fn exported_type<'a>(
    uti: &'a str,
    description: &'a str,
    conforms_to: &[&'a str],
    extension: &'a str,
) -> Plist<'a> {
    use Plist::{Dict, String as Str};
    Dict(vec![
        ("UTTypeIdentifier", Str(uti)),
        ("UTTypeDescription", Str(description)),
        ("UTTypeConformsTo", strings(conforms_to)),
        (
            "UTTypeTagSpecification",
            Dict(vec![("public.filename-extension", strings(&[extension]))]),
        ),
    ])
}

/// The bundle's `Info.plist` (XML property list), of a package made at `built`
/// (seconds since 1970).
pub fn info_plist(version: &str, built: u64) -> String {
    use Plist::{Array, Bool, String as Str};
    let bundle_version = bundle_version(version);
    let build = bundle_build(built);
    let entries = [
        ("CFBundleName", Str(BUNDLE_NAME)),
        ("CFBundleDisplayName", Str(BUNDLE_NAME)),
        ("CFBundleIdentifier", Str(BUNDLE_ID)),
        ("CFBundleExecutable", Str(APP_BIN)),
        ("CFBundlePackageType", Str("APPL")),
        ("CFBundleShortVersionString", Str(bundle_version)),
        ("CFBundleVersion", Str(&build)),
        ("CFBundleInfoDictionaryVersion", Str("6.0")),
        ("CFBundleIconFile", Str(ICON_NAME)),
        ("LSMinimumSystemVersion", Str(MIN_MACOS)),
        ("NSHighResolutionCapable", Bool(true)),
        ("NSSupportsAutomaticGraphicsSwitching", Bool(true)),
        (
            "LSApplicationCategoryType",
            Str("public.app-category.video"),
        ),
        ("NSHumanReadableCopyright", Str("Apache-2.0")),
        // A `.bae` or `.baez` project is one file. A `.bae` folder of an earlier
        // version is a package: Finder shows it as one document that opens in BAE on
        // double-click too.
        (
            "CFBundleDocumentTypes",
            Array(vec![
                document_type("BAE Project", PROJECT_UTI, true),
                document_type("BAE Project Package", PACKAGE_UTI, false),
                // After Effects projects open in BAE (#866), only from "Open With" and
                // Dock drops: never the default over After Effects. By extension, as
                // AE's own bundle declares it (there is no public UTI for `.aep`).
                Plist::Dict(vec![
                    ("CFBundleTypeName", Str("After Effects Project")),
                    ("CFBundleTypeRole", Str("Viewer")),
                    ("LSHandlerRank", Str("Alternate")),
                    ("CFBundleTypeExtensions", strings(&["aep"])),
                ]),
                // Accept footage drops on the Dock without becoming the default viewer.
                Plist::Dict(vec![
                    ("CFBundleTypeName", Str("Footage")),
                    ("CFBundleTypeRole", Str("Viewer")),
                    ("LSHandlerRank", Str("Alternate")),
                    (
                        "LSItemContentTypes",
                        strings(&[
                            "public.png",
                            "public.jpeg",
                            "public.tiff",
                            "com.adobe.photoshop-image",
                            "com.adobe.photoshop-large-image",
                            "org.webmproject.webp",
                            "com.ilm.openexr-image",
                            "com.apple.quicktime-movie",
                            "public.mpeg-4",
                            "com.microsoft.waveform-audio",
                            "public.aiff-audio",
                            "public.mp3",
                            "org.xiph.flac",
                        ]),
                    ),
                ]),
                document_type("BAE Project", PROJECT_FILE_UTI, false),
            ]),
        ),
        (
            "UTExportedTypeDeclarations",
            Array(vec![
                exported_type(
                    PROJECT_UTI,
                    "BAE Project",
                    &["com.apple.package", "public.composite-content"],
                    "bae",
                ),
                exported_type(
                    PACKAGE_UTI,
                    "BAE Project Package",
                    &["public.data", "public.composite-content"],
                    "baez",
                ),
                exported_type(
                    PROJECT_FILE_UTI,
                    "BAE Project",
                    &["public.data", "public.composite-content"],
                    "bae",
                ),
            ]),
        ),
    ];
    let mut xml = String::from(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" ",
        "\"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
        "<plist version=\"1.0\">\n",
    ));
    write_plist(&mut xml, &Plist::Dict(entries.into()), 0);
    xml.push_str("</plist>\n");
    xml
}

/// Appends `value` as plist XML, one element per line, indented with tabs.
fn write_plist(xml: &mut String, value: &Plist<'_>, depth: usize) {
    let pad = "\t".repeat(depth);
    match value {
        Plist::String(s) => xml.push_str(&format!("{pad}<string>{}</string>\n", xml_escape(s))),
        Plist::Bool(true) => xml.push_str(&format!("{pad}<true/>\n")),
        Plist::Bool(false) => xml.push_str(&format!("{pad}<false/>\n")),
        Plist::Array(items) => {
            xml.push_str(&format!("{pad}<array>\n"));
            for item in items {
                write_plist(xml, item, depth + 1);
            }
            xml.push_str(&format!("{pad}</array>\n"));
        }
        Plist::Dict(entries) => {
            xml.push_str(&format!("{pad}<dict>\n"));
            for (key, item) in entries {
                xml.push_str(&format!("{pad}\t<key>{}</key>\n", xml_escape(key)));
                write_plist(xml, item, depth + 1);
            }
            xml.push_str(&format!("{pad}</dict>\n"));
        }
    }
}

/// macOS wants up to three dot-separated integers: drop SemVer pre-release/build suffixes.
fn bundle_version(version: &str) -> &str {
    version.split(['-', '+']).next().unwrap_or(version)
}

/// The build number of a package: when it was made (UTC), as `2026.1222.955`.
/// Of several BAEs of one version, macOS keeps opening projects in the first
/// one it saw; it moves to a higher build number once that one was started.
fn bundle_build(built: u64) -> String {
    let (year, month, day) = civil_from_days(built / 86_400);
    let minutes = built % 86_400 / 60;
    format!(
        "{year}.{}.{}",
        u32::from(month) * 100 + u32::from(day),
        minutes / 60 * 100 + minutes % 60
    )
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Zip
// ---------------------------------------------------------------------------

/// Zips the Windows package at the archive root in sorted order.
fn zip_dir(src: &Path, zip_path: &Path, stamp: DateTime) -> Result<()> {
    let file = File::create(zip_path)
        .with_context(|| format!("failed to create {}", zip_path.display()))?;
    let mut zip = ZipWriter::new(BufWriter::new(file));
    let base = SimpleFileOptions::default()
        .system(System::Unix)
        .last_modified_time(stamp);
    let mut entries = Vec::new();
    collect_entries(src, "", &mut entries)?;
    for (name, path, is_dir) in entries {
        if is_dir {
            zip.add_directory(name, base.unix_permissions(0o755))?;
            continue;
        }
        let mode = if name.ends_with(".exe") { 0o755 } else { 0o644 };
        zip.start_file(
            name,
            base.compression_method(CompressionMethod::Deflated)
                .compression_level(Some(9))
                .unix_permissions(mode),
        )?;
        let mut input =
            File::open(&path).with_context(|| format!("failed to open {}", path.display()))?;
        io::copy(&mut input, &mut zip)
            .with_context(|| format!("failed to compress {}", path.display()))?;
    }
    zip.finish()?
        .flush()
        .with_context(|| format!("failed to write {}", zip_path.display()))
}

/// Depth-first, sorted: (relative name with `/`, absolute path, is directory).
fn collect_entries(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf, bool)>) -> Result<()> {
    let mut children = fs::read_dir(dir)
        .with_context(|| format!("failed to read {}", dir.display()))?
        .collect::<io::Result<Vec<_>>>()?;
    children.sort_by_key(fs::DirEntry::file_name);
    for child in children {
        let name = child.file_name().to_string_lossy().into_owned();
        let rel = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        let path = child.path();
        if child.file_type()?.is_dir() {
            out.push((rel.clone(), path.clone(), true));
            collect_entries(&path, &rel, out)?;
        } else {
            out.push((rel, path, false));
        }
    }
    Ok(())
}

/// When the package is made, in seconds since 1970: `SOURCE_DATE_EPOCH` when set
/// (reproducible builds), otherwise now.
fn build_time() -> u64 {
    std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs())
        })
}

/// Unix seconds to a zip (MS-DOS) timestamp; out-of-range times become 1980-01-01.
fn dos_datetime(unix_secs: u64) -> DateTime {
    let (year, month, day) = civil_from_days(unix_secs / 86_400);
    let secs_of_day = unix_secs % 86_400;
    let (Ok(year), Ok(hour), Ok(minute), Ok(second)) = (
        u16::try_from(year),
        u8::try_from(secs_of_day / 3600),
        u8::try_from(secs_of_day / 60 % 60),
        u8::try_from(secs_of_day % 60),
    ) else {
        return DateTime::default();
    };
    DateTime::from_date_and_time(year, month, day, hour, minute, second).unwrap_or_default()
}

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian calendar
/// (Howard Hinnant's `civil_from_days`, restricted to non-negative days).
fn civil_from_days(days: u64) -> (u64, u8, u8) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    // month is 1..=12 and day 1..=31 by construction.
    (year, month as u8, day as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nobody gets a BAE that takes its updates from somewhere else.
    #[test]
    fn a_program_for_trying_updates_is_known() {
        let words = include_str!("../../crates/bae-update/src/keys.rs");
        assert!(words.contains(std::str::from_utf8(TRYING).unwrap()));
        assert!(!takes_other_releases(b"MZ and nothing of it"));
        assert!(takes_other_releases(&[b"MZ\0", TRYING, b"\0more"].concat()));
    }

    /// 2023-11-14 22:13:20 UTC.
    const BUILT: u64 = 1_700_000_000;

    #[test]
    fn plist_has_every_required_key() {
        let xml = info_plist("0.1.0", BUILT);
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist"));
        assert!(xml.ends_with("</dict>\n</plist>\n"));
        for (key, value) in [
            ("CFBundleName", "<string>BAE</string>"),
            ("CFBundleDisplayName", "<string>BAE</string>"),
            (
                "CFBundleIdentifier",
                "<string>io.github.felixdad.bae</string>",
            ),
            ("CFBundleExecutable", "<string>bae</string>"),
            ("CFBundlePackageType", "<string>APPL</string>"),
            ("CFBundleShortVersionString", "<string>0.1.0</string>"),
            ("CFBundleVersion", "<string>2023.1114.2213</string>"),
            ("CFBundleInfoDictionaryVersion", "<string>6.0</string>"),
            ("CFBundleIconFile", "<string>bae</string>"),
            ("LSMinimumSystemVersion", "<string>12.0</string>"),
            ("NSHighResolutionCapable", "<true/>"),
            ("NSSupportsAutomaticGraphicsSwitching", "<true/>"),
            (
                "LSApplicationCategoryType",
                "<string>public.app-category.video</string>",
            ),
            ("NSHumanReadableCopyright", "<string>Apache-2.0</string>"),
        ] {
            let pair = format!("\t<key>{key}</key>\n\t{value}\n");
            assert!(xml.contains(&pair), "missing {pair:?} in\n{xml}");
        }
        // Every element on its own line and every container closed.
        for (open, close) in [("<dict>", "</dict>"), ("<array>", "</array>")] {
            assert_eq!(xml.matches(open).count(), xml.matches(close).count());
        }
        for uti in [PROJECT_UTI, PACKAGE_UTI, PROJECT_FILE_UTI] {
            // Declared as a document type and exported as a type.
            assert_eq!(xml.matches(&format!("<string>{uti}</string>")).count(), 2);
        }
        assert!(xml.contains("<key>LSTypeIsPackage</key>"));
        assert!(xml.contains("\t\t\t\t<string>com.apple.package</string>\n"));
    }

    /// macOS parses the plist and finds the document types where Launch Services
    /// looks for them (#115).
    #[cfg(target_os = "macos")]
    #[test]
    fn plutil_reads_the_document_types() {
        let path = scratch_dir("plist").join("Info.plist");
        fs::write(&path, info_plist("0.1.0", BUILT)).unwrap();
        let plutil = |args: &[&str]| {
            let out = Command::new("plutil")
                .args(args)
                .arg(&path)
                .output()
                .unwrap();
            assert!(out.status.success(), "plutil {args:?}: {out:?}");
            String::from_utf8(out.stdout).unwrap().trim().to_owned()
        };
        plutil(&["-lint"]);
        let get = |key: &str| plutil(&["-extract", key, "raw", "-o", "-"]);
        assert_eq!(get("CFBundleIconFile"), "bae");
        // .aep: "Open With" only, never the default over After Effects (#866).
        assert_eq!(get("CFBundleDocumentTypes.2.LSHandlerRank"), "Alternate");
        assert_eq!(
            get("CFBundleDocumentTypes.2.CFBundleTypeExtensions.0"),
            "aep"
        );
        assert_eq!(get("CFBundleDocumentTypes.2.CFBundleTypeRole"), "Viewer");
        assert_eq!(get("CFBundleDocumentTypes.3.LSHandlerRank"), "Alternate");
        assert_eq!(
            get("CFBundleDocumentTypes.3.LSItemContentTypes.0"),
            "public.png"
        );
        assert_eq!(
            get("CFBundleDocumentTypes.0.LSItemContentTypes.0"),
            PROJECT_UTI
        );
        assert_eq!(get("CFBundleDocumentTypes.0.LSTypeIsPackage"), "true");
        assert_eq!(get("CFBundleDocumentTypes.0.CFBundleTypeRole"), "Editor");
        assert_eq!(
            get("CFBundleDocumentTypes.1.LSItemContentTypes.0"),
            PACKAGE_UTI
        );
        assert_eq!(
            get(
                "UTExportedTypeDeclarations.0.UTTypeTagSpecification.public\\.filename-extension.0"
            ),
            "bae"
        );
        assert_eq!(
            get("UTExportedTypeDeclarations.0.UTTypeConformsTo.0"),
            "com.apple.package"
        );
        assert_eq!(
            get(
                "UTExportedTypeDeclarations.1.UTTypeTagSpecification.public\\.filename-extension.0"
            ),
            "baez"
        );
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn bundle_version_drops_semver_suffixes() {
        assert_eq!(bundle_version("0.1.0"), "0.1.0");
        assert_eq!(bundle_version("1.2.3-alpha.1"), "1.2.3");
        assert_eq!(bundle_version("1.2.3+build.5"), "1.2.3");
        assert!(info_plist("1.0.0-rc.1", BUILT).contains("<string>1.0.0</string>"));
    }

    /// Higher with every later package, and than the 0.1.1 and 0.2.0 that had
    /// their version here; no leading zeros.
    #[test]
    fn bundle_builds_grow() {
        let day = 86_400;
        let new_year = 1_798_761_600; // 2027-01-01 00:00 UTC
        let builds = [
            (new_year - 60, "2026.1231.2359"),
            (new_year, "2027.101.0"),
            (new_year + 5 * 60, "2027.101.5"),
            (new_year + 9 * 3_600 + 5 * 60, "2027.101.905"),
            (new_year + 31 * day, "2027.201.0"),
        ];
        let mut last = vec![0, 2, 0];
        for (built, expected) in builds {
            let build = bundle_build(built);
            assert_eq!(build, expected);
            let numbers: Vec<u32> = build.split('.').map(|n| n.parse().unwrap()).collect();
            assert!(numbers > last, "{build}");
            last = numbers;
        }
    }

    #[test]
    fn xml_is_escaped() {
        assert_eq!(xml_escape("a&b<c>\"d'"), "a&amp;b&lt;c&gt;&quot;d&apos;");
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(civil_from_days(1_700_000_000 / 86_400), (2023, 11, 14));
    }

    #[test]
    fn dos_timestamps() {
        let t = dos_datetime(1_700_000_000); // 2023-11-14 22:13:20 UTC
        assert_eq!(
            (
                t.year(),
                t.month(),
                t.day(),
                t.hour(),
                t.minute(),
                t.second()
            ),
            (2023, 11, 14, 22, 13, 20)
        );
        // Before 1980 is not representable: falls back to 1980-01-01.
        let t = dos_datetime(0);
        assert_eq!((t.year(), t.month(), t.day()), (1980, 1, 1));
    }

    fn scratch_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("bae-xtask-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A workspace rooted at the real repository (for LICENSE / README.md).
    fn test_workspace(target_directory: &Path) -> Workspace {
        Workspace {
            workspace_root: Path::new(env!("CARGO_MANIFEST_DIR")).join(".."),
            target_directory: target_directory.to_owned(),
            packages: Vec::new(),
        }
    }

    /// (name, is directory, unix mode) of every entry.
    fn zip_entries(path: &Path) -> Vec<(String, bool, u32)> {
        let mut archive = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
        (0..archive.len())
            .map(|i| {
                let entry = archive.by_index(i).unwrap();
                (
                    entry.name().unwrap().into_owned(),
                    entry.is_dir(),
                    entry.unix_mode().unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn macos_bundle_layout() {
        let tmp = scratch_dir("mac");
        let binary = tmp.join("bae-input");
        fs::write(&binary, b"binary").unwrap();
        let runner = tmp.join("runner-input");
        fs::write(&runner, b"runner").unwrap();
        let binaries = Binaries {
            app: &binary,
            runner: &runner,
        };
        let app =
            assemble_macos_bundle(&test_workspace(&tmp), binaries, "0.1.0", BUILT, &tmp).unwrap();
        assert_eq!(file_name(&app), "BAE.app");
        let contents = app.join("Contents");
        assert_eq!(fs::read(contents.join("MacOS/bae")).unwrap(), b"binary");
        assert_eq!(
            fs::read(contents.join("MacOS/bae-aex-runner")).unwrap(),
            b"runner"
        );
        assert_eq!(
            fs::read_to_string(contents.join("Info.plist")).unwrap(),
            info_plist("0.1.0", BUILT)
        );
        let resources = contents.join("Resources");
        assert!(resources.join("bae.icns").is_file());
        assert!(resources.join("LICENSE").is_file());
        for (_, license) in THIRD_PARTY_NOTICES {
            assert!(resources.join("ThirdPartyNotices").join(license).is_file());
        }
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn the_market_comes_along() {
        let tmp = scratch_dir("market");
        let (from, to) = (tmp.join("market"), tmp.join("to"));
        let ws = Workspace {
            workspace_root: tmp.clone(),
            ..test_workspace(&tmp)
        };
        copy_market(&ws, &to).unwrap();
        assert!(!to.exists(), "nothing was signed yet");

        fs::create_dir_all(from.join("packages")).unwrap();
        fs::write(from.join("packages/ours-1.0.0.baeplugin"), b"ours").unwrap();
        let (size, sha256) =
            crate::sign::signature::measure(&from.join("packages/ours-1.0.0.baeplugin")).unwrap();
        let package = |url: &str| serde_json::json!({"url": url, "size": size, "sha256": sha256});
        let catalog = serde_json::json!({"number": 3, "plugins": [
            {"versions": [{"package": package("packages/ours-1.0.0.baeplugin")}]},
            {"versions": [{"package": package("https://github.com/a/b/releases/download/v1/b.baeplugin")}]},
        ]});
        let text = format!("BAE-MARKET 3\ned25519 0\n{catalog}\n");
        fs::write(from.join("catalog.signed"), &text).unwrap();
        copy_market(&ws, &to).unwrap();
        let there = |name: &str| fs::read(to.join("market").join(name)).unwrap();
        assert_eq!(there("catalog.signed"), text.as_bytes());
        assert_eq!(there("packages/ours-1.0.0.baeplugin"), b"ours");
        assert_eq!(fs::read_dir(to.join("market/packages")).unwrap().count(), 1);

        // An effect of ours is there at once: its files, not a package of them. One with a script
        // is not.
        let mut zip = ZipWriter::new(File::create(from.join("packages/dots.baeplugin")).unwrap());
        for name in ["bae-plugin.toml", "shaders/dots.wgsl"] {
            let options = SimpleFileOptions::default();
            zip.start_file(name, options).unwrap();
            zip.write_all(name.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let (size, sha256) =
            crate::sign::signature::measure(&from.join("packages/dots.baeplugin")).unwrap();
        for (level, unpacked) in [("content", true), ("script", false)] {
            let catalog = serde_json::json!({"number": 4, "plugins": [
                {"id": "org.bae.dots", "kind": "effect", "versions": [{"level": level, "package":
                    {"url": "packages/dots.baeplugin", "size": size, "sha256": sha256}}]},
            ]});
            let text = format!("BAE-MARKET 4\ned25519 0\n{catalog}\n");
            fs::write(from.join("catalog.signed"), &text).unwrap();
            let to = tmp.join(level);
            copy_market(&ws, &to).unwrap();
            let shader = to.join("market/built-in/org.bae.dots/shaders/dots.wgsl");
            assert_eq!(shader.is_file(), unpacked);
            let package = to.join("market/packages/dots.baeplugin");
            assert_eq!(package.is_file(), !unpacked);
        }
        fs::write(from.join("catalog.signed"), &text).unwrap();

        // Another package than the one that was signed does not go out.
        fs::write(from.join("packages/ours-1.0.0.baeplugin"), b"mine").unwrap();
        assert!(copy_market(&ws, &to).is_err());
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn windows_package_layout() {
        let tmp = scratch_dir("win");
        let binary = tmp.join("bae-input.exe");
        fs::write(&binary, b"MZ").unwrap();
        let runner = tmp.join("runner-input.exe");
        fs::write(&runner, b"MZ").unwrap();
        let shaders = tmp.join("baked");
        let records = shaders.join("v1");
        fs::create_dir_all(&records).unwrap();
        fs::write(records.join("test.dxbc"), b"packaged record").unwrap();
        fs::write(records.join("writer.lock"), b"").unwrap();
        fs::write(records.join("writing.tmp"), b"incomplete").unwrap();
        let target = Target {
            triple: "x86_64-pc-windows-msvc".into(),
            explicit: true,
        };
        let binaries = Binaries {
            app: &binary,
            runner: &runner,
        };
        let (stage, zip) = package_windows(
            &test_workspace(&tmp),
            binaries,
            "0.1.0",
            &target,
            &tmp,
            DateTime::default(),
            (Some(&shaders), true),
        )
        .unwrap();
        assert_eq!(file_name(&stage), "BAE-0.1.0-x86_64-windows");
        assert_eq!(file_name(&zip), "BAE-0.1.0-x86_64-windows.zip");
        // What is in there says so, all of it.
        let packed = bae_delta::Packed::read(&stage).unwrap();
        let files = zip_entries(&zip)
            .into_iter()
            .filter(|(_, folder, _)| !folder);
        assert!(packed.official && packed.files.len() == files.count() - 1);
        assert_eq!(packed.changed(&stage), None);
        let names = zip_entries(&zip).into_iter().map(|e| e.0);
        // (What is in there changes with every plug-in: `the_market_comes_along`.)
        let names: Vec<String> = names.filter(|n| !n.starts_with("market/")).collect();
        // Unpacked over an older BAE: what the user put into it is all there.
        let installed = tmp.join("installed");
        let mine = [
            "Plug-ins/Glow.aex",
            "Plug-ins/README.txt",
            "Plug-ins/Maker/Look.aex",
            "Plug-ins/com.example.tint/bae-plugin.toml",
            "Scripts/README.txt",
            "Scripts/do.jsx",
            "Scripts/ScriptUI Panels/panel.jsx",
        ];
        for name in mine {
            let path = installed.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, name).unwrap();
        }
        fs::write(installed.join("bae.exe"), b"old").unwrap();
        let mut archive = zip::ZipArchive::new(File::open(&zip).unwrap()).unwrap();
        archive.extract(&installed).unwrap();
        assert_eq!(fs::read(installed.join("bae.exe")).unwrap(), b"MZ");
        for name in mine {
            assert_eq!(fs::read_to_string(installed.join(name)).unwrap(), name);
        }
        for (folder, name, _) in USER_FOLDERS {
            assert!(installed.join(folder).join(name).is_file());
        }
        fs::remove_dir_all(&tmp).unwrap();
        assert_eq!(
            names,
            [
                "LICENSE",
                "Plug-ins/",
                "Plug-ins/BAE - put plug-ins here.txt",
                "README.md",
                "Scripts/",
                "Scripts/BAE - put scripts here.txt",
                "Scripts/ScriptUI Panels/",
                "ThirdPartyNotices/",
                "ThirdPartyNotices/FFmpeg.txt",
                "ThirdPartyNotices/OpenColorIO-Configs.txt",
                "ThirdPartyNotices/Spectrum-Icons/",
                "ThirdPartyNotices/Spectrum-Icons/COPYRIGHT",
                "ThirdPartyNotices/Spectrum-Icons/LICENSE",
                "ThirdPartyNotices/Spectrum-Icons/NOTICE",
                "ThirdPartyNotices/Spectrum-Icons/README.md",
                "ThirdPartyNotices/UI-Skins/",
                "ThirdPartyNotices/UI-Skins/NOTICE",
                "ThirdPartyNotices/ufbx.txt",
                "bae-aex-runner.exe",
                "bae.exe",
                "files.json",
                "shaders/",
                "shaders/fxc/",
                "shaders/fxc/v1/",
                "shaders/fxc/v1/test.dxbc",
            ]
        );
    }

    /// What is in `folder` and has BAE in its path, below the folder.
    #[cfg(target_os = "linux")]
    fn named_bae(folder: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut folders = vec![folder.to_owned()];
        while let Some(inner) = folders.pop() {
            for entry in fs::read_dir(inner).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path.clone());
                }
                let below = path.strip_prefix(folder).unwrap().to_string_lossy();
                if below.contains("bae") || below.contains("after-effects") {
                    found.push(path);
                }
            }
        }
        found.sort();
        found
    }

    /// The names stay out of the package, and in the file beside it.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_linux_program_is_split_from_its_symbols() {
        let tmp = scratch_dir("strip");
        let program = std::env::current_exe().unwrap();
        let (bae, symbols) = (tmp.join("bae"), tmp.join("bae.debug"));
        assert!(strip(&program, &bae, Some(&symbols)).unwrap());
        let read = |path: &Path| fs::read(path).unwrap();
        assert!(!has_symbols(&read(&bae)) && has_symbols(&read(&symbols)));
        assert!(read(&bae).len() < read(&program).len());
        let runs = Command::new(&bae).arg("--list").output().unwrap();
        assert!(runs.status.success());
        // One that has none, and what is no program.
        fs::remove_file(&symbols).unwrap();
        let script = tmp.join("script");
        fs::write(&script, "#!/bin/sh\n").unwrap();
        for program in [&bae, &script] {
            let copy = tmp.join("copy");
            assert!(!strip(program, &copy, Some(&symbols)).unwrap());
            assert!(read(&copy) == read(program) && !symbols.exists());
        }
        fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_package_layout() {
        let tmp = scratch_dir("linux");
        let binary = tmp.join("bae");
        fs::write(&binary, "#!/bin/sh\necho it runs\n").unwrap();
        let target = Target {
            triple: "x86_64-unknown-linux-gnu".into(),
            explicit: false,
        };
        let ws = test_workspace(&tmp);
        let (stage, archive) = package_linux(&ws, &binary, "0.2.5", &target, &tmp, None).unwrap();
        assert_eq!(file_name(&stage), "BAE-0.2.5-x86_64-linux");
        assert_eq!(file_name(&archive), "BAE-0.2.5-x86_64-linux.tar.gz");
        assert!(stage.join("ThirdPartyNotices/ufbx.txt").is_file());
        // With the plug-ins that come with BAE, some of them unpacked.
        assert!(stage.join("market/catalog.signed").is_file());
        assert!(
            stage
                .join("market/built-in/org.bae.halftone/bae-plugin.toml")
                .is_file()
        );

        // As somebody gets it: unpacked, installed, started, removed.
        let user = tmp.join("a user");
        fs::create_dir_all(&user).unwrap();
        let tar = |c: &mut Command| assert!(c.status().unwrap().success());
        tar(Command::new("tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(&user));
        let run = |script: &str, arguments: &[&str], prefix: Option<&Path>| {
            let mut script = Command::new(user.join(script));
            script.args(arguments).env("HOME", user.join("home"));
            match prefix {
                Some(prefix) => script.env("PREFIX", prefix),
                None => script.env_remove("PREFIX"),
            };
            script.status().unwrap().success()
        };
        let prefix = user.join("prefix");
        // (What it replaces: an older one with other names.)
        let old = prefix.join("share/icons/hicolor/scalable/apps/bae.svg");
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(&old, "old").unwrap();
        for _ in 0..2 {
            let script = "BAE-0.2.5-x86_64-linux/install.sh";
            assert!(run(script, &[], Some(&prefix)));
        }
        assert!(!old.exists());
        let program = prefix.join("bin/bae");
        let said = Command::new(&program).output().unwrap().stdout;
        assert_eq!(said, b"it runs\n");
        for file in [
            "market/catalog.signed",
            "ThirdPartyNotices/ufbx.txt",
            "manual/index.html",
        ] {
            assert!(prefix.join("lib/bae").join(file).is_file(), "{file}");
        }
        let entry = prefix.join("share/applications/io.github.felixdad.bae.desktop");
        let entry = fs::read_to_string(entry).unwrap();
        let exec = format!("Exec=\"{}\" %F", prefix.join("lib/bae/bae").display());
        assert!(entry.contains(&exec), "{entry}");
        assert!(entry.contains("Comment[zh_CN]="), "{entry}");
        let types = prefix.join("share/mime/packages/io.github.felixdad.bae.xml");
        let types = fs::read_to_string(types).unwrap();
        let endings = [
            "bae",
            "baez",
            "baeplugin",
            "aep",
            "aet",
            "aepx",
            "ffx",
            "mogrt",
        ];
        for ending in endings {
            assert!(types.contains(&format!("\"*.{ending}\"")), "{ending}");
        }
        let kinds = entry.lines().find_map(|l| l.strip_prefix("MimeType="));
        let kinds: Vec<_> = kinds.unwrap().split_terminator(';').collect();
        for kind in &kinds {
            assert!(types.contains(&format!("type=\"{kind}\"")), "{kind}");
        }
        assert_eq!(types.matches("<mime-type ").count(), kinds.len());
        assert_eq!(types.matches("zh_CN").count(), kinds.len());
        // The icon that both name, in every size.
        let icons = prefix.join("share/icons/hicolor");
        assert!(entry.contains(&format!("\nIcon={BUNDLE_ID}\n")), "{entry}");
        let named = format!("<icon name=\"{BUNDLE_ID}\"/>");
        assert_eq!(types.matches(&named).count(), kinds.len());
        assert!(
            icons
                .join(format!("scalable/apps/{BUNDLE_ID}.svg"))
                .is_file()
        );
        for size in icon::HICOLOR_SIZES {
            let file = icons.join(format!("{size}x{size}/apps/{BUNDLE_ID}.png"));
            let png = png::Decoder::new(io::BufReader::new(File::open(file).unwrap()));
            let picture = png.read_info().unwrap();
            assert_eq!(picture.info().size(), (size.into(), size.into()));
        }

        // Removed with the script that stayed with it: only what the user put in is left.
        let own = prefix.join("lib/bae/Plug-ins/mine.txt");
        fs::write(&own, "mine").unwrap();
        assert!(!run("prefix/lib/bae/install.sh", &[], None));
        assert!(program.exists(), "it installed itself over itself");
        assert!(run("prefix/lib/bae/install.sh", &["--remove"], None));
        let left = ["lib/bae", "lib/bae/Plug-ins", "lib/bae/Plug-ins/mine.txt"];
        assert_eq!(named_bae(&prefix), left.map(|name| prefix.join(name)));
        fs::remove_dir_all(&tmp).unwrap();
    }
}
