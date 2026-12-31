//! Effects whose controls show one of several sets of values, which one a menu says: the channels of
//! Levels, the ranges of Hue/Saturation, the colour groups of Selective Color. As AE keeps them, and
//! what goes along when the menu or a control is set, by whomever ([`along`]).

use bae_model::Value;

/// Effects whose controls show one of several stored sets (AE's Hue/Saturation
/// ranges, Levels' channels): the selector, the data and the shown parameters.
pub fn stored_channels(match_name: &str) -> Option<(u32, u32, std::ops::RangeInclusive<u32>)> {
    match match_name {
        "ADBE HUE SATURATION" => Some((2, 3, 4..=6)),
        "ADBE Easy Levels2" | "ADBE Easy Levels" => Some((1, 2, 3..=7)),
        _ => None,
    }
}

/// The values BAE's numbers in a [`stored_channels`] effect's data keep for
/// slot `slot` (0-based), read at some time; `None` for AE's bytes or no
/// data. While the data is keyframed they are what the controls show.
pub fn stored_shown(match_name: &str, data: Option<&Value>, slot: usize) -> Option<Vec<f64>> {
    if !matches!(data, Some(Value::FloatList(_))) {
        return None;
    }
    match match_name {
        "ADBE HUE SATURATION" => {
            ChannelRange::from_value(data).map(|c| c.values[slot.min(6)].to_vec())
        }
        "ADBE Easy Levels2" | "ADBE Easy Levels" => Some(channels_in(data)[slot.min(4)].to_vec()),
        _ => None,
    }
}

/// A [`stored_channels`] effect's data with slot `slot` (0-based) set to
/// `shown`, as BAE's numbers.
pub fn with_stored(
    match_name: &str,
    data: Option<&Value>,
    slot: usize,
    shown: &[f64],
) -> Option<Value> {
    match match_name {
        "ADBE HUE SATURATION" => {
            let mut c = ChannelRange::from_value(data).unwrap_or_default();
            for (k, v) in shown.iter().take(3).enumerate() {
                c.values[slot.min(6)][k] = *v;
            }
            Some(c.to_value())
        }
        "ADBE Easy Levels2" | "ADBE Easy Levels" => Some(with_channel(data, slot, shown)),
        _ => None,
    }
}

/// The selector of a [`stored_channels`] effect going from `from` to `to`
/// (1-based) while the controls show `shown`: the data to write (none while
/// it is keyframed, as it keeps every slot; else numbers keeping `shown` for
/// `from`), and the values to show for `to`.
pub fn switch_stored_channel(
    match_name: &str,
    data: Option<&Value>,
    keyed: bool,
    from: usize,
    shown: &[f64],
    to: usize,
) -> Option<(Option<Value>, Vec<f64>)> {
    let (from, to) = (from.max(1) - 1, to.max(1) - 1);
    if keyed && let Some(values) = stored_shown(match_name, data, to) {
        return Some((None, values));
    }
    let data = with_stored(match_name, data, from, shown)?;
    let values = stored_shown(match_name, Some(&data), to)?;
    Some((Some(data), values))
}

/// Selective Color's four sliders on top: they show the colour group its menu
/// selects, and Details has every group's. A slider that is set stands for its
/// group (as earlier versions kept it); with all four at 0 Details counts.
#[derive(Clone, Copy, Debug)]
pub struct GroupSliders;

impl GroupSliders {
    /// The menu of colour groups.
    pub const MENU: u32 = 2;
    /// The sliders on top.
    pub const SLIDERS: [u32; 4] = [3, 4, 5, 6];

    /// Those of effect `match_name`, if it has any.
    pub fn of(match_name: &str) -> Option<Self> {
        (match_name == "ADBE SelectiveColor").then_some(Self)
    }

    /// The parameters in Details the sliders show with item `group` (from 1)
    /// of the menu.
    pub fn details(self, group: f64) -> [u32; 4] {
        let first = 9 + 6 * ((group as u32).clamp(1, 9) - 1);
        [0, 1, 2, 3].map(|k| first + k)
    }
}

