//! What After Effects' preferences files say, as BAE's preferences ("Import from
//! After Effects"). Only reads; finding the files is `bae_host::ae_prefs`'s.
//! How AE writes each value is measured in `docs/interop/ae-settings.md`; its
//! keys are in the schema ([`Pref::ae`]).

use std::borrow::Cow;

use serde_json::Value;

use crate::{Kind, LABEL_NAMES, Pref, Preferences, format_color, i18n, keys, schema};

/// Pseudo section: the XML file AE shares with Premiere ([`Values::add_shared`]).
const SHARED: &str = "MC Prefs";
/// Pseudo section: where the media cache is, which AE keeps outside its files.
pub const MEDIA_CACHE: &str = "Media Cache";
/// The start of the sections with the colors of an expression editor theme.
const THEME: &str = "Expression Editor Theme (v9) - ";

/// The values in After Effects' preferences files, by section and key, as bytes.
/// Sections of plug-ins and scripts are not kept: licenses may be in them.
/// Those of one key are one after the other as they were read: the last one counts.
#[derive(Clone, Default)]
pub struct Values(Vec<(String, String, Vec<u8>)>);

impl Values {
    /// Adds what `file`, the contents of a preferences file, says.
    pub fn add(&mut self, file: &[u8]) {
        parse(file, &is_ours, &mut |section, key, value| {
            self.0.push((section.to_owned(), key, value));
        });
    }

    /// Adds what `xml`, the contents of "Adobe After Effects … MC Prefs", says.
    pub fn add_shared(&mut self, xml: &str) {
        for pref in schema::all() {
            let Some((SHARED, name)) = pref.ae.split_once('/') else {
                continue;
            };
            let of = |text: &'static str| xml.contains(&format!("<{name}>{text}</{name}>"));
            if let Some(on) = [("true", 1), ("false", 0)].iter().find(|(t, _)| of(t)) {
                self.set(SHARED, name, vec![on.1]);
            }
        }
    }

    pub fn set(&mut self, section: &str, key: &str, value: impl Into<Vec<u8>>) {
        self.0
            .push((section.to_owned(), key.to_owned(), value.into()));
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn bytes(&self, section: &str, key: &str) -> Option<&[u8]> {
        let mut all = self.0.iter().rev();
        let (_, _, value) = all.find(|(s, k, _)| k == key && s == section)?;
        Some(value)
    }

    pub fn text(&self, section: &str, key: &str) -> Option<&str> {
        std::str::from_utf8(self.bytes(section, key)?).ok()
    }

    /// A number: digits, `0x…`, or a byte (0 or 1).
    fn number(&self, section: &str, key: &str) -> Option<f64> {
        if let [byte @ 0..=1] = self.bytes(section, key)? {
            return Some(f64::from(*byte));
        }
        let text = self.text(section, key)?;
        match text.strip_prefix("0x") {
            Some(hex) => u32::from_str_radix(hex, 16).ok().map(f64::from),
            None => text.parse().ok().filter(|n: &f64| n.is_finite()),
        }
    }

    fn on(&self, section: &str, key: &str) -> Option<bool> {
        Some(self.number(section, key)? != 0.0)
    }

    /// A time, `150/30`: 5 seconds. Without a denominator it means something else.
    fn time(&self, section: &str, key: &str) -> Option<(i64, i64)> {
        let (n, of) = self.text(section, key)?.split_once('/')?;
        Some((n.parse().ok()?, of.parse().ok()?))
    }

    /// `#rrggbb` of `0xffrrggbb` or the four bytes of it.
    fn color(&self, section: &str, key: &str) -> Option<String> {
        let color = match self.bytes(section, key)? {
            [_, r, g, b] => [*r, *g, *b],
            _ => {
                let [_, r, g, b] = (self.number(section, key)? as u32).to_be_bytes();
                [r, g, b]
            }
        };
        Some(format_color(color))
    }
}

/// Goes through a file of AE's (preferences, shortcuts): each section `wanted`,
/// and the names and values in it.
fn parse(file: &[u8], wanted: &dyn Fn(&str) -> bool, each: &mut dyn FnMut(&str, String, Vec<u8>)) {
    let lines = file.split(|b| matches!(b, b'\r' | b'\n'));
    let mut lines = lines.filter(|l| !l.is_empty());
    let mut section = None;
    while let Some(line) = lines.next() {
        // A long value goes on in the next line.
        let mut line = Cow::Borrowed(line);
        while line.last() == Some(&b'\\')
            && let Some(more) = lines.next()
        {
            let whole = line.to_mut();
            whole.pop();
            whole.extend(more.trim_ascii_start());
        }
        let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();
        if let Some(name) = line.strip_prefix(b"[") {
            section = Some(text(decode(name).0)).filter(|n| wanted(n));
        } else if let Some(section) = &section
            && let (key, rest) = decode(line.trim_ascii_start())
            && let Some(value) = rest.strip_prefix(b" = ")
        {
            each(section, text(key), decode(value).0);
        }
    }
}

/// A command of AE's whose keyboard shortcuts the user changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    /// AE's names, as in `bae_catalog::Key`.
    pub context: String,
    pub command: String,
    /// The shortcuts it has now, in AE's notation: `Cmd+Option+K`.
    pub keys: Vec<String>,
}

/// Which commands have other shortcuts in `own`, a file of AE's folder `aeks`, than in
/// `default`, the one there AE came with. Each lists every command. AE writes a file of
/// the user's anew in its own way (modifiers in another order, a shortcut twice), which
/// is no change.
pub fn shortcuts(own: &[u8], default: &[u8]) -> Vec<Shortcut> {
    let mut before: Vec<(String, String, Vec<String>)> = Vec::new();
    parse(default, &|_| true, &mut |context, command, keys| {
        before.push((context.to_owned(), command, chords(&keys)));
    });
    let mut changed = Vec::new();
    // (Both have the commands in the same order: where the last one was is looked first.)
    let mut next = 0;
    parse(own, &|_| true, &mut |context, command, keys| {
        let (done, rest) = before.split_at(next.min(before.len()));
        let is = |(c, k, _): &(String, String, Vec<String>)| *k == command && *c == context;
        let at = match rest.iter().position(is) {
            Some(at) => at + done.len(),
            None => match done.iter().position(is) {
                Some(at) => at,
                None => return,
            },
        };
        next = at + 1;
        let before = &before[at].2;
        let keys = chords(&keys);
        if *before == keys {
            return;
        }
        let context = context.to_owned();
        // It is in two contexts with one shortcut: AE takes it from both.
        let dropped = command == "CompTimeZoomWorkArea" && keys.is_empty();
        if !(dropped && before.iter().all(|k| k.ends_with("+;"))) {
            changed.push(Shortcut {
                context,
                command,
                keys,
            });
        }
    });
    changed
}

