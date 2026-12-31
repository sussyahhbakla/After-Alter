//! The AEGP Footage suite: what an item is made of (its file, how that is read, a solid's
//! colour), and footage a plug-in brings into the project. In a frame it is what BAE sent of
//! the comp's layers; otherwise the project is asked and changed through BAE's scripting.
//! What After Effects 26.2.1 answers was asked with the examiner
//! (`examples/examiner/library.rs`).

// SDK constants are u32 on macOS and i32 on Windows: casts are uniform.
#![allow(clippy::unnecessary_cast)]

use std::collections::HashSet;
use std::ffi::{c_char, c_void};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use after_effects_sys as ae;
use bae_aex_host::ipc::Footage;
use serde_json::Value as Json;

use super::items::ROOT;
use super::script::{item_handle, item_of, utf16_handle};
use super::{STUB_SLOTS, Stub, bad, by_name, draws, fresh, idle, locked, ok};

type E = ae::A_Err;
type Item = ae::AEGP_ItemH;
type Handle = ae::AEGP_FootageH;

/// What a footage handle is.
#[derive(Clone, Debug)]
enum Kept {
    /// That of an item (its proxy's).
    Of { item: Item, proxy: bool },
    /// A file not in the project yet; one of a sequence, by name instead of by number.
    File {
        path: String,
        sequence: Option<bool>,
    },
    Solid {
        name: String,
        size: [i32; 2],
        color: [f64; 3],
    },
    Placeholder {
        name: String,
        size: [i32; 2],
        seconds: f64,
    },
}

// SAFETY: an item handle is a number here; the project's is one for all threads.
unsafe impl Send for Kept {}

/// The handles given out and not disposed of.
static LIVE: Mutex<Option<HashSet<usize>>> = Mutex::new(None);

fn give(kept: Kept) -> Handle {
    let made = Box::into_raw(Box::new(kept));
    let mut live = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
    live.get_or_insert_default().insert(made as usize);
    made.cast()
}

fn of(h: Handle) -> Option<Kept> {
    let live = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
    let known = live.as_ref()?.contains(&(h as usize));
    // SAFETY: one of ours, which lives until it is disposed of.
    known.then(|| unsafe { (*h.cast::<Kept>()).clone() })
}

/// What is known of an item's footage.
struct Facts {
    footage: Footage,
    seconds: f64,
    has_audio: bool,
    missing: bool,
}

/// `text` as JSON, or that it is none.
fn json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, E> {
    serde_json::from_str(text).map_err(|_| crate::gaps::refused(ae::A_Err_GENERIC as E))
}

/// What `item` is made of; an error for what is no footage.
fn facts(item: Item, proxy: bool) -> Result<Facts, E> {
    let (id, source) = item_of(item).ok_or_else(bad)?;
    if let Some(s) = source.filter(|_| draws()) {
        let footage = s.footage.filter(|_| !proxy).ok_or_else(bad)?;
        return Ok(Facts {
            footage,
            seconds: s.duration,
            has_audio: s.has_audio,
            missing: false,
        });
    }
    if draws() || id == ROOT {
        return Err(bad());
    }
    let source = format!(
        "(function () {{ {} var i = app.project.itemByID({id}); if (!(i instanceof FootageItem)) return ''; \
         var s = {}; if (!s) return ''; var solid = s instanceof SolidSource, f = s.file, still = !!s.isStill; \
         return j([f ? String(f.fsName) : '', solid ? s.color : [], still || !i.hasVideo ? 0 : s.nativeFrameRate, \
         still ? 0 : s.conformFrameRate, s.hasAlpha ? s.alphaMode : 0, !!s.invertAlpha, s.premulColor || [0, 0, 0], \
         s.loop || 1, i.width, i.height, i.duration, !!i.hasAudio, !!i.footageMissing]); }})()",
        idle::TO_JSON,
        if proxy {
            "i.proxySource"
        } else {
            "i.mainSource"
        },
    );
    let said = idle::run(&source)?;
    if said.is_empty() {
        return Err(bad());
    }
    let f: Vec<Json> = json(&said)?;
    let number = |i: usize| f.get(i).and_then(Json::as_f64).unwrap_or(0.0);
    let on = |i: usize| f.get(i).and_then(Json::as_bool).unwrap_or(false);
    let color = |i: usize| -> Option<[f64; 3]> {
        let all = f.get(i)?.as_array()?;
        let all: Vec<f64> = all.iter().filter_map(Json::as_f64).collect();
        all.get(..3)?.try_into().ok()
    };
    Ok(Facts {
        footage: Footage {
            file: crate::wine::here(
                (f.first().and_then(Json::as_str))
                    .unwrap_or_default()
                    .to_owned(),
            ),
            color: color(1),
            rates: [number(2), number(3)],
            // (AlphaMode.STRAIGHT, IGNORE, PREMULTIPLIED.)
            alpha: match number(4) as i32 {
                5413 => "ignore",
                5414 => "premultiplied",
                5412 => "straight",
                _ => "",
            }
            .into(),
            inverted: on(5),
            matte: (color(6).unwrap_or_default()).map(|v| (v * 255.0).round() as u8),
            loops: number(7) as i32,
        },
        seconds: number(10),
        has_audio: on(11),
        missing: on(12),
    })
}

