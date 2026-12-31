//! Help ▸ Report a Problem…, Provide Feedback… and the button in Preferences ▸ About, where the
//! project takes no reports of this build ([`bae_platform::links::TAKES_REPORTS`]): the report in
//! a window, for the user to go on with and to copy. Nothing is sent.

use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use bae_app::Resources;
use bae_gpu::GpuContext;
use bae_platform::AppDirs;
use bae_ui::dialog;
use bae_ui::theme::color;
use egui::vec2;

use crate::i18n::tr;

const TITLE: &str = "Report a Problem";
const HOW: &str = "Write down what you did and what came of it, then copy all of it and give it to whoever looks after this copy of BAE. Nothing is sent from here. The names of your files are left out; names of compositions and layers can still be in it.";
const QUESTIONS: &str = "What I did:


What I expected:


What happened instead:


——————
";
/// How long "Copied" stays, in seconds.
const COPIED: f64 = 1.5;
/// What is taken of the log and of a crash report, in lines.
const LINES: usize = 40;
/// What is taken of one message in the log, in lines.
const MESSAGE: usize = 10;
/// So much of the log's end is looked at for them.
const LOG_END: u64 = 512 * 1024;
/// No line of them is longer, in characters.
const LINE: usize = 400;
/// An older crash is another problem.
const LATELY: Duration = Duration::from_secs(7 * 24 * 60 * 60);

pub const ZH: &[(&str, &str)] = &[
    (TITLE, "报告问题"),
    (
        HOW,
        "写下你做了什么、出了什么问题，然后全部复制，发给维护这个 BAE 的人。这里什么都不会发出去。文件名已经去掉，但里面可能还有合成和图层的名称。",
    ),
    (
        QUESTIONS,
        "我做了什么：


本来应该：


实际上：


——————
",
    ),
    ("System: ", "系统："),
    ("Desktop: ", "桌面："),
    ("Window: ", "窗口："),
    ("Graphics card: ", "显卡："),
    ("Logs: ", "日志："),
    ("Copy All", "全部复制"),
    ("The last crash:", "最近一次崩溃："),
    ("What the log says went wrong:", "日志里说出了什么问题："),
    ("Reading the log...", "正在读日志..."),
];

/// What was pressed that the shell does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Logs,
    Close,
}

/// The window while it is open.
pub struct Report {
    text: String,
    /// The part of it that BAE found out, from a thread: it has parts of files in it.
    comes: Option<mpsc::Receiver<String>>,
    known: String,
    /// What the user wrote into the last one, until the text is there.
    written: Option<Written>,
    /// When it was copied, and what.
    copied: Option<(f64, String)>,
}

/// What the user wrote into the window and did not copy before it was closed.
#[derive(Clone, Debug, PartialEq)]
pub enum Written {
    /// Above what BAE found out, which is looked up again.
    Above(String),
    /// In that part, too (a name taken out of it, say): all of the text, as it was left.
    All(String),
}

/// What the text is made of.
struct Known {
    /// The card BAE draws with, or why there is none.
    gpu: Result<Arc<GpuContext>, String>,
    /// How large the window is, where there is one.
    window: String,
    log: Option<PathBuf>,
    dirs: Option<AppDirs>,
    home: Option<PathBuf>,
}

impl Report {
    /// `written`: what [`Self::written`] was when the last one was closed.
    pub fn new(ctx: &egui::Context, resources: &Resources, written: Option<Written>) -> Self {
        let scale = ctx.pixels_per_point();
        let size = ctx.content_rect().size() * scale;
        let known = Known {
            gpu: (resources.get::<Arc<GpuContext>>().cloned()).ok_or("—".to_owned()),
            window: format!("{:.0}x{:.0}, {:.0} %", size.x, size.y, scale * 100.0),
            log: bae_platform::logging::current_log_file(),
            dirs: resources.get::<AppDirs>().cloned(),
            home: bae_platform::dirs::home_dir(),
        };
        let (say, comes) = mpsc::channel();
        let thread = std::thread::Builder::new().name("bae-report".into());
        let read = move || {
            bae_platform::logging::flush();
            let _ = say.send(known.text());
        };
        if let Err(error) = thread.spawn(read) {
            tracing::warn!("no text for the report: {error}");
        }
        Self {
            text: String::new(),
            comes: Some(comes),
            known: String::new(),
            written,
            copied: None,
        }
    }

