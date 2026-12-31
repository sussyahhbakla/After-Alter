//! A text animator's font axes, as After Effects 26 has them: `animator:font_axis:<tag>` is where the
//! selected characters go to on the axis, in the axis' own numbers (a weight of 700), from where their
//! font is. Its least and greatest number, its name and its place among the animator's axes lie beside
//! it in `font_axis_of:<tag>`: they stay what they were when it was added, whatever font the text gets,
//! and on a computer that has none of them.
//!
//! Up to 0.2.11 BAE had an offset instead ([`crate::schema::TEXT_AXIS_PREFIX`]). It is still drawn.

use serde::{Deserialize, Serialize};

use crate::{PrimView, Value};

/// The number, which can have keyframes and an expression.
pub const PREFIX: &str = "animator:font_axis:";
/// What is said of it: an [`Axis`].
pub const OF_PREFIX: &str = "font_axis_of:";
/// What BAE up to 0.2.11 kept of After Effects' axes when it opened an `.aep`, without a use for it:
/// the property's match name, and its pairs of the number and the axis ([`kept`]).
pub const KEPT_PREFIX: &str = "ae:ADBE_Text_Animator_Properties:ADBE_Text_VF_Axis_";
/// So many a text layer can have (After Effects).
pub const MOST: usize = 8;

/// What is said of an animated font axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Axis {
    pub min: f64,
    pub max: f64,
    /// The font's name for it (`Weight`).
    #[serde(default)]
    pub name: String,
    /// After Effects' name of the property, in the language it was added in (`字体轴 Weight`), of one that
    /// is from its file: it shows what the file says.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// After Effects' property of the animator it is: from 1 to [`MOST`].
    #[serde(default)]
    pub slot: u8,
}

impl Axis {
    pub fn read(value: &Value) -> Option<Self> {
        Self::said(value.as_str()?)
    }

    /// [`Self::read`] of the value's text.
    pub fn said(text: &str) -> Option<Self> {
        let axis: Self = serde_json::from_str(text).ok()?;
        (axis.min <= axis.max).then_some(axis)
    }

    pub fn value(&self) -> Value {
        Value::String(serde_json::to_string(self).unwrap_or_default())
    }
}

/// What is said of the axis `attr` of the animator `view`; `None`: it is no font axis, or nothing is.
pub fn of(view: &PrimView<'_>, attr: &str) -> Option<Axis> {
    let tag = attr.strip_prefix(PREFIX)?;
    Axis::read(view.value(&format!("{OF_PREFIX}{tag}"))?)
}

/// The font axes of the animator `view`, by their places.
pub fn all(view: &PrimView<'_>) -> Vec<(String, Option<Axis>)> {
    let mut all: Vec<_> = (view.attr_names().into_iter())
        .filter_map(|name| Some((name.strip_prefix(PREFIX)?.to_owned(), of(view, name))))
        .collect();
    use crate::ColdSort as _;
    all.cold_sort_by_key(|(tag, axis)| (axis.as_ref().map_or(u8::MAX, |a| a.slot), tag.clone()));
    all
}

/// The number and the axis' tag of a pair of After Effects', as `attr` has it that is kept
/// ([`KEPT_PREFIX`]).
pub fn kept(attr: &str, value: &Value) -> Option<(f64, String)> {
    match value {
        Value::Vec2([number, tag]) if attr.starts_with(KEPT_PREFIX) => {
            Some((*number, tag_of(*tag)?))
        }
        _ => None,
    }
}

/// An axis' tag as After Effects' files have it: its four letters as one number.
pub fn number_of(tag: &str) -> Option<f64> {
    let four: [u8; 4] = tag.as_bytes().try_into().ok()?;
    Some(f64::from(u32::from_be_bytes(four)))
}

/// The other way round; `None`: no four letters.
pub fn tag_of(number: f64) -> Option<String> {
    let whole = number as u32;
    let tag = String::from_utf8(whole.to_be_bytes().to_vec()).ok()?;
    let plain = tag.bytes().all(|b| (0x20..0x7f).contains(&b));
    (plain && f64::from(whole) == number).then_some(tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_axis_is_kept_as_text_and_its_tag_as_a_number() {
        let axis = Axis {
            min: 400.0,
            max: 700.0,
            name: "Weight".into(),
            title: String::new(),
            slot: 1,
        };
        assert_eq!(Axis::read(&axis.value()), Some(axis));
        assert_eq!(
            Axis::read(&Value::String("{\"min\":2,\"max\":1}".into())),
            None
        );
        // (As After Effects 26.2.1 writes `wght`.)
        assert_eq!(number_of("wght"), Some(2_003_265_652.0));
        assert_eq!(tag_of(2_003_265_652.0).as_deref(), Some("wght"));
        assert_eq!(
            (tag_of(700.0), tag_of(-1.0), number_of("weight")),
            (None, None, None)
        );
    }
}
