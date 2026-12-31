//! What the user's fontconfig says of a family that is not installed.

use std::ffi::{CStr, CString, OsStr, c_char, c_int};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::atomic::Ordering;

use fontconfig_sys as fc;

use super::super::SYSTEM_SCANS;

/// `FcValue`. Only strings are read of it; the number makes it as large as it is.
#[repr(C)]
struct Value {
    kind: c_int,
    value: Content,
}
#[repr(C)]
union Content {
    string: *const c_char,
    _number: f64,
}

unsafe extern "C" {
    /// (Since fontconfig 2.12.5; the bindings do not have it.)
    fn FcPatternGetWithBinding(
        pattern: *const fc::FcPattern,
        object: *const c_char,
        n: c_int,
        value: *mut Value,
        binding: *mut c_int,
    ) -> c_int;
}

/// `FcValueBindingWeak`: a rule names the family for want of a better one.
const WEAK: c_int = 0;

/// The rules as they are read from the user's and the system's files; no fonts are looked for.
struct Config(NonNull<fc::FcConfig>);

// SAFETY: a configuration that is not the current one belongs to who made it, and is only used
// while `CONFIG` is locked.
unsafe impl Send for Config {}

impl Config {
    fn load() -> Option<Self> {
        // SAFETY: makes a new configuration, which is ours, or gives a null pointer.
        NonNull::new(unsafe { fc::FcInitLoadConfig() }).map(Self)
    }
}

impl Drop for Config {
    fn drop(&mut self) {
        // SAFETY: made by `load`, and nothing has it any more.
        unsafe { fc::FcConfigDestroy(self.0.as_ptr()) }
    }
}

struct Pattern(NonNull<fc::FcPattern>);

impl Drop for Pattern {
    fn drop(&mut self) {
        // SAFETY: made in `families`, and nothing has it any more.
        unsafe { fc::FcPatternDestroy(self.0.as_ptr()) }
    }
}

/// The rules, and the scan of the fonts ([`SYSTEM_SCANS`]) they were read for: who installs fonts may
/// have changed them, too.
static CONFIG: parking_lot::Mutex<Option<(usize, Option<Config>)>> = parking_lot::Mutex::new(None);

fn with_config<T: Default>(ask: impl FnOnce(&Config) -> T) -> T {
    let scan = SYSTEM_SCANS.load(Ordering::Acquire);
    let mut known = CONFIG.lock();
    if known.as_ref().is_none_or(|(of, _)| *of != scan) {
        *known = Some((scan, Config::load()));
    }
    match &*known {
        Some((_, Some(config))) => ask(config),
        _ => T::default(),
    }
}

/// No language: the rules for the user's would put its fonts before all others.
const NO_LANGUAGE: Option<&CStr> = Some(c"und");

/// Whether a rule puts a font before whatever is asked for, as some do with their emoji. That one is then
/// the first answer for every family, and who stops at the first of another name finds none of its fonts.
pub(in crate::fonts) fn hides_all() -> bool {
    const ASKED: &str = "bae no such font";
    // (The rules as they are now, with those for the user's language, as when a family is asked for.)
    let named = Config::load().map(|config| families(&config, ASKED, None));
    let firm = named.iter().flatten().find(|(_, firm)| *firm);
    firm.is_some_and(|(name, _)| name != ASKED)
}

/// The families that a rule calls as good as `family`: with the same widths
/// (`30-metric-aliases.conf`), or what the user wants for it.
pub(super) fn as_good_as(family: &str) -> Vec<String> {
    with_config(|config| {
        let firm = |family: &str| {
            let named = families(config, family, NO_LANGUAGE).into_iter();
            let named = named.skip_while(|(_, firm)| !firm);
            let named = named.take_while(|(_, firm)| *firm).map(|(name, _)| name);
            named.collect::<Vec<_>>()
        };
        let mut named = firm(family);
        // What the user wants for every sans serif is not made for this one.
        for any in ["no such font", "serif", "monospace"] {
            let usual = firm(any);
            named.retain(|name| !usual.contains(name));
        }
        named.retain(|name| !name.eq_ignore_ascii_case(family));
        named
    })
}

