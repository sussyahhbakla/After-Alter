//! Finding things by what somebody types of their names: in either language, any word or part of
//! it, the first letters of the words, and Chinese names by their pinyin, whole (`gaosimohu`), the
//! initials (`gsmh`) or anything between (`gaosmh`).
//!
//! [`Names`] is what a thing is called, made once; [`Query`] what was typed. [`Query::score`] says
//! how well they fit, so that the likeliest comes first.

use std::ops::Range;
use std::sync::OnceLock;

/// How a [`Query`] fits: the higher the better. A step in between is a hundred, so that the
/// shorter of two names that fit alike comes first.
pub const STEP: u32 = 100;
/// Below this, what was typed is only somewhere in the name, letter by letter: worth showing when
/// nothing fits better.
pub const LOOSE: u32 = 30 * STEP;
/// Below this it is only the group a thing is in that was typed.
pub const BY_GROUP: u32 = (GROUP + 1) * STEP;

const SAME: u32 = 100;
const SOUNDS_THE_SAME: u32 = 98;
const BEGINS: u32 = 90;
const SOUND_BEGINS: u32 = 85;
const WORD: u32 = 84;
const WORD_BEGINS: u32 = 80;
const INITIALS: u32 = 70;
const SOUND_INSIDE: u32 = 62;
const INSIDE: u32 = 60;
const ACROSS: u32 = 55;
const LATER_INITIALS: u32 = 50;
const SOUND_ACROSS: u32 = 45;
const GROUP: u32 = 35;
const MISTYPED: u32 = 26;
const SCATTERED: u32 = 20;

/// The syllables, and each character with one of its readings (its first one first), by the
/// character.
struct Pinyin {
    syllables: Vec<&'static str>,
    readings: Vec<(char, u16)>,
}

fn pinyin() -> &'static Pinyin {
    static TABLE: OnceLock<Pinyin> = OnceLock::new();
    TABLE.get_or_init(|| {
        // (Written by tools/i18n/pinyin.py: the characters of GB 2312's first level and those of
        // the interface, read as macOS transliterates them. Other readings come after a line of
        // their own.)
        let mut table = Pinyin {
            syllables: Vec::new(),
            readings: Vec::new(),
        };
        for line in include_str!("pinyin.txt").lines() {
            let letters = line.bytes().take_while(u8::is_ascii_lowercase).count();
            let (syllable, characters) = line.split_at(letters);
            let at = table.syllables.len() as u16;
            table.syllables.push(syllable);
            let characters = characters.chars().filter(|c| *c != '-');
            table.readings.extend(characters.map(|c| (c, at)));
        }
        // (Stable: a character's readings stay in their order.)
        table.readings.sort_by_key(|(c, _)| *c);
        table
    })
}

/// The pinyin of `c` without its tone (ü is `v`); `None` for what is not a common Chinese
/// character.
pub fn syllable(c: char) -> Option<&'static str> {
    let at = readings(c);
    let table = pinyin();
    let (_, first) = table.readings.get(at.start as usize)?;
    (!at.is_empty()).then(|| table.syllables[*first as usize])
}

/// The pinyin of `name`, whole and by the initials of its characters, for what finds names by a
/// part of a text; `None` when there is nothing Chinese in it.
pub fn said(name: &str) -> Option<(String, String)> {
    if !name.chars().any(is_chinese) {
        return None;
    }
    let (mut whole, mut initials) = (String::new(), String::new());
    for c in name.to_lowercase().chars() {
        match syllable(c) {
            Some(syllable) => {
                whole.push_str(syllable);
                initials.push_str(&syllable[..1]);
            }
            None if c.is_alphanumeric() => {
                whole.push(c);
                initials.push(c);
            }
            None => {}
        }
    }
    Some((whole, initials))
}

/// Where the readings of `c` are.
fn readings(c: char) -> Range<u16> {
    if !is_chinese(c) {
        return 0..0;
    }
    let table = &pinyin().readings;
    let start = table.partition_point(|(k, _)| *k < c);
    let len = table[start..].iter().take_while(|(k, _)| *k == c).count();
    start as u16..(start + len) as u16
}

