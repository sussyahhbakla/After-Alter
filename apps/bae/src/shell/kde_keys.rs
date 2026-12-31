//! Keys that KDE keeps for itself: Ctrl+Alt+T opens its terminal, Alt+` goes through the windows
//! of a program, and BAE never hears them. BAE says once which of its own keys those are, by KDE's
//! settings as they are at the start, and opens their page when it is asked to. It changes nothing
//! there.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use bae_platform::AppDirs;
use bae_ui::dialog::{Alert, AlertButton, AlertKind};
use bae_ui::keymap::{Binding, Chord, Keymap};
use bae_ui::{Invocation, tr};

use super::{Proxy, Shell, UserEvent};
use crate::ui::{NoticeAction, PendingAlert};

/// The link of the notice, and the button of the box behind it.
pub const SHOW: &str = "kde.show_its_keys";
pub const SETTINGS: &str = "kde.open_key_settings";

/// The state file with those that were told.
const TOLD: &str = "kde-keys.txt";

/// KDE's own from the start, by its group and name. (Its file has them as soon as it wrote it;
/// those of programs are in their desktop files.)
const FROM_THE_START: [(&str, &str, &str); 3] = [
    (
        "kwin",
        "Walk Through Windows of Current Application",
        "Alt+`",
    ),
    (
        "kwin",
        "Walk Through Windows of Current Application (Reverse)",
        "Alt+~",
    ),
    ("plasmashell", "show dashboard", "Ctrl+F12"),
];

/// A key that KDE has.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    chord: Chord,
    /// What for, as its settings name it.
    by: String,
}

/// What a program's desktop file says: the program starts with these keys, until KDE's settings
/// say something else.
#[derive(Clone, Debug, PartialEq)]
struct Starts {
    file: String,
    /// `_launch`, or the action of the program.
    entry: String,
    keys: String,
    name: String,
}

/// One of KDE's keys (`Ctrl+Alt+Del`) as BAE has them; none for those with the Windows key, which
/// BAE does not use, and for those of the numeric keypad.
fn chord(keys: &str) -> Option<Chord> {
    let keys = keys.trim();
    let (modifiers, key) = keys.rsplit_once('+').unwrap_or(("", keys));
    if keys.is_empty() || modifiers.split('+').any(|m| m == "Meta" || m == "Num") {
        return None;
    }
    let key = match key {
        "" => "+",
        "~" => "Shift+`",
        "Del" => "Delete",
        "Ins" => "Insert",
        "PgUp" => "PageUp",
        "PgDown" => "PageDown",
        key => key,
    };
    Chord::parse(&format!("{modifiers}+{key}")).ok()
}

/// The fields of a value of KDE's settings: `Alt+\`\tMeta+\`,none,Name`.
fn fields(value: &str) -> Vec<String> {
    let mut plain = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('t') => plain.push('\t'),
                Some('s') => plain.push(' '),
                Some(c) => plain.push(c),
                None => {}
            },
            c => plain.push(c),
        }
    }
    let mut fields = vec![String::new()];
    let mut chars = plain.chars();
    while let Some(c) = chars.next() {
        let last = fields.last_mut().expect("there is one from the start");
        match c {
            '\\' => last.extend(chars.next()),
            ',' => fields.push(String::new()),
            c => last.push(c),
        }
    }
    fields
}

/// KDE's keys: by `file`, its kglobalshortcutsrc, and for what that does not name, as KDE and the
/// `programs` have them from the start.
fn read(file: &str, programs: &[Starts]) -> Vec<Held> {
    let mut held = Vec::new();
    let mut named: Vec<(&str, &str)> = Vec::new();
    let mut group = "";
    for line in file.lines() {
        if let Some(name) = line.trim().strip_prefix('[') {
            // (Programs: `[services][org.kde.konsole.desktop]`, before Plasma 6 without the first.)
            let name = name.strip_suffix(']').unwrap_or(name);
            group = name.rsplit("][").next().unwrap_or_default();
            continue;
        }
        let Some((entry, value)) = line.split_once('=') else {
            continue;
        };
        if entry.starts_with("_k_") {
            continue;
        }
        named.push((group, entry));
        let fields = fields(value);
        let program = programs.iter().find(|p| p.file == group);
        let name = match (fields.get(2), program) {
            (_, Some(program)) => &program.name,
            (Some(name), None) if !name.is_empty() => name,
            _ => entry,
        };
        let keys = fields[0].split('\t').filter_map(chord);
        held.extend(keys.map(|chord| Held {
            chord,
            by: name.to_owned(),
        }));
    }
    let is_named = |group: &str, entry: &str| named.contains(&(group, entry));
    for (group, entry, keys) in FROM_THE_START {
        if !is_named(group, entry) {
            held.extend(chord(keys).map(|chord| Held {
                chord,
                by: entry.to_owned(),
            }));
        }
    }
    for program in programs {
        if !is_named(&program.file, &program.entry) {
            held.extend(program.keys.split(',').filter_map(chord).map(|chord| Held {
                chord,
                by: program.name.clone(),
            }));
        }
    }
    held
}

