//! What a report of a problem says of the computer (`bae report`, Help ▸ Report a Problem...): what
//! BAE draws, plays and reads movies with, and which of the programs and fonts it works with are
//! there. Linux only: there the owner of the computer puts all of that together.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use bae_app::{AppBuilder, AppModule};
use bae_gpu::{GpuContext, GpuContextDescriptor, wgpu};
use bae_platform::cli::CliSubcommand;
use bae_platform::system;

/// A line of the report: what it is about, and what was found out.
pub type Fact = (&'static str, String);

/// What a driver or a program has not said by then is not in the report.
const PATIENCE: Duration = Duration::from_secs(10);
/// How long one program has for its answer.
const ONE: Duration = Duration::from_secs(3);
/// How long the graphics driver has to start. (The first time it reads its files from the disk.)
const DRIVER: Duration = Duration::from_secs(20);
/// How long there is for the fonts, which are asked for five times: one after the other they
/// would be late together.
const FONTS: Duration = Duration::from_secs(6);

/// (What was found out is in English everywhere: it is for whoever mends BAE.)
pub const ZH: &[(&str, &str)] = &[
    ("Memory: ", "内存："),
    ("Screens: ", "屏幕："),
    ("Graphics cards in it: ", "装有的显卡："),
    ("Vulkan drivers: ", "Vulkan 驱动："),
    ("Graphics memory: ", "显存："),
    ("Performance level: ", "性能档位："),
    ("Movies are read with: ", "读取影片用的是："),
    ("Movies are written with: ", "写出影片用的是："),
    ("Sound: ", "声音："),
    ("Fonts: ", "字体："),
    ("Programs for dialogs and links: ", "对话框和链接用的程序："),
    ("Files that may be open: ", "可以同时打开的文件数："),
    ("Disk of the cache: ", "缓存所在的磁盘："),
    ("Program: ", "程序："),
    ("Set by hand: ", "手动设置的变量："),
    (LATE, "没有及时回答的："),
];

const LATE: &str = "Did not answer in time: ";

/// What finds a line out.
type Question = (&'static str, Box<dyn FnOnce() -> String + Send>);

pub fn facts(gpu: Option<Arc<GpuContext>>, cache: PathBuf) -> Vec<Fact> {
    within(PATIENCE, questions(gpu, cache))
}

fn questions(gpu: Option<Arc<GpuContext>>, cache: PathBuf) -> Vec<Question> {
    let sys = Path::new("/sys/class/drm");
    vec![
        ("Memory: ", Box::new(memory)),
        ("Screens: ", Box::new(|| screens(sys))),
        ("Graphics cards in it: ", Box::new(|| cards(sys))),
        ("Vulkan drivers: ", Box::new(vulkan_drivers)),
        (
            "Graphics memory: ",
            Box::new(move || gpu.as_deref().and_then(heaps).unwrap_or_default()),
        ),
        ("Performance level: ", Box::new(level)),
        ("Movies are read with: ", Box::new(reads_movies)),
        ("Movies are written with: ", Box::new(writes_movies)),
        ("Sound: ", Box::new(sound)),
        ("Fonts: ", Box::new(fonts)),
        ("Programs for dialogs and links: ", Box::new(programs)),
        ("Files that may be open: ", Box::new(open_files)),
        ("Disk of the cache: ", Box::new(move || disk(&cache))),
        ("Program: ", Box::new(program)),
        ("Set by hand: ", Box::new(variables)),
    ]
}

/// Asks for everything at once, each on a thread of its own: some of it is drivers' and other
/// programs' to say, and one that hangs takes nothing else with it. The answers come in the order
/// of the questions, and what is missing after `time` is named in the end.
fn within(time: Duration, questions: Vec<Question>) -> Vec<Fact> {
    let (say, hear) = mpsc::channel();
    let mut answers: Vec<(&str, Option<String>)> = Vec::new();
    for (n, (what, find)) in questions.into_iter().enumerate() {
        answers.push((what, None));
        let say = say.clone();
        let thread = std::thread::Builder::new().name("bae-report-facts".into());
        let asked = thread.spawn(move || {
            let _ = say.send((n, find()));
        });
        if let Err(error) = asked {
            tracing::warn!("{what}not found out for the report: {error}");
        }
    }
    drop(say);
    let until = Instant::now() + time;
    let next = || {
        let left = until.saturating_duration_since(Instant::now());
        hear.recv_timeout(left).ok()
    };
    for (n, answer) in std::iter::from_fn(next) {
        answers[n].1 = Some(answer);
    }
    let late = answers.iter().filter(|(_, answer)| answer.is_none());
    let late: Vec<_> = late.map(|(what, _)| what.trim_end_matches(": ")).collect();
    let late = (!late.is_empty()).then(|| (LATE, late.join(", ")));
    let known = answers.into_iter().filter_map(|(what, a)| Some((what, a?)));
    known.chain(late).collect()
}

fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / f64::from(1 << 30))
}

