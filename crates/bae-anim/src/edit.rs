//! AE's automatic keyframe values, for editing commands.
//!
//! Evaluation uses the values stored in each [`Keyframe`]. When keyframes change
//! (added, moved, values edited), AE recomputes some of those values itself; commands
//! that edit keyframes (12's graph editor, agents) call [`update_auto_values`] so the
//! stored data stays what AE would have stored. All rules were measured in AE 26.2.1
//! (`tests/fixtures/ae-26.2-auto.json`):
//!
//! - **Temporal auto-Bezier** (AE-ANI-040): an inner key's in and out speed are the
//!   slope between its neighbours, `(v[i+1] − v[i−1]) / (t[i+1] − t[i−1])`, per
//!   dimension; the first key's out speed and the last key's in speed are the slope of
//!   their segment; influence 16.67 %. Local extrema are not flattened. Of a place and a
//!   colour, which have one ease, it is the way between them, along the path.
//! - **Spatial auto-Bezier** (AE-ANI-042): tangents `±(P[i+1] − P[i−1]) / 6`, using the
//!   key itself for a missing neighbour; independent of key times and distances.
//! - **Roving keys** (AE-ANI-051): re-timed so that the span between the surrounding
//!   non-roving keys is one ease over the total arc length — a roving key's time is
//!   when that ease reaches the key's cumulative distance.

use std::collections::BTreeMap;

use bae_model::{Ease, Interpolation, Keyframe, Time, Value};

use crate::curve::{Curve, CurveKind};

/// Influence AE gives automatic eases.
const AUTO_INFLUENCE: f64 = 100.0 / 6.0;

/// Recompute AE's automatic values of `keys`: temporal auto-Bezier eases, spatial
/// auto-Bezier tangents (spatial curves) and roving key times (spatial curves). Returns
/// the updated keyframes (roving keys may move).
pub fn update_auto_values(
    keys: &BTreeMap<Time, Keyframe>,
    kind: CurveKind,
) -> BTreeMap<Time, Keyframe> {
    let mut out = keys.clone();
    match kind {
        CurveKind::Spatial => {
            auto_bezier_spatial(&mut out);
            auto_bezier_along(&mut out, kind);
            out = rove(&out);
            // (A roving key's time decides how fast it is around it.)
            auto_bezier_along(&mut out, kind);
        }
        CurveKind::PerDimension => auto_bezier_temporal(&mut out),
        CurveKind::Turn => auto_bezier_of_the_segment(&mut out),
    }
    out
}

fn comps(v: &Value) -> Option<Vec<f64>> {
    Some(match v {
        Value::Float(x) => vec![*x],
        Value::Vec2(x) => x.to_vec(),
        Value::Vec3(x) => x.to_vec(),
        Value::Color(x) => x.to_vec(),
        Value::Time(t) => vec![t.as_seconds()],
        _ => return None,
    })
}

/// Temporal auto-Bezier eases of non-spatial curves (see the module docs).
pub fn auto_bezier_temporal(keys: &mut BTreeMap<Time, Keyframe>) {
    if keys.values().all(|k| matches!(k.value, Value::Bezier(_))) {
        return auto_bezier_of_the_segment(keys);
    }
    let list: Vec<(f64, Vec<f64>)> = keys
        .iter()
        .filter_map(|(t, k)| Some((t.as_seconds(), comps(&k.value)?)))
        .collect();
    if list.len() != keys.len() || list.len() < 2 {
        return;
    }
    let n = list.len();
    let dims = list[0].1.len();
    let slope = |a: usize, b: usize, d: usize| {
        let dt = list[b].0 - list[a].0;
        if dt > 0.0 {
            (list[b].1.get(d).copied().unwrap_or(0.0) - list[a].1.get(d).copied().unwrap_or(0.0))
                / dt
        } else {
            0.0
        }
    };
    // Colours share one ease (AE-ANI-034).
    if keys.values().all(|k| matches!(k.value, Value::Color(_))) {
        return auto_bezier_along(keys, CurveKind::PerDimension);
    }
    for (i, k) in keys.values_mut().enumerate() {
        if !k.flags.temporal_auto_bezier {
            continue;
        }
        let ease = |speed: f64| Ease {
            speed,
            influence: AUTO_INFLUENCE,
        };
        let (inn, out): (Vec<Ease>, Vec<Ease>) = (0..dims)
            .map(|d| {
                if i == 0 {
                    (ease(0.0), ease(slope(0, 1, d)))
                } else if i + 1 == n {
                    (ease(slope(n - 2, n - 1, d)), ease(0.0))
                } else {
                    let s = slope(i - 1, i + 1, d);
                    (ease(s), ease(s))
                }
            })
            .unzip();
        k.interp_in = Interpolation::Bezier;
        k.interp_out = Interpolation::Bezier;
        k.ease_in = inn;
        k.ease_out = out;
    }
}