/// The keys in a program's desktop file `text`.
fn starts(file: &str, text: &str) -> Vec<Starts> {
    let mut found = Vec::new();
    let mut entry = None;
    let mut name = "";
    for line in text.lines() {
        if let Some(group) = line.strip_prefix('[') {
            let group = group.trim_end().trim_end_matches(']');
            entry = match group.strip_prefix("Desktop Action ") {
                Some(action) => Some(action),
                None => (group == "Desktop Entry").then_some("_launch"),
            };
        } else if let Some(title) = line.strip_prefix("Name=").filter(|_| name.is_empty()) {
            name = title.trim();
        } else if let Some(keys) = line.strip_prefix("X-KDE-Shortcuts=")
            && let Some(entry) = entry
        {
            found.push(Starts {
                file: file.to_owned(),
                entry: entry.to_owned(),
                keys: keys.trim().to_owned(),
                name: String::new(),
            });
        }
    }
    let name = match name {
        "" => file,
        name => name,
    };
    for one in &mut found {
        name.clone_into(&mut one.name);
    }
    found
}

/// Where programs leave what is for others, the user's own first.
pub(super) fn data_folders() -> Vec<PathBuf> {
    let own = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    let own = own.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")));
    let all = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|v| !v.is_empty());
    let all = all.unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
    let all = all.split(':').map(PathBuf::from);
    own.into_iter().chain(all).collect()
}

/// [`starts`] of every program there is, the user's own first. Reads the disk.
fn programs() -> Vec<Starts> {
    let mut seen = std::collections::HashSet::new();
    let mut found = Vec::new();
    for folder in data_folders() {
        for folder in ["applications", "kglobalaccel"].map(|f| folder.join(f)) {
            for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                if name.ends_with(".desktop")
                    && seen.insert(name.clone())
                    && let Ok(text) = std::fs::read_to_string(file.path())
                {
                    found.extend(starts(&name, &text));
                }
            }
        }
    }
    found
}

/// Whether this is KDE's desktop.
pub(super) fn is_kde() -> bool {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    desktop.split(':').any(|d| d.eq_ignore_ascii_case("KDE"))
}

/// Looks for KDE's keys, once BAE has started.
pub fn look(proxy: Proxy, dirs: AppDirs) {
    if !is_kde() {
        return;
    }
    let looked = std::thread::Builder::new()
        .name("bae-kde-keys".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(5));
            let file = bae_platform::dirs::user_config_dir().map(|d| d.join("kglobalshortcutsrc"));
            let file = file.and_then(|f| std::fs::read(f).ok()).unwrap_or_default();
            let held = read(&String::from_utf8_lossy(&file), &programs());
            let told = std::fs::read_to_string(dirs.state_file(TOLD)).unwrap_or_default();
            let _ = proxy.send_event(UserEvent::KdeKeys(held, told));
        });
    if let Err(e) = looked {
        tracing::warn!("KDE's keys not read: {e}");
    }
}

/// A key of BAE's that KDE has.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    keys: String,
    command: String,
    /// Another key of the same command, which KDE leaves alone.
    other: Option<String>,
    by: String,
}

/// BAE's keys that KDE has.
#[derive(Clone, Debug, PartialEq)]
pub struct Taken(Vec<Line>);