    /// The text is complete, but for what the user writes: `known` is what BAE found out.
    fn begin(&mut self, known: String) {
        self.text = match self.written.take() {
            Some(Written::All(text)) => text,
            Some(Written::Above(text)) => text + &known,
            None => tr(QUESTIONS).to_owned() + &known,
        };
        (self.known, self.comes) = (known, None);
    }

    /// What the user wrote into it and did not copy, for the next one.
    pub fn written(self) -> Option<Written> {
        if self.comes.is_some() {
            return self.written;
        }
        if self.copied.is_some_and(|(_, text)| text == self.text) {
            return None;
        }
        match self.text.strip_suffix(&*self.known) {
            Some(above) if above == tr(QUESTIONS) => None,
            Some(above) => Some(Written::Above(above.to_owned())),
            None => Some(Written::All(self.text)),
        }
    }

    /// Draws the window; what was pressed.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Pressed> {
        if let Some(comes) = &self.comes {
            match comes.try_recv() {
                Ok(known) => self.begin(known),
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(50));
                }
                // (There was no thread: the user writes all of it.)
                Err(mpsc::TryRecvError::Disconnected) => self.begin(String::new()),
            }
        }
        let id = egui::Id::new("bae.report-a-problem");
        let shown = dialog::window(ctx, id, tr(TITLE), |ui| self.contents(ui));
        match shown {
            Some(pressed) => pressed,
            None => dialog::closed_by_title_bar(ctx, id).then_some(Pressed::Close),
        }
    }

    fn contents(&mut self, ui: &mut egui::Ui) -> Option<Pressed> {
        let room = ui.ctx().content_rect().size();
        ui.set_width(640.0_f32.min(room.x - 60.0));
        ui.add(egui::Label::new(tr(HOW)).wrap());
        ui.add_space(6.0);
        let high = 380.0_f32.min(room.y - 200.0);
        egui::ScrollArea::vertical()
            .max_height(high)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let hint = match self.comes {
                    Some(_) => tr("Reading the log..."),
                    None => "",
                };
                let field = egui::TextEdit::multiline(&mut self.text)
                    .desired_width(f32::INFINITY)
                    .min_size(vec2(0.0, high))
                    .hint_text(hint)
                    .interactive(self.comes.is_none());
                ui.add(field);
            });
        ui.add_space(9.0);
        let (mut pressed, mut copy) = (None, false);
        ui.horizontal(|ui| {
            if dialog::button(ui, tr("Open Log Folder"), 0.0).clicked() {
                pressed = Some(Pressed::Logs);
            }
            let row = vec2(ui.available_width(), 24.0);
            let from_right = egui::Layout::right_to_left(egui::Align::Center);
            ui.allocate_ui_with_layout(row, from_right, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if dialog::pill(ui, tr("Close"), false, true).clicked() {
                    pressed = Some(Pressed::Close);
                }
                let there = self.comes.is_none();
                copy = dialog::pill(ui, tr("Copy All"), true, there).clicked();
                self.say_copied(ui);
            });
        });
        match dialog::keys(ui.ctx(), self.comes.is_none()) {
            dialog::Outcome::Ok => copy = true,
            dialog::Outcome::Cancel => pressed = Some(Pressed::Close),
            dialog::Outcome::None => {}
        }
        if copy {
            ui.ctx().copy_text(self.text.clone());
            self.copied = Some((ui.input(|i| i.time), self.text.clone()));
        }
        pressed
    }

    fn say_copied(&self, ui: &mut egui::Ui) {
        let left = |at: f64| at + COPIED - ui.input(|i| i.time);
        let left = self.copied.as_ref().map(|(at, _)| left(*at));
        if let Some(left) = left.filter(|left| *left > 0.0) {
            ui.label(egui::RichText::new(tr("Copied")).color(color::TEXT_DIM));
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(left));
        }
    }
}

/// What `bae report` prints, which has no window: the same but for the questions.
#[cfg(target_os = "linux")]
pub fn printed(gpu: Result<Arc<GpuContext>, String>, dirs: Option<AppDirs>) -> String {
    let log = dirs
        .as_ref()
        .and_then(|dirs| newest(&dirs.logs, "", ".log"));
    let known = Known {
        gpu,
        window: String::new(),
        log,
        dirs,
        home: bae_platform::dirs::home_dir(),
    };
    known.text()
}