fn memory() -> String {
    let there = bae_platform::memory::total_bytes();
    there.map(gb).unwrap_or_default()
}

/// The first line of a small file of the system's.
fn line(file: &Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    Some(text.lines().next().unwrap_or_default().trim().to_owned())
}

/// The entries of a folder by name, in their order.
fn entries(folder: &Path) -> Vec<(String, PathBuf)> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut all: Vec<_> = files
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    all.sort();
    all
}

/// The screens that are on, with their size: `DP-1 3840x2160`. (`card1-DP-1` in `sys`.)
fn screens(sys: &Path) -> String {
    let screens = entries(sys).into_iter().filter_map(|(name, folder)| {
        let socket = name.strip_prefix("card")?.split_once('-')?.1;
        (line(&folder.join("status"))? == "connected").then(|| {
            // (The one it is made for comes first.)
            let size = line(&folder.join("modes")).unwrap_or_default();
            format!("{socket} {size}").trim_end().to_owned()
        })
    });
    screens.collect::<Vec<_>>().join(", ")
}

/// The graphics cards, whether BAE can use them or not: `NVIDIA 10de:2684 (nvidia)`.
fn cards(sys: &Path) -> String {
    let cards = entries(sys).into_iter().filter_map(|(name, folder)| {
        name.strip_prefix("card")?.parse::<u32>().ok()?;
        let id = |what| {
            let id = line(&folder.join("device").join(what))?;
            Some(id.trim_start_matches("0x").to_owned())
        };
        let (vendor, device) = (id("vendor")?, id("device")?);
        let maker = match &*vendor {
            "1002" => "AMD ",
            "10de" => "NVIDIA ",
            "8086" => "Intel ",
            _ => "",
        };
        let driver = std::fs::read_link(folder.join("device/driver")).ok();
        let driver = driver.as_deref().and_then(Path::file_name);
        let driver = driver.map_or("no driver".into(), |name| name.to_string_lossy());
        Some(format!("{maker}{vendor}:{device} ({driver})"))
    });
    cards.collect::<Vec<_>>().join(", ")
}

/// What is installed to draw with, by the names of its files: `radeon_icd.x86_64`.
fn vulkan_drivers() -> String {
    let folders = ["/etc/vulkan/icd.d", "/usr/share/vulkan/icd.d"];
    let files = folders.iter().flat_map(|f| entries(Path::new(f)));
    let names: Vec<_> = files
        .filter_map(|(name, _)| Some(name.strip_suffix(".json")?.to_owned()))
        .collect();
    match names.is_empty() {
        true => "none".into(),
        false => names.join(", "),
    }
}