/// The shortcuts in `(Cmd+K)(Shift+Option+F5)`, sorted, the modifiers in AE's order.
fn chords(keys: &[u8]) -> Vec<String> {
    const ORDER: [&str; 6] = ["Cmd", "Ctrl", "Alt", "Option", "Shift", "macControl"];
    let keys = String::from_utf8_lossy(keys);
    let keys = keys.strip_prefix('(').and_then(|k| k.strip_suffix(')'));
    let mut all: Vec<String> = Vec::new();
    for chord in keys.unwrap_or_default().split(")(") {
        let (modifiers, key) = chord.rsplit_once('+').unwrap_or(("", chord));
        if key.is_empty() {
            continue;
        }
        let mut sorted = String::new();
        // (A word that is none of them stays before them.)
        for at in 0..=ORDER.len() {
            for modifier in modifiers.split('+').filter(|_| !modifiers.is_empty()) {
                let place = ORDER.iter().position(|o| *o == modifier);
                if place.map_or(0, |place| place + 1) == at {
                    sorted.push_str(modifier);
                    sorted.push('+');
                }
            }
        }
        sorted.push_str(key);
        if let Err(at) = all.binary_search(&sorted) {
            all.insert(at, sorted);
        }
    }
    all
}

/// A Render Settings template of AE's; choices by AE's numbers (`getSettings` of a render
/// queue item: 2 is Current Settings where there is one).
#[derive(Clone, Debug, PartialEq)]
pub struct RenderTemplate {
    pub name: String,
    pub span: TemplateSpan,
    /// Every which pixel, across and down; 0: Current Settings.
    pub resolution: [u16; 2],
    /// -1 Current Settings, 0 Wireframe, 1 Draft, 2 Best.
    pub quality: i16,
    /// 0 All Off, 1 All On.
    pub effects: u8,
    /// 0 none, 1 all, 3 the comps' only.
    pub proxies: u8,
    /// 0 Off for All Layers, 1 On for Checked Layers.
    pub motion_blur: u8,
    pub frame_blending: u8,
    /// 0 All Off.
    pub solo: u8,
    pub guides: u8,
    /// Use this frame rate.
    pub frame_rate: Option<f64>,
    pub skip_existing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TemplateSpan {
    Composition,
    WorkArea,
    /// Start and duration in seconds.
    Custom(f64, f64),
}

/// An Output Module template of AE's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputTemplate {
    pub name: String,
    /// Four letters: `MooV`, `H264`, `png!`, `TIF `.
    pub format: String,
    /// Of a QuickTime movie, four letters too: `apcn`, `rle `.
    pub codec: Option<String>,
    /// 0 RGB, 1 RGB + Alpha, 2 Alpha.
    pub channels: u8,
    /// Bits a pixel: 24, 32, 48, 64, 96, 128.
    pub depth: u8,
    pub straight: bool,
    /// Kilobits a second, of H.264.
    pub bit_rate: Option<u32>,
}

/// The start of a list AE keeps, before its records.
const LIST: usize = 52;

impl Values {
    /// The projects opened last, the last one first: where they are and when that was
    /// (seconds since 1970).
    pub fn recent_projects(&self) -> Vec<(String, u64)> {
        let of = |n: usize, what: &str| {
            let key = format!("MRU Project Path ID # {n}, {what}");
            self.text("Most Recently Used (MRU) Search v2", &key)
        };
        let paths = (0..100).map_while(|n| Some((of(n, "File Path")?, of(n, "Last Opened"))));
        let paths = paths.filter(|(path, _)| !path.is_empty());
        let time = |at: Option<&str>| at.and_then(seconds_since_1970).unwrap_or(0);
        paths
            .map(|(path, at)| (path.to_owned(), time(at)))
            .collect()
    }

    /// The Render Settings templates, AE's own among them. `None`: they are kept in a way
    /// that is not known (another version of the list).
    pub fn render_templates(&self) -> Option<Vec<RenderTemplate>> {
        const SIZE: usize = 2182;
        let list = self.bytes(
            "Render Settings Preference Section v70 ",
            "Render Settings List",
        )?;
        let mut found = Vec::new();
        for r in records(list, SIZE)? {
            let name = r[70..].split(|b| *b == 0).next()?;
            let (long, short) = (|at| be(&r[at..at + 4]), |at| be(&r[at..at + 2]) as u16);
            let time = |at| match (long(at), long(at + 4)) {
                (_, 0) => 0.0,
                (n, of) => f64::from(n) / f64::from(of),
            };
            found.push(RenderTemplate {
                name: String::from_utf8_lossy(name).into_owned(),
                span: match long(2126) {
                    0 => TemplateSpan::Composition,
                    1 => TemplateSpan::WorkArea,
                    _ => TemplateSpan::Custom(time(0), time(8)),
                },
                resolution: [short(38), short(40)],
                quality: short(36) as i16,
                effects: r[45],
                proxies: r[49],
                motion_blur: r[53],
                frame_blending: r[57],
                solo: r[2145],
                guides: r[2153],
                frame_rate: (r[2125] != 0).then(|| f64::from(long(24)) / 65536.0),
                skip_existing: r[65] != 0,
            });
        }
        found.retain(|t| !t.name.is_empty());
        Some(found)
    }

    /// The Output Module templates, AE's own among them; `None` as with
    /// [`Self::render_templates`].
    pub fn output_templates(&self) -> Option<Vec<OutputTemplate>> {
        let list = self.bytes(
            "Output Module Preference Section v28",
            "Output Module List v28",
        )?;
        let mut found = Vec::new();
        for (at, r) in records(list, 128)?.enumerate() {
            let of = |section: &str, key: &str| {
                self.bytes(
                    &format!("Output {section} Section v28"),
                    &format!("{key} {at}"),
                )
            };
            let name = of("Module Spec Strings", "Output Module Spec Strings Name");
            let info = of("File Info Preference", "Output File Info ID #");
            let (Some(name), Some(info)) = (name, info.filter(|i| i.len() > 77)) else {
                continue;
            };
            let options = of("File Options Preference", "Output File Options ID #");
            let options = options.unwrap_or_default();
            let letters = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            let codec = options.get(26..30).filter(|_| options.starts_with(b"MooV"));
            found.push(OutputTemplate {
                name: letters(name),
                format: letters(&info[26..30]),
                codec: codec.map(letters),
                channels: r[15],
                depth: info[71],
                straight: info[77] == 0,
                bit_rate: bit_rate(options),
            });
        }
        Some(found)
    }
}

/// Of `20261227T162952`, which is in UTC.
fn seconds_since_1970(time: &str) -> Option<u64> {
    let (day, time) = time.split_once('T')?;
    if day.len() != 8 || time.len() != 6 {
        return None;
    }
    let number = |text: &str, at: usize, digits: usize| -> Option<u64> {
        text.get(at..at + digits)?.parse().ok()
    };
    let (year, month, date) = (number(day, 0, 4)?, number(day, 4, 2)?, number(day, 6, 2)?);
    if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&date) {
        return None;
    }
    // (Years that begin in March have the leap day last.)
    let (year, month) = match month {
        1 | 2 => (year - 1, month + 9),
        _ => (year, month - 3),
    };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + date;
    let days = days.checked_sub(719_469)?;
    let of_day = number(time, 0, 2)? * 3600 + number(time, 2, 2)? * 60 + number(time, 4, 2)?;
    Some(days * 86_400 + of_day)
}