/// The families the rules name for a kind of font, the best first, also those that are not installed.
pub(super) fn named(kind: fontique::GenericFamily) -> Vec<String> {
    let kind = kind.to_string();
    let named = with_config(|config| families(config, &kind, NO_LANGUAGE));
    named.into_iter().map(|(name, _)| name).collect()
}

/// What kind of font the rules say `family` is (`serif`).
pub(super) fn generic(family: &str) -> Option<&'static str> {
    const KINDS: [&str; 5] = ["serif", "sans-serif", "monospace", "cursive", "emoji"];
    let named = with_config(|config| families(config, family, NO_LANGUAGE));
    let mut kinds = named.iter().filter_map(|(name, _)| {
        let known = KINDS.iter().find(|k| *k == name);
        known.copied()
    });
    kinds.next()
}

/// The folders it finds fonts in, also those that are not there.
pub(in crate::fonts) fn folders() -> Vec<PathBuf> {
    with_config(|config| {
        let mut folders = Vec::new();
        // SAFETY: the configuration is locked; the list is ours, and each of its strings is there until
        // the next one is asked for.
        unsafe {
            let list = fc::FcConfigGetFontDirs(config.0.as_ptr());
            while !list.is_null() {
                let folder = fc::FcStrListNext(list);
                if folder.is_null() {
                    fc::FcStrListDone(list);
                    break;
                }
                let folder = CStr::from_ptr(folder.cast()).to_bytes();
                folders.push(PathBuf::from(OsStr::from_bytes(folder)));
            }
        }
        folders
    })
}

/// The families fontconfig would look for in place of `family`, the best first, and whether it is
/// sure of each. `language`: of the text; `None`: the user's.
fn families(config: &Config, family: &str, language: Option<&CStr>) -> Vec<(String, bool)> {
    let Ok(family) = CString::new(family) else {
        return Vec::new();
    };
    // SAFETY: makes a new pattern, which is ours, or gives a null pointer.
    let Some(pattern) = NonNull::new(unsafe { fc::FcPatternCreate() }).map(Pattern) else {
        return Vec::new();
    };
    let asked = [
        Some((fc::constants::FC_FAMILY, family.as_c_str())),
        language.map(|language| (fc::constants::FC_LANG, language)),
    ];
    for (object, value) in asked.into_iter().flatten() {
        // SAFETY: both strings end with a zero, and the pattern copies them.
        unsafe {
            fc::FcPatternAddString(pattern.0.as_ptr(), object.as_ptr(), value.as_ptr().cast());
        }
    }
    // SAFETY: the configuration is locked, the pattern is ours.
    unsafe {
        fc::FcConfigSubstitute(config.0.as_ptr(), pattern.0.as_ptr(), fc::FcMatchPattern);
    }
    let mut out: Vec<(String, bool)> = Vec::new();
    // (The rules for `sans-serif` alone make hundreds.)
    for n in 0..4096 {
        let mut value = Value {
            kind: 0,
            value: Content { _number: 0. },
        };
        let mut binding = WEAK;
        // SAFETY: the pattern is ours; `value` and `binding` are as fontconfig declares them.
        let found = unsafe {
            FcPatternGetWithBinding(
                pattern.0.as_ptr(),
                fc::constants::FC_FAMILY.as_ptr(),
                n,
                &raw mut value,
                &raw mut binding,
            )
        };
        if found != fc::FcResultMatch as c_int {
            break;
        }
        if value.kind != fc::FcTypeString as c_int {
            continue;
        }
        // SAFETY: a value of that kind has the string, which the pattern keeps.
        let name = unsafe {
            let string = value.value.string;
            (!string.is_null()).then(|| CStr::from_ptr(string))
        };
        if let Some(name) = name.and_then(|n| n.to_str().ok())
            && out.iter().all(|(other, _)| other != name)
        {
            out.push((name.to_owned(), binding != WEAK));
        }
    }
    out
}