/// [`facts`] of what a handle is.
fn known(h: Handle) -> Result<Facts, E> {
    let new = |file: &str, color, seconds| Facts {
        footage: Footage {
            file: file.to_owned(),
            color,
            loops: 1,
            ..Footage::default()
        },
        seconds,
        has_audio: false,
        missing: false,
    };
    match of(h).ok_or_else(bad)? {
        Kept::Of { item, proxy } => facts(item, proxy),
        Kept::File { path, .. } => Ok(new(&path, None, 0.0)),
        Kept::Solid { color, .. } => Ok(new("", Some(color), 0.0)),
        Kept::Placeholder { seconds, .. } => Ok(Facts {
            missing: true,
            ..new("", None, seconds)
        }),
    }
}

/// `result` into the plug-in's `out`.
///
/// # Safety
/// `out` is null or the plug-in's out value.
unsafe fn put<T>(result: Result<T, E>, out: *mut T) -> E {
    // SAFETY: as the caller accepts.
    match (result, unsafe { fresh(out) }) {
        (Ok(v), Some(out)) => {
            *out = v;
            ok()
        }
        (Err(e), _) => e,
        _ => bad(),
    }
}

/// AEGP_GetMainFootageFromItem, AEGP_GetProxyFootageFromItem.
unsafe extern "C" fn from_item<const PROXY: bool>(item: Item, out: *mut Handle) -> E {
    let there = facts(item, PROXY).map(|_| give(Kept::Of { item, proxy: PROXY }));
    // SAFETY: the plug-in's out value.
    unsafe {
        let e = put(there, out);
        if let (true, Some(out)) = (e != ok(), out.as_mut()) {
            *out = std::ptr::null_mut();
        }
        e
    }
}

/// A sequence's files are pictures.
fn is_picture(file: &str) -> bool {
    let ends = Path::new(file).extension().unwrap_or_default();
    let ends = ends.to_string_lossy().to_lowercase();
    const PICTURES: [&str; 14] = [
        "png", "jpg", "jpeg", "tif", "tiff", "exr", "dpx", "tga", "psd", "bmp", "cin", "hdr",
        "sgi", "webp",
    ];
    PICTURES.contains(&ends.as_str())
}

/// How many files there are: a sequence has one a frame.
fn files(f: &Facts) -> i64 {
    match (f.footage.file.is_empty(), is_picture(&f.footage.file)) {
        (true, _) => 0,
        (false, true) if f.seconds > 0.0 => {
            (f.seconds * f.footage.rates[0]).round().max(1.0) as i64
        }
        _ => 1,
    }
}

/// AEGP_GetFootageNumFiles.
unsafe extern "C" fn how_many(h: Handle, main: *mut ae::A_long, each: *mut ae::A_long) -> E {
    let f = match known(h) {
        Ok(f) => f,
        Err(e) => return e,
    };
    let n = files(&f);
    // SAFETY: the plug-in's out values, or null.
    unsafe {
        if let Some(main) = fresh(main) {
            *main = n as ae::A_long;
        }
        if let Some(each) = fresh(each) {
            *each = n.min(1) as ae::A_long;
        }
    }
    ok()
}