fn be(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0, |n, b| n << 8 | u32::from(*b))
}

/// The records of a list, `size` bytes each: how many there are is written before them.
fn records(list: &[u8], size: usize) -> Option<impl Iterator<Item = &[u8]>> {
    let (head, records) = list.split_at_checked(LIST)?;
    let count = be(&head[8..12]) as usize;
    let right = be(&head[16..20]) as usize == size && records.len() >= count * size;
    right.then(|| records.chunks_exact(size).take(count))
}

/// The target bit rate in the settings of an H.264 file, an exporter's preset in XML.
fn bit_rate(options: &[u8]) -> Option<u32> {
    let xml = String::from_utf8_lossy(options);
    let at = xml.find("<ParamIdentifier>ADBEVideoTargetBitrate<")?;
    // (The value stands before the name.)
    let value = xml[..at].rsplit("<ParamValue>").next()?;
    let megabits: f64 = value.split('<').next()?.trim().parse().ok()?;
    (megabits > 0.0 && megabits < 10_000.0).then_some((megabits * 1000.0) as u32)
}

/// Whether a section has something for BAE.
fn is_ours(section: &str) -> bool {
    let more = [
        "Output File Info Preference Section v28",
        "Output File Options Preference Section v28",
        "Output Module Preference Section v28",
        "Output Module Spec Strings Section v28",
        "Render Settings Preference Section v70 ",
        "Workspace Preference Section 4",
        "Most Recently Used (MRU) Search v2",
    ];
    let of = |p: &&Pref| p.ae.split_once('/').is_some_and(|(s, _)| s == section);
    more.contains(&section) || section.starts_with(THEME) || schema::all().iter().any(of)
}

/// Reads a name or value as AE writes it, text in quotes and other bytes in
/// hexadecimal, one after the other: `"After Effects "E7BB8F`. Also what follows it.
fn decode(mut text: &[u8]) -> (Vec<u8>, &[u8]) {
    let mut out = Vec::new();
    loop {
        match text {
            [b'"', rest @ ..] => {
                let end = rest.iter().position(|b| *b == b'"');
                out.extend(&rest[..end.unwrap_or(rest.len())]);
                text = end.map_or(&[], |end| &rest[end + 1..]);
            }
            [a, b, rest @ ..] if a.is_ascii_hexdigit() && b.is_ascii_hexdigit() => {
                let digit = |d: &u8| (*d as char).to_digit(16).unwrap_or(0) as u8;
                out.push(digit(a) << 4 | digit(b));
                text = rest;
            }
            _ => return (out, text),
        }
    }
}

/// `h:mm:ss:ff` at 30 frames a second, as the dialogs of both show a duration.
fn timecode(seconds: f64) -> String {
    let frames = (seconds.max(0.0) * 30.0).round() as u64;
    let (seconds, frames) = (frames / 30, frames % 30);
    let (minutes, seconds) = (seconds / 60, seconds % 60);
    let (hours, minutes) = (minutes / 60, minutes % 60);
    format!("{hours}:{minutes:02}:{seconds:02}:{frames:02}")
}