impl Known {
    /// One line each: what it is about, and what is known of it.
    fn facts(&self) -> Vec<(&'static str, String)> {
        let build = match env!("BAE_BUILD_SHA") {
            "" => String::new(),
            commit => format!(", {}", commit.get(..12).unwrap_or(commit)),
        };
        let desktop = [
            "XDG_CURRENT_DESKTOP",
            "KDE_SESSION_VERSION",
            "XDG_SESSION_TYPE",
        ];
        let desktop = desktop.iter().filter_map(|name| std::env::var(name).ok());
        let gpu = match &self.gpu {
            Ok(gpu) => {
                let info = gpu.adapter_info();
                let driver = format!("{} {}", info.driver, info.driver_info);
                format!("{} ({:?}, {})", info.name, info.backend, driver.trim())
            }
            Err(why) => why.clone(),
        };
        #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
        let mut facts = vec![
            (
                "BAE: ",
                format!("{}{build}", bae_platform::version_details()),
            ),
            ("System: ", bae_platform::system::name()),
            ("Desktop: ", desktop.collect::<Vec<_>>().join(" ")),
            ("Window: ", self.window.clone()),
            ("Graphics card: ", gpu),
        ];
        #[cfg(target_os = "linux")]
        {
            let cache = self.dirs.as_ref().map(|dirs| dirs.cache.clone());
            let gpu = self.gpu.as_ref().ok().cloned();
            facts.extend(crate::computer_linux::facts(gpu, cache.unwrap_or_default()));
        }
        let logs = self
            .dirs
            .as_ref()
            .map(|dirs| dirs.logs.display().to_string());
        facts.push(("Logs: ", logs.unwrap_or_default()));
        facts
    }

    fn text(&self) -> String {
        let mut text = String::new();
        for (what, found) in self.facts() {
            if !found.is_empty() {
                text += &format!("{}{found}\n", tr(what));
            }
        }
        // (What BAE noted for its crash reports: the window system, a card that stopped.)
        for (what, found) in bae_platform::crash::context() {
            if what != "gpu" {
                text += &format!("{what}: {found}\n");
            }
        }
        let crashes = self
            .dirs
            .as_ref()
            .map(|dirs| last_crash(&dirs.crash_reports));
        for (title, lines) in [
            ("The last crash:", crashes.unwrap_or_default()),
            (
                "What the log says went wrong:",
                self.log.as_deref().map(problems).unwrap_or_default(),
            ),
        ] {
            if !lines.is_empty() {
                text += &format!("\n{}\n{}\n", tr(title), lines.join("\n"));
            }
        }
        match self.home.as_ref().and_then(|home| home.to_str()) {
            Some(home) => without_names(&text, home),
            None => text,
        }
    }
}

/// Whose folders they are and what is in them is nobody's business. Of a path in the `home` folder
/// or on a disk that was plugged in only the kind of file stays (`~/….mov`), but for BAE's own
/// folders (`~/.cache/bae/media/…`).
fn without_names(text: &str, home: &str) -> String {
    let home = home.trim_end_matches('/');
    let mut text = match home {
        "" => text.to_owned(),
        _ => masked(text, home, "~"),
    };
    for disks in ["/run/media", "/media", "/mnt"] {
        text = masked(&text, disks, disks);
    }
    text
}

/// `text` without what the paths below the folder `place` say; it is called `name` there.
fn masked(text: &str, place: &str, name: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(place) {
        clean.push_str(&rest[..at]);
        let before = clean.chars().next_back();
        rest = &rest[at + place.len()..];
        // (`/home/ann` is not the beginning of `/home/anna`, and `/usr/share/media` no disk.)
        let longer = rest.starts_with(|c: char| c.is_alphanumeric() || "-_".contains(c));
        let deeper = before.is_some_and(|c| c.is_alphanumeric() || "~._-…".contains(c));
        if longer || deeper && name != "~" {
            clean.push_str(place);
            continue;
        }
        clean.push_str(name);
        if !rest.starts_with('/') {
            continue;
        }
        // It ends with the quote or the bracket it began with. (The last one: a name can have
        // some, too.) Else where the line does, or where it goes on with a reason.
        let line = &rest[..rest.find('\n').unwrap_or(rest.len())];
        let closes = match before {
            Some(quote @ ('"' | '\'' | '`')) => Some(quote),
            Some('“') => Some('”'),
            Some('‘') => Some('’'),
            Some('(') => Some(')'),
            _ => None,
        };
        let closed = closes.and_then(|closes| line.rfind(closes));
        let end = closed.or_else(|| line.find(": ")).unwrap_or(line.len());
        clean.push_str(&kept(&rest[..end]));
        rest = &rest[end..];
    }
    clean.push_str(rest);
    clean
}