/// The file of frame `frame` of the sequence that begins with `first`: its number that much
/// higher.
fn numbered(first: &str, frame: i64) -> Option<String> {
    let name = first.rfind(['/', '\\']).map_or(0, |i| i + 1);
    let digits = |c: char| c.is_ascii_digit();
    let ends = name + first[name..].rfind(digits)? + 1;
    let begins = first[name..ends].rfind(|c| !digits(c));
    let begins = name + begins.map_or(0, |i| i + 1);
    let (number, wide) = (&first[begins..ends], ends - begins);
    let number = number.parse::<i64>().ok()?.checked_add(frame)?;
    Some(format!(
        "{}{number:0wide$}{}",
        &first[..begins],
        &first[ends..]
    ))
}

/// AEGP_GetFootagePath: nothing of a solid.
unsafe extern "C" fn path(
    h: Handle,
    frame: ae::A_long,
    file: ae::A_long,
    out: *mut ae::AEGP_MemHandle,
) -> E {
    let found = known(h).and_then(|f| {
        let n = files(&f);
        let file = &f.footage.file;
        match i64::from(frame) {
            0 if n <= 1 => Ok(file.clone()),
            i if (0..n).contains(&i) => numbered(file, i).ok_or_else(bad),
            _ => Err(bad()),
        }
    });
    // (The other files of a frame are none.)
    let found = found.and_then(|path| if file == 0 { Ok(path) } else { Err(bad()) });
    // SAFETY: the plug-in's out value.
    unsafe { put(found.map(|p| utf16_handle(&p)), out) }
}

/// AEGP_GetFootageSignature: AE's four letters for the kind of file.
unsafe extern "C" fn signature(h: Handle, out: *mut ae::AEGP_FootageSignature) -> E {
    let letters = |s: &[u8; 4]| i32::from_be_bytes(*s);
    let kind = known(h).map(|f| {
        let ends = Path::new(&f.footage.file).extension().unwrap_or_default();
        match ends.to_string_lossy().to_lowercase().as_str() {
            _ if f.footage.color.is_some() => ae::AEGP_FootageSignature_SOLID as i32,
            _ if f.missing => ae::AEGP_FootageSignature_MISSING as i32,
            "wav" => letters(b"WAVE"),
            "aif" | "aiff" => letters(b"AIFF"),
            "mp3" => letters(b"MP3 "),
            "png" => letters(b"png!"),
            "jpg" | "jpeg" => letters(b"JPEG"),
            "tif" | "tiff" => letters(b"TIFF"),
            "psd" => letters(b"8BPS"),
            "exr" => letters(b"oEXR"),
            "mov" | "mp4" | "m4v" => letters(b"MooV"),
            _ => ae::AEGP_FootageSignature_NONE as i32,
        }
    });
    // SAFETY: the plug-in's out value.
    unsafe { put(kind.map(|k| k as ae::AEGP_FootageSignature), out) }
}

/// AEGP_GetFootageLayerKey: the whole of a file.
unsafe extern "C" fn layer_key(h: Handle, out: *mut ae::AEGP_FootageLayerKey) -> E {
    let key = known(h).map(|_| {
        // SAFETY: numbers and text, for which all-zero is valid.
        let mut key: ae::AEGP_FootageLayerKey = unsafe { std::mem::zeroed() };
        key.layer_idL = -1;
        key.layer_indexL = -1;
        key
    });
    // SAFETY: the plug-in's out value.
    unsafe { put(key, out) }
}