impl Taken {
    /// Those of `keymap` that are in `held`; `title` names a command, or not one that BAE does
    /// not have.
    fn of(held: &[Held], keymap: &Keymap, title: impl Fn(&Binding) -> Option<String>) -> Self {
        let mut lines: Vec<Line> = Vec::new();
        for binding in &keymap.bindings {
            let Some(by) = held.iter().find(|h| h.chord == binding.chord) else {
                continue;
            };
            let Some(command) = title(binding) else {
                continue;
            };
            let other = keymap.bindings.iter().find(|b| {
                (&b.action, &b.params) == (&binding.action, &binding.params)
                    && !held.iter().any(|h| h.chord == b.chord)
            });
            let line = Line {
                keys: binding.chord.display(),
                command,
                other: other.map(|b| b.chord.display()),
                by: by.by.clone(),
            };
            // (One command in several panels.)
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
        Self(lines)
    }

    /// The keys, for the file of those that were told.
    fn list(&self) -> String {
        let mut keys: Vec<_> = self.0.iter().map(|l| l.keys.as_str()).collect();
        keys.sort_unstable();
        keys.dedup();
        keys.join("\n")
    }

    /// Whether there is one that is not in `told`, the list of last time.
    fn is_news(&self, told: &str) -> bool {
        let was_told = |line: &Line| told.lines().any(|keys| keys == line.keys);
        !self.0.iter().all(was_told)
    }

    /// The line and its link.
    fn notice(&self) -> (String, NoticeAction) {
        let text = match self.0.len() {
            1 => tr("KDE keeps one of BAE's keyboard shortcuts for itself").to_owned(),
            n => tr("KDE keeps {n} of BAE's keyboard shortcuts for itself")
                .replace("{n}", &n.to_string()),
        };
        let action = NoticeAction {
            label: tr("Show Which").to_owned(),
            invocation: Invocation::new(SHOW),
        };
        (text, action)
    }

    /// The box behind the link.
    fn alert(&self) -> PendingAlert {
        let mut text = tr("These keys do not reach BAE, because KDE uses them itself:").to_owned();
        text.push('\n');
        for line in &self.0 {
            let says = tr("{keys}: {command}. KDE has “{use}” there.");
            let says = says.replace("{keys}", &line.keys);
            let says = says.replace("{command}", &line.command);
            text += &format!("\n{}", says.replace("{use}", &line.by));
            if let Some(other) = &line.other {
                text += &tr(" {keys} does the same.").replace("{keys}", other);
            }
        }
        text.push_str("\n\n");
        text += tr(
            "To have them in BAE, take them from KDE in its System Settings > Keyboard > Shortcuts, or give the commands other keys in Edit > Keyboard Shortcuts.",
        );
        let buttons = vec![
            AlertButton::new(tr("OK")).default().cancel(),
            AlertButton::new(tr("Open System Settings")),
        ];
        PendingAlert {
            alert: Alert::new(AlertKind::Info, text, buttons),
            then: vec![None, Some(Invocation::new(SETTINGS))],
        }
    }

    /// Remembers that these were told.
    fn told(&self, path: &Path) {
        let folder = path.parent().unwrap_or(path);
        let kept = std::fs::create_dir_all(folder)
            .and_then(|()| bae_platform::settings::write_atomic(path, self.list().as_bytes()));
        if let Err(e) = kept {
            tracing::warn!("{}: {e}", path.display());
        }
    }
}

/// KDE's page for its keys. It stays open for long: a thread waits for it.
fn open_settings() {
    let opened = std::thread::Builder::new()
        .name("bae-kde-settings".into())
        .spawn(|| {
            let opens = |program: &str| {
                let mut command = std::process::Command::new(program);
                command.arg("kcm_keys").stdin(Stdio::null());
                command.stdout(Stdio::null()).stderr(Stdio::null());
                command.status().is_ok()
            };
            if !["systemsettings", "systemsettings5"].into_iter().any(opens) {
                tracing::warn!("KDE's System Settings are not installed");
            }
        });
    if let Err(e) = opened {
        tracing::warn!("KDE's System Settings not opened: {e}");
    }
}

/// Names the commands `app` has.
fn titles(app: &bae_app::App) -> impl Fn(&Binding) -> Option<String> + use<> {
    let infos = app.get_registry::<bae_ui::ActionInfo>();
    let infos = infos.map(|r| r.snapshot());
    move |binding| {
        let title = &infos.as_ref()?.get(&binding.action)?.title;
        Some(tr(title).trim_end_matches(['.', '…']).to_owned())
    }
}

impl Shell {
    /// [`look`] is done; `told` are the keys that were told before.
    pub(super) fn kde_keys_read(&mut self, held: &[Held], told: &str) {
        let taken = Taken::of(held, self.workspace.keymap(), titles(&self.app));
        if !taken.0.is_empty() {
            tracing::info!("keys that KDE has: {}", taken.list().replace('\n', ", "));
            self.kde_keys_to_tell = taken.is_news(told);
            self.kde_keys = Some(taken);
            self.request_redraw();
        }
    }