fn is_chinese(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

/// A character of a name as it is typed: a Chinese one by one of its readings.
struct Sound {
    c: char,
    readings: Range<u16>,
}

fn sounds(name: &str) -> Vec<Sound> {
    if !name.chars().any(is_chinese) {
        return Vec::new();
    }
    let sound = |c| Sound {
        c,
        readings: readings(c),
    };
    name.chars().map(sound).collect()
}

/// Whether `typed` (letters and digits) is how `name` begins, and if so whether it is all of it.
/// Of every Chinese character the whole syllable or its beginning is typed (`zh`, `z`), of the
/// last one any part.
fn sounds_like(name: &[Sound], typed: &[u8]) -> Option<bool> {
    let Some(first) = typed.first() else {
        return Some(name.iter().all(|s| !s.c.is_alphanumeric()));
    };
    let (head, rest) = name.split_first()?;
    if head.readings.is_empty() {
        return match head.c.is_alphanumeric() {
            true if head.c as u32 == u32::from(*first) => sounds_like(rest, &typed[1..]),
            true => None,
            false => sounds_like(rest, typed),
        };
    }
    let table = pinyin();
    let at = head.readings.start as usize..head.readings.end as usize;
    let mut found = None;
    for (_, syllable) in &table.readings[at] {
        let syllable = table.syllables[*syllable as usize].as_bytes();
        if syllable.starts_with(typed) {
            let whole = rest.iter().all(|s| !s.c.is_alphanumeric());
            found = found.max(Some(whole));
        }
        let two = matches!(syllable, [_, b'h', ..]).then_some(2);
        for taken in [Some(syllable.len()), two, Some(1)].into_iter().flatten() {
            if typed.len() > taken && typed.starts_with(&syllable[..taken]) {
                found = found.max(sounds_like(rest, &typed[taken..]));
            }
            if syllable.len() == 1 {
                break;
            }
        }
        if found == Some(true) {
            break;
        }
    }
    found
}

/// [`sounds_like`] from the beginning of `name`, or from a Chinese character further on: whether
/// from the beginning, and whether to the end.
fn sound_of(name: &[Sound], typed: &[u8]) -> Option<(bool, bool)> {
    if let Some(whole) = sounds_like(name, typed) {
        return Some((true, whole));
    }
    let later = |i: &usize| !name[*i].readings.is_empty();
    (1..name.len())
        .filter(later)
        .find_map(|i| sounds_like(&name[i..], typed))
        .map(|whole| (false, whole))
}

/// Whether a word begins at the byte `at` of `name`: a Chinese character is one of its own.
fn begins_word(name: &str, at: usize) -> bool {
    let Some(c) = name[at..].chars().next() else {
        return false;
    };
    let before = name[..at].chars().next_back();
    c.is_alphanumeric()
        && (!c.is_ascii() || before.is_none_or(|b| !b.is_alphanumeric() || !b.is_ascii()))
}

/// Whether a word ends before the byte `at` of `name`.
fn ends_word(name: &str, at: usize) -> bool {
    let next = name[at..].chars().next();
    next.is_none_or(|c| !c.is_ascii_alphanumeric())
}

/// Whether `typed` is made of beginnings of `name`'s words, one after the other (`gb`, `gausbl`
/// and `ccrfb` for "cc radial fast blur"). `inside`: in the middle of a word.
fn initials(name: &str, typed: &str, inside: bool) -> bool {
    let Some(c) = typed.chars().next() else {
        return true;
    };
    let rest = &typed[c.len_utf8()..];
    if inside && name.starts_with(c) && initials(&name[c.len_utf8()..], rest, true) {
        return true;
    }
    // (From here on the name is cut, so its first letter tells nothing about the word it is in.)
    let mut before = inside.then_some('a');
    for (at, n) in name.char_indices() {
        let starts = n.is_alphanumeric()
            && (!n.is_ascii() || before.is_none_or(|b| !b.is_alphanumeric() || !b.is_ascii()));
        if starts && n == c && initials(&name[at + n.len_utf8()..], rest, true) {
            return true;
        }
        before = Some(n);
    }
    false
}

/// Whether the letters of `typed` are in `name` in their order, close together.
fn scattered(name: &str, typed: &str) -> bool {
    let length = typed.chars().count();
    if length < 3 {
        return false;
    }
    name.char_indices().any(|(at, c)| {
        if !typed.starts_with(c) || !begins_word(name, at) {
            return false;
        }
        let mut left = typed.chars().peekable();
        for n in name[at..].chars().take(length * 3) {
            left.next_if_eq(&n);
        }
        left.peek().is_none()
    })
}

/// How many letters of `typed` may be wrong: none of a short one, which would fit everything.
fn slips(typed: &str) -> usize {
    match typed.len() {
        0..=3 => 0,
        4..=5 => 1,
        _ => 2,
    }
}

/// With how many wrong letters `name` begins as `typed`, at most `slips`: another one, one too
/// many, one left out, or two that changed places.
fn begins_nearly(name: &[u8], typed: &[u8], slips: usize) -> Option<u32> {
    /// The longest `name` looked at, and one more.
    const LONG: usize = 48;
    let name = &name[..name.len().min(LONG - 1).min(typed.len() + slips)];
    if name.len() + slips < typed.len() {
        return None;
    }
    // What it takes to make the letters typed so far of the first `i` letters of the name; of
    // the letter before, and of the one before that.
    let mut last = [0_u8; LONG];
    let mut before = [0_u8; LONG];
    for (i, cost) in last.iter_mut().enumerate() {
        *cost = i as u8;
    }
    for (t, letter) in typed.iter().enumerate() {
        let mut now = [0_u8; LONG];
        now[0] = t as u8 + 1;
        let mut least = now[0];
        for (n, own) in name.iter().enumerate() {
            let mut cost = (last[n] + u8::from(letter != own)).min(last[n + 1].min(now[n]) + 1);
            if t > 0 && n > 0 && *letter == name[n - 1] && typed[t - 1] == *own {
                cost = cost.min(before[n - 1] + 1);
            }
            now[n + 1] = cost;
            least = least.min(cost);
        }
        if usize::from(least) > slips {
            return None;
        }
        (before, last) = (last, now);
    }
    let least = last[..=name.len()].iter().min()?;
    (usize::from(*least) <= slips).then_some(u32::from(*least))
}

/// How well a word of `name` begins as `typed` with a typing error or two; 0: it does not.
fn mistyped(name: &str, typed: &str) -> u32 {
    let slips = slips(typed);
    if slips == 0 || typed.len() > 40 || !typed.is_ascii() {
        return 0;
    }
    let words = name.char_indices().filter(|(at, _)| begins_word(name, *at));
    let from = |(at, _)| begins_nearly(&name.as_bytes()[at..], typed.as_bytes(), slips);
    words.filter_map(from).min().map_or(0, nearly)
}

fn nearly(slips: u32) -> u32 {
    MISTYPED - 2 * slips
}

/// How well the word `typed` fits `name` (both in small letters); 0: not.
fn fits(name: &str, typed: &str) -> u32 {
    if name == typed {
        return SAME;
    }
    if name.starts_with(typed) {
        return BEGINS;
    }
    let word = |(at, _)| match begins_word(name, at) {
        true if ends_word(name, at + typed.len()) => WORD,
        true => WORD_BEGINS,
        false => INSIDE,
    };
    if let Some(best) = name.match_indices(typed).map(word).max() {
        return best;
    }
    if typed.chars().nth(1).is_some() && initials(name, typed, false) {
        return match name.chars().next() == typed.chars().next() {
            true => INITIALS,
            false => LATER_INITIALS,
        };
    }
    match mistyped(name, typed) {
        0 if scattered(name, typed) => SCATTERED,
        nearly => nearly,
    }
}

/// What a thing is called.
pub struct Names {
    /// Its names, in small letters.
    names: Vec<String>,
    /// Its group and its name in one, without what is between words, and how much of it is the
    /// group: "图层新建纯色".
    whole: Vec<(String, usize)>,
    sounds: Vec<Vec<Sound>>,
    whole_sounds: Vec<(Vec<Sound>, usize)>,
    length: u32,
    /// What programs call it, in small letters.
    code: String,
}

impl Names {
    /// `names`: what it is called, the shown name first, each with the group it is in (a menu, a
    /// category), which finds it too.
    pub fn new<'a>(names: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut out = Names {
            names: Vec::new(),
            whole: Vec::new(),
            sounds: Vec::new(),
            whole_sounds: Vec::new(),
            length: 0,
            code: String::new(),
        };
        for (name, group) in names {
            let name = name.trim_end_matches(['.', '…']).to_lowercase();
            if out.names.contains(&name) {
                continue;
            }
            if out.names.is_empty() {
                out.length = name.chars().count().min(STEP as usize - 1) as u32;
            }
            let letters = |s: &str| -> String {
                let letters = s.chars().filter(|c| c.is_alphanumeric());
                letters.flat_map(char::to_lowercase).collect()
            };
            let group = letters(group);
            let whole = format!("{group}{}", letters(&name));
            let sound = sounds(&name);
            if !sound.is_empty() {
                let of_group = group.chars().count();
                out.whole_sounds.push((sounds(&whole), of_group));
                out.sounds.push(sound);
            }
            out.whole.push((whole, group.len()));
            out.names.push(name);
        }
        out
    }

    /// With what programs call it (`ADBE Gaussian Blur 2`), which finds it when it is typed from
    /// its beginning on: too much is called something like it for a part of it to count, and
    /// little of it comes after all that is called so (`APC Foam` for `ap`).
    pub fn with_code(mut self, code: &str) -> Self {
        self.code = code.to_lowercase();
        self
    }

    fn coded(&self, typed: &str) -> u32 {
        match self.code.strip_prefix(typed) {
            Some("") => SAME,
            Some(_) if typed.len() > 5 => BEGINS,
            Some(_) if typed.len() > 1 && !self.code.starts_with("adbe ") => ACROSS,
            _ => 0,
        }
    }

    /// How well `typed` fits one of its names.
    fn named(&self, typed: &str) -> u32 {
        self.names.iter().map(|n| fits(n, typed)).max().unwrap_or(0)
    }

    fn fits(&self, typed: &str) -> u32 {
        let named = self.named(typed);
        if named > ACROSS {
            return named;
        }
        let across = |(whole, group): &(String, usize)| match whole.rfind(typed) {
            Some(at) if at + typed.len() > *group => ACROSS,
            Some(_) => GROUP,
            None => 0,
        };
        named.max(self.whole.iter().map(across).max().unwrap_or(0))
    }

    /// How well the letters `typed` fit its Chinese name as it is said.
    fn said(&self, typed: &[u8]) -> u32 {
        let of = |s: &Vec<Sound>| match sound_of(s, typed) {
            Some((true, true)) => SOUNDS_THE_SAME,
            Some((true, false)) => SOUND_BEGINS,
            Some((false, _)) => SOUND_INSIDE,
            None => 0,
        };
        self.sounds.iter().map(of).max().unwrap_or(0)
    }

    /// How well `typed` is its Chinese name as it is said, from any character on, with a typing
    /// error or two (`gaosimehu`); 0: it is not.
    fn nearly_said(&self, typed: &str) -> u32 {
        let slips = slips(typed);
        if slips == 0 || typed.len() > 40 {
            return 0;
        }
        let table = pinyin();
        let of = |name: &Vec<Sound>| {
            let (mut said, mut begins) = (Vec::with_capacity(48), Vec::with_capacity(12));
            for s in name.iter().filter(|s| s.c.is_alphanumeric()) {
                begins.push(said.len());
                match table.readings.get(s.readings.start as usize) {
                    Some((_, at)) if !s.readings.is_empty() => {
                        said.extend(table.syllables[*at as usize].as_bytes());
                    }
                    _ => said.push(u8::try_from(s.c).unwrap_or(b'?')),
                }
            }
            let from = |at: usize| begins_nearly(&said[at..], typed.as_bytes(), slips);
            begins.into_iter().filter_map(from).min()
        };
        self.sounds.iter().filter_map(of).min().map_or(0, nearly)
    }

    fn sounds(&self, typed: &[u8]) -> u32 {
        let named = self.said(typed);
        if named > 0 || typed.len() < 2 {
            return named;
        }
        // From a word of the group on into the name: "xjcs" for 新建 > 纯色.
        let across = |(s, group): &(Vec<Sound>, usize)| {
            let begins = |i: usize| (sounds_like(&s[i..], typed), i);
            let hit = (0..*group).map(begins).find(|(hit, _)| hit.is_some());
            let short = hit.is_some_and(|(_, i)| sounds_like(&s[i..*group], typed).is_some());
            match hit {
                Some(_) if short => GROUP,
                Some(_) => SOUND_ACROSS,
                None => 0,
            }
        };
        self.whole_sounds.iter().map(across).max().unwrap_or(0)
    }
}