/// Temporal auto-Bezier eases of what has one for the way it goes, a place and a colour: the
/// way from the key before to the one after over the time it takes. A roving key is on the way
/// and no end of it (AE 26.2.1).
fn auto_bezier_along(keys: &mut BTreeMap<Time, Keyframe>, kind: CurveKind) {
    if !keys.values().any(|k| k.flags.temporal_auto_bezier) {
        return;
    }
    let Some(curve) = Curve::new(keys, kind) else {
        return;
    };
    let times: Vec<f64> = keys.keys().map(|t| t.as_seconds()).collect();
    let last = times.len() - 1;
    let mut way = vec![0.0];
    for length in curve.ways() {
        way.push(way[way.len() - 1] + length);
    }
    let ends: Vec<usize> = (keys.values().enumerate())
        .filter(|(i, k)| *i == 0 || *i == last || !k.flags.roving)
        .map(|(i, _)| i)
        .collect();
    for (i, k) in keys.values_mut().enumerate() {
        let sides = [k.interp_in, k.interp_out];
        if !k.flags.temporal_auto_bezier || sides != [Interpolation::Bezier; 2] {
            continue;
        }
        let before = ends.iter().rev().find(|e| **e < i).map_or(i, |e| *e);
        let after = ends.iter().find(|e| **e > i).map_or(i, |e| *e);
        let long = times[after] - times[before];
        let speed = if long > 0.0 {
            (way[after] - way[before]) / long
        } else {
            0.0
        };
        let ease = |end: bool| {
            vec![Ease {
                speed: if end { 0.0 } else { speed },
                influence: AUTO_INFLUENCE,
            }]
        };
        k.ease_in = ease(i == 0);
        k.ease_out = ease(i == last);
    }
}

/// Temporal auto-Bezier eases of an orientation or a path: AE keeps it at the
/// speed of each segment (26.2).
fn auto_bezier_of_the_segment(keys: &mut BTreeMap<Time, Keyframe>) {
    let last = keys.len().saturating_sub(1);
    for (i, k) in keys.values_mut().enumerate() {
        if !k.flags.temporal_auto_bezier {
            continue;
        }
        let ease = |end: bool| Ease {
            speed: if end { 0.0 } else { 1.0 },
            influence: AUTO_INFLUENCE,
        };
        k.interp_in = Interpolation::Bezier;
        k.interp_out = Interpolation::Bezier;
        k.ease_in = vec![ease(i == 0)];
        k.ease_out = vec![ease(i == last)];
    }
}

/// Spatial auto-Bezier tangents (see the module docs).
pub fn auto_bezier_spatial(keys: &mut BTreeMap<Time, Keyframe>) {
    let points: Vec<[f64; 3]> = keys
        .values()
        .map(|k| match &k.value {
            Value::Vec2(v) => [v[0], v[1], 0.0],
            Value::Vec3(v) => *v,
            _ => [0.0; 3],
        })
        .collect();
    let n = points.len();
    for (i, k) in keys.values_mut().enumerate() {
        if !k.flags.spatial_auto_bezier {
            continue;
        }
        let prev = points[i.saturating_sub(1)];
        let next = points[(i + 1).min(n - 1)];
        let t: [f64; 3] = std::array::from_fn(|d| (next[d] - prev[d]) / 6.0);
        k.spatial_out = Some(t);
        k.spatial_in = Some(t.map(|v| -v));
    }
}

