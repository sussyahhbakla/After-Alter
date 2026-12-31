//! A conservative fit of Basic Correction's six Light controls. The control
//! responses are measured. The percentile targets are BAE's own heuristic.

use super::{BLACKS, KNOTS, tone_curve};

/// Exposure, Contrast, Highlights, Shadows, Whites and Blacks from the input
/// histogram. Its RGB channels exclude transparent pixels. No samples, or
/// a flat image without a tonal range, leave the current grade alone.
pub fn lumetri_auto_tone(bins: &[[u32; 256]; 4]) -> Option<[f64; 6]> {
    // Pool the channels like Curves, weighting green more than red and blue.
    // These are marginal histograms, not a histogram of per-pixel luminance.
    if bins[..3]
        .iter()
        .all(|c| c.iter().filter(|&&n| n != 0).nth(1).is_none())
    {
        return None;
    }
    let mut total = 0u64;
    let cumulative: [u64; 256] = std::array::from_fn(|i| {
        total += 2126 * u64::from(bins[0][i])
            + 7152 * u64::from(bins[1][i])
            + 722 * u64::from(bins[2][i]);
        total
    });
    let levels = [1, 10, 50, 90, 99].map(|p| {
        let rank = total * p / 100;
        cumulative.partition_point(|&n| n <= rank) as f64 / 255.
    });
    if total == 0 || levels[4] - levels[0] < 2. / 255. {
        return None;
    }
    // Move partway towards a full tonal range. A narrow distribution should
    // not be stretched to fill the whole range, amplifying noise.
    let targets = [0.04, 0.18, 0.47, 0.8, 0.96];
    let score = |controls: [f64; 6]| {
        let [ev, contrast, highlights, shadows, whites, blacks] = controls;
        let curves = [
            tone_curve(0, contrast),
            tone_curve(1, highlights),
            tone_curve(2, shadows),
        ];
        let mut cost =
            0.002 * ev * ev + 0.000002 * controls[1..].iter().map(|x| x * x).sum::<f64>();
        for (x, goal) in levels.into_iter().zip(targets) {
            let y = light(x, ev, whites, blacks, &curves);
            let target = x + (goal - x) * 0.55;
            cost += (y - target).powi(2);
        }
        cost
    };
    // Small, fixed search on five samples, independent of the frame size.
    let mut best = [0.; 6];
    let mut error = score(best);
    for step in [1., 0.5, 0.25, 0.125, 0.0625] {
        for i in 0..6 {
            let delta = if i == 0 { step } else { step * 40. };
            let base = best[i];
            for sign in [-1., 1.] {
                let mut trial = best;
                trial[i] = base + sign * delta;
                let next = score(trial);
                if next < error {
                    best = trial;
                    error = next;
                }
            }
        }
    }
    Some(best)
}

// The grayscale path of basic.wgsl, including its response to positive EV.
fn light(x: f64, ev: f64, whites: f64, blacks: f64, curves: &[[f64; KNOTS]; 3]) -> f64 {
    let v = x.powf(2.4) * (whites * 0.01).exp2();
    let v = (v + blacks * 0.01 * BLACKS * (1. - v)).max(0.);
    let exposed = if ev <= 0. {
        v * ev.exp2()
    } else if v <= 1. {
        1. - (1. - v).powf(ev.exp2())
    } else {
        v
    };
    let mut y = exposed.powf(1. / 2.4);
    for curve in curves {
        if y > 0. && y < 1. {
            let at = y * (KNOTS - 1) as f64;
            let k = at as usize;
            y = curve[k] + (curve[k + 1] - curve[k]) * at.fract();
        }
    }
    y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lumetri_tone_protects_flat_frames_and_balances_dark_and_bright_ramps() {
        let mut bins = [[0; 256]; 4];
        bins[3][0] = 10000;
        assert_eq!(lumetri_auto_tone(&bins), None);
        for channel in &mut bins[..3] {
            channel[45] = 10;
        }
        assert_eq!(lumetri_auto_tone(&bins), None);
        for (start, sign) in [(20, 1.), (170, -1.)] {
            for channel in &mut bins[..3] {
                channel.fill(0);
                channel[start..=start + 60].fill(200);
                channel[255] = 1;
            }
            let tone = lumetri_auto_tone(&bins).unwrap();
            assert!(tone[0] * sign > 0., "{tone:?}");
            assert!(tone.iter().all(|n| n.is_finite() && n.abs() <= 100.));
        }
    }
}