/// The card's memory in the pieces its driver names, and how much of it the processor sees: all
/// of it with Resizable BAR, else a window of 256 MB.
fn heaps(gpu: &GpuContext) -> Option<String> {
    // SAFETY: only asks the adapter, which `gpu` keeps alive, what it has.
    let memory = unsafe {
        let adapter = gpu.adapter().as_hal::<wgpu::hal::api::Vulkan>()?;
        let instance = adapter.shared_instance().raw_instance();
        instance.get_physical_device_memory_properties(adapter.raw_physical_device())
    };
    let count = |n: u32, most: usize| usize::try_from(n).map_or(most, |n| n.min(most));
    let heaps = &memory.memory_heaps[..count(memory.memory_heap_count, 16)];
    let kinds = &memory.memory_types[..count(memory.memory_type_count, 32)];
    // (VK_MEMORY_HEAP_DEVICE_LOCAL_BIT)
    let heaps: Vec<_> = (heaps.iter().map(|h| (h.size, h.flags.as_raw() & 1 != 0))).collect();
    // (VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT and _HOST_VISIBLE_BIT)
    let seen = |heap: usize| {
        let mut kinds = kinds.iter();
        kinds.any(|k| k.heap_index as usize == heap && k.property_flags.as_raw() & 3 == 3)
    };
    let seen = (0..heaps.len()).filter(|heap| seen(*heap)).collect();
    Some(heaps_text(&heaps, seen))
}

/// `heaps`: the size of each, and whether it is the card's own; `seen`: those of the card's that
/// the processor writes to.
fn heaps_text(heaps: &[(u64, bool)], seen: Vec<usize>) -> String {
    let of = |own: bool| {
        let sizes = heaps.iter().filter(|h| h.1 == own).map(|h| gb(h.0));
        sizes.collect::<Vec<_>>().join(" + ")
    };
    let largest = heaps.iter().filter(|h| h.1).map(|h| h.0).max();
    let window = seen.iter().filter_map(|heap| heaps.get(*heap)).map(|h| h.0);
    let bar = match (window.max(), largest) {
        (Some(window), Some(largest)) if window >= largest => "yes".into(),
        (Some(window), _) => format!("no ({} MB)", window >> 20),
        (None, _) => "no".into(),
    };
    let computers = match of(false) {
        none if none.is_empty() => none,
        sizes => format!(", {sizes} of the computer's"),
    };
    format!("{}{computers}; Resizable BAR: {bar}", of(true))
}

fn level() -> String {
    use bae_gpu::level::{self, Chosen};
    if level::machine().is_none() {
        return String::new();
    }
    match level::chosen() {
        Chosen::Auto => level::automatic().key().into(),
        Chosen::Level(chosen) => {
            format!("{} (automatic: {})", chosen.key(), level::automatic().key())
        }
        Chosen::Custom(_) => format!("custom (automatic: {})", level::automatic().key()),
    }
}

/// What is wrong with a graphics driver that crashes, or never answers. `other`, a BAE that asks
/// the driver, goes first: whoever opens such a one says nothing any more.
fn driver_fails(other: &mut Command, time: Duration) -> Option<String> {
    use std::os::unix::process::ExitStatusExt as _;
    match system::output_within(other, time) {
        Ok((ended, _)) => {
            let signal = ended.signal()?;
            Some(format!("the graphics driver crashes (signal {signal})"))
        }
        Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
            let time = time.as_secs();
            Some(format!("the graphics driver does not answer ({time} s)"))
        }
        // (Then it is asked here.)
        Err(_) => None,
    }
}

/// The file of a library that BAE has opened, by the beginning of its name.
fn opened(library: &str) -> Option<String> {
    let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
    let files = maps
        .lines()
        .filter_map(|line| line.find('/').map(|at| &line[at..]));
    let named = |file: &&str| {
        file.rsplit('/')
            .next()
            .is_some_and(|f| f.starts_with(library))
    };
    files.into_iter().find(named).map(str::to_owned)
}

fn reads_movies() -> String {
    match bae_media::component::installed() {
        true => opened("libavcodec.so").unwrap_or_else(|| "FFmpeg".into()),
        false => "nothing: no libraries of FFmpeg that fit".into(),
    }
}