/// AEGP_GetFootageSoundDataFormat: as AE hands a file's sound on; of what has none, nothing.
unsafe extern "C" fn sound_format(h: Handle, out: *mut ae::AEGP_SoundDataFormat) -> E {
    let format = known(h).map(|f| match f.has_audio {
        true => ae::AEGP_SoundDataFormat {
            sample_rateF: 44_100.0,
            encoding: ae::AEGP_SoundEncoding_FLOAT as _,
            bytes_per_sampleL: 4,
            num_channelsL: 2,
        },
        false => ae::AEGP_SoundDataFormat {
            sample_rateF: 0.0,
            encoding: ae::AEGP_SoundEncoding_UNSIGNED_PCM as _,
            bytes_per_sampleL: 0,
            num_channelsL: 0,
        },
    });
    // SAFETY: the plug-in's out value.
    unsafe { put(format, out) }
}

/// AEGP_GetFootageSequenceImportOptions.
unsafe extern "C" fn sequence(h: Handle, out: *mut ae::AEGP_FileSequenceImportOptions) -> E {
    let options = known(h).map(|f| ae::AEGP_FileSequenceImportOptions {
        all_in_folderB: (files(&f) > 1).into(),
        force_alphabeticalB: 0,
        start_frameL: 0,
        end_frameL: (files(&f) - 1).max(0) as ae::A_long,
    });
    // SAFETY: the plug-in's out value.
    unsafe { put(options, out) }
}

/// AEGP_GetFootageInterpretation.
unsafe extern "C" fn interpretation(
    item: Item,
    proxy: ae::A_Boolean,
    out: *mut ae::AEGP_FootageInterp,
) -> E {
    let read = facts(item, proxy != 0).map(|f| {
        let how = f.footage;
        // SAFETY: numbers, for which all-zero is valid.
        let mut i: ae::AEGP_FootageInterp = unsafe { std::mem::zeroed() };
        let premultiplied = how.alpha == "premultiplied";
        let flags = [
            (premultiplied, ae::AEGP_AlphaPremul as u32),
            (how.inverted, ae::AEGP_AlphaInverted as u32),
            (how.alpha == "ignore", ae::AEGP_AlphaIgnore as u32),
        ];
        let flags = flags.iter().filter(|(on, _)| *on).map(|(_, flag)| flag);
        i.al.flags = flags.sum::<u32>() as _;
        if premultiplied {
            [i.al.redCu, i.al.greenCu, i.al.blueCu] = how.matte;
        }
        i.loop_.loops = how.loops.max(1) as ae::A_long;
        let aspect = crate::host::aspect_ratio(pixel_aspect(item));
        i.pix_aspect_ratio = ae::A_Ratio {
            num: aspect.num as ae::A_long,
            den: aspect.den as ae::A_u_long,
        };
        [i.native_fpsF, i.conform_fpsF] = how.rates;
        i
    });
    // SAFETY: the plug-in's out value.
    unsafe { put(read, out) }
}

fn pixel_aspect(item: Item) -> f64 {
    let Some((id, source)) = item_of(item) else {
        return 1.0;
    };
    match source.filter(|_| draws()) {
        Some(s) => s.pixel_aspect,
        None => idle::run(&format!("String(app.project.itemByID({id}).pixelAspect)"))
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or(1.0),
    }
}

/// Runs the ExtendScript `body` with `i` the item and `s` its source (its proxy's): what
/// it returns. AE refuses changes while it draws.
fn change(item: Item, proxy: bool, body: &str) -> Result<String, E> {
    if draws() {
        return Err(locked());
    }
    let (id, _) = item_of(item)
        .filter(|(id, _)| *id != ROOT)
        .ok_or_else(bad)?;
    let source = if proxy { "proxySource" } else { "mainSource" };
    idle::run(&format!(
        "(function () {{ var i = app.project.itemByID({id}); \
         if (!(i instanceof FootageItem)) throw new Error('not footage'); var s = i.{source}; {body} }})()"
    ))
}

fn done(result: Result<String, E>) -> E {
    result.map_or_else(|e| e, |_| ok())
}