/// What goes along when parameter `id` of effect `match_name` is set to `value`, as AE does it by
/// itself: another channel's or range's own values when the menu goes there, with those of the one
/// before kept in the data; the colour group a slider stands for. `now`: a parameter's value at that
/// time, before; `varies`: whether it has keyframes or an expression. The last word counts: a
/// slider of Selective Color is given back to its group.
pub fn along(
    match_name: &str,
    id: u32,
    value: &Value,
    now: &dyn Fn(u32) -> Option<Value>,
    varies: &dyn Fn(u32) -> bool,
) -> Vec<(u32, Value)> {
    let number = |id: u32| now(id).and_then(|v| v.as_f64());
    let slot = |v: Option<f64>| v.unwrap_or(1.0).max(1.0) as usize;
    if let Some((menu, data, shown)) = stored_channels(match_name) {
        if id != menu && !(shown.contains(&id) && varies(data)) {
            return Vec::new();
        }
        let start = |k: usize| if menu == 1 { LEVELS[k] } else { 0.0 };
        let mut values: Vec<f64> = (shown.clone().enumerate())
            .map(|(k, id)| number(id).unwrap_or(start(k)))
            .collect();
        let (held, from) = (now(data), slot(number(menu)));
        if id != menu {
            // The data has keyframes: it is what counts, so that is what is set.
            if let Some(of_data) = stored_shown(match_name, held.as_ref(), from - 1) {
                values = of_data;
            }
            values[(id - shown.start()) as usize] = value.as_f64().unwrap_or(0.0);
            let kept = with_stored(match_name, held.as_ref(), from - 1, &values);
            return kept.map(|kept| (data, kept)).into_iter().collect();
        }
        let to = slot(value.as_f64());
        if to == from {
            return Vec::new();
        }
        let keyed = varies(data);
        let Some((kept, values)) =
            switch_stored_channel(match_name, held.as_ref(), keyed, from, &values, to)
        else {
            return Vec::new();
        };
        let kept = kept.map(|kept| (data, kept)).into_iter();
        return kept
            .chain(shown.zip(values.into_iter().map(Value::Float)))
            .collect();
    }
    let Some(sliders) = GroupSliders::of(match_name) else {
        return Vec::new();
    };
    if GroupSliders::SLIDERS.into_iter().any(varies) {
        return Vec::new();
    }
    let details = sliders.details(number(GroupSliders::MENU).unwrap_or(1.0));
    let held = GroupSliders::SLIDERS.map(|id| number(id).unwrap_or(0.0));
    let slider = GroupSliders::SLIDERS.iter().position(|s| *s == id);
    let place = slider.or_else(|| details.iter().position(|d| *d == id));
    let set = held != [0.0; 4];
    if slider.is_none() && !(set && (place.is_some() || id == GroupSliders::MENU)) {
        return Vec::new();
    }
    // What the others hold themselves goes to the group first.
    let mut out: Vec<(u32, Value)> = (details.into_iter().zip(held).enumerate())
        .filter(|(k, (id, _))| set && place != Some(*k) && !varies(*id))
        .map(|(_, (id, v))| (id, Value::Float(v)))
        .collect();
    if let Some(k) = slider {
        out.push((details[k], value.clone()));
    }
    out.extend(GroupSliders::SLIDERS.map(|id| (id, Value::Float(0.0))));
    out
}

/// The parameter that holds what `id` of effect `match_name` shows: a slider of Selective Color
/// shows its group's in Details unless one of the four is set itself, or `varies`.
pub fn shown_by(
    match_name: &str,
    id: u32,
    now: &dyn Fn(u32) -> Option<f64>,
    varies: &dyn Fn(u32) -> bool,
) -> u32 {
    let slider = GroupSliders::SLIDERS.iter().position(|s| *s == id);
    let (Some(sliders), Some(k)) = (GroupSliders::of(match_name), slider) else {
        return id;
    };
    let set = |id: &u32| varies(*id) || now(*id).is_some_and(|v| v != 0.0);
    if GroupSliders::SLIDERS.iter().any(set) {
        return id;
    }
    sliders.details(now(GroupSliders::MENU).unwrap_or(1.0))[k]
}

/// A channel's settings when nothing was done: input black, input white, gamma, output black,
/// output white.
pub const LEVELS: [f64; 5] = [0.0, 1.0, 1.0, 0.0, 1.0];
/// Where the channels' settings start in the Histogram data.
const FIRST: usize = 8;

