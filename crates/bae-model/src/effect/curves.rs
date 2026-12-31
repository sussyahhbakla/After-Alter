//! The levels of After Effects' Curves (`ADBE CurvesCustom`), of which the effect's setting is
//! made: a `FloatList` of `[channel, x, y]`, 0 to 1. Channels 0 to 4 (RGB, red, green, blue,
//! alpha) have the points of a curve, and one left out is straight; or the pencil drew them,
//! then 5 to 9 have a level for each of [`LEVELS`].

use crate::ColdSort as _;

pub const LEVELS: usize = 256;
const CHANNELS: usize = 5;

/// The curve through sorted `points`, as After Effects computes it: a natural cubic spline,
/// flat outside the points. Rounded and kept within 0 and 1, it is the levels After Effects
/// has in its file, exactly.
pub fn through(points: &[[f64; 2]]) -> [f64; LEVELS] {
    let n = points.len();
    let mut second = vec![0.; n];
    let mut rhs = vec![0.; n];
    for i in 1..n - 1 {
        let [x, y] = points[i];
        let [x0, y0] = points[i - 1];
        let [x1, y1] = points[i + 1];
        let t = (x - x0) / (x1 - x0);
        let den = t * second[i - 1] + 2.;
        second[i] = (t - 1.) / den;
        rhs[i] =
            (6. * ((y1 - y) / (x1 - x) - (y - y0) / (x - x0)) / (x1 - x0) - t * rhs[i - 1]) / den;
    }
    for i in (0..n - 1).rev() {
        second[i] = second[i] * second[i + 1] + rhs[i];
    }
    let mut i = 0;
    std::array::from_fn(|k| {
        let x = k as f64 / 255.;
        while i + 1 < n && x >= points[i + 1][0] {
            i += 1;
        }
        let [x0, y0] = points[i];
        if i + 1 == n || x <= x0 {
            return y0;
        }
        let [x1, y1] = points[i + 1];
        let dx = x1 - x0;
        let b = (x - x0) / dx;
        let a = 1. - b;
        a * y0
            + b * y1
            + ((a * a * a - a) * second[i] + (b * b * b - b) * second[i + 1]) * dx * dx / 6.
    })
}

/// A whole level, 0 to 255.
fn level(v: f64) -> f64 {
    (v.clamp(0., 1.) * 255.).round()
}

/// What `setting` makes of each level, in whole ones.
fn tables(setting: &[f64]) -> [[f64; LEVELS]; CHANNELS] {
    let mut out = [std::array::from_fn(|i| i as f64); CHANNELS];
    let triples = setting.as_chunks::<3>().0;
    let drawn = triples.iter().any(|t| t[0] >= CHANNELS as f64);
    for (ch, table) in out.iter_mut().enumerate() {
        let own = if drawn { ch + CHANNELS } else { ch } as f64;
        let points = triples.iter().filter(|t| t[0] == own);
        if drawn {
            points.for_each(|&[_, x, y]| table[level(x) as usize] = level(y));
            continue;
        }
        let mut points: Vec<_> = points.map(|&[_, x, y]| [x, y]).collect();
        points.cold_sort_by(|a, b| a[0].total_cmp(&b[0]));
        points.dedup_by(|a, b| a[0] == b[0]);
        if points.len() > 1 {
            *table = through(&points).map(level);
        }
    }
    out
}

/// The setting `way` (0 to 1) of the way from one keyframe to the next. After Effects 26.2.1
/// goes from level to level, however many points the two have, and also if they are as many:
/// between keyframes there are only levels, as if drawn with the pencil.
pub fn between(from: &[f64], to: &[f64], way: f64) -> Vec<f64> {
    let (from, to) = (tables(from), tables(to));
    let mut out = Vec::with_capacity(3 * CHANNELS * LEVELS);
    for (ch, (from, to)) in from.iter().zip(&to).enumerate() {
        for (i, (a, b)) in from.iter().zip(to).enumerate() {
            let v = (a + (b - a) * way + 0.5).floor().clamp(0., 255.);
            out.extend([(ch + CHANNELS) as f64, i as f64 / 255., v / 255.]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From a straight line to five points, eased, and from one to a line that falls
    /// (AE 26.2.1: every 32nd level of RGB).
    #[test]
    fn levels_go_to_levels() {
        let setting = |points: &[[u8; 2]]| -> Vec<f64> {
            let points = points.iter();
            (points.flat_map(|p| [0., f64::from(p[0]) / 255., f64::from(p[1]) / 255.])).collect()
        };
        let five = setting(&[[0, 20], [60, 120], [120, 60], [200, 220], [255, 200]]);
        let falls = setting(&[[0, 255], [255, 0]]);
        let bent = setting(&[[0, 0], [40, 10], [80, 120], [160, 130], [255, 255]]);
        for (from, to, way, ae) in [
            (&vec![], &five, 0.52, [10, 65, 92, 87, 95, 144, 200, 226]),
            (&vec![], &five, 0.14515, [3, 41, 72, 93, 119, 156, 194, 225]),
            (&bent, &falls, 0.24, [61, 54, 104, 148, 140, 122, 128, 156]),
        ] {
            let got = between(from, to, way);
            assert_eq!(got.len(), 3 * CHANNELS * LEVELS);
            let rgb: Vec<_> = got.as_chunks::<3>().0[..LEVELS]
                .iter()
                .step_by(32)
                .collect();
            assert!(rgb.iter().all(|t| t[0] == 5.));
            let rgb: Vec<_> = rgb.iter().map(|t| (t[2] * 255.).round() as i32).collect();
            assert_eq!(rgb, ae);
            // The other channels are straight in both.
            let red = got.as_chunks::<3>().0[LEVELS..2 * LEVELS].iter();
            assert!(red.into_iter().all(|t| t[0] == 6. && t[1] == t[2]));
        }
    }

    /// An ease that goes past the next keyframe stays a level.
    #[test]
    fn no_level_is_past_the_last() {
        let falls = [0., 0., 1., 0., 1., 0.];
        for way in [-0.2, 1.3] {
            let got = between(&[], &falls, way);
            assert!(
                got.as_chunks::<3>()
                    .0
                    .iter()
                    .all(|t| (0. ..=1.).contains(&t[2]))
            );
        }
    }
}