/// AEGP_SetFootageInterpretation: alpha, loops, rate, shape of the pixels.
unsafe extern "C" fn set_interpretation(
    item: Item,
    proxy: ae::A_Boolean,
    to: *const ae::AEGP_FootageInterp,
) -> E {
    // SAFETY: the plug-in's value, unaligned in AE's packed struct.
    let Some(to) = (!to.is_null()).then(|| unsafe { to.read_unaligned() }) else {
        return bad();
    };
    let flags = to.al.flags as u32;
    let is = |flag: u32| flags & flag != 0;
    let alpha = match () {
        () if is(ae::AEGP_AlphaIgnore as u32) => "IGNORE",
        () if is(ae::AEGP_AlphaPremul as u32) => "PREMULTIPLIED",
        () => "STRAIGHT",
    };
    let matte = [to.al.redCu, to.al.greenCu, to.al.blueCu].map(|v| f64::from(v) / 255.0);
    let (loops, conform) = (to.loop_.loops, to.conform_fpsF);
    let (num, den) = (to.pix_aspect_ratio.num, to.pix_aspect_ratio.den);
    let aspect = if den == 0 {
        1.0
    } else {
        f64::from(num) / f64::from(den)
    };
    let body = format!(
        "if (s.hasAlpha) {{ s.alphaMode = AlphaMode.{alpha}; s.invertAlpha = {}; \
         if (s.alphaMode === AlphaMode.PREMULTIPLIED) s.premulColor = {matte:?}; }} \
         if (!s.isStill) {{ s.loop = {}; if ({conform} !== s.conformFrameRate) s.conformFrameRate = {conform}; }} \
         if (Math.abs(i.pixelAspect - {aspect}) > 0.0001) i.pixelAspect = {aspect};",
        is(ae::AEGP_AlphaInverted as u32),
        loops.max(1),
    );
    done(change(item, proxy != 0, &body))
}

/// AEGP_GetSolidFootageColor.
unsafe extern "C" fn solid_color(
    item: Item,
    proxy: ae::A_Boolean,
    out: *mut ae::AEGP_ColorVal,
) -> E {
    let color = facts(item, proxy != 0).and_then(|f| f.footage.color.ok_or_else(bad));
    let color = color.map(|[red, green, blue]| ae::AEGP_ColorVal {
        alphaF: 1.0,
        redF: red,
        greenF: green,
        blueF: blue,
    });
    // SAFETY: the plug-in's out value.
    unsafe { put(color, out) }
}

const SOLID: &str = "if (!(s instanceof SolidSource)) throw new Error('not a solid');";

/// AEGP_SetSolidFootageColor.
unsafe extern "C" fn set_solid_color(
    item: Item,
    proxy: ae::A_Boolean,
    to: *const ae::AEGP_ColorVal,
) -> E {
    // SAFETY: the plug-in's value.
    let Some(c) = (unsafe { to.as_ref() }) else {
        return bad();
    };
    let color = [c.redF, c.greenF, c.blueF];
    done(change(
        item,
        proxy != 0,
        &format!("{SOLID} s.color = {color:?};"),
    ))
}

/// AEGP_SetSolidFootageDimensions.
unsafe extern "C" fn set_solid_size(
    item: Item,
    proxy: ae::A_Boolean,
    width: ae::A_long,
    height: ae::A_long,
) -> E {
    if width <= 0 || height <= 0 {
        return bad();
    }
    let body = format!("{SOLID} i.width = {width}; i.height = {height};");
    done(change(item, proxy != 0, &body))
}

/// AEGP_GetItemSolidColor (AEGP_ItemSuite1 to 3).
unsafe extern "C" fn item_solid_color(item: Item, out: *mut ae::AEGP_ColorVal) -> E {
    // SAFETY: the plug-in's out value.
    unsafe { solid_color(item, 0, out) }
}

/// AEGP_SetSolidColor (AEGP_ItemSuite1 to 3).
unsafe extern "C" fn set_item_solid_color(item: Item, to: ae::AEGP_ColorVal) -> E {
    // SAFETY: a local.
    unsafe { set_solid_color(item, 0, &to) }
}

/// AEGP_SetSolidDimensions (AEGP_ItemSuite1 to 3).
unsafe extern "C" fn set_item_solid_size(item: Item, width: ae::A_short, height: ae::A_short) -> E {
    // SAFETY: it takes numbers.
    unsafe { set_solid_size(item, 0, width.into(), height.into()) }
}