/// What stays of `path`, which begins with `/` below such a folder.
fn kept(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').skip(1).collect();
    let hidden = parts.first().is_some_and(|part| part.starts_with('.'));
    let own = parts.iter().position(|part| *part == "bae");
    let keep = match (hidden, own) {
        (true, Some(own)) => (own + 2).min(parts.len()),
        (true, None) => 1,
        (false, _) => 0,
    };
    let mut kept: String = parts[..keep]
        .iter()
        .map(|part| format!("/{part}"))
        .collect();
    if keep < parts.len() {
        kept.push_str("/…");
        let kind = Path::new(path).extension().and_then(|kind| kind.to_str());
        let known = |kind: &&str| kind.len() <= 8 && kind.chars().all(char::is_alphanumeric);
        if let Some(kind) = kind.filter(known) {
            kept.push_str(&format!(".{kind}"));
        }
    }
    kept
}

/// The file in `folder` that was written last, of those with such a name.
fn newest(folder: &Path, begins: &str, ends: &str) -> Option<PathBuf> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let named = |path: &PathBuf| {
        let name = path.file_name().and_then(|n| n.to_str());
        name.is_some_and(|n| n.starts_with(begins) && n.ends_with(ends))
    };
    let written = |path: &PathBuf| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    // (Of one time: a name begins with it, too.)
    let files = files.map(|entry| entry.path()).filter(named);
    files.max_by_key(|path| (written(path), path.clone()))
}

/// The newest crash report, as far as its stack; nothing when it is no news.
fn last_crash(reports: &Path) -> Vec<String> {
    let Some(newest) = newest(reports, "crash-", ".txt") else {
        return Vec::new();
    };
    let at = std::fs::metadata(&newest).and_then(|m| m.modified());
    if !at.is_ok_and(|at| at.elapsed().is_ok_and(|ago| ago < LATELY)) {
        return Vec::new();
    }
    let text = std::fs::read(&newest).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let lines = text.lines().take_while(|line| *line != "backtrace:");
    let lines = lines.filter(|line| !line.trim().is_empty());
    lines.take(2 * LINES).map(cut).collect()
}

/// The last warnings and errors of a log.
fn problems(log: &Path) -> Vec<String> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = std::fs::File::open(log)?;
        let length = file.metadata()?.len();
        file.seek(SeekFrom::Start(length.saturating_sub(LOG_END)))?;
        let mut end = Vec::new();
        file.take(LOG_END).read_to_end(&mut end)?;
        Ok(end)
    };
    let text = read().unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    // (`2026-12-31T09:44:54.293581Z  WARN bae_ui::theme: …`)
    let is_problem = |line: &&str| {
        let level = line.split_whitespace().nth(1);
        level.is_some_and(|level| matches!(level, "WARN" | "ERROR"))
    };
    let mut last: Vec<String> = (text.lines().rev().filter(is_problem).take(LINES))
        .map(cut)
        .collect();
    last.reverse();
    last
}