/// How AE keeps a preference where that is not what its kind says.
#[derive(Clone, Copy)]
enum How {
    /// The opposite.
    Not,
    /// Negative is off.
    Positive,
    /// Negative while it is off: a count of files, and of KB.
    Count,
    Megabytes,
    /// Milliseconds.
    Seconds,
    /// The lowest resolution's denominator; the slider goes the other way.
    Resolution,
    ColorTheme,
    SaveLocation,
    /// A folder or file, with the key that says whether it is used.
    If(&'static str),
    /// The second choice is AE's 0, the first its 1.
    Second,
    DurationMode,
    Duration,
    MotionPathMode,
    MotionPathKeyframes,
    MotionPathTime,
    /// AE counts the menu's lines, those between the choices too.
    Line(&'static [u8]),
    TransparencyColor,
    AutoReload,
    Folding,
    Theme,
    /// AE's own name for it, in its language: BAE has it in the user's.
    Named(&'static str),
    Digits,
    /// Does not go from one program to the other.
    Never,
}

const HOW: &[(&str, How)] = &[
    ("composition.pen_shortcut_toggles_mask_feather", How::Not),
    ("appearance.use_system_color_picker", How::Not),
    ("appearance.disable_thumbnails_in_project_panel", How::Not),
    (
        "scripting_expressions.show_scripts_progress_dialog",
        How::Not,
    ),
    ("export.segment_sequences_enabled", How::Positive),
    ("export.segment_video_only_movies_enabled", How::Positive),
    ("export.segment_sequences_files", How::Count),
    ("export.segment_video_only_movies_mb", How::Megabytes),
    ("previews.idle_delay_before_caching", How::Seconds),
    ("previews.adaptive_resolution_priority", How::Resolution),
    (keys::COLOR_THEME, How::ColorTheme),
    (keys::AUTO_SAVE_LOCATION, How::SaveLocation),
    (keys::AUTO_SAVE_FOLDER, How::If("Save To Custom Location")),
    ("project.project_template", How::If("Enabled")),
    // (The layer panel is AE's 1 and BAE's first.)
    ("composition.double_click_footage_layer", How::Second),
    ("composition.double_click_comp_layer", How::Second),
    ("import.indeterminate_media_ntsc", How::Second),
    ("previews.magnification_type", How::Second),
    (
        "composition.synthetic_layers_duration_mode",
        How::DurationMode,
    ),
    ("import.still_footage_duration_mode", How::DurationMode),
    (
        "composition.synthetic_layers_duration_timecode",
        How::Duration,
    ),
    ("import.still_footage_duration_timecode", How::Duration),
    ("audio.audio_block_duration", How::Duration),
    (keys::MOTION_PATH_MODE, How::MotionPathMode),
    (
        "appearance.motion_path_max_keyframes",
        How::MotionPathKeyframes,
    ),
    ("appearance.motion_path_time_window", How::MotionPathTime),
    (
        keys::TRANSPARENCY_PRESET,
        How::Line(&[0, 2, 3, 4, 6, 7, 8, 9, 10]),
    ),
    (
        "import.interpret_unlabeled_alpha_as",
        How::Line(&[1, 3, 5, 6, 7, 8]),
    ),
    (
        "import.drag_import_multiple_items_as",
        How::Line(&[1, 2, 3]),
    ),
    (keys::TRANSPARENCY_FIRST, How::TransparencyColor),
    (keys::TRANSPARENCY_SECOND, How::TransparencyColor),
    ("import.auto_reload_mode", How::AutoReload),
    ("scripting_expressions.expr_folding", How::Folding),
    (keys::EXPR_THEME, How::Theme),
    ("project.new_project_solids_folder", How::Named("Solids")),
    ("type.recent_fonts_count", How::Digits),
    ("audio.audio_device_class", How::Never),
    ("audio.audio_map_left", How::Never),
    ("audio.audio_map_right", How::Never),
];

/// A value of AE's on its way to JSON: each kind of it is made at one place.
enum Is<'a> {
    On(bool),
    Number(f64),
    Whole(i64),
    Text(Cow<'a, str>),
    /// Which of the choices.
    Choice(usize),
}

/// What AE has for BAE's preference `p`; `None`: nothing, or nothing to take over
/// (a name AE gave in its own language, a duration that is not used).
fn value_of(p: &Pref, v: &Values) -> Option<Value> {
    if let Some(color) = theme_color(p.key) {
        return own_theme(v).and_then(|theme| color.of(v, theme));
    }
    let (section, key) = p.ae.split_once('/')?;
    let mut how = HOW
        .iter()
        .find(|(key, _)| *key == p.key)
        .map(|(_, how)| *how);
    if let Some(index) = p.key.strip_prefix("labels.label_name_") {
        how = Some(How::Named(LABEL_NAMES[index.parse::<usize>().ok()?]));
    }
    let number = || v.number(section, key);
    let on = |key| v.on(section, key);
    let text = || v.text(section, key).filter(|t| !t.is_empty());
    let is = match how {
        Some(How::Never) => return None,
        Some(How::Not) => Is::On(!on(key)?),
        Some(How::Positive) => Is::On(number()? > 0.0),
        Some(How::Count) => Is::Number(number()?.abs()),
        Some(How::Megabytes) => Is::Number(number()?.abs() / 1024.0),
        Some(How::Seconds) => Is::Number(number()? / 1000.0),
        Some(How::Resolution) => Is::Number(16.0 - number()?.clamp(1.0, 16.0)),
        Some(How::ColorTheme) => Is::Text(Cow::Borrowed(match number()? {
            dark if dark < 0.2 => "darkest",
            dark if dark < 0.6 => "dark",
            _ => "light",
        })),
        Some(How::SaveLocation) => Is::Text(Cow::Borrowed(match on(key)? {
            true => keys::CUSTOM_LOCATION,
            false => "next_to_project",
        })),
        Some(How::If(used)) => {
            if on(used) != Some(true) {
                return None;
            }
            Is::Text(Cow::Borrowed(text()?))
        }
        Some(How::Second) => Is::Choice(usize::from(!on(key)?)),
        Some(How::DurationMode) => Is::Choice(usize::from(v.time(section, key)?.1 != 0)),
        Some(How::Duration) => Is::Text(Cow::Owned(timecode(seconds(v.time(section, key)?)?))),
        // One pair of keys for all three: `0/0` none, `-1/0` all, `2/0` two keyframes
        // before (and after) this one, `15/2` 7.5 seconds before.
        Some(How::MotionPathMode) => Is::Text(Cow::Borrowed(match v.time(section, key)? {
            (0, 0) => "no_motion_path",
            (n, 0) if n < 0 => "all_keyframes",
            (_, 0) => "max_keyframes",
            _ => "time_window",
        })),
        Some(how @ (How::MotionPathKeyframes | How::MotionPathTime)) => {
            let before = v.time(section, key)?;
            let after = v.time(section, "Pref_COMP_PATH_DISPLAY_POST")?;
            match (how, before, after) {
                (How::MotionPathKeyframes, (before, 0), (after, 0)) if before > 0 => {
                    Is::Whole(before + after + 1)
                }
                (How::MotionPathTime, ..) => {
                    Is::Text(Cow::Owned(timecode(seconds(before)? + seconds(after)?)))
                }
                _ => return None,
            }
        }
        Some(How::Line(lines)) => {
            let at = number()?;
            Is::Choice(lines.iter().position(|l| f64::from(*l) == at)?)
        }
        // They come with the choice above unless it is Custom.
        Some(How::TransparencyColor) => {
            let menu = "Pref_TRANSPARENCY_GRID_COLOR_POPUP_INDEX";
            if v.number(section, menu).is_some_and(|line| line != 0.0) {
                return None;
            }
            Is::Text(Cow::Owned(v.color(section, key)?))
        }
        Some(How::AutoReload) => Is::Choice(match on(key)? {
            false => 2,
            true => usize::from(on("Image Sequence Footage") != Some(true)),
        }),
        Some(How::Folding) => Is::Choice(match on("Folding - Enable") {
            Some(false) => 0,
            _ => number()? as usize + 1,
        }),
        Some(How::Theme) => Is::Text(Cow::Borrowed(theme(p, text()?).unwrap_or("custom"))),
        Some(How::Named(english)) => Is::Text(Cow::Borrowed(named(text()?, english)?)),
        Some(How::Digits) => Is::Text(Cow::Owned(number()?.to_string())),
        None => match p.kind {
            Kind::Bool => Is::On(on(key)?),
            Kind::Choice { .. } => Is::Choice(number()? as usize),
            Kind::Color => Is::Text(Cow::Owned(v.color(section, key)?)),
            Kind::Text | Kind::Path | Kind::Timecode | Kind::AudioOutput => {
                Is::Text(Cow::Borrowed(text()?))
            }
            // After Effects has no such setting.
            Kind::GraphicsCard => return None,
            Kind::Label => Is::Whole(number()? as i64),
            Kind::Int { .. } | Kind::Float { .. } | Kind::Slider { .. } => Is::Number(number()?),
        },
    };
    Some(match is {
        Is::On(on) => Value::Bool(on),
        Is::Number(number) => number.into(),
        Is::Whole(number) => number.into(),
        Is::Text(text) => Value::String(text.into_owned()),
        Is::Choice(index) => {
            let Kind::Choice { options, .. } = p.kind else {
                return None;
            };
            Value::String(options.get(index)?.value.to_owned())
        }
    })
}

/// Of a time as [`Values::time`] gives it; `None`: it is none.
fn seconds((n, of): (i64, i64)) -> Option<f64> {
    (of != 0).then(|| n as f64 / of as f64)
}

/// `name`, unless it is what AE calls it itself (`english`).
fn named<'a>(name: &'a str, english: &str) -> Option<&'a str> {
    (name != english && i18n::zh(english) != Some(name)).then_some(name)
}

/// The built-in expression editor theme with this name, which AE writes in its language.
fn theme(p: &Pref, name: &str) -> Option<&'static str> {
    let Kind::Choice { options, .. } = p.kind else {
        return None;
    };
    let mut themes = options.iter();
    let theme = themes.find(|o| o.label == name || i18n::zh(o.label) == Some(name))?;
    Some(theme.value)
}

/// The section of the expression editor theme in use, if its colors are the user's.
fn own_theme(v: &Values) -> Option<String> {
    let p = schema::find(keys::EXPR_THEME)?;
    let (section, key) = p.ae.split_once('/')?;
    let name = v.text(section, key).filter(|n| !n.is_empty())?;
    let own = theme(p, name).is_none_or(|theme| theme == "custom");
    own.then(|| format!("{THEME}{name}"))
}

