//! What Lumetri Color's (`ADBE Lumetri`) wheels and HSL key are between two keyframes. After
//! Effects keeps hue, luminance and amount of a wheel, and hue, saturation and lightness of
//! the key; BAE has a colour for each (parameters 1001 to 1005 and 1016, and 70).

use crate::Value;

/// The colour of a wheel nobody moved.
pub const NEUTRAL: [f64; 4] = [0.5, 0.5, 0.5, 1.];
/// What a wheel that is not moved but has a hue has for an amount: between keyframes the hue
/// goes on from there.
const NO_AMOUNT: f64 = 1e-9;

/// Hue (0 to 1), saturation and lightness, as the key has them.
pub fn hsl([r, g, b, _]: [f64; 4]) -> [f64; 3] {
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let (chroma, light) = (hi - lo, (hi + lo) / 2.);
    if chroma <= 0. {
        return [0., 0., light];
    }
    let sector = if hi == r {
        (g - b) / chroma
    } else if hi == g {
        2. + (b - r) / chroma
    } else {
        4. + (r - g) / chroma
    };
    let sat = chroma / (1. - (2. * light - 1.).abs());
    [(sector / 6.).rem_euclid(1.), sat.min(1.), light]
}

pub fn rgb([hue, sat, light]: [f64; 3]) -> [f64; 4] {
    let chroma = (1. - (2. * light - 1.).abs()) * sat;
    let [r, g, b] = [0., 2. / 3., 1. / 3.].map(|offset| {
        let v = ((hue + offset).rem_euclid(1.) * 6. - 3.).abs() - 1.;
        light + (v.clamp(0., 1.) - 0.5) * chroma
    });
    [r, g, b, 1.]
}

/// The colour of a wheel by hue (degrees) and amount: only how far apart its
/// channels are counts.
pub fn wheel_color(hue: f64, amount: f64) -> [f64; 4] {
    if amount == 0. && hue == 0. {
        return NEUTRAL;
    }
    let pure = rgb([hue / 360., 1., 0.5]);
    let [r, g, b, _] = pure.map(|v| 1. - amount.max(NO_AMOUNT) * (1. - v));
    [r, g, b, 1.]
}

/// Hue (degrees) and amount of a wheel's colour.
pub fn wheel(color: [f64; 4]) -> [f64; 2] {
    let [r, g, b, _] = color;
    let amount = r.max(g).max(b) - r.min(g).min(b);
    let amount = if amount < 2. * NO_AMOUNT { 0. } else { amount };
    [hsl(color)[0] * 360., amount]
}

fn straight(a: f64, b: f64, way: f64) -> f64 {
    a + (b - a) * way
}

/// Around the circle, of which `whole` is once: the short way.
fn around(a: f64, b: f64, way: f64, whole: f64) -> f64 {
    let turn = b - a;
    a + (turn - whole * (turn / whole).round()) * way
}

fn colors(a: &Value, b: &Value, f: impl Fn([f64; 4], [f64; 4]) -> [f64; 4]) -> Option<Value> {
    match (a, b) {
        (Value::Color(a), Value::Color(b)) => Some(Value::Color(f(*a, *b))),
        _ => None,
    }
}

type Between = fn(&Value, &Value, f64) -> Option<Value>;

/// How parameter `id` is `way` (0 to 1) of the way from one keyframe to the next, where that is
/// not as another number or colour (AE 26.2.1).
pub fn between(id: u32) -> Option<Between> {
    match id {
        1001..=1005 | 1016 => Some(|a, b, way| {
            colors(a, b, |a, b| {
                let ([a, less], [b, more]) = (wheel(a), wheel(b));
                wheel_color(around(a, b, way, 360.), straight(less, more, way))
            })
        }),
        70 => Some(|a, b, way| {
            colors(a, b, |a, b| {
                let (a, b) = (hsl(a), hsl(b));
                let [sat, light] = [1, 2].map(|i| straight(a[i], b[i], way));
                rgb([around(a[0], b[0], way, 1.), sat, light])
            })
        }),
        // Beside a wheel or the key, as part of the same data: they go as it does.
        1006..=1009 | 1013..=1015 => {
            Some(|a, b, way| Some(Value::Float(straight(a.as_f64()?, b.as_f64()?, way))))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hue and amount After Effects 26.2.1 has between two keyframes.
    #[test]
    fn a_wheel_turns_the_short_way() {
        let go = between(1003).unwrap();
        for ([hue, amount], to, way, ae) in [
            ([30., 0.4], [330., 0.8], 0.24, [15.6, 0.496]),
            ([30., 0.4], [330., 0.8], 0.76, [344.4, 0.704]),
            ([200., 0.2], [250., 0.6], 0.52, [226., 0.408]),
            ([0., 0.], [200., 0.5], 0.24, [321.6, 0.12]),
            // (One that is not moved, but has a hue.)
            ([10., 0.], [120., 0.5], 0.24, [36.4, 0.12]),
        ] {
            let color = |[hue, amount]: [f64; 2]| Value::Color(wheel_color(hue, amount));
            let Some(Value::Color(got)) = go(&color([hue, amount]), &color(to), way) else {
                panic!("a colour");
            };
            let got = wheel(got);
            let near = |i: usize| (got[i] - ae[i]).abs() < 1e-4;
            assert!(near(0) && near(1), "{got:?}, not {ae:?}");
        }
        assert_eq!(wheel_color(0., 0.), NEUTRAL);
        assert_eq!(wheel(wheel_color(10., 0.))[1], 0.);
    }

    #[test]
    fn the_key_turns_the_short_way_too() {
        let color = |v| Value::Color(rgb(v));
        let (a, b) = (color([0.05, 0.5, 0.4]), color([0.95, 0.8, 0.6]));
        let Some(Value::Color(got)) = between(70).unwrap()(&a, &b, 0.52) else {
            panic!("a colour");
        };
        let ae = [0.998, 0.656, 0.504];
        let got = hsl(got);
        assert!(
            got.iter().zip(ae).all(|(a, b)| (a - b).abs() < 1e-6),
            "{got:?}"
        );
    }
}