/// What the Item suite had of solids before there was a suite for footage.
pub(super) fn of_items() -> [(&'static str, Stub); 3] {
    [
        (
            "AEGP_GetItemSolidColor",
            slot!(
                item_solid_color,
                unsafe extern "C" fn(Item, *mut ae::AEGP_ColorVal) -> E
            ),
        ),
        (
            "AEGP_SetSolidColor",
            slot!(
                set_item_solid_color,
                unsafe extern "C" fn(Item, ae::AEGP_ColorVal) -> E
            ),
        ),
        (
            "AEGP_SetSolidDimensions",
            slot!(
                set_item_solid_size,
                unsafe extern "C" fn(Item, ae::A_short, ae::A_short) -> E
            ),
        ),
    ]
}

/// AEGP_NewFootage: a file, whether it is there is found out when it is imported.
unsafe extern "C" fn new_file(
    _: ae::AEGP_PluginID,
    path: *const ae::A_UTF16Char,
    _layer: *const ae::AEGP_FootageLayerKey,
    options: *const ae::AEGP_FileSequenceImportOptions,
    _style: ae::AEGP_InterpretationStyle,
    _: *mut c_void,
    out: *mut Handle,
) -> E {
    // SAFETY: the plug-in's NUL-terminated text and options, or null.
    let (path, options) = unsafe { (idle::name(path.cast(), true), options.as_ref()) };
    let there = path.filter(|p| Path::new(p).is_file()).ok_or_else(bad);
    let made = there.map(|path| {
        give(Kept::File {
            path,
            sequence: options.map(|o| o.force_alphabeticalB != 0),
        })
    });
    // SAFETY: the plug-in's out value.
    unsafe { put(made, out) }
}

/// AEGP_NewSolidFootage.
unsafe extern "C" fn new_solid(
    name: *const c_char,
    width: ae::A_long,
    height: ae::A_long,
    color: *const ae::AEGP_ColorVal,
    out: *mut Handle,
) -> E {
    // SAFETY: the plug-in's NUL-terminated text and colour.
    let (name, color) = unsafe { (idle::name(name.cast(), false), color.as_ref()) };
    let made = color.filter(|_| width > 0 && height > 0).map(|c| {
        give(Kept::Solid {
            name: name.unwrap_or_default(),
            size: [width as i32, height as i32],
            color: [c.redF, c.greenF, c.blueF],
        })
    });
    // SAFETY: the plug-in's out value.
    unsafe { put(made.ok_or_else(bad), out) }
}

fn placeholder(name: String, size: [i32; 2], t: Option<&ae::A_Time>) -> Result<Handle, E> {
    let t = t.filter(|t| t.scale != 0).ok_or_else(bad)?;
    let seconds = f64::from(t.value) / f64::from(t.scale);
    Ok(give(Kept::Placeholder {
        name,
        size,
        seconds,
    }))
}

/// AEGP_NewPlaceholderFootage.
unsafe extern "C" fn new_placeholder(
    _: ae::AEGP_PluginID,
    name: *const c_char,
    width: ae::A_long,
    height: ae::A_long,
    lasts: *const ae::A_Time,
    out: *mut Handle,
) -> E {
    // SAFETY: the plug-in's NUL-terminated text, time and out value.
    unsafe {
        let name = idle::name(name.cast(), false).unwrap_or_default();
        let size = [width as i32, height as i32];
        put(placeholder(name, size, lasts.as_ref()), out)
    }
}

/// AEGP_NewPlaceholderFootageWithPath: one named as the file that is to come.
#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn new_placeholder_for(
    _: ae::AEGP_PluginID,
    path: *const ae::A_UTF16Char,
    _platform: ae::AEGP_Platform,
    _type: ae::AEIO_FileType,
    width: ae::A_long,
    height: ae::A_long,
    lasts: *const ae::A_Time,
    out: *mut Handle,
) -> E {
    // SAFETY: the plug-in's NUL-terminated text, time and out value.
    unsafe {
        let path = idle::name(path.cast(), true).unwrap_or_default();
        let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
        let size = [width as i32, height as i32];
        put(placeholder(name.to_owned(), size, lasts.as_ref()), out)
    }
}