/// The five channels' settings (RGB, Red, Green, Blue, Alpha) in AE's
/// Histogram data; defaults where there is none.
pub fn channels(data: Option<&[u8]>) -> [[f64; 5]; 5] {
    std::array::from_fn(|c| {
        std::array::from_fn(|i| {
            let at = FIRST + c * 20 + i * 4;
            data.and_then(|d| d.get(at..at + 4)).map_or(LEVELS[i], |b| {
                f64::from(f32::from_be_bytes([b[0], b[1], b[2], b[3]]))
            })
        })
    })
}

/// The five channels' settings in an instance's data: BAE's 25 numbers or
/// AE's bytes; defaults where there is none.
pub fn channels_in(data: Option<&Value>) -> [[f64; 5]; 5] {
    match data {
        Some(Value::FloatList(v)) => std::array::from_fn(|c| {
            std::array::from_fn(|i| v.get(c * 5 + i).copied().unwrap_or(LEVELS[i]))
        }),
        Some(Value::Bytes(b)) => channels(Some(b)),
        _ => channels(None),
    }
}

/// Data as BAE keeps it (25 numbers) for these settings.
pub fn numbers(c: &[[f64; 5]; 5]) -> Value {
    Value::FloatList(c.iter().flatten().copied().collect())
}

/// `data` (numbers, AE's bytes or none) as numbers with `values` as channel
/// `c`'s settings.
pub fn with_channel(data: Option<&Value>, c: usize, values: &[f64]) -> Value {
    let mut all = channels_in(data);
    for (i, v) in values.iter().take(5).enumerate() {
        all[c.min(4)][i] = *v;
    }
    numbers(&all)
}

/// AE's default range points (Reds, Yellows, Greens, Cyans, Blues, Magentas).
const RANGES: [[i32; 4]; 6] = [
    [315, 345, 15, 45],
    [15, 45, 75, 105],
    [75, 105, 135, 165],
    [135, 165, 195, 225],
    [195, 225, 255, 285],
    [255, 285, 315, 345],
];

/// Master and the six ranges as stored in the Channel Range data.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelRange {
    /// Hue, saturation, lightness of Master, then of each range.
    pub values: [[f64; 3]; 7],
    /// Each range's outer, inner, inner and outer points in degrees.
    pub ranges: [[i32; 4]; 6],
}

impl Default for ChannelRange {
    fn default() -> Self {
        Self {
            values: [[0.0; 3]; 7],
            ranges: RANGES,
        }
    }
}