/// A color of a theme: AE's name for it, or the selection's opacity.
struct ThemeColor(&'static str, bool);

const THEME_COLORS: [(&str, &str); 13] = [
    ("default", "Theme - Color - Default"),
    ("background", "Theme - Color - Background"),
    ("line_numbers", "Syntax Highlighting - Color - LineNumbers"),
    ("keywords", "Syntax Highlighting - Color - Keyword"),
    ("identifiers", "Syntax Highlighting - Color - Identifier"),
    ("comments", "Syntax Highlighting - Color - Comment"),
    ("numbers", "Syntax Highlighting - Color - Number"),
    ("strings", "Syntax Highlighting - Color - String"),
    ("operators", "Syntax Highlighting - Color - Operator"),
    ("indent_guides", "Syntax Highlighting - Color - IndentGuide"),
    ("correct_braces", "Syntax Highlighting - Color - BraceLight"),
    ("incorrect_braces", "Syntax Highlighting - Color - BraceBad"),
    ("selection", "Syntax Highlighting - Color - Selection Back"),
];

fn theme_color(key: &str) -> Option<ThemeColor> {
    let alpha = key == "scripting_expressions.expr_selection_alpha";
    let color = match alpha {
        true => "selection",
        false => key.strip_prefix("scripting_expressions.expr_color_")?,
    };
    let (_, name) = THEME_COLORS.iter().find(|(c, _)| *c == color)?;
    Some(ThemeColor(name, alpha))
}

impl ThemeColor {
    fn of(&self, v: &Values, section: String) -> Option<Value> {
        let part = |which: char| v.number(&section, &format!("{} {which}", self.0));
        if self.1 {
            return Some(part('A')?.into());
        }
        let byte = |which| Some((part(which)?.clamp(0.0, 1.0) * 255.0).round() as u8);
        Some(format_color([byte('R')?, byte('G')?, byte('B')?]).into())
    }
}

/// What AE 26 has for `p` until the user changes it: BAE's default except here
/// (a run of AE without these keys in its files, 2026-12-27).
fn ae_default(p: &Pref) -> Value {
    match p.key {
        "project.preserve_current_workspace_on_open" => false.into(),
        keys::AUTO_SAVE_INTERVAL => 20.into(),
        keys::AUTO_SAVE_MAX_VERSIONS => 5.into(),
        "appearance.show_coachmarks" => true.into(),
        keys::LEVELS_OF_UNDO => 99.into(),
        _ => p.default_value(),
    }
}

/// One of BAE's preferences that is not as in After Effects.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub pref: &'static Pref,
    /// AE's value.
    pub value: Value,
    /// Why it is not taken over unless the user says so.
    pub doubt: Option<Doubt>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doubt {
    /// The user has not changed it in AE.
    AeDefault,
    /// It goes with the computer the settings are from.
    OtherComputer,
    /// The folder is not there.
    NoFolder,
}

/// What the files do not say of the After Effects they are of.
#[derive(Clone, Copy, Debug, Default)]
pub struct Place {
    /// It is on this computer.
    pub here: bool,
    /// The size of the disk its disk cache is on, in bytes.
    pub cache_disk: Option<u64>,
}

/// How BAE's preferences differ from After Effects'.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offers {
    /// In the order of the pages.
    pub offers: Vec<Offer>,
    /// Those that are the same.
    pub same: Vec<&'static Pref>,
}

impl Values {
    /// Where AE keeps its disk cache.
    pub fn disk_cache_folder(&self) -> Option<&str> {
        let p = schema::find("disk.disk_cache_folder")?;
        let (section, key) = p.ae.split_once('/')?;
        self.text(section, key).filter(|f| !f.is_empty())
    }

    /// AE's value of the preference `key`, whether the user changed it or not.
    pub fn preference(&self, key: &str) -> Option<Value> {
        value_of(schema::find(key)?, self)
    }

    /// What is to be offered to somebody with the preferences `current`.
    pub fn offers(&self, current: &Preferences, place: Place) -> Offers {
        let mut found = Offers::default();
        for pref in here() {
            let Some(value) = value_of(pref, self).filter(|_| !pref.unsupported) else {
                continue;
            };
            if is_ae_folder(pref.key, &value) {
                continue;
            }
            // (Set as the dialog would: out of its range it is brought into it.)
            let mut with = current.clone();
            with.set(pref.key, value);
            let Some(value) = with.get(pref.key).cloned() else {
                continue;
            };
            if current.get(pref.key) == Some(&value) {
                found.same.push(pref);
                continue;
            }
            let doubt = doubt(pref, &value, place);
            found.offers.push(Offer { pref, value, doubt });
        }
        found
    }
}

/// The preferences this platform's dialog has, and those without a place in it.
fn here() -> Vec<&'static Pref> {
    let mut all = Vec::new();
    for page in schema::PAGES {
        schema::visit_here(page.items, &mut |p| all.push(p));
    }
    all.extend(schema::HIDDEN);
    all
}

fn is_folder(key: &str) -> bool {
    matches!(
        key,
        "disk.disk_cache_folder"
            | "disk.media_cache_folder"
            | "disk.media_cache_database_folder"
            | "project.project_template"
            | keys::AUTO_SAVE_FOLDER
    )
}

/// Whether it is a folder AE chose itself: BAE has its own.
fn is_ae_folder(key: &str, value: &Value) -> bool {
    if !matches!(
        key,
        "disk.disk_cache_folder" | "disk.media_cache_folder" | "disk.media_cache_database_folder"
    ) {
        return false;
    }
    let folder = value.as_str().unwrap_or_default().replace('\\', "/");
    let folder = folder.trim_end_matches('/');
    let ends = [
        "/Library/Caches",
        "/AppData/Local/Temp",
        "/Adobe/Common",
        "/Adobe/Common/Media Cache",
        "/Adobe/Common/Media Cache Files",
    ];
    ends.iter().any(|end| folder.ends_with(end))
}