fn writes_movies() -> String {
    let program = std::env::var_os("BAE_FFMPEG").filter(|v| !v.is_empty());
    let program = PathBuf::from(program.unwrap_or_else(|| "ffmpeg".into()));
    let program = match program.is_dir() {
        true => program.join("bin/ffmpeg"),
        false => program,
    };
    // (`ffmpeg version n8.1.2 Copyright (c) …`)
    match says_within(ONE, &program, &["-version"]) {
        Some(text) => {
            let words = text.split_whitespace().take(3);
            words
                .filter(|w| *w != "version")
                .collect::<Vec<_>>()
                .join(" ")
        }
        None => "nothing: the program ffmpeg is not there".into(),
    }
}

/// What it goes through and how many outputs there are. (Not their names: they can have the user's
/// in them.)
fn sound() -> String {
    sound_of(&bae_media::playback::OutputDevices::enumerate())
}

fn sound_of(devices: &bae_media::playback::OutputDevices) -> String {
    let outputs = match devices.outputs.len() {
        // (One that answers says its name, with or without outputs.)
        0 if devices.away && devices.system.is_empty() => {
            return "the sound server does not answer".into();
        }
        0 => "no output".into(),
        1 => "1 output".into(),
        n => format!("{n} outputs"),
    };
    match devices.system.is_empty() {
        true => outputs,
        false => format!("{}, {outputs}", devices.system),
    }
}

/// What is there for the fonts most projects have, and for what no Latin font has.
fn fonts() -> String {
    let until = Instant::now() + FONTS;
    let says = |program: &str, arguments: &[&str]| {
        let left = until.saturating_duration_since(Instant::now());
        says_within(left.min(ONE), Path::new(program), arguments)
    };
    let mut found = Vec::new();
    for name in ["Arial", "Times New Roman", "Courier New"] {
        let family = says("fc-match", &["-f", "%{family[0]}", name]);
        found.push(format!("{name}: {}", family.unwrap_or_else(|| "?".into())));
    }
    for (what, script) in [("emoji", ":lang=und-zsye"), ("Chinese", ":lang=zh-cn")] {
        let families = says("fc-list", &["-f", "%{family[0]}\n", script]);
        let families = families.unwrap_or_else(|| "?".into());
        let mut families: Vec<_> = families.lines().filter(|f| !f.is_empty()).collect();
        families.sort_unstable();
        found.push(format!("{what}: {}", families.first().unwrap_or(&"none")));
    }
    found.join("; ")
}

fn programs() -> String {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let there =
        |name: &&str| std::env::split_paths(&path).any(|folder| folder.join(name).is_file());
    let all = ["kdialog", "zenity", "xdg-open", "curl"];
    let (there, not): (Vec<_>, Vec<_>) = all.into_iter().partition(there);
    let mut found = there.join(", ");
    if !not.is_empty() {
        found += &format!(" (not {})", not.join(", "));
    }
    let portals = entries(Path::new("/usr/share/xdg-desktop-portal/portals"));
    let portals = portals.iter().filter_map(|p| p.0.strip_suffix(".portal"));
    let portals = portals.collect::<Vec<_>>().join(", ");
    match portals.is_empty() {
        true => found + "; no portal",
        false => format!("{found}; portals: {portals}"),
    }
}

fn open_files() -> String {
    system::open_files().map_or_else(String::new, |n| n.to_string())
}

fn program() -> String {
    std::env::current_exe().map_or_else(|e| e.to_string(), |p| p.display().to_string())
}

fn disk(folder: &Path) -> String {
    use bae_platform::disk::{available_bytes, total_bytes};
    match (available_bytes(folder), total_bytes(folder)) {
        (Some(free), Some(all)) => format!("{} free of {}", gb(free), gb(all)),
        _ => String::new(),
    }
}

/// The variables that change what BAE does, but for those with a secret in them.
fn variables() -> String {
    let set = std::env::vars_os().filter_map(|(name, value)| {
        let (name, value) = (
            name.into_string().ok()?,
            value.to_string_lossy().into_owned(),
        );
        let ours = name.starts_with("BAE_") || name.starts_with("VK_") || name == "GDK_BACKEND";
        let secret = ["KEY", "TOKEN", "SECRET"]
            .iter()
            .any(|word| name.contains(word));
        (ours && !secret).then(|| format!("{name}={value}"))
    });
    let mut set: Vec<_> = set.collect();
    set.sort_unstable();
    // (A line each: of a path the rest of the line is left out.)
    set.join("\n  ")
}