/// AEGP_DisposeFootage.
unsafe extern "C" fn dispose(h: Handle) -> E {
    let mut live = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
    if !(live.as_mut()).is_some_and(|l| l.remove(&(h as usize))) {
        return bad();
    }
    // SAFETY: made by `give`, and no longer known.
    drop(unsafe { Box::from_raw(h.cast::<Kept>()) });
    ok()
}

/// The ExtendScript expression for folder `item`; the project's for none.
pub(super) fn folder(item: Item) -> Option<String> {
    if item.is_null() {
        return Some("app.project.rootFolder".into());
    }
    Some(match item_of(item)?.0 {
        ROOT => "app.project.rootFolder".into(),
        id => format!("app.project.itemByID({id})"),
    })
}

/// AEGP_AddFootageToProject: AE takes the footage over.
unsafe extern "C" fn add(h: Handle, into: Item, out: *mut Item) -> E {
    if draws() {
        return locked();
    }
    let (Some(kept), Some(folder)) = (of(h), folder(into)) else {
        return bad();
    };
    let make = match &kept {
        Kept::File { path, sequence } => format!(
            "var o = new ImportOptions(new File({})); {} var i = app.project.importFile(o);",
            idle::file(path),
            match sequence {
                Some(by_name) => format!("o.sequence = true; o.forceAlphabetical = {by_name};"),
                None => String::new(),
            }
        ),
        Kept::Solid { name, size, color } => {
            let [w, h] = size;
            let name = idle::quoted(name);
            format!(
                "var i = app.project.importPlaceholder({name}, {w}, {h}, 30, 1); \
                 i.replaceWithSolid({color:?}, {name}, {w}, {h}, 1);"
            )
        }
        Kept::Placeholder {
            name,
            size: [w, h],
            seconds,
        } => format!(
            "var i = app.project.importPlaceholder({}, {w}, {h}, 30, {});",
            idle::quoted(name),
            seconds.max(1.0 / 30.0)
        ),
        Kept::Of { .. } => return bad(),
    };
    let source = format!(
        "(function () {{ {make} var f = {folder}; if (i.parentFolder !== f) i.parentFolder = f; return String(i.id); }})()"
    );
    let added = idle::run(&source).and_then(|id| {
        let id = id.trim().parse::<u32>();
        id.map_err(|_| crate::gaps::refused(ae::A_Err_GENERIC as E))
    });
    match added {
        Ok(id) => {
            // SAFETY: the plug-in's handle, and its out value, or null.
            unsafe {
                dispose(h);
                if let Some(out) = fresh(out) {
                    *out = item_handle(id);
                }
            }
            ok()
        }
        Err(e) => e,
    }
}

/// AEGP_SetItemProxyFootage.
unsafe extern "C" fn set_proxy(h: Handle, item: Item) -> E {
    match of(h) {
        Some(Kept::File { path, .. }) => {
            let body = format!("i.setProxy(new File({}));", idle::file(&path));
            let e = done(change(item, false, &body));
            if e == ok() {
                // SAFETY: the plug-in's handle, which AE takes over.
                unsafe { dispose(h) };
            }
            e
        }
        Some(_) => {
            crate::gaps::not_yet("proxies that are no files");
            crate::gaps::refused(ae::A_Err_GENERIC as E)
        }
        None => bad(),
    }
}

/// AEGP_ReplaceItemMainFootage.
unsafe extern "C" fn replace(h: Handle, item: Item) -> E {
    let body = match of(h) {
        Some(Kept::File { path, sequence }) => {
            let file = format!("new File({})", idle::file(&path));
            match sequence {
                Some(by_name) => format!("i.replaceWithSequence({file}, {by_name});"),
                None => format!("i.replace({file});"),
            }
        }
        Some(Kept::Solid {
            name,
            size: [w, h],
            color,
        }) => format!(
            "i.replaceWithSolid({color:?}, {}, {w}, {h}, 1);",
            idle::quoted(&name)
        ),
        Some(Kept::Placeholder {
            name,
            size: [w, h],
            seconds,
        }) => format!(
            "i.replaceWithPlaceholder({}, {w}, {h}, 30, {seconds});",
            idle::quoted(&name)
        ),
        _ => return bad(),
    };
    let e = done(change(item, false, &body));
    if e == ok() {
        // SAFETY: the plug-in's handle, which AE takes over.
        unsafe { dispose(h) };
    }
    e
}

