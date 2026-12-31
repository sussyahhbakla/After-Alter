//! The font axes of a text animator in an `.aep` (After Effects 26.2.1): `ADBE Text VF Axis 1` to `8`,
//! each with two numbers, where the axis goes to and the axis' four letters as one number. What the
//! axis goes from and to (`tdum`, `tduM`) and After Effects' name of the property (`vfdn`, after it)
//! are what they were when it was added, whatever font the text gets.
//!
//! In BAE and in the interchange they are `animator:font_axis:<tag>` and `font_axis_of:<tag>`
//! ([`bae_model::font_axis`]).

use bae_model::font_axis::{self, Axis};
use bae_model::{AttrSpec, PrimSpec, Value};

use super::write::Chunks;
use super::{Chunk, Fields};

/// What the properties' match names begin with.
pub(super) const PROPERTY: &str = "ADBE Text VF Axis ";

/// Makes the property `property` (`at`, of the group `all`), read as a pair of numbers into `key` of
/// `spec`, BAE's font axis. One that is something else stays as it was read.
pub(super) fn read(
    key: &str,
    property: &str,
    at: &Chunk<'_>,
    all: &Chunk<'_>,
    spec: &mut PrimSpec,
) {
    let Some((tag, one)) = spec.attrs.get(key).and_then(alone) else {
        return;
    };
    let number = |id: &[u8; 4]| at.child(id).and_then(|c| Fields(c.data).f64(0));
    let mut after = all.children.iter().skip_while(|c| !std::ptr::eq(*c, at));
    let name = after
        .nth(1)
        .filter(|c| c.is(b"vfdn"))
        .and_then(|c| utf8(c.data));
    let (min, max) = number(b"tdum").zip(number(b"tduM")).unwrap_or((0.0, 0.0));
    let title = name.unwrap_or_default();
    // (The words around the axis' own name in the languages BAE has; else all of it.)
    let own = ["Font Axis ", "字体轴 "];
    let own = own.iter().find_map(|words| title.strip_prefix(words));
    let axis = Axis {
        min,
        max,
        name: own.unwrap_or(&title).to_owned(),
        title: title.clone(),
        slot: property[PROPERTY.len()..].parse().unwrap_or_default(),
    };
    spec.attrs.remove(key);
    // (Where the file does not say how far it goes, nothing limits it.)
    if min < max {
        let said = AttrSpec::with_value(axis.value());
        spec.attrs
            .insert(format!("{}{tag}", font_axis::OF_PREFIX).into(), said);
    }
    spec.attrs
        .insert(format!("{}{tag}", font_axis::PREFIX).into(), one);
}

/// The font axis an older BAE kept as `name`, and its tag: `pair`, with one number for each two.
pub(crate) fn kept(name: &str, pair: &AttrSpec) -> Option<(String, AttrSpec)> {
    name.starts_with(font_axis::KEPT_PREFIX)
        .then(|| alone(pair))?
}

/// The axis' tag of the pairs of numbers `pair`, and the first of each alone.
fn alone(pair: &AttrSpec) -> Option<(String, AttrSpec)> {
    let keys = pair.keyframes.values().map(|k| &k.value);
    let mut values = pair.value.iter().chain(keys);
    let (_, tag) = values.next().and_then(two)?;
    let tag = font_axis::tag_of(tag)?;
    if !values.all(|v| two(v).is_some()) {
        return None;
    }
    let mut one = pair.clone();
    let first = |v: &mut Value| *v = Value::Float(two(v).map_or(0.0, |(value, _)| value));
    if let Some(value) = &mut one.value {
        first(value);
    }
    for key in one.keyframes.values_mut() {
        first(&mut key.value);
        key.ease_in.truncate(1);
        key.ease_out.truncate(1);
    }
    Some((tag, one))
}

fn two(value: &Value) -> Option<(f64, f64)> {
    match value {
        Value::Vec2([value, tag]) => Some((*value, *tag)),
        _ => None,
    }
}

/// The text of a `Utf8` chunk that is alone in `data`.
fn utf8(data: &[u8]) -> Option<String> {
    let rest = data.strip_prefix(b"Utf8")?;
    let (len, text) = rest.split_first_chunk::<4>()?;
    let text = text.get(..u32::from_be_bytes(*len) as usize)?;
    String::from_utf8(text.to_vec()).ok()
}

/// Of the animator `spec`: each font axis as After Effects' property, by their places: its match name,
/// its pairs of numbers, how far it goes and its name.
pub(super) fn to_write(spec: &PrimSpec) -> Vec<(String, AttrSpec, (f64, f64), String)> {
    let mut all: Vec<_> = (spec.attrs.iter())
        .filter_map(|(name, one)| {
            let tag = name.strip_prefix(font_axis::PREFIX)?;
            let number = font_axis::number_of(tag)?;
            let said = spec.attrs.get(&format!("{}{tag}", font_axis::OF_PREFIX));
            let axis = said.and_then(|a| Axis::read(a.value.as_ref()?));
            let pair = |v: &Value| Value::Vec2([v.as_f64().unwrap_or_default(), number]);
            let mut two = one.clone();
            two.value = one.value.as_ref().map(pair);
            if two.value.is_none() && two.keyframes.is_empty() {
                // (An expression alone goes on a number.)
                let least = axis.as_ref().map_or(0.0, |a| a.min);
                two.value = Some(pair(&Value::Float(least)));
            }
            for key in two.keyframes.values_mut() {
                key.value = pair(&key.value);
            }
            Some((axis, tag.to_owned(), two))
        })
        .collect();
    use bae_model::ColdSort as _;
    all.cold_sort_by_key(|(axis, tag, _)| (axis.as_ref().map_or(u8::MAX, |a| a.slot), tag.clone()));
    let mut last = 0;
    let mut out = Vec::new();
    for (axis, tag, two) in all {
        // (Two have one place where two people added them at once.)
        let slot = axis.as_ref().map_or(0, |a| a.slot).max(last + 1);
        last = slot;
        if usize::from(slot) > font_axis::MOST {
            break;
        }
        let name = match &axis {
            Some(axis) if !axis.title.is_empty() => axis.title.clone(),
            Some(axis) if !axis.name.is_empty() => format!("Font Axis {}", axis.name),
            _ => format!("Font Axis {tag}"),
        };
        // (Without what is said of it, on a computer without the font: as far as the axes there are go,
        // and its numbers.)
        let values = two
            .value
            .iter()
            .chain(two.keyframes.values().map(|k| &k.value));
        let numbers = values.filter_map(self::two).map(|(value, _)| value);
        let ends = numbers.fold((0.0_f64, 1000.0_f64), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let range = axis.map_or(ends, |a| (a.min, a.max));
        out.push((format!("{PROPERTY}{slot}"), two, range, name));
    }
    out
}

/// After Effects' name of the property, after it.
pub(super) fn name(out: &mut Chunks, name: &str) {
    let mut text = Chunks::default();
    text.text(name);
    out.leaf(b"vfdn", &text.0);
}
