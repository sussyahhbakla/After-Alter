//! Lumetri Color's data. AE keeps its curves, colour wheels, HSL key and the
//! menus of LUTs, looks and colour spaces in custom parameters (little-endian);
//! BAE has points, colours, numbers and menu choices for them.
//!
//! - RGB Curves (39: master, red, green, blue) and the five hue, saturation and
//!   luma curves: a record each of the curve's kind, how many points it has, and
//!   room for 32 of them (x, y).
//! - Split Toning (32: shadows, highlights): hue in degrees and amount. Wheels
//!   (47: shadows, midtones, highlights and one more) and the correction's (85:
//!   eight, of which 4 to 6 draw): hue, luminance (0.5: none) and amount.
//! - HSL Sliders (73): whether a colour is picked, then for hue, saturation and
//!   lightness the middle, half the width, half the width with the falloff, and
//!   whether it is on.
//! - Input LUT (95) and Look (96) by name, or a file by its path (4, 24); the
//!   menus' own numbers are not kept. The Look's colour space (129) by an id.

use crate::format::Interchange;
use bae_model::ColdSort as _;
use bae_model::effect::lumetri::{NEUTRAL, hsl, rgb, wheel, wheel_color};
use bae_model::effect::{ParamKind, param_attr};
use bae_model::{AttrSpec, EffectDef, PrimSpec, PrimTree, Value};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

pub(crate) const EFFECT: &str = "ADBE Lumetri";
/// What AE has where there is no text.
const NONE: [u8; 2] = [0xfe, 0xfe];

/// The curves: parameter, AE's kind, channels.
const CURVES: [(u32, u32, usize); 6] = [
    (39, 0, 4),
    (42, 3, 1),
    (106, 3, 1),
    (108, 3, 1),
    (110, 2, 1),
    (112, 2, 1),
];
const POINTS: usize = 32;
const CURVE: usize = 8 + POINTS * 16;

/// A wheel: AE's parameter, where its record starts there, BAE's colour and
/// luminance.
struct Wheel {
    data: u32,
    at: usize,
    color: u32,
    light: Option<u32>,
}

const WHEELS: [Wheel; 6] = {
    const fn wheel(data: u32, at: usize, color: u32, light: Option<u32>) -> Wheel {
        Wheel {
            data,
            at,
            color,
            light,
        }
    }
    [
        wheel(SPLIT, 0, 1001, None),
        wheel(SPLIT, 16, 1002, None),
        wheel(47, 0, 1003, Some(1013)),
        wheel(47, 24, 1004, Some(1014)),
        wheel(47, 48, 1005, Some(1015)),
        wheel(CORRECTION, 5 * 24, 1016, None),
    ]
};
const SPLIT: u32 = 32;
const CORRECTION: u32 = 85;

const KEY: u32 = 73;
const PICKED: u32 = 70;
/// BAE's widths of the key (degrees, percent, percent), falloff, and whether a
/// colour is picked; their defaults.
const WIDTHS: [(u32, f64, f64); 3] = [(1006, 360., 18.), (1007, 100., 5.), (1008, 100., 5.)];
const FALLOFF: (u32, f64) = (1009, 5.);
const ACTIVE: u32 = 1017;

/// The menus: BAE's (AE has it twice), AE's name and path.
const MENUS: [([u32; 2], u32, u32); 2] = [([5, 127], 95, 4), ([25, 128], 96, 24)];
/// The file of one's own that BAE keeps with the project, of each menu.
const FILES: [u32; 2] = [125, 126];
/// "[Custom]" there: a file of one's own.
const CUSTOM: usize = 2;
const SPACE: u32 = 130;
const SPACE_ID: u32 = 129;
/// Rec. 709 (Scene), a new effect's.
const DEFAULT_SPACE: usize = 27;
/// AE's ids of the colour spaces, in the menu's order.
const SPACES: [u128; 33] = [
    0x00000000000000000000000000000000,
    0x216cff19710706f193cebead932663a6,
    0x0be951ebd11087f51d75faf9ef5506a6,
    0xf0ddffdc7aae481d420ffd99dd128bbd,
    0xff8e6138db8db132ec8304b0c6848dc3,
    0xbf3b2f9888eebb562862ec47da5c11c5,
    0x44ff815b3aaaba9f813aa5805c0380d0,
    0x5e085c8729e86350305f6eb5e8c42f7b,
    0x73b65abe4c105726771dc44fe287f40e,
    0x8a4000e770b32e881aa76c7d2f235339,
    0x3fd7a86325a30cfd9bb6d708ea1bf3b3,
    0x0e9aef8a404be6301cc0b7c992ae820b,
    0x91a0493fd64b7e01e6bfde28719d1766,
    0x3742e70ddcd3dd206e04f8892ef5f876,
    0xb92da8668774229d79314abfc766a84a,
    0x10de89dc5b1256ef4c6106ea5eb1e5d9,
    0x63163dbef6438c3c1c67d433b7e3555e,
    0xc4b87c98df8c5e6588ef0facb2bff509,
    0x2040a88b52bec3ac956ffe36260253b8,
    0xdd9baf439ab80fa283429b513a2e3534,
    0x5b84bff9d3a85d92997040cb8ef8738c,
    0x3a5a0d35b9a6a84bf862b2be542b9ea6,
    0x56ca88eba1a06a8f375e9a9c4b92bd6e,
    0x5ee92cc683bc7308e7197c8b490ff69b,
    0xab255229f9855bd7ae4e3047e3237279,
    0x72af7eee75e590c91d14b9046cc16376,
    0x3491c4cd1e212af09af0a4e119768173,
    0xab48cf3566c1ce99d9a2e4a7df39d508,
    0x844afb4871740c4afe5b6634abe6b83c,
    0x8a87bde48afafc740e8d3ed9a3e17aab,
    0x8ac3df2d41ba51e276ca3ebbb8f5582b,
    0x6271b6b66d6cd7d6b64c1af80320a16a,
    0x48f89a208bd0455cdc984a34d4f96322,
];