static TABLES: Mutex<Vec<(i32, &'static [Stub; STUB_SLOTS])>> = Mutex::new(Vec::new());

pub(super) fn suite(version: i32) -> Option<*const c_void> {
    type Id = ae::AEGP_PluginID;
    type Long = ae::A_long;
    type Is = ae::A_Boolean;
    type Interp = ae::AEGP_FootageInterp;
    type Color = ae::AEGP_ColorVal;
    type Wide = *const ae::A_UTF16Char;
    type Options = ae::AEGP_FileSequenceImportOptions;
    type Key = ae::AEGP_FootageLayerKey;
    macro_rules! f {
        ($name:literal, $f:expr $(, $t:ty)*) => {
            ($name, slot!($f, unsafe extern "C" fn($($t),*) -> E))
        };
    }
    #[rustfmt::skip]
    let given = [
        f!("AEGP_GetMainFootageFromItem", from_item::<false>, Item, *mut Handle),
        f!("AEGP_GetProxyFootageFromItem", from_item::<true>, Item, *mut Handle),
        f!("AEGP_GetFootageNumFiles", how_many, Handle, *mut Long, *mut Long),
        f!("AEGP_GetFootagePath", path, Handle, Long, Long, *mut ae::AEGP_MemHandle),
        f!("AEGP_GetFootageSignature", signature, Handle, *mut ae::AEGP_FootageSignature),
        f!("AEGP_NewFootage", new_file, Id, Wide, *const Key, *const Options, ae::AEGP_InterpretationStyle, *mut c_void, *mut Handle),
        f!("AEGP_AddFootageToProject", add, Handle, Item, *mut Item),
        f!("AEGP_SetItemProxyFootage", set_proxy, Handle, Item),
        f!("AEGP_ReplaceItemMainFootage", replace, Handle, Item),
        f!("AEGP_DisposeFootage", dispose, Handle),
        f!("AEGP_GetFootageInterpretation", interpretation, Item, Is, *mut Interp),
        f!("AEGP_SetFootageInterpretation", set_interpretation, Item, Is, *const Interp),
        f!("AEGP_GetFootageLayerKey", layer_key, Handle, *mut Key),
        f!("AEGP_NewPlaceholderFootage", new_placeholder, Id, *const c_char, Long, Long, *const ae::A_Time, *mut Handle),
        f!("AEGP_NewPlaceholderFootageWithPath", new_placeholder_for, Id, Wide, ae::AEGP_Platform, ae::AEIO_FileType, Long, Long, *const ae::A_Time, *mut Handle),
        f!("AEGP_NewSolidFootage", new_solid, *const c_char, Long, Long, *const Color, *mut Handle),
        f!("AEGP_GetSolidFootageColor", solid_color, Item, Is, *mut Color),
        f!("AEGP_SetSolidFootageColor", set_solid_color, Item, Is, *const Color),
        f!("AEGP_SetSolidFootageDimensions", set_solid_size, Item, Is, Long, Long),
        f!("AEGP_GetFootageSoundDataFormat", sound_format, Handle, *mut ae::AEGP_SoundDataFormat),
        f!("AEGP_GetFootageSequenceImportOptions", sequence, Handle, *mut Options),
    ];
    by_name(ae::kAEGPFootageSuite, version, &given, &TABLES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sequences_files_are_numbered() {
        let at = |file, frame| numbered(file, frame);
        assert_eq!(
            at("/a/b2/shot_0098.png", 3),
            Some("/a/b2/shot_0101.png".into())
        );
        assert_eq!(at(r"C:\x\f9.exr", 1), Some(r"C:\x\f10.exr".into()));
        assert_eq!(at("/a/v2/shot.png", 1), None);
    }
}