/// Re-time roving keys (see the module docs). Non-spatial or rove-free keyframes are
/// returned unchanged.
pub fn rove(keys: &BTreeMap<Time, Keyframe>) -> BTreeMap<Time, Keyframe> {
    if !keys.values().any(|k| k.flags.roving) {
        return keys.clone();
    }
    let Some(curve) = Curve::new(keys, CurveKind::Spatial) else {
        return keys.clone();
    };
    let times = curve.roving_times();
    keys.values()
        .zip(times)
        .map(|(k, t)| (t, k.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bae_model::KeyframeFlags;

    /// AE 26.2.1, keys at 0, 1, 3 and 6 s, all automatic: a place's ease goes along its path, a
    /// colour's between the two (in steps of 255), and a roving key is no end of a way.
    #[test]
    fn a_place_and_a_colour_have_one_automatic_ease() {
        let auto = |value: Value| Keyframe {
            interp_in: Interpolation::Bezier,
            interp_out: Interpolation::Bezier,
            flags: KeyframeFlags {
                temporal_auto_bezier: true,
                temporal_continuous: true,
                ..Default::default()
            },
            ..Keyframe::linear(value)
        };
        let keys = |values: [Value; 4]| -> BTreeMap<Time, Keyframe> {
            let times = [0.0, 1.0, 3.0, 6.0].map(Time::from_seconds);
            times.into_iter().zip(values.map(auto)).collect()
        };
        let check = |keys: &BTreeMap<Time, Keyframe>, want: [f64; 4]| {
            for (i, (k, want)) in keys.values().zip(want).enumerate() {
                let (inn, out) = (k.ease_in[0].speed, k.ease_out[0].speed);
                let [inn_, out_] = [
                    if i == 0 { 0.0 } else { want },
                    if i == 3 { 0.0 } else { want },
                ];
                assert!(
                    (inn - inn_).abs() < 2e-3 && (out - out_).abs() < 2e-3,
                    "key {i}: {inn} {out}, After Effects {want}"
                );
                assert_eq!((k.ease_in.len(), k.ease_out.len()), (1, 1));
            }
        };
        let places = [[0.0, 0.0], [100.0, 0.0], [100.0, 60.0], [0.0, 60.0]];
        let mut place = keys(places.map(Value::Vec2));
        let done = update_auto_values(&place, CurveKind::Spatial);
        check(&done, [100.0, 160.0 / 3.0, 32.0, 100.0 / 3.0]);
        let bent = place.get_mut(&Time::from_seconds(1.0)).unwrap();
        bent.spatial_in = Some([-30.0, -30.0, 0.0]);
        bent.spatial_out = Some([30.0, 30.0, 0.0]);
        let done = update_auto_values(&place, CurveKind::Spatial);
        check(&done, [105.1041, 57.4694, 33.4608, 100.0 / 3.0]);
        let bent = place.get_mut(&Time::from_seconds(1.0)).unwrap();
        bent.flags.roving = true;
        let done = update_auto_values(&place, CurveKind::Spatial);
        check(&done, [57.4694, 57.4694, 45.4013, 100.0 / 3.0]);
        let colors = [
            [1.0, 0.0, 0.0, 1.0],
            [0.0, 0.5, 1.0, 1.0],
            [0.2, 0.2, 0.2, 1.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let done = update_auto_values(&keys(colors.map(Value::Color)), CurveKind::PerDimension);
        check(&done, [382.5, 202.0872, 62.4192, 29.4449]);
    }

    #[test]
    fn temporal_auto_bezier_unequal_spacing() {
        // AE 26.2.1: rotation keys (0 s, 0), (0.5, 100), (2, 30), (2.5, 200), (5, −50).
        let mut keys: BTreeMap<Time, Keyframe> = [
            (0.0, 0.0),
            (0.5, 100.0),
            (2.0, 30.0),
            (2.5, 200.0),
            (5.0, -50.0),
        ]
        .into_iter()
        .map(|(t, v)| {
            (
                Time::from_seconds(t),
                Keyframe {
                    flags: KeyframeFlags {
                        temporal_auto_bezier: true,
                        temporal_continuous: true,
                        ..Default::default()
                    },
                    ..Keyframe::linear(v)
                },
            )
        })
        .collect();
        auto_bezier_temporal(&mut keys);
        let speeds: Vec<(f64, f64)> = keys
            .values()
            .map(|k| (k.ease_in[0].speed, k.ease_out[0].speed))
            .collect();
        let want = [
            (0.0, 200.0),
            (15.0, 15.0),
            (50.0, 50.0),
            (-80.0 / 3.0, -80.0 / 3.0),
            (-100.0, 0.0),
        ];
        for (g, w) in speeds.iter().zip(want) {
            assert!(
                (g.0 - w.0).abs() < 1e-9 && (g.1 - w.1).abs() < 1e-9,
                "{g:?} {w:?}"
            );
        }
    }
}