fn attr(spec: &PrimSpec, id: u32) -> Option<&AttrSpec> {
    spec.attrs.get(&param_attr(id))
}

fn is_static(a: &AttrSpec) -> bool {
    a.keyframes.is_empty() && a.expression.is_none()
}

fn double(data: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?))
}

fn put(data: &mut [u8], at: usize, v: f64) {
    data[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

/// `a` with each value made by `f`; `None` when one cannot be.
fn each(a: &AttrSpec, f: impl Fn(&Value) -> Option<Value>) -> Option<AttrSpec> {
    let mut a = a.clone();
    let keys = a.keyframes.values_mut().map(|k| &mut k.value);
    for v in a.value.iter_mut().chain(keys) {
        *v = f(v)?;
    }
    Some(a)
}

fn all(a: &AttrSpec, f: impl Fn(&Value) -> bool) -> bool {
    let keys = a.keyframes.values().map(|k| &k.value);
    a.value.iter().chain(keys).all(f)
}

/// BAE's points (channel, x, y) of a curve's data; a straight RGB curve has
/// none.
fn points(data: &[u8], channels: usize) -> Option<Vec<f64>> {
    if data.len() != channels * CURVE {
        return None;
    }
    let mut out = Vec::new();
    for (channel, record) in data.as_chunks::<CURVE>().0.iter().enumerate() {
        let count = u32::from_le_bytes(record[4..8].try_into().ok()?) as usize;
        let at = |i| Some([double(record, 8 + 16 * i)?, double(record, 16 + 16 * i)?]);
        let points: Vec<[f64; 2]> = (0..count.min(POINTS)).map(at).collect::<Option<_>>()?;
        if count > POINTS || points.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        if channels > 1 && points == [[0., 0.], [1., 1.]] {
            continue;
        }
        out.extend(points.iter().flat_map(|&[x, y]| [channel as f64, x, y]));
    }
    Some(out)
}

/// AE's data of the curve `param` with BAE's `points`; `None` where AE has no
/// room for them, or for another parameter.
pub(super) fn curve_data(param: &str, points: &[f64]) -> Option<Vec<u8>> {
    let id: u32 = param
        .strip_prefix(EFFECT)?
        .strip_prefix('-')?
        .parse()
        .ok()?;
    let (_, kind, channels) = *CURVES.iter().find(|c| c.0 == id)?;
    let (triples, []) = points.as_chunks::<3>() else {
        return None;
    };
    if triples.iter().any(|t| t[0] < 0. || t[0] >= channels as f64) {
        return None;
    }
    let mut out = vec![0; channels * CURVE];
    for (channel, record) in out.as_chunks_mut::<CURVE>().0.iter_mut().enumerate() {
        let own = triples.iter().filter(|t| t[0] == channel as f64);
        let mut own: Vec<[f64; 2]> = own.map(|&[_, x, y]| [x, y]).collect();
        own.cold_sort_by(|a, b| a[0].total_cmp(&b[0]));
        if own.len() > POINTS {
            return None;
        }
        // Without points AE has these two there all the same: an RGB curve is
        // the straight line through them, the others have none.
        let mut count = own.len();
        if own.is_empty() {
            own = vec![[0., 0.], [1., 1.]];
            count = if kind == 0 { 2 } else { 0 };
        }
        record[..4].copy_from_slice(&kind.to_le_bytes());
        record[4..8].copy_from_slice(&(count as u32).to_le_bytes());
        for (i, [x, y]) in own.into_iter().enumerate() {
            put(record, 8 + 16 * i, x);
            put(record, 16 + 16 * i, y);
        }
    }
    Some(out)
}

/// A new effect's data of a wheels parameter.
fn new_wheels(data: u32) -> Vec<u8> {
    let count = match data {
        SPLIT => return vec![0; 32],
        CORRECTION => 8,
        _ => 4,
    };
    [0., 0.5, 0.].map(f64::to_le_bytes).concat().repeat(count)
}

impl Wheel {
    fn amount_at(&self) -> usize {
        self.at + if self.data == SPLIT { 8 } else { 16 }
    }

    /// `keyed`: the hue counts also where the wheel is not moved.
    fn read_color(&self, data: &[u8], keyed: bool) -> Option<Value> {
        let (hue, amount) = (double(data, self.at)?, double(data, self.amount_at())?);
        let color = match amount == 0. && !keyed {
            true => NEUTRAL,
            false => wheel_color(hue, amount),
        };
        Some(Value::Color(color))
    }

    fn read_light(&self, data: &[u8]) -> Option<Value> {
        Some(Value::Float((double(data, self.at + 8)? - 0.5) * 200.))
    }

    fn write_color(&self, data: &mut [u8], color: [f64; 4]) {
        let [hue, amount] = wheel(color);
        put(data, self.at, hue);
        put(data, self.amount_at(), amount);
    }

    fn write_light(&self, data: &mut [u8], light: f64) {
        put(data, self.at + 8, 0.5 + light / 200.);
    }
}

/// Turns AE's data of a Lumetri effect just read into BAE's values. What BAE has
/// nothing for stays as AE's data too, and is written back.
/// `lost`: a parameter with something BAE does not draw.
pub(super) fn read(spec: &mut PrimSpec, lost: &mut dyn FnMut(&str)) {
    let bytes = |v: &Value| match v {
        Value::Bytes(b) => Some(b.to_vec()),
        _ => None,
    };
    for (id, _, channels) in CURVES {
        let key = param_attr(id);
        let read = |v: &Value| Some(Value::FloatList(points(&bytes(v)?, channels)?));
        if let Some(a) = spec.attrs.get(&key).and_then(|a| each(a, read)) {
            let straight = |v: &Value| matches!(v, Value::FloatList(n) if n.is_empty());
            if all(&a, straight) {
                spec.attrs.remove(&key);
            } else {
                spec.attrs.insert(key.into(), a);
            }
        }
    }
    for w in &WHEELS {
        let Some(a) = attr(spec, w.data).cloned() else {
            continue;
        };
        let keyed = !a.keyframes.is_empty();
        let color = each(&a, |v| w.read_color(&bytes(v)?, keyed));
        let light = w
            .light
            .map(|id| (id, each(&a, |v| w.read_light(&bytes(v)?))));
        for (id, a) in [(w.color, color)].into_iter().chain(light) {
            let new = |v: &Value| match v {
                Value::Float(v) => v.abs() < 1e-9,
                v => *v == Value::Color(NEUTRAL),
            };
            if let Some(a) = a.filter(|a| !all(a, new)) {
                spec.attrs.insert(param_attr(id).into(), a);
            }
        }
    }
    let moved = |data: &[u8], i: usize| {
        double(data, i * 24 + 8).is_some_and(|v| v != 0.5)
            || double(data, i * 24 + 16).is_some_and(|v| v != 0.)
    };
    let shows = |v: &Value| {
        bytes(v)
            .is_some_and(|d| moved(&d, 4) || moved(&d, 6) || double(&d, 5 * 24 + 8) != Some(0.5))
    };
    if attr(spec, CORRECTION).is_some_and(|a| !all(a, |v| !shows(v))) {
        lost("ADBE Lumetri-0085");
    }
    if let Some(key) = attr(spec, KEY).cloned() {
        // (BAE has one falloff for the three.)
        let even = |v: &Value| {
            let falloffs = bytes(v).and_then(|b| Some(key_ranges(&b)?.map(|(r, _)| r[2] - r[1])));
            falloffs.is_none_or(|[hue, sat, light]| {
                (hue - sat).abs() < 1e-3 && (hue - light).abs() < 1e-3
            })
        };
        if !(is_static(&key) || read_key_keys(spec)) || !all(&key, even) {
            lost("ADBE Lumetri-0073");
        }
    }
    read_key(spec);
    let space = attr(spec, SPACE_ID).and_then(|a| bytes(a.value.as_ref()?));
    let space = space.and_then(|b| Some(u128::from_be_bytes(b.try_into().ok()?)));
    if let Some(i) = space.and_then(|id| SPACES.iter().position(|s| *s == id)) {
        spec.attrs.remove(&param_attr(SPACE_ID));
        if i + 1 != DEFAULT_SPACE {
            let choice = AttrSpec::with_value(Value::Float(i as f64 + 1.));
            spec.attrs.insert(param_attr(SPACE).into(), choice);
        }
    }
    // What BAE's values say all of needs no data beside them.
    for id in [SPLIT, 47, CORRECTION, KEY] {
        let Some(kept) = attr(spec, id).filter(|a| a.expression.is_none()) else {
            continue;
        };
        let mut rest = spec.clone();
        rest.attrs.remove(&param_attr(id));
        let new = || match id {
            KEY => NEW_KEY.concat(),
            _ => new_wheels(id),
        };
        let again = match data_of(&rest, id) {
            Data::These(a) => a,
            _ => AttrSpec::with_value(Value::Bytes(new().into())),
        };
        let values = |a: &AttrSpec| -> Vec<Option<Vec<u8>>> {
            let keys = a.keyframes.values().map(|k| &k.value);
            a.value.iter().chain(keys).map(bytes).collect()
        };
        let (kept, again) = (values(kept), values(&again));
        let same = |(a, b): (&Option<Vec<u8>>, &Option<Vec<u8>>)| match (a, b) {
            (Some(a), Some(b)) => same_data(a, b, id == KEY),
            _ => false,
        };
        if kept.len() == again.len() && kept.iter().zip(&again).all(same) {
            *spec = rest;
        }
    }
}

/// AE's data of the wheels or the key `id`.
fn data_of(spec: &PrimSpec, id: u32) -> Data {
    match id {
        KEY => key_data(spec),
        _ => wheels_data(spec, id),
    }
}

/// The data AE has the parameter `id` in, itself or together with others: their keyframes are
/// those of one property there.
pub(super) fn in_data(id: u32) -> Option<u32> {
    let wheel = WHEELS.iter().find(|w| w.color == id || w.light == Some(id));
    if let Some(wheel) = wheel {
        return Some(wheel.data);
    }
    match id {
        SPLIT | 47 | CORRECTION | KEY => Some(id),
        PICKED | ACTIVE => Some(KEY),
        _ if id == FALLOFF.0 || WIDTHS.iter().any(|w| w.0 == id) => Some(KEY),
        _ => None,
    }
}

/// Equal but for rounding.
fn same_data(a: &[u8], b: &[u8], key: bool) -> bool {
    if key {
        let f = |d: &[u8]| {
            let numbers = |r: &[u8]| {
                let r: Vec<f32> = r
                    .as_chunks()
                    .0
                    .iter()
                    .map(|b| f32::from_le_bytes(*b))
                    .collect();
                r
            };
            d[1..].chunks(13).flat_map(numbers).collect::<Vec<_>>()
        };
        let on = |d: &[u8]| (0..3).map(|i| d[13 + 13 * i]).collect::<Vec<_>>();
        return a.len() == 40
            && b.len() == 40
            && a[0] == b[0]
            && on(a) == on(b)
            && f(a).iter().zip(f(b)).all(|(x, y)| (x - y).abs() < 1e-5);
    }
    let close = |i| {
        let pair = double(a, i).zip(double(b, i));
        pair.is_some_and(|(x, y)| (x - y).abs() < 1e-9)
    };
    a.len() == b.len() && (0..a.len()).step_by(8).all(close)
}

/// A new effect's key: no colour picked.
const NEW_KEY: [&[u8]; 4] = [
    &[0],
    &[0, 0, 0, 0x3f, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    &[0, 0, 0, 0x3f, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    &[0, 0, 0, 0x3f, 0, 0, 0, 0, 0, 0, 0, 0, 1],
];

/// Middle, half the width, and that with the falloff, of hue, saturation and lightness, and
/// whether each is on.
fn key_ranges(data: &[u8]) -> Option<[([f32; 3], bool); 3]> {
    (data.len() == 40).then(|| {
        std::array::from_fn(|i| {
            let r = &data[1 + 13 * i..14 + 13 * i];
            let f = |k: usize| f32::from_le_bytes(r[4 * k..4 * k + 4].try_into().expect("4 bytes"));
            ([f(0), f(1), f(2)], r[12] != 0)
        })
    })
}

fn rounded(v: f64) -> Value {
    Value::Float((v * 1e4).round() / 1e4)
}

/// The key's keyframes as BAE's: a colour, widths and falloff with one each. After Effects
/// draws what lies between them also from one where no colour was picked yet, whose range is
/// empty. `false` where that is not all: one of the three is on at one keyframe and off at
/// another (it changes halfway), or there is an expression.
fn read_key_keys(spec: &mut PrimSpec) -> bool {
    let Some(data) = attr(spec, KEY).filter(|a| a.expression.is_none()).cloned() else {
        return false;
    };
    let ranges = |v: &Value| match v {
        Value::Bytes(b) => key_ranges(b),
        _ => None,
    };
    let mut set = |id: u32, f: &dyn Fn([([f64; 3], bool); 3]) -> Value| {
        let of = |v: &Value| Some(f(ranges(v)?.map(|(r, on)| (r.map(f64::from), on))));
        if let Some(a) = each(&data, of) {
            spec.attrs.insert(param_attr(id).into(), a);
        }
    };
    set(PICKED, &|r| Value::Color(rgb(r.map(|(r, _)| r[0]))));
    for (i, (id, unit, _)) in WIDTHS.into_iter().enumerate() {
        set(id, &|r| match r[i] {
            ([_, half, _], true) => rounded(half * unit),
            _ => Value::Float(every(id)),
        });
    }
    set(FALLOFF.0, &|[([_, half, whole], _), ..]| {
        rounded((whole - half) * 100.)
    });
    let mut on = (data.keyframes.values()).map(|k| ranges(&k.value).map(|r| r.map(|(_, on)| on)));
    let first = on.next().flatten();
    first.is_some() && on.all(|on| on == first)
}

/// The width that takes every value: of a range that is switched off.
fn every(id: u32) -> f64 {
    if id == WIDTHS[0].0 { 180. } else { 100. }
}

fn read_key(spec: &mut PrimSpec) {
    let data = attr(spec, KEY).filter(|a| is_static(a));
    let Some(Value::Bytes(data)) = data.and_then(|a| a.value.clone()) else {
        return;
    };
    let Some(records) = key_ranges(&data) else {
        return;
    };
    if data[0] == 0 {
        if attr(spec, PICKED).is_some() {
            let off = AttrSpec::with_value(Value::Bool(false));
            spec.attrs.insert(param_attr(ACTIVE).into(), off);
        }
        return;
    }
    let mut set = |id, v: f64| {
        let v = AttrSpec::with_value(rounded(v));
        spec.attrs.insert(param_attr(id).into(), v);
    };
    let middle = records.map(|r| f64::from(r.0[0]));
    let falloff = f64::from(records[0].0[2] - records[0].0[1]) * 100.;
    for ((id, unit, _), ([_, half, _], on)) in WIDTHS.into_iter().zip(records) {
        let width = if on {
            f64::from(half) * unit
        } else {
            every(id)
        };
        set(id, width);
    }
    set(FALLOFF.0, falloff);
    let picked = attr(spec, PICKED).and_then(|a| a.value.as_ref());
    let same = matches!(picked, Some(Value::Color(c)) if hsl(*c)
        .iter()
        .zip(middle)
        .all(|(a, b)| (a - b).abs() < 1. / 255.));
    if !same {
        let color = AttrSpec::with_value(Value::Color(rgb(middle)));
        spec.attrs.insert(param_attr(PICKED).into(), color);
    }
}

/// What BAE's values of the wheels or the key are for AE.
enum Data {
    /// There are none: AE's data stays, if there is any.
    AsRead,
    /// An expression, or keys at other times than another value's of the same data.
    NotForAe,
    /// As in a new effect.
    New,
    These(AttrSpec),
}

/// Makes AE's data at a keyframe of the values there, by parameter.
type Build<'a> = dyn Fn(Option<bae_model::Time>, &dyn Fn(u32) -> Option<Value>) -> Value + 'a;

/// AE's data made by `build` of the values it asks for by parameter, `set` being all that are
/// set: one, or one for each of the keyframes they share.
fn together(spec: &PrimSpec, set: &[&AttrSpec], build: &Build<'_>) -> Option<AttrSpec> {
    let keyed: Vec<_> = set.iter().filter(|a| !a.keyframes.is_empty()).collect();
    let same_keys = |a: &&&AttrSpec| a.keyframes.keys().eq(keyed[0].keyframes.keys());
    if set.iter().any(|a| a.expression.is_some()) || !keyed.iter().all(same_keys) {
        return None;
    }
    let at_rest = |id: u32| {
        let a = attr(spec, id)?;
        let first = || a.keyframes.values().next().map(|k| &k.value);
        a.value.as_ref().or_else(first).cloned()
    };
    let Some(first) = keyed.first() else {
        return Some(AttrSpec::with_value(build(None, &at_rest)));
    };
    let mut out = (**first).clone();
    out.value = None;
    for (time, key) in &mut out.keyframes {
        key.value = build(
            Some(*time),
            &|id| match attr(spec, id)?.keyframes.get(time) {
                Some(k) => Some(k.value.clone()),
                None => at_rest(id),
            },
        );
    }
    Some(out)
}

/// AE's data of the key; [`Data::New`]: no colour is picked.
fn key_data(spec: &PrimSpec) -> Data {
    let ids = WIDTHS.map(|w| w.0).into_iter().chain([FALLOFF.0, PICKED]);
    let set: Vec<&AttrSpec> = ids.filter_map(|id| attr(spec, id)).collect();
    let still = set.iter().all(|a| is_static(a));
    let picked = attr(spec, PICKED);
    if !picked.is_some_and(|a| all(a, |v| matches!(v, Value::Color(_)))) {
        return if still { Data::New } else { Data::NotForAe };
    }
    match attr(spec, ACTIVE) {
        Some(a) if !is_static(a) => return Data::NotForAe,
        Some(a) => {
            let active = a.value.as_ref();
            let active = active.and_then(|v| v.as_bool().or(v.as_f64().map(|v| v != 0.)));
            if active == Some(false) {
                return if still { Data::New } else { Data::NotForAe };
            }
        }
        None => {}
    }
    let made = together(spec, &set, &|time, value| {
        let number = |id, default| value(id).and_then(|v| v.as_f64()).unwrap_or(default);
        let color = match value(PICKED) {
            Some(Value::Color(c)) => c,
            _ => NEUTRAL,
        };
        let falloff = number(FALLOFF.0, FALLOFF.1) / 100.;
        let mut out = vec![1];
        let mut empty = falloff == 0.;
        for ((id, unit, default), middle) in WIDTHS.into_iter().zip(hsl(color)) {
            let half = number(id, default) / unit;
            empty &= half == 0.;
            for v in [middle, half, half + falloff] {
                out.extend((v as f32).to_le_bytes());
            }
            out.push(1);
        }
        // A keyframe from before a colour was picked.
        if empty && time.is_some() {
            out[0] = 0;
        }
        Value::Bytes(out.into())
    });
    made.map_or(Data::NotForAe, Data::These)
}

/// AE's data of the wheels parameter `data`.
fn wheels_data(spec: &PrimSpec, data: u32) -> Data {
    let wheels = || WHEELS.iter().filter(|w| w.data == data);
    let ids = || wheels().flat_map(|w| [Some(w.color), w.light].into_iter().flatten());
    let set: Vec<&AttrSpec> = ids().filter_map(|id| attr(spec, id)).collect();
    if set.is_empty() {
        return Data::AsRead;
    }
    let new = Value::Bytes(new_wheels(data).into());
    let made = together(spec, &set, &|time, value| {
        // What BAE has no value for stays as it was.
        let kept = attr(spec, data).and_then(|a| {
            let key = time.and_then(|t| a.keyframes.get(&t)).map(|k| &k.value);
            key.or_else(|| a.value.as_ref().filter(|_| is_static(a)))
        });
        let mut out = match kept {
            Some(Value::Bytes(b)) if b.len() == new_wheels(data).len() => b.to_vec(),
            _ => new_wheels(data),
        };
        for w in wheels() {
            let color = match value(w.color) {
                Some(Value::Color(c)) => c,
                _ => NEUTRAL,
            };
            // (What nobody changed stays to the last digit.)
            if w.read_color(&out, time.is_some()) != Some(Value::Color(color)) {
                w.write_color(&mut out, color);
            }
            if let Some(id) = w.light {
                let light = value(id).and_then(|v| v.as_f64()).unwrap_or(0.);
                if w.read_light(&out) != Some(Value::Float(light)) {
                    w.write_light(&mut out, light);
                }
            }
        }
        Value::Bytes(out.into())
    });
    match made {
        None => Data::NotForAe,
        Some(a) if a.value.as_ref() == Some(&new) => Data::New,
        Some(a) => Data::These(a),
    }
}

/// Lumetri's `effect` with its values as AE's data, for the writer. A value AE
/// cannot have stays BAE's own, which the writer then names.
pub(super) fn as_ae_keeps<'a>(effect: &'a PrimTree, def: Option<&EffectDef>) -> Cow<'a, PrimTree> {
    let mut out = effect.clone();
    let spec = &effect.spec;
    let mut replace = |own: &[u32], data: u32, value: Option<AttrSpec>| {
        for id in own {
            out.spec.attrs.remove(&param_attr(*id));
        }
        if let Some(value) = value {
            out.spec.attrs.insert(param_attr(data).into(), value);
        }
    };
    for data in [SPLIT, 47, CORRECTION] {
        let wheels = WHEELS.iter().filter(|w| w.data == data);
        let own: Vec<u32> = wheels
            .flat_map(|w| [Some(w.color), w.light])
            .flatten()
            .collect();
        match wheels_data(spec, data) {
            Data::AsRead | Data::NotForAe => {}
            Data::These(value) => replace(&own, data, Some(value)),
            Data::New => {
                replace(&own, data, None);
                replace(&[data], data, None);
            }
        }
    }
    // (AE's own data where nobody changed what BAE made of it: it has more, as a falloff for
    // each of the three.)
    let own = [WIDTHS[0].0, WIDTHS[1].0, WIDTHS[2].0, FALLOFF.0, ACTIVE];
    let unchanged = attr(spec, KEY).is_some_and(|kept| {
        let mut read = PrimSpec::default();
        let picked = attr(spec, PICKED).filter(|a| is_static(a));
        for (id, a) in [(KEY, Some(kept)), (PICKED, picked)] {
            if let Some(a) = a {
                read.attrs.insert(param_attr(id).into(), a.clone());
            }
        }
        if !is_static(kept) {
            read_key_keys(&mut read);
        }
        read_key(&mut read);
        (own.iter().chain(&[PICKED])).all(|id| attr(&read, *id) == attr(spec, *id))
    });
    let data = match unchanged {
        true => Data::New,
        false => key_data(spec),
    };
    let value = match data {
        Data::These(value) => Some(Some(value)),
        // Nothing is picked: the widths show nothing.
        Data::New => Some(None),
        Data::AsRead | Data::NotForAe => None,
    };
    if let Some(value) = value {
        replace(&own, KEY, value);
        // (The colour itself has no keyframes in AE.)
        let first = attr(spec, PICKED).and_then(|a| a.keyframes.values().next());
        if let Some(first) = first {
            replace(&[], PICKED, Some(AttrSpec::with_value(first.value.clone())));
        }
    }
    let choice = |ids: &[u32]| {
        let chosen = |id: &u32| {
            attr(spec, *id)
                .filter(|a| is_static(a))
                .and_then(|a| a.value.as_ref()?.as_f64())
        };
        ids.iter()
            .rev()
            .filter_map(chosen)
            .map(|v| v.round() as usize)
            .find(|v| *v != 1)
    };
    for (ids, name, path) in MENUS {
        let text = |id| matches!(attr(spec, id).and_then(|a| a.value.as_ref()), Some(Value::Bytes(b)) if b.len() > 2);
        match choice(&ids) {
            // None, or as the file it came from has it.
            None => replace(&ids, name, None),
            Some(CUSTOM) if text(path) || text(name) => replace(&ids, name, None),
            Some(i) if i > CUSTOM => {
                let option = def.and_then(|d| match &d.param(ids[0])?.kind {
                    ParamKind::Popup { options } => options.get(i - 1),
                    _ => None,
                });
                if let Some(option) = option {
                    let value = AttrSpec::with_value(as_text(option));
                    replace(&ids, name, Some(value));
                    replace(&[path], name, None);
                }
            }
            Some(_) => {}
        }
    }
    // BAE's own ([`place_luts`]).
    for file in FILES {
        let own = bytes(&spec.attrs, file).and_then(bae_color::lutfile::embedded_name);
        if own.is_some_and(|name| !name.is_empty()) {
            replace(&[file], file, None);
        }
    }
    if let Some(id) = choice(&[SPACE]).and_then(|i| SPACES.get(i.checked_sub(1)?)) {
        let id = AttrSpec::with_value(Value::Bytes(id.to_be_bytes().to_vec().into()));
        replace(&[SPACE], SPACE_ID, Some(id));
    }
    Cow::Owned(out)
}

/// AE's text `b` (UTF-16 with a 0 after it); `None` for none.
fn text(b: &[u8]) -> Option<String> {
    let units: Vec<u16> = (b.as_chunks().0.iter())
        .map(|u| u16::from_le_bytes(*u))
        .collect();
    let text = String::from_utf16(&units).ok()?;
    let text = text.trim_end_matches('\0');
    (*b != NONE && !text.is_empty()).then(|| text.to_owned())
}

fn as_text(s: &str) -> Value {
    let text = s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes);
    Value::Bytes(text.collect::<Vec<u8>>().into())
}

fn bytes(attrs: &Attrs, id: u32) -> Option<&[u8]> {
    match attrs.get(&param_attr(id))?.value.as_ref()? {
        Value::Bytes(b) => Some(b),
        _ => None,
    }
}

type Attrs = bae_model::AttrMap;

/// The folder a project's own LUTs are put into, next to its file.
fn folder(project: &Path) -> PathBuf {
    let name = project.file_stem().unwrap_or_default().to_string_lossy();
    project.with_file_name(format!("{name} LUT"))
}

/// The LUT menus' choices by AE's names, once the effect's definition is at
/// hand (`def`), and the files they name, where this computer has them (or the
/// folder of `project`). Returns the LUTs it has not, all files BAE does not
/// come with; the name of one that is in no menu stays as it is.
pub(crate) fn choose_luts(
    attrs: &mut Attrs,
    def: &EffectDef,
    project: &Path,
    loaded: &mut std::collections::HashMap<String, Option<AttrSpec>>,
) -> Vec<String> {
    let mut luts = Vec::new();
    for ((ids, name, path), file) in MENUS.into_iter().zip(FILES) {
        let options = match def.param(ids[0]).map(|p| &p.kind) {
            Some(ParamKind::Popup { options }) => options.as_slice(),
            _ => return luts,
        };
        let named = bytes(attrs, name).and_then(text);
        let at = bytes(attrs, path).and_then(text);
        let Some(lut) = named.clone().or(at.clone()) else {
            continue;
        };
        let known = options.iter().position(|o| *o == lut);
        let chosen = known.map_or(CUSTOM, |i| i + 1);
        attrs.insert(
            param_attr(ids[0]).into(),
            AttrSpec::with_value(Value::Int(chosen as i64)),
        );
        if chosen != CUSTOM {
            attrs.remove(&param_attr(name));
            if ids[0] == 5 && chosen > 4 && bae_color::lutfile::camera_lut(&lut).is_some() {
                continue;
            }
        }
        let own = at.filter(|_| named.is_none()).and_then(|at| {
            loaded
                .entry(at.clone())
                .or_insert_with(|| {
                    // (A path of another system's too.)
                    let name = at.rsplit(['/', '\\']).next()?;
                    [
                        PathBuf::from(&at),
                        folder(project).join(name),
                        project.with_file_name(name),
                    ]
                    .iter()
                    .find_map(|p| bae_color::lutfile::embed(p).ok())
                    .map(|bytes| AttrSpec::with_value(Value::Bytes(bytes.into())))
                })
                .clone()
        });
        match own {
            Some(own) => {
                attrs.insert(param_attr(file).into(), own);
            }
            None => luts.push(lut),
        }
    }
    luts
}

/// AE goes by the path of a LUT of one's own, where BAE keeps the file itself:
/// gives every Lumetri in `model` the path it has in an AE project saved as
/// `project`. Returns the files to write for that, next to the project; where
/// the one AE went by is still the same, that one stays.
pub fn place_luts(model: &mut Interchange, project: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut place = Place {
        folder: folder(project),
        files: Vec::new(),
    };
    model.prims.iter_mut().for_each(|t| place.tree(t));
    place.files
}

struct Place {
    folder: PathBuf,
    files: Vec<(PathBuf, Vec<u8>)>,
}

impl Place {
    fn tree(&mut self, t: &mut PrimTree) {
        let name = t.spec.attrs.get("match_name");
        if name.and_then(|a| a.value.as_ref()?.as_str()) == Some(EFFECT) {
            self.effect(&mut t.spec.attrs);
        }
        t.children.iter_mut().for_each(|c| self.tree(c));
    }

    fn effect(&mut self, attrs: &mut Attrs) {
        for ((ids, name, path), file) in MENUS.into_iter().zip(FILES) {
            let Some(own) = bytes(attrs, file) else {
                continue;
            };
            let chosen = |id: &u32| {
                let a = attrs.get(&param_attr(*id))?;
                a.value.as_ref()?.as_f64().map(|v| v.round() as usize)
            };
            let chosen = ids.iter().rev().filter_map(chosen).find(|v| *v != 1);
            // (The file without the menu shows too.)
            let shown = chosen == Some(CUSTOM)
                || ids.iter().all(|id| !attrs.contains_key(&param_attr(*id)));
            if shown {
                let at = bytes(attrs, path).and_then(text).map(PathBuf::from);
                let same = |p: &PathBuf| bae_color::lutfile::embed(p).is_ok_and(|f| f == own);
                let Some(at) = at.filter(same).or_else(|| self.file(own)) else {
                    continue;
                };
                let at = AttrSpec::with_value(as_text(&at.to_string_lossy()));
                attrs.insert(param_attr(path).into(), at);
                attrs.remove(&param_attr(name));
                attrs.remove(&param_attr(ids[1]));
                let custom = AttrSpec::with_value(Value::Float(CUSTOM as f64));
                attrs.insert(param_attr(ids[0]).into(), custom);
            }
            attrs.remove(&param_attr(file));
        }
    }

    /// Where the file kept as `own` goes: under its name, or with a number where
    /// another has it. `None` for one AE does not read.
    fn file(&mut self, own: &[u8]) -> Option<PathBuf> {
        let name = bae_color::lutfile::embedded_name(own)?;
        let data = &own[name.len() + 1..];
        // (A name, not a path.)
        let name = name.rsplit(['/', '\\']).next()?;
        let (stem, kind) = name.rsplit_once('.')?;
        if !kind.eq_ignore_ascii_case("cube") {
            return None;
        }
        for n in 1.. {
            let name = match n {
                1 => name.to_owned(),
                n => format!("{stem} {n}.{kind}"),
            };
            let at = self.folder.join(name);
            match self.files.iter().find(|(p, _)| *p == at) {
                Some((_, there)) if there == data => return Some(at),
                Some(_) => continue,
                None => {}
            }
            match std::fs::read(&at) {
                Ok(there) if there == data => return Some(at),
                Ok(_) => continue,
                Err(_) => {
                    self.files.push((at.clone(), data.to_vec()));
                    return Some(at);
                }
            }
        }
        None
    }
}