impl ChannelRange {
    /// Reads AE's 180-byte Channel Range data.
    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        let words: Vec<i32> = data
            .get(..180)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| i32::from_be_bytes(*w))
            .collect();
        let mut out = Self::default();
        out.values[0] = [0, 1, 2].map(|k| f64::from(words[k]));
        for (r, chunk) in words[3..].as_chunks::<7>().0.iter().enumerate() {
            out.ranges[r] = [chunk[0], chunk[1], chunk[2], chunk[3]];
            out.values[r + 1] = [4, 5, 6].map(|k| f64::from(chunk[k]));
        }
        Some(out)
    }

    /// Reads the data an instance holds: BAE's 45 numbers (rounded, as AE
    /// keeps whole numbers) or AE's bytes.
    pub fn from_value(data: Option<&Value>) -> Option<Self> {
        match data? {
            Value::Bytes(b) => Self::from_bytes(b),
            Value::FloatList(v) if v.len() >= 45 => {
                let w = |k: usize| v[k].round();
                let mut out = Self::default();
                out.values[0] = [w(0), w(1), w(2)];
                for r in 0..6 {
                    let at = 3 + 7 * r;
                    out.ranges[r] = [0, 1, 2, 3].map(|k| (w(at + k) as i32).rem_euclid(360));
                    out.values[r + 1] = [4, 5, 6].map(|k| w(at + k));
                }
                Some(out)
            }
            _ => None,
        }
    }

    /// The data as BAE keeps it: AE's 45 numbers.
    pub fn to_value(&self) -> Value {
        let mut words: Vec<f64> = self.values[0].to_vec();
        for (range, values) in self.ranges.iter().zip(&self.values[1..]) {
            words.extend(range.map(f64::from));
            words.extend(values);
        }
        Value::FloatList(words)
    }

    /// AE's 180-byte layout (the values rounded, as AE keeps them).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut words: Vec<i32> = self.values[0].map(|v| v.round() as i32).to_vec();
        for (range, values) in self.ranges.iter().zip(&self.values[1..]) {
            words.extend(range);
            words.extend(values.map(|v| v.round() as i32));
        }
        words.iter().flat_map(|w| w.to_be_bytes()).collect()
    }

    /// Range `r`'s (0 Reds … 5 Magentas) outer, inner, inner and outer
    /// points in degrees.
    pub fn points(&self, r: usize) -> [i32; 4] {
        self.ranges[r.min(5)]
    }

    /// Moves point `k` of range `r` to `deg`, keeping the points in their
    /// order around the circle (each stops at its neighbours).
    pub fn move_point(&mut self, r: usize, k: usize, deg: i32) {
        let p = self.ranges[r.min(5)];
        // The points unwrapped from the first: increasing, within a turn.
        let mut u = [0i32; 4];
        for i in 1..4 {
            u[i] = u[i - 1] + (p[i] - p[i - 1]).rem_euclid(360);
        }
        let near = u[k] + ((deg - p[k] + 180).rem_euclid(360) - 180);
        let lo = if k == 0 { u[3] - 360 } else { u[k - 1] };
        let hi = if k == 3 { u[0] + 360 } else { u[k + 1] };
        let moved = near.clamp(lo, hi);
        self.ranges[r.min(5)][k] = (p[0] + moved).rem_euclid(360);
    }

    /// How much range `r` covers `hue`: 1 between its inner points, falling
    /// to 0 at the outer ones.
    fn weight(&self, r: usize, hue: f64) -> f64 {
        let [o0, i0, i1, o1] = self.ranges[r].map(f64::from);
        let at = |deg: f64| (deg - o0).rem_euclid(360.0);
        let (u, a, b, c) = (at(hue), at(i0), at(i1), at(o1));
        if u <= a {
            if a > 0.0 { u / a } else { 1.0 }
        } else if u <= b {
            1.0
        } else if u <= c && c > b {
            (c - u) / (c - b)
        } else {
            0.0
        }
    }

    /// What the settings make of the fully saturated `hue`: its hue in
    /// degrees, saturation (0–1) and lightness (−1 black … 1 white), for
    /// Effect Controls' output bar.
    pub fn output(&self, hue: f64) -> [f64; 3] {
        let mut out = self.values[0];
        for r in 0..6 {
            let w = self.weight(r, hue);
            for k in 0..3 {
                out[k] += w * self.values[r + 1][k];
            }
        }
        [
            (hue + out[0]).rem_euclid(360.0),
            (1.0 + out[1] / 100.0).clamp(0.0, 1.0),
            (out[2] / 100.0).clamp(-1.0, 1.0),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// An effect's parameters, set one after the other as a script does.
    struct Fx(&'static str, BTreeMap<u32, Value>, Vec<u32>);

    impl Fx {
        fn set(&mut self, id: u32, v: f64) {
            let (value, params, keyed) = (Value::Float(v), &self.1, &self.2);
            let now = |id| params.get(&id).cloned();
            let more = along(self.0, id, &value, &now, &|id| keyed.contains(&id));
            self.1.insert(id, value);
            self.1.extend(more);
        }

        fn shown<const N: usize>(&self, ids: [u32; N]) -> [f64; N] {
            let now = |id: u32| self.1.get(&id).and_then(|v| v.as_f64());
            ids.map(|id| now(shown_by(self.0, id, &now, &|_| false)).unwrap_or(-1.0))
        }
    }

    /// AE 26.2.1, asked by a script after each step.
    #[test]
    fn each_channel_keeps_its_own() {
        let levels = [1, 3, 4, 5, 6, 7];
        let mut fx = Fx("ADBE Easy Levels2", BTreeMap::new(), Vec::new());
        fx.set(3, 0.2);
        fx.set(5, 1.5);
        fx.set(1, 2.0);
        assert_eq!(fx.shown(levels), [2.0, 0.0, 1.0, 1.0, 0.0, 1.0]);
        fx.set(3, 0.1);
        fx.set(1, 5.0);
        assert_eq!(fx.shown(levels), [5.0, 0.0, 1.0, 1.0, 0.0, 1.0]);
        fx.set(7, 0.4);
        fx.set(1, 1.0);
        assert_eq!(fx.shown([1, 3, 4, 5]), [1.0, 0.2, 1.0, 1.5]);
        fx.set(1, 2.0);
        assert_eq!(fx.shown([1, 3, 5]), [2.0, 0.1, 1.0]);
        fx.set(1, 5.0);
        fx.set(1, 5.0);
        assert_eq!(fx.shown([1, 3, 7]), [5.0, 0.0, 0.4]);

        let mut fx = Fx("ADBE HUE SATURATION", BTreeMap::new(), Vec::new());
        for (id, v) in [(4, 30.0), (5, -20.0), (6, 7.0), (2, 2.0)] {
            fx.set(id, v);
        }
        assert_eq!(fx.shown([4, 5, 6]), [0.0; 3]);
        fx.set(4, -15.5);
        fx.set(5, 44.0);
        fx.set(2, 1.0);
        assert_eq!(fx.shown([4, 5, 6]), [30.0, -20.0, 7.0]);
        fx.set(2, 2.0);
        // (Whole numbers, as AE keeps them.)
        assert_eq!(fx.shown([4, 5, 6]), [-16.0, 44.0, 0.0]);
    }

    /// With keyframes on the data the controls set the data, at that time.
    #[test]
    fn data_with_keyframes_is_what_the_controls_set() {
        let mut fx = Fx("ADBE Easy Levels2", BTreeMap::new(), Vec::new());
        fx.set(3, 0.3);
        fx.set(1, 2.0);
        fx.set(1, 1.0);
        fx.2.push(2);
        fx.set(1, 2.0);
        fx.set(3, 0.15);
        let kept = channels_in(fx.1.get(&2));
        assert_eq!((kept[0][0], kept[1][0]), (0.3, 0.15));
        fx.set(1, 1.0);
        assert_eq!(fx.shown([3]), [0.3]);
        fx.set(1, 2.0);
        assert_eq!(fx.shown([3]), [0.15]);
    }

    /// Selective Color (AE 26.2.1): a slider sets the group the menu says, and the others keep theirs.
    #[test]
    fn a_slider_sets_its_colour_group() {
        let mut fx = Fx("ADBE SelectiveColor", BTreeMap::new(), Vec::new());
        fx.set(10, 5.0);
        fx.set(3, 20.0);
        assert_eq!(fx.shown([3, 4, 9, 10]), [20.0, 5.0, 20.0, 5.0]);
        fx.set(2, 2.0);
        fx.set(3, -10.0);
        assert_eq!(fx.shown([3, 9, 15]), [-10.0, 20.0, -10.0]);
        fx.set(2, 1.0);
        assert_eq!(fx.shown([3, 4]), [20.0, 5.0]);
        // One that is set itself, from an earlier version: it stands for its group.
        fx.1.insert(4, Value::Float(7.0));
        fx.set(2, 3.0);
        assert_eq!(fx.shown([3, 4, 9, 10]), [-1.0, -1.0, 0.0, 7.0]);
    }

    #[test]
    fn a_channel_is_written_where_it_is_read() {
        let data = with_channel(None, 1, &[0.0, 0.6, 1.0, 0.0, 1.0]);
        let c = channels_in(Some(&data));
        assert_eq!(c[1], [0.0, 0.6, 1.0, 0.0, 1.0]);
        assert_eq!(c[0], LEVELS);
        // AE's bytes become numbers on the first edit.
        let mut bytes = vec![0u8; FIRST + 100];
        for (k, v) in [0.0f32, 0.5, 1.0, 0.0, 1.0]
            .iter()
            .cycle()
            .take(25)
            .enumerate()
        {
            bytes[FIRST + 4 * k..FIRST + 4 * k + 4].copy_from_slice(&v.to_be_bytes());
        }
        let edited = with_channel(Some(&Value::Bytes(bytes.into())), 4, &LEVELS);
        assert_eq!(channels_in(Some(&edited))[2], [0.0, 0.5, 1.0, 0.0, 1.0]);
        assert_eq!(channels_in(Some(&edited))[4], LEVELS);
    }
}