/// What `program` prints; `None`: nothing, or it is not there, or it does not end in time.
fn says_within(time: Duration, program: &Path, arguments: &[&str]) -> Option<String> {
    let answer = system::output_within(Command::new(program).args(arguments), time);
    let text = String::from_utf8_lossy(&answer.ok()?.1).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// `bae report`.
#[derive(Debug, Default)]
pub struct ReportCliModule;

impl AppModule for ReportCliModule {
    fn name(&self) -> &str {
        "bae-report-cli"
    }

    fn build(&self, app: &mut AppBuilder) {
        let report = CliSubcommand::new(
            "report",
            "Print what a report of a problem needs: versions, graphics card, sound, fonts",
        )
        .with_run(|cx| {
            let desc = cx.app.resource::<GpuContextDescriptor>().cloned();
            let other = std::env::current_exe().map(Command::new).ok();
            let fails = other.and_then(|mut bae| driver_fails(bae.arg("gpu-info"), DRIVER));
            // (The sentence says what is missing where there is no card.)
            let gpu = match fails {
                Some(why) => Err(why),
                None => GpuContext::new_headless(desc.unwrap_or_default())
                    .map_err(|error| error.to_string()),
            };
            let dirs = cx.app.resource::<bae_platform::AppDirs>().cloned();
            let text = crate::ui::report::printed(gpu, dirs);
            // (Not `println`, which panics where nobody reads any more.)
            let _ = std::io::Write::write_all(&mut std::io::stdout(), text.as_bytes());
            // (Beside it: it is for who copies the text, not for who gets it.)
            let hint = "\nThe names of your files are left out; names of compositions and layers can still be in it.\n";
            let _ = std::io::Write::write_all(&mut std::io::stderr(), hint.as_bytes());
            Ok(ExitCode::SUCCESS)
        });
        let registry = app.registry::<CliSubcommand>();
        if let Err(error) = registry.register(app.current_owner(), "report", report) {
            tracing::warn!("no subcommand report: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, files: &[(&str, &str)]) {
        for (file, text) in files {
            let file = root.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
    }

    /// Cards and screens as the system lists them.
    #[test]
    fn cards_and_screens_are_named() {
        let folder = tempfile::tempdir().unwrap();
        let sys = folder.path();
        assert_eq!((cards(sys), screens(sys)), (String::new(), String::new()));
        write(
            sys,
            &[
                ("card0/device/vendor", "0x1002\n"),
                ("card0/device/device", "0x164e\n"),
                ("card1/device/vendor", "0x10de\n"),
                ("card1/device/device", "0x2684\n"),
                ("card1-DP-1/status", "connected\n"),
                ("card1-DP-1/modes", "3840x2160\n2560x1440\n"),
                ("card1-DP-2/status", "disconnected\n"),
                ("card1-HDMI-A-1/status", "connected\n"),
                ("card1-HDMI-A-1/modes", ""),
                ("renderD128/device/vendor", "0x10de\n"),
                ("version", "drm 1.1.0\n"),
            ],
        );
        std::os::unix::fs::symlink(
            "../../bus/pci/drivers/nvidia",
            sys.join("card1/device/driver"),
        )
        .unwrap();
        assert_eq!(
            cards(sys),
            "AMD 1002:164e (no driver), NVIDIA 10de:2684 (nvidia)"
        );
        assert_eq!(screens(sys), "DP-1 3840x2160, HDMI-A-1");
    }

    #[test]
    fn sound_says_the_server_and_how_many_outputs_it_has() {
        let said = |system: &str, outputs: usize, away: bool| {
            sound_of(&bae_media::playback::OutputDevices {
                system: system.into(),
                away,
                outputs: vec![<(String, String)>::default(); outputs].into(),
                ..Default::default()
            })
        };
        let pipewire = "PulseAudio (on PipeWire 1.6.2)";
        assert_eq!(said(pipewire, 2, false), format!("{pipewire}, 2 outputs"));
        assert_eq!(said(pipewire, 0, true), format!("{pipewire}, no output"));
        assert_eq!(said("ALSA", 1, false), "ALSA, 1 output");
        assert_eq!(said("", 0, true), "the sound server does not answer");
    }

    #[test]
    fn the_cards_memory_is_told_in_its_pieces() {
        let (mb, gb) = (1_u64 << 20, 1_u64 << 30);
        // Without Resizable BAR, with it, and in the processor.
        let window = [
            (16 * gb - 256 * mb, true),
            (32 * gb, false),
            (256 * mb, true),
        ];
        assert_eq!(
            heaps_text(&window, vec![2]),
            "15.8 GB + 0.2 GB, 32.0 GB of the computer's; Resizable BAR: no (256 MB)"
        );
        let all = [(16 * gb, true), (32 * gb, false)];
        assert_eq!(
            heaps_text(&all, vec![0]),
            "16.0 GB, 32.0 GB of the computer's; Resizable BAR: yes"
        );
        assert_eq!(
            heaps_text(&[(32 * gb, true)], vec![0]),
            "32.0 GB; Resizable BAR: yes"
        );
        assert_eq!(heaps_text(&[], vec![]), "; Resizable BAR: no");
    }

    #[test]
    fn a_library_that_is_open_is_found() {
        let libc = opened("libc.so").unwrap();
        assert!(Path::new(&libc).is_file(), "{libc}");
        assert_eq!(opened("libnobody.so"), None);
    }

    #[test]
    fn a_driver_that_does_not_start_is_told() {
        let fails = |bae: &str| {
            let mut other = Command::new("/bin/sh");
            driver_fails(other.args(["-c", bae]), Duration::from_secs(1))
        };
        let crashes = "the graphics driver crashes (signal 11)";
        assert_eq!(fails("kill -SEGV $$").as_deref(), Some(crashes));
        let hangs = "the graphics driver does not answer (1 s)";
        assert_eq!(fails("exec sleep 30").as_deref(), Some(hangs));
        // That there is no driver at all is for BAE itself to say.
        assert_eq!(fails("echo none; exit 1"), None);
        assert_eq!(driver_fails(&mut Command::new("/nobody/bae"), DRIVER), None);
    }

    /// One program that hangs is named, and the rest is there all the same.
    #[test]
    fn what_does_not_answer_is_named() {
        let (end, hangs) = mpsc::channel::<()>();
        let questions: Vec<Question> = vec![
            ("Sound: ", Box::new(|| "1 output".into())),
            (
                "Fonts: ",
                Box::new(move || {
                    let _ = hangs.recv();
                    "Arial".into()
                }),
            ),
            ("Program: ", Box::new(|| "/usr/lib/bae/bae".into())),
        ];
        let facts = within(Duration::from_secs(1), questions);
        let said = |what, answer: &str| (what, answer.to_owned());
        assert_eq!(
            facts,
            [
                said("Sound: ", "1 output"),
                said("Program: ", "/usr/lib/bae/bae"),
                said(LATE, "Fonts"),
            ]
        );
        drop(end);
    }

    /// What there is to say is said on every computer, and in Chinese.
    #[test]
    fn the_facts_come_in_their_order() {
        let questions = questions(None, std::env::temp_dir());
        let facts = within(Duration::from_secs(120), questions);
        let what: Vec<_> = facts.iter().map(|f| f.0).chain([LATE]).collect();
        let all: Vec<_> = ZH.iter().map(|f| f.0).collect();
        assert_eq!(what, all);
        let said = |what: &str| &facts.iter().find(|f| f.0 == what).unwrap().1;
        assert!(said("Memory: ").ends_with(" GB"));
        assert!(said("Disk of the cache: ").contains(" GB free of "));
        assert!(said("Fonts: ").starts_with("Arial: "));
        assert!(said("Files that may be open: ").parse::<u64>().is_ok());
        assert!(said("Graphics memory: ").is_empty());
    }
}