fn cut(line: &str) -> String {
    match line.char_indices().nth(LINE) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    fn known(folder: &Path) -> Known {
        Known {
            gpu: Err("Test Card (Vulkan, test 1.0)".into()),
            window: "1920x1080, 150 %".into(),
            log: Some(folder.join("bae.log")),
            dirs: Some(AppDirs {
                logs: folder.join(".state/bae/logs"),
                crash_reports: folder.join("crashes"),
                ..AppDirs::under_root(folder)
            }),
            home: Some(folder.to_owned()),
        }
    }

    /// The text says what is known, what went wrong last, and not whose computer it is.
    #[test]
    fn a_report_says_what_is_known() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path();
        let said = known(path).text();
        for part in [
            bae_platform::VERSION,
            "Test Card (Vulkan, test 1.0)",
            &bae_platform::system::name(),
            "1920x1080, 150 %",
            "~/.state/bae/logs",
        ] {
            assert!(said.contains(part), "{part} is not in {said}");
        }
        assert!(!said.contains(tr("The last crash:")));
        assert!(!said.contains(tr("What the log says went wrong:")));

        std::fs::create_dir(path.join("crashes")).unwrap();
        for (name, message) in [("1", "the older one"), ("2", "the newer one")] {
            let file = path.join(format!("crashes/crash-2026010{name}-000000-1.txt"));
            let text = format!("BAE crash report\n\nmessage:\n{message}\n\nbacktrace:\n deep\n");
            std::fs::write(file, text).unwrap();
        }
        let mut log = String::from("2026-12-31T09:44:54Z  WARN first: too old\n");
        for n in 0..60 {
            log += &format!("2026-12-31T09:44:55Z  INFO some: thing {n}\n");
            log += &format!(
                "2026-12-31T09:44:55Z ERROR some: trouble {n}: \"{}/For Anna/Film.aep\" is gone\n",
                path.display()
            );
        }
        log += &format!(
            "2026-12-31T09:44:56Z  WARN long: {}\n",
            "长".repeat(2 * LINE)
        );
        std::fs::write(path.join("bae.log"), log).unwrap();
        let said = known(path).text();
        assert!(said.contains("the newer one") && !said.contains("the older one"));
        assert!(!said.contains("deep"), "{said}");
        assert!(said.contains("trouble 59: \"~/….aep\" is gone"), "{said}");
        assert!(
            !said.contains("INFO") && !said.contains("too old"),
            "{said}"
        );
        assert_eq!(said.matches("trouble").count(), LINES - 1);
        assert!(!said.contains(&*path.to_string_lossy()), "{said}");
    }

    #[test]
    fn a_report_does_not_say_whose_files_they_are() {
        for (line, clean) in [
            ("/home/ann", "~"),
            ("nothing in /home/ann.", "nothing in ~."),
            ("/home/anna/a.mov", "/home/anna/a.mov"),
            ("/home/ann/.local/state/bae/logs", "~/.local/state/bae/logs"),
            (
                "/home/ann/.local/share/bae/autosave/For Anna.bae: full",
                "~/.local/share/bae/autosave/….bae: full",
            ),
            (
                "/home/ann/.cache/bae/media/a.pcm",
                "~/.cache/bae/media/….pcm",
            ),
            ("/home/ann/.wine/drive_c/Anna.aex", "~/.wine/….aex"),
            (
                "cannot open /home/ann/My Films/Film (Anna).aep: No such file",
                "cannot open ~/….aep: No such file",
            ),
            (
                "\"/home/ann/Tom's \\\"b\\\".mov\" is gone",
                "\"~/….mov\" is gone",
            ),
            ("'/home/ann/Tom's film' is gone", "'~/…' is gone"),
            ("(/home/ann/a (1) b)", "(~/…)"),
            ("“/home/ann/长/片.MOV”\n/home/ann/x", "“~/….MOV”\n~/…"),
            ("/home/ann/notes. all of them", "~/…"),
            ("file:///home/ann/a%20b.mov", "file://~/….mov"),
            ("/run/media/ann/Disk/a.mov", "/run/media/….mov"),
            ("/mnt/nas/Anna/a.mov: gone", "/mnt/….mov: gone"),
            ("/usr/share/media/a.mov", "/usr/share/media/a.mov"),
        ] {
            assert_eq!(without_names(line, "/home/ann"), clean, "{line}");
        }
        // (Who has no home folder of their own.)
        for home in ["", "/"] {
            assert_eq!(without_names("/a/b", home), "/a/b");
        }
    }

    /// What the user wrote into it is copied with the rest, and nothing is opened.
    #[test]
    fn it_is_copied_as_a_whole() {
        let _ = bae_platform::take_launches();
        let mut h = Harness::builder()
            .with_size(vec2(900.0, 700.0))
            .build_ui_state(
                |ui, (report, pressed): &mut (Report, Vec<Pressed>)| {
                    if bae_ui::testing::first_pass_installs_fonts(ui.ctx()) {
                        return;
                    }
                    pressed.extend(report.show(ui.ctx()));
                },
                (
                    Report::new(&egui::Context::default(), &Resources::default()),
                    Vec::new(),
                ),
            );
        for _ in 0..1000 {
            h.run_steps(2);
            if h.state().0.comes.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(h.state().0.text.contains(bae_platform::VERSION));
        h.state_mut().0.text.insert_str(0, "It fell over. ");
        h.run_steps(2);
        h.get_by_label(tr("Copy All")).click();
        h.step();
        let copied = h
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|c| match c {
                egui::OutputCommand::CopyText(text) => Some(text.clone()),
                _ => None,
            });
        assert_eq!(copied.as_deref(), Some(h.state().0.text.as_str()));
        assert!(copied.unwrap().starts_with("It fell over. "));
        h.run_steps(2);
        assert!(h.query_by_label(tr("Copied")).is_some());
        h.get_by_label(tr("Open Log Folder")).click();
        h.run_steps(2);
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert_eq!(h.state().1, [Pressed::Logs, Pressed::Close]);
        assert!(
            !h.get_by_label(tr("Copy All"))
                .accesskit_node()
                .is_disabled()
        );
        assert_eq!(bae_platform::take_launches(), []);
    }
}