/// What was typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    words: Vec<String>,
    /// All of it, one space between the words.
    all: String,
    /// All of it without spaces, when it can be pinyin. (An input method shows what is being
    /// typed with apostrophes or spaces: `g's'm'h`.)
    letters: String,
}

impl Query {
    pub fn new(typed: &str) -> Self {
        let typed = typed.to_lowercase();
        let letters: String = typed
            .chars()
            .filter(|c| !c.is_whitespace() && !matches!(c, '\'' | '’'))
            .collect();
        let pinyin = letters.bytes().all(|b| b.is_ascii_alphanumeric())
            && letters.bytes().any(|b| b.is_ascii_lowercase());
        let words: Vec<String> = typed.split_whitespace().map(str::to_owned).collect();
        Query {
            all: words.join(" "),
            words,
            letters: if pinyin { letters } else { String::new() },
        }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Whether it finds a thing by its names alone, not by its group, and not only by letters
    /// scattered over them.
    pub fn names(&self, names: &Names) -> bool {
        let word = |w: &String| names.named(w) >= LATER_INITIALS;
        self.words.iter().all(word)
            || names.coded(&self.all) > 0
            || (!self.letters.is_empty() && names.said(self.letters.as_bytes()) > 0)
    }

    /// How well it fits `names`: every word has to. `None`: not at all.
    pub fn score(&self, names: &Names) -> Option<u32> {
        let mut sum = 0;
        for word in &self.words {
            match names.fits(word) {
                0 => {
                    sum = 0;
                    break;
                }
                fits => sum += fits,
            }
        }
        let words = sum * STEP / (self.words.len() as u32).max(1);
        let all = match self.words.len() > 1 {
            true => names.named(&self.all).max(names.coded(&self.all)) * STEP,
            false => names.coded(&self.all) * STEP,
        };
        let sounds = match self.letters.is_empty() {
            true => 0,
            false => names.sounds(self.letters.as_bytes()) * STEP,
        };
        let mut best = words.max(all).max(sounds);
        if best < LOOSE {
            best = best.max(names.nearly_said(&self.letters) * STEP);
        }
        (best > 0 || self.is_empty()).then(|| (best + STEP).saturating_sub(names.length + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effect(zh: &str, en: &str) -> Names {
        Names::new([(zh, "模糊和锐化"), (en, "Blur & Sharpen")])
    }

    fn found(typed: &str, names: &Names) -> bool {
        Query::new(typed).score(names).is_some_and(|s| s >= LOOSE)
    }

    #[test]
    fn a_name_is_found_in_both_languages_and_by_its_pinyin() {
        let blur = effect("高斯模糊", "Gaussian Blur");
        for typed in [
            "高斯",
            "模糊",
            "斯模",
            "高斯模糊",
            "gaussian",
            "blur",
            "Gaussian Bl",
            "blur gauss",
            "gb",
            "gausblur",
            "gsmh",
            "gaosimohu",
            "gaosi",
            "gaosmh",
            "mh",
            "g",
            "gs m",
            "g's'm'h",
            "锐化 高斯",
            "sharpen gaussian",
        ] {
            assert!(found(typed, &blur), "{typed}");
        }
        for typed in ["高的", "gsmhx", "glow", "bg", "gaosho", "发光"] {
            assert!(!found(typed, &blur), "{typed}");
        }
    }

    #[test]
    fn characters_are_found_by_all_their_readings() {
        assert_eq!(syllable('调'), Some("diao"));
        assert_eq!(syllable('滤'), Some("lv"));
        assert_eq!((syllable('A'), syllable('。')), (None, None));
        let said = said("柔焦 In 2");
        assert_eq!(said, Some(("roujiaoin2".into(), "rjin2".into())));
        assert_eq!(super::said("Fade In"), None);
        let colour = effect("色调/饱和度调整", "Hue/Saturation");
        for typed in ["sdbhdtz", "sediao", "setiao", "tz", "tiaozheng"] {
            assert!(found(typed, &colour), "{typed}");
        }
        assert!(found("zdcdhm", &effect("自动重定画面", "")));
        assert!(
            found("zft", &effect("直方图", "Histogram")) && found("zhift", &effect("直方图", ""))
        );
    }

    #[test]
    fn latin_words_in_a_chinese_name_are_typed_as_they_are() {
        let sphere = Names::new([("VR 球面到平面", "沉浸式视频"), ("VR Sphere to Plane", "")]);
        for typed in ["vrqm", "vr qm", "qmdpm", "vr", "vr球面", "vr 平面"] {
            assert!(found(typed, &sphere), "{typed}");
        }
        assert!(found(
            "ccrfb",
            &Names::new([("CC Radial Fast Blur", "模糊和锐化")])
        ));
        assert!(found("glow", &Names::new([("S_Glow", "Sapphire")])));
    }

    #[test]
    fn what_programs_call_it_finds_it_from_its_beginning_on() {
        let blur = effect("高斯模糊", "Gaussian Blur").with_code("ADBE Gaussian Blur 2");
        for typed in ["adbe gaussian blur 2", "ADBE Gauss", "adbe g"] {
            assert!(
                found(typed, &blur) && Query::new(typed).names(&blur),
                "{typed}"
            );
        }
        for typed in ["ad", "adbe", "blur 2", "adbe blur"] {
            assert!(!found(typed, &blur), "{typed}");
        }
        assert!(Query::new("").score(&blur).is_some() && !found("adbe", &effect("发光", "Glow")));
        // Of another maker's little is enough, after what is called so.
        let foam = Names::new([("Foam", "Simulation"), ("泡沫", "模拟")]).with_code("APC Foam");
        let grain = Names::new([("Apply Grain", "Noise")]).with_code("ADBE Apply Grain");
        let score = |typed: &str, names: &Names| Query::new(typed).score(names);
        assert!(score("apc", &foam) >= Some(LOOSE) && score("ap", &foam) < score("ap", &grain));
        assert!(score("a", &foam) < score("a", &grain) && score("adb", &grain).is_none());
    }

    /// The menu a command is in helps: "新建纯色", "xjcs", "new solid".
    #[test]
    fn a_command_is_found_with_the_menu_it_is_in() {
        let solid = Names::new([("纯色...", "图层 > 新建"), ("Solid...", "Layer > New")]);
        for typed in [
            "纯色",
            "cs",
            "新建纯色",
            "新建 纯色",
            "xjcs",
            "new solid",
            "solid",
            "图层",
        ] {
            assert!(found(typed, &solid), "{typed}");
        }
        assert!(Query::new("cs").names(&solid) && Query::new("SOLID").names(&solid));
        assert!(!Query::new("图层").names(&solid) && !Query::new("sld").names(&solid));
    }

    #[test]
    fn the_likeliest_comes_first() {
        fn order<'a>(typed: &str, names: [(&'a str, &str); 3]) -> Vec<&'a str> {
            let query = Query::new(typed);
            let score = |(zh, en): (&'a str, &str)| (query.score(&effect(zh, en)), zh);
            let mut all = names.map(score);
            all.sort_by(|a, b| b.cmp(a));
            all.map(|(_, zh)| zh).to_vec()
        }
        assert_eq!(
            order(
                "glow",
                [
                    ("光晕", "Lens Glowing"),
                    ("发光", "Glow"),
                    ("深度发光", "Deep Glow")
                ]
            ),
            ["发光", "深度发光", "光晕"]
        );
        assert_eq!(
            order(
                "mh",
                [
                    ("高斯模糊", "Gaussian Blur"),
                    ("模糊", "Blur"),
                    ("模糊遮罩", "Blur Matte")
                ]
            ),
            ["模糊", "模糊遮罩", "高斯模糊"]
        );
    }

    /// Letters that are only somewhere in the name count less than all else.
    #[test]
    fn a_typing_error_still_finds_something() {
        let blur = effect("高斯模糊", "Gaussian Blur");
        // (Left out, another one, one too many, changed places, two of them.)
        for typed in [
            "gussian",
            "gausian",
            "gaussien",
            "gaussiian",
            "guassian",
            "guasian",
            "guassien blr",
            "blru",
            "gaosimehu",
            "gasoimohu",
            "mohuu",
            "gausian bulr",
        ] {
            let score = Query::new(typed).score(&blur);
            assert!(score.is_some_and(|s| s < LOOSE), "{typed}: {score:?}");
        }
        for typed in ["qwerty", "glow", "blaze", "fashe", "gsnh", "sharpness"] {
            assert_eq!(Query::new(typed).score(&blur), None, "{typed}");
        }
    }

    #[test]
    fn nothing_typed_fits_everything() {
        let query = Query::new("  ");
        assert!(query.is_empty() && query.score(&effect("发光", "Glow")).is_some());
    }
}