    /// Once nothing else is said, and nothing covers it.
    pub(super) fn show_kde_keys(&mut self) {
        let free = self.view.as_ref().is_some_and(|v| v.status.is_free())
            && !self.workspace.modal_open(self.app.resources());
        if !free || !std::mem::take(&mut self.kde_keys_to_tell) {
            return;
        }
        let Some(taken) = self.kde_keys.clone() else {
            return;
        };
        let (text, action) = taken.notice();
        self.set_notice(text);
        if let Some(view) = &mut self.view {
            view.status.notice_action = Some(action);
        }
        if let Some(dirs) = self.app.resource::<AppDirs>() {
            let path = dirs.state_file(TOLD);
            std::thread::spawn(move || taken.told(&path));
        }
        self.request_redraw();
    }

    /// [`SHOW`] and [`SETTINGS`].
    pub(super) fn run_kde_keys(&mut self, id: &str) {
        self.set_notice(String::new());
        match (id, &self.kde_keys) {
            (SHOW, Some(taken)) => self.workspace.alert(taken.alert()),
            (SETTINGS, _) => open_settings(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(held: &[Held]) -> Vec<(String, &str)> {
        let keys = held.iter().map(|h| (h.chord.display(), h.by.as_str()));
        let mut keys: Vec<_> = keys.collect();
        keys.sort();
        keys
    }

    fn konsole() -> Vec<Starts> {
        starts(
            "org.kde.konsole.desktop",
            "[Desktop Entry]\nName=Konsole\nName[de]=Konsole\nExec=konsole\n\
             X-KDE-Shortcuts=Ctrl+Alt+T\n\n[Desktop Action NewTab]\nName=Open a New Tab\n",
        )
    }

    /// Those of the start are not in the file; with the Windows key they are not BAE's.
    #[test]
    fn kde_has_its_keys_until_its_settings_say_otherwise() {
        let start = [
            ("Alt+Shift+`".to_owned(), FROM_THE_START[1].1),
            ("Alt+`".to_owned(), FROM_THE_START[0].1),
            ("Ctrl+Alt+T".to_owned(), "Konsole"),
            ("Ctrl+F12".to_owned(), "show dashboard"),
        ];
        assert_eq!(keys(&read("", &konsole())), start);
        let plasma_6 = "[kwin]\n\
            Walk Through Windows of Current Application=Meta+`\\tAlt+`,Meta+`\\tAlt+`,Fenster dieser Anwendung\n\
            Walk Through Windows of Current Application (Reverse)=none,Meta+~\\tAlt+~,Rückwärts\n\
            Overview=Meta+W,Meta+W,Overview\n\
            _k_friendly_name=KWin\n\n\
            [plasmashell]\nshow dashboard=Ctrl+Alt+D,Ctrl+F12,Show Desktop\n\n\
            [services][org.kde.konsole.desktop]\n_launch=Ctrl+Alt+K\\tCtrl+Alt+Shift+Del\n";
        let changed = [
            ("Alt+`".to_owned(), "Fenster dieser Anwendung"),
            ("Ctrl+Alt+D".to_owned(), "Show Desktop"),
            ("Ctrl+Alt+K".to_owned(), "Konsole"),
            ("Ctrl+Alt+Shift+Delete".to_owned(), "Konsole"),
        ];
        assert_eq!(keys(&read(plasma_6, &konsole())), changed);
        let plasma_5 = "[org.kde.konsole.desktop]\n_k_friendly_name=Konsole\n\
            _launch=none,Ctrl+Alt+T,Konsole\n";
        let left = read(plasma_5, &konsole());
        assert!(!keys(&left).iter().any(|(_, by)| *by == "Konsole"));
    }

    /// As Qt writes them.
    #[test]
    fn a_key_of_kdes_is_one_of_baes() {
        for (kde, bae) in [
            ("Ctrl+Alt+T", "Ctrl+Alt+T"),
            ("Alt+~", "Alt+Shift+`"),
            ("Ctrl++", "Ctrl++"),
            ("Ctrl+PgUp", "Ctrl+PageUp"),
            ("Shift+Ins", "Shift+Insert"),
            ("Alt+Return", "Alt+Enter"),
            ("F12", "F12"),
        ] {
            assert_eq!(chord(kde), Some(Chord::parse(bae).unwrap()), "{kde}");
        }
        for none in [
            "",
            " ",
            "none",
            "Meta+T",
            "Ctrl+Meta+T",
            "Num+5",
            "Volume Up",
            "Ctrl+ß",
        ] {
            assert_eq!(chord(none), None, "{none}");
        }
    }

    #[test]
    fn a_file_that_is_no_settings_file_does_no_harm() {
        for text in [
            "[",
            "[]\n=\n",
            "a=\\",
            "[kwin]\nx=,,\ny=\\\\,\\,,a,b\nz=+,+,+\n",
        ] {
            read(text, &[]);
        }
        assert_eq!(
            fields(r"Meta+\\,\tAlt+X,none,A\\, b"),
            ["Meta+,\tAlt+X", "none", "A, b"]
        );
    }

    /// KDE's keys from the start without the Windows key: KWin 6.4's own (`useractions.cpp`,
    /// `tabbox.cpp`, `virtualdesktops.cpp`, `windowvieweffect.cpp`), those of the desktop, of the
    /// start menu and of KRunner, and the terminal's.
    const KDE: &str = "Alt+F1 Alt+F2 Alt+F3 Alt+F4 Alt+Shift+F2 Alt+Space Alt+Tab Alt+Shift+Tab \
        Alt+` Alt+Shift+` Ctrl+F1 Ctrl+F2 Ctrl+F3 Ctrl+F4 Ctrl+F7 Ctrl+F8 Ctrl+F9 Ctrl+F10 \
        Ctrl+F12 Ctrl+Alt+Delete Ctrl+Alt+T";

    /// A key that is new in the tables and KDE's from the start is noticed here. What opens KDE's
    /// terminal has another key in BAE.
    #[test]
    fn few_of_baes_keys_are_kdes() {
        let held: Vec<Held> = KDE
            .split_whitespace()
            .map(|keys| Held {
                chord: Chord::parse(keys).unwrap(),
                by: "KDE".to_owned(),
            })
            .collect();
        let mut app = crate::acceptance::build_app();
        let workspace = crate::ui::Workspace::new(&mut app, Default::default());
        let taken = Taken::of(&held, workspace.keymap(), titles(&app));
        let mut lines: Vec<_> = (taken.0.iter())
            .map(|l| (l.keys.as_str(), l.command.as_str(), l.other.as_deref()))
            .collect();
        lines.sort_unstable();
        assert_eq!(
            lines,
            [
                ("Alt+Shift+`", "Select Previous Mask", None),
                ("Alt+`", "Select Next Mask", None),
                ("Ctrl+Alt+T", "Enable Time Remapping", Some("Ctrl+Alt+X")),
            ]
        );
    }

    /// Told once; the box has them all, with what to do instead.
    #[test]
    fn the_box_says_what_the_key_is_for_and_which_other_there_is() {
        let held = [("Ctrl+Alt+T", "Konsole"), ("Alt+`", "Walk Through Windows")];
        let held = held.map(|(keys, by)| Held {
            chord: Chord::parse(keys).unwrap(),
            by: by.to_owned(),
        });
        let keymap = Keymap::new(
            "",
            vec![
                Binding::new("Ctrl+Alt+T", "remap"),
                Binding::new("Ctrl+Alt+X", "remap"),
                Binding::new("Alt+`", "mask").when("composition"),
                Binding::new("Alt+`", "mask").when("layer"),
                Binding::new("Alt+`", "not there"),
                Binding::new("Ctrl+K", "mask"),
            ],
        );
        let title = |b: &Binding| (b.action != "not there").then(|| b.action.clone());
        let taken = Taken::of(&held, &keymap, title);
        assert_eq!(taken.0.len(), 2);
        assert!(taken.notice().0.contains('2'));
        let PendingAlert { alert, then } = taken.alert();
        for line in [
            "Ctrl+Alt+T: remap. KDE has “Konsole” there. Ctrl+Alt+X does the same.",
            "Alt+`: mask. KDE has “Walk Through Windows” there. Ctrl+K does the same.",
        ] {
            assert!(alert.message.contains(line), "{}", alert.message);
        }
        assert_eq!(then.len(), alert.buttons.len());
        assert_eq!(then[1], Some(Invocation::new(SETTINGS)));
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("state").join(TOLD);
        assert!(taken.is_news(""));
        taken.told(&file);
        let told = std::fs::read_to_string(file).unwrap();
        assert!(!taken.is_news(&told));
        // One was taken from KDE since, or another was given to it.
        assert!(!Taken(taken.0[1..].to_vec()).is_news(&told));
        assert!(taken.is_news("Ctrl+Alt+T"));
    }
}