fn doubt(p: &Pref, value: &Value, place: Place) -> Option<Doubt> {
    if is_folder(p.key) {
        let there = std::path::Path::new(value.as_str()?).exists();
        return (!there).then_some(Doubt::NoFolder);
    }
    if p.key == keys::DISK_LIMIT_GB {
        if !place.here {
            return Some(Doubt::OtherComputer);
        }
        // AE takes a tenth of the disk.
        let own = place.cache_disk.map(|bytes| (bytes / 10) >> 30);
        let near = |own: u64| value.as_u64().is_some_and(|gb| gb.abs_diff(own) <= 1);
        return own.is_none_or(near).then_some(Doubt::AeDefault);
    }
    let same = match (value.as_f64(), ae_default(p).as_f64()) {
        (Some(value), Some(default)) => value == default,
        _ => *value == ae_default(p),
    };
    same.then_some(Doubt::AeDefault)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Place = Place {
        here: true,
        cache_disk: Some(228 << 30),
    };
    const MAIN: &str = "Main Pref Section v2";

    /// What a file with these lines says, in the notation of AE's files.
    fn values(sections: &[(&str, &[(&str, &str)])]) -> Values {
        let mut text = String::from("# Text File Version 1.1\r# After Effects Preferences\r");
        for (section, lines) in sections {
            text += &format!("\r[{section:?}]\r");
            for (key, value) in *lines {
                text += &format!("\t{key:?} = {value}\r");
            }
        }
        let mut values = Values::default();
        values.add(text.as_bytes());
        values
    }

    /// The preference `key` where AE has `raw` for it.
    fn read(key: &str, raw: &str) -> Option<Value> {
        let (section, ae) = schema::find(key).unwrap().ae.split_once('/').unwrap();
        values(&[(section, &[(ae, raw)])]).preference(key)
    }

    #[test]
    fn values_are_read_as_ae_writes_them() {
        let mut v = Values::default();
        v.add(
            "[\"General Section\"]\r\n\t\"Levels of Undo v2\" = \"99\"\r\n\t\"Shortcut File Location\" = \
             \"After Effects \"E9BB98\\\r\n\t\tE8AEA4E580BC\".txt\"\r\n\t\"Show Tip of the Day\" = 01\r\n\r\n\
             [\"Expression Editor Theme (v9) - \"E9BB91]\r\n\t\"a\" = \"D:\\Cache\\\"\r\n\
             [\"Settings_somebody\"]\r\n\t\"key\" = \"secret\"\r\n"
                .as_bytes(),
        );
        assert_eq!(v.number("General Section", "Levels of Undo v2"), Some(99.0));
        assert_eq!(v.on("General Section", "Show Tip of the Day"), Some(true));
        let shortcuts = v.text("General Section", "Shortcut File Location");
        assert_eq!(shortcuts, Some("After Effects 默认值.txt"));
        let theme = v.text("Expression Editor Theme (v9) - 黑", "a");
        assert_eq!(theme, Some(r"D:\Cache\"));
        // Scripts keep licenses there.
        assert!(!v.0.iter().any(|(s, ..)| s.starts_with("Settings_")));
        assert_eq!(
            v.color("General Section", "Levels of Undo v2").as_deref(),
            Some("#000063")
        );
    }

    #[test]
    fn preferences_are_read() {
        for (key, raw, expected) in [
            // On and off, the other way round too.
            ("appearance.show_tool_tips", "00", Value::from(false)),
            ("appearance.show_tool_tips", "\"1\"", true.into()),
            ("appearance.use_system_color_picker", "\"1\"", false.into()),
            (
                "appearance.disable_thumbnails_in_project_panel",
                "\"0\"",
                true.into(),
            ),
            (
                "composition.pen_shortcut_toggles_mask_feather",
                "\"0\"",
                true.into(),
            ),
            (
                "scripting_expressions.show_scripts_progress_dialog",
                "01",
                false.into(),
            ),
            // Choices.
            (keys::GRID_STYLE, "\"2\"", "dots".into()),
            (
                "previews.cache_frames_order",
                "\"2\"",
                "from_start_of_range".into(),
            ),
            ("previews.magnification_type", "01", "legacy".into()),
            ("import.indeterminate_media_ntsc", "01", "drop_frame".into()),
            (
                "import.footage_interpretation_on_replace",
                "01",
                "remember".into(),
            ),
            (
                "composition.double_click_comp_layer",
                "\"0\"",
                "source_comp_panel".into(),
            ),
            (keys::TRANSPARENCY_PRESET, "\"0\"", "custom".into()),
            (keys::TRANSPARENCY_PRESET, "\"4\"", "dark".into()),
            (
                "import.interpret_unlabeled_alpha_as",
                "\"8\"",
                "premultiplied_white".into(),
            ),
            (
                "import.drag_import_multiple_items_as",
                "\"2\"",
                "composition".into(),
            ),
            ("type.recent_fonts_count", "\"14\"", "14".into()),
            (keys::COLOR_THEME, "\"0.079000\"", "darkest".into()),
            (keys::COLOR_THEME, "\"0.349000\"", "dark".into()),
            (keys::COLOR_THEME, "\"0.800000\"", "light".into()),
            (
                "scripting_expressions.expr_word_wrap",
                "\"2\"",
                "character".into(),
            ),
            (
                keys::EXPR_THEME,
                "\"After Effects \"E7BB8FE585B8E69A97E889B2",
                "ae_classic_dark".into(),
            ),
            (keys::EXPR_THEME, "\"Monakai\"", "monakai".into()),
            // Numbers.
            ("export.segment_sequences_enabled", "\"-700\"", false.into()),
            ("export.segment_sequences_files", "\"-700\"", 700.0.into()),
            (
                "export.segment_video_only_movies_mb",
                "\"2097152\"",
                2048.0.into(),
            ),
            ("previews.idle_delay_before_caching", "\"8000\"", 8.0.into()),
            (
                "previews.adaptive_resolution_priority",
                "\"6\"",
                10.0.into(),
            ),
            (keys::GRID_COLOR, "\"0xff008000\"", "#008000".into()),
            ("labels.label_color_1", "FFB5\"88\"", "#b53838".into()),
            ("labels.label_default_solid", "\"3\"", 3.into()),
            // Durations.
            (
                "import.still_footage_duration_mode",
                "\"0/0\"",
                "length_of_composition".into(),
            ),
            (
                "import.still_footage_duration_mode",
                "\"5/1\"",
                "fixed_duration".into(),
            ),
            (keys::STILL_DURATION, "\"150/30\"", "0:00:05:00".into()),
            (
                "composition.synthetic_layers_duration_timecode",
                "\"7201/2\"",
                "1:00:00:15".into(),
            ),
            ("labels.label_name_2", "\"Mine\"", "Mine".into()),
        ] {
            assert_eq!(read(key, raw), Some(expected), "{key} {raw}");
        }
        for (key, raw) in [
            (keys::STILL_DURATION, "\"0/0\""),
            // AE's own names.
            ("labels.label_name_1", "E7BAA2E889B2"),
            ("labels.label_name_1", "\"Red\""),
            ("project.new_project_solids_folder", "E7BAAFE889B2"),
            // Off, and lines of a menu that are no choices.
            (keys::AUTO_SAVE_FOLDER, "\"/somewhere\""),
            ("import.interpret_unlabeled_alpha_as", "\"2\""),
            ("audio.audio_device_class", "\"1835885856\""),
        ] {
            assert_eq!(read(key, raw), None, "{key} {raw}");
        }
    }

    #[test]
    fn preferences_that_need_two_keys_are_read() {
        let path = |raw: &str| {
            let v = values(&[(
                MAIN,
                &[
                    ("Pref_COMP_PATH_DISPLAY_PRE", raw),
                    ("Pref_COMP_PATH_DISPLAY_POST", raw),
                ],
            )]);
            let of = |key| v.preference(key);
            [
                of(keys::MOTION_PATH_MODE),
                of("appearance.motion_path_max_keyframes"),
                of("appearance.motion_path_time_window"),
            ]
        };
        let is = |mode: &str| Some(Value::from(mode));
        assert_eq!(path("\"0/0\""), [is("no_motion_path"), None, None]);
        assert_eq!(path("\"-1/0\""), [is("all_keyframes"), None, None]);
        assert_eq!(path("\"2/0\""), [is("max_keyframes"), Some(5.into()), None]);
        // (AE doubles both numbers each time the dialog is closed.)
        let window = [is("time_window"), None, is("0:00:15:00")];
        assert_eq!(path("\"15/2\""), window);
        assert_eq!(path("\"62914560/8388608\""), window);

        let reload = |on, sequences| {
            let keys = [("Enabled", on), ("Image Sequence Footage", sequences)];
            let section = "Auto Reload Footage On Application Focus";
            values(&[(section, &keys)]).preference("import.auto_reload_mode")
        };
        assert_eq!(reload("01", "01"), is("all_footage_types"));
        assert_eq!(reload("01", "00"), is("non_sequence_footage"));
        assert_eq!(reload("00", "00"), is("off"));

        let section = "Expression Editor Settings (v9)";
        let folding = schema::find("scripting_expressions.expr_folding").unwrap();
        let (_, preset) = folding.ae.split_once('/').unwrap();
        for (on, raw, expected) in [
            ("00", "\"3\"", "off"),
            ("01", "\"0\"", "arrows"),
            ("01", "\"3\"", "box_tree"),
        ] {
            let v = values(&[(section, &[("Folding - Enable", on), (preset, raw)])]);
            assert_eq!(v.preference(folding.key), is(expected));
        }

        // A theme of the user's own brings its colors, a built-in one does not.
        let colors = [
            ("Theme - Color - Default R", "\"1.000000\""),
            ("Theme - Color - Default G", "\"0.501961\""),
            ("Theme - Color - Default B", "\"0.000000\""),
            (
                "Syntax Highlighting - Color - Selection Back A",
                "\"0.600000\"",
            ),
        ];
        for (name, own) in [("\"Night\"", true), ("\"Monakai\"", false)] {
            let theme = format!("{THEME}{}", name.trim_matches('"'));
            let used = [("Current Expression Theme", name)];
            let v = values(&[(section, &used), (&theme, &colors)]);
            let color = v.preference("scripting_expressions.expr_color_default");
            assert_eq!(color, is("#ff8000").filter(|_| own));
            let alpha = v.preference("scripting_expressions.expr_selection_alpha");
            assert_eq!(alpha, own.then(|| Value::from(0.6)));
        }

        let mut v = Values::default();
        v.add_shared("<a>\n<Project.Prefs.EnablehHWAcceleratedDecode>false</Project.Prefs.EnablehHWAcceleratedDecode>\n</a>");
        let decoding = v.preference("import.enable_hardware_accelerated_decoding");
        assert_eq!(decoding, Some(false.into()));
    }

    /// What the user set in AE is chosen, what AE came with is not.
    #[test]
    fn what_is_different_is_offered() {
        let v = values(&[
            (
                "Auto Save",
                &[
                    ("Auto Save Interval", "\"20\""),
                    ("Auto Save Max Project Vers", "\"12\""),
                ],
            ),
            ("General Section", &[("Levels of Undo v2", "\"99\"")]),
            (
                "Disk Cache Controls",
                &[
                    ("Max Size 3", "\"22\""),
                    ("Folder 7", "\"/Users/me/Library/Caches\""),
                    ("Compressed", "01"),
                ],
            ),
            (MAIN, &[("Pref_TOOL_TIPS", "00")]),
        ]);
        let offers = |v: &Values, current: &Preferences, place| {
            let found = v.offers(current, place);
            let offers = found.offers.into_iter();
            let list = offers.map(|o| (o.pref.key, o.value, o.doubt));
            (list.collect::<Vec<_>>(), found.same.len())
        };
        let ae = Some(Doubt::AeDefault);
        let mut mine = Preferences::default();
        let expected = [
            (keys::AUTO_SAVE_INTERVAL, 20.into(), ae),
            (keys::AUTO_SAVE_MAX_VERSIONS, 12.into(), None),
            ("appearance.show_tool_tips", false.into(), None),
            (keys::DISK_LIMIT_GB, 22.into(), ae),
            (keys::LEVELS_OF_UNDO, 99.into(), ae),
        ];
        assert_eq!(offers(&v, &mine, HERE), (expected.to_vec(), 1));
        // Taken over, nothing is left to offer.
        for (key, value, _) in expected {
            mine.set(key, value);
        }
        assert_eq!(offers(&v, &mine, HERE), (Vec::new(), 6));

        // A size the user chose; and the settings of another computer.
        let v = values(&[("Disk Cache Controls", &[("Max Size 3", "\"150\"")])]);
        let size = |doubt| (vec![(keys::DISK_LIMIT_GB, 150.into(), doubt)], 0);
        let mine = Preferences::default();
        assert_eq!(offers(&v, &mine, HERE), size(None));
        let away = Place {
            here: false,
            cache_disk: None,
        };
        assert_eq!(offers(&v, &mine, away), size(Some(Doubt::OtherComputer)));

        // A folder has to be there.
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().to_str().unwrap();
        for (path, doubt) in [(folder, None), ("/not/there", Some(Doubt::NoFolder))] {
            let raw = format!("\"{path}\"");
            let v = values(&[("Disk Cache Controls", &[("Folder 7", &raw)])]);
            let (found, _) = offers(&v, &mine, HERE);
            assert_eq!(found, [("disk.disk_cache_folder", path.into(), doubt)]);
        }
    }

    #[test]
    fn recent_projects_are_read() {
        assert_eq!(seconds_since_1970("19700101T000000"), Some(0));
        assert_eq!(seconds_since_1970("20000229T120001"), Some(951_825_601));
        assert_eq!(seconds_since_1970("20261227T162952"), Some(1_798_388_992));
        assert_eq!(seconds_since_1970("yesterday"), None);
        let v = values(&[(
            "Most Recently Used (MRU) Search v2",
            &[
                ("MRU Project Path ID # 0, File Path", "\"/a/one.aep\""),
                (
                    "MRU Project Path ID # 0, Last Opened",
                    "\"20261227T162952\"",
                ),
                ("MRU Project Path ID # 1, File Path", "\"/a/two.aep\""),
                ("MRU Project Path ID # 2, File Path", "\"\""),
            ],
        )]);
        let two = [("/a/one.aep", 1_798_388_992), ("/a/two.aep", 0)];
        assert_eq!(v.recent_projects(), two.map(|(p, t)| (p.to_owned(), t)));
    }

    #[test]
    fn templates_are_read() {
        let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02X}")).collect::<String>();
        let list = |size: usize, records: &[Vec<u8>]| {
            let mut out = vec![0x00, 0xd0, 0x0b, 0xee, 0, 0, 0, 0];
            for n in [
                records.len(),
                records.len(),
                size,
                1,
                records.len(),
                records.len(),
            ] {
                out.extend((n as u32).to_be_bytes());
            }
            out.resize(LIST, 0);
            out.extend(records.concat());
            // (One more that is empty.)
            out.resize(out.len() + size, 0);
            hex(&out)
        };
        let record = |name: &str, set: &[(usize, &[u8])]| {
            let mut r = vec![0_u8; 2182];
            r[70..70 + name.len()].copy_from_slice(name.as_bytes());
            for (at, bytes) in set {
                r[*at..at + bytes.len()].copy_from_slice(bytes);
            }
            r
        };
        let best: [(usize, &[u8]); 8] = [
            (24, &[0, 30, 0, 0]),
            (37, &[2, 0, 1, 0, 1]),
            (45, &[2]),
            (53, &[1]),
            (57, &[1]),
            (2129, &[1]),
            (2145, &[2]),
            (2158, &[255; 4]),
        ];
        let mut own = best.to_vec();
        own.extend([
            (
                0,
                &[0, 0, 0x1e, 0, 0, 0, 0x78, 0, 0, 0, 0xb4, 0, 0, 0, 0x78, 0][..],
            ),
            (24, &[0, 12, 128, 0]),
            (36, &[255, 255, 0, 5, 0, 3]),
            (49, &[3]),
            (65, &[1]),
            (2125, &[1]),
            (2129, &[2]),
            (2153, &[2]),
        ]);
        let render = list(2182, &[record("最佳设置", &best), record("审片", &own)]);
        let section = "Render Settings Preference Section v70 ";
        let v = values(&[(section, &[("Render Settings List", &render)])]);
        let all = v.render_templates().unwrap();
        let standard = RenderTemplate {
            name: "最佳设置".into(),
            span: TemplateSpan::WorkArea,
            resolution: [1, 1],
            quality: 2,
            effects: 2,
            proxies: 0,
            motion_blur: 1,
            frame_blending: 1,
            solo: 2,
            guides: 0,
            frame_rate: None,
            skip_existing: false,
        };
        let own = RenderTemplate {
            name: "审片".into(),
            span: TemplateSpan::Custom(0.25, 1.5),
            resolution: [5, 3],
            quality: -1,
            proxies: 3,
            guides: 2,
            frame_rate: Some(12.5),
            skip_existing: true,
            ..standard.clone()
        };
        assert_eq!(all, [standard, own]);
        // A list of another version is left alone.
        let other = list(2246, &[vec![0; 2246]]);
        let v = values(&[(section, &[("Render Settings List", &other)])]);
        assert_eq!(v.render_templates(), None);

        let mut module = vec![0_u8; 128];
        module[15] = 1;
        let mut info = vec![0_u8; 154];
        info[26..30].copy_from_slice(b"MooV");
        (info[71], info[77]) = (32, 1);
        let mut movie = b"MooV".to_vec();
        movie.resize(26, 0);
        movie.extend(b"ap4h");
        let mut h264 = info.clone();
        h264[26..30].copy_from_slice(b"H264");
        let xml = "<ParamValue>7</ParamValue><ParamValue>12.5</ParamValue>\n\
             <ParamIdentifier>ADBEVideoTargetBitrate</ParamIdentifier>";
        let modules = list(128, &[module, vec![0; 128]]);
        let (info, h264, movie) = (hex(&info), hex(&h264), hex(&movie));
        let v = values(&[
            (
                "Output Module Preference Section v28",
                &[("Output Module List v28", &modules)],
            ),
            (
                "Output Module Spec Strings Section v28",
                &[
                    ("Output Module Spec Strings Name 0", "\"Master\""),
                    ("Output Module Spec Strings Name 1", "\"Web\""),
                ],
            ),
            (
                "Output File Info Preference Section v28",
                &[
                    ("Output File Info ID # 0", &info),
                    ("Output File Info ID # 1", &h264),
                ],
            ),
            (
                "Output File Options Preference Section v28",
                &[
                    ("Output File Options ID # 0", &movie),
                    ("Output File Options ID # 1", &hex(xml.as_bytes())),
                ],
            ),
        ]);
        let master = OutputTemplate {
            name: "Master".into(),
            format: "MooV".into(),
            codec: Some("ap4h".into()),
            channels: 1,
            depth: 32,
            straight: false,
            bit_rate: None,
        };
        let web = OutputTemplate {
            name: "Web".into(),
            format: "H264".into(),
            codec: None,
            channels: 0,
            bit_rate: Some(12_500),
            ..master.clone()
        };
        assert_eq!(v.output_templates(), Some(vec![master, web]));
    }

    #[test]
    fn shortcuts_the_user_changed_are_found() {
        let default = "[\"** header **\"]\r\t\"major_version\" = \"109\"\r\r[\"CCompCmd\"]\r\
             \t\"AddMarker\" = \"(PadMultiply)(macControl+8)\"\r\t\"Clear\" = \"(Delete)(FwdDel)\"\r\
             \t\"CompTimeZoomWorkArea\" = \"(Option+;)\"\r\t\"FlipVertical\" = \"()\"\r\
             [\"TextLayerUI\"]\r\t\"TextAlignLeft\" = \"(Shift+Cmd+L)\"\r\t\"Zoom\" = \"(F10)\"\r";
        // Saved by AE without a change: written in another way.
        let same = default
            .replace("(Shift+Cmd+L)", "(Cmd+Shift+L)")
            .replace("(Option+;)", "()")
            .replace("(F10)", "(F10)(F10)")
            .replace("\t\"Clear\" = \"(Delete)(FwdDel)\"\r", "");
        assert!(shortcuts(same.as_bytes(), default.as_bytes()).is_empty());
        let own = same
            .replace("(PadMultiply)(macControl+8)", "(macControl+8)")
            .replace(
                "\"FlipVertical\" = \"()\"",
                "\"FlipVertical\" = \"(Option+Cmd+V)(F5)\"",
            )
            .replace("(Cmd+Shift+L)", "()");
        let is = |context: &str, command: &str, keys: &[&str]| Shortcut {
            context: context.into(),
            command: command.into(),
            keys: keys.iter().map(|k| (*k).to_owned()).collect(),
        };
        assert_eq!(
            shortcuts(own.as_bytes(), default.as_bytes()),
            [
                is("CCompCmd", "AddMarker", &["macControl+8"]),
                is("CCompCmd", "FlipVertical", &["Cmd+Option+V", "F5"]),
                is("TextLayerUI", "TextAlignLeft", &[]),
            ]
        );
    }

    /// No preference with a key of AE's is forgotten: whatever its kind, a plain value is read.
    #[test]
    fn every_key_is_read() {
        let not_moved =
            |key: &str| key.starts_with("audio.audio_device") || key.starts_with("audio.audio_map");
        for p in schema::all().iter().filter(|p| !p.ae.is_empty()) {
            let (section, key) = p.ae.split_once('/').unwrap();
            // One of these is right for every kind.
            let plain = [
                "\"0\"",
                "\"1\"",
                "\"1/2\"",
                "\"Text\"",
                "\"1/0\"",
                "\"0xff102030\"",
            ];
            let read = plain.iter().any(|raw| {
                let v = values(&[(
                    section,
                    &[
                        (key, raw),
                        ("Pref_COMP_PATH_DISPLAY_POST", raw),
                        ("Save To Custom Location", "\"1\""),
                        ("Enabled", "01"),
                    ],
                )]);
                let mut shared = Values::default();
                shared.set(section, key, "1");
                v.preference(p.key).is_some()
                    || matches!(section, SHARED | MEDIA_CACHE) && shared.preference(p.key).is_some()
            });
            assert!(read || not_moved(p.key), "{}: {}", p.key, p.ae);
        }
    }
}
