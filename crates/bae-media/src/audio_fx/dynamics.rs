use super::Processor;

fn smoothing(milliseconds: f64, rate: u32) -> f64 {
    if milliseconds <= 0. {
        0.
    } else {
        (-1000. / (milliseconds * f64::from(rate))).exp()
    }
}

#[derive(Default)]
pub(super) struct Compressor {
    level: [f64; 2],
    gain: [f64; 2],
    threshold: f64,
    inverse_width: f64,
    slope: f64,
    attack: f64,
    release: f64,
    auto: bool,
    drive: f64,
    limit: f64,
}

impl Processor for Compressor {
    fn update(&mut self, p: &[f64], rate: u32) {
        self.threshold = 10_f64.powf(p[0] / 20.);
        self.slope = 1. - 1. / p[1].max(0.4);
        // AE specifies the width as attenuation. In particular zero dB
        // selects a full unit of linear amplitude, not a hard knee.
        self.inverse_width = 10_f64.powf(p[2] / 20.);
        self.attack = smoothing(p[3], rate);
        self.release = smoothing(p[4], rate);
        self.auto = p[5] >= 0.5;
        self.limit = 10_f64.powf(p[7] / 20.);
        self.drive = 10_f64.powf(p[6] / 20.) / self.limit;
    }

    fn apply(&mut self, mut frame: [f32; 2], _: &[f64], rate: u32) -> [f32; 2] {
        for (c, sample) in frame.iter_mut().enumerate() {
            let input = f64::from(*sample);
            let peak = input.abs();
            let drop = self.level[c] - peak;
            let coefficient = if drop <= 0. {
                self.attack
            } else if self.auto {
                // In the measured release ramp a drop of 0.3 or more
                // releases in 10 ms, tending to 500 ms as the gap closes.
                let ms = (500. - (490. / 0.3) * drop).max(10.);
                let n = ms * (f64::from(rate) * 0.001);
                // [2/2] Pade approximation of exp(-1/n). At 8 kHz and
                // above n >= 80, so the absolute error is below 5e-13.
                if n >= 80. {
                    1. - (12. * n) / (12. * n * n + 6. * n + 1.)
                } else {
                    smoothing(ms, rate)
                }
            } else {
                self.release
            };
            let level = peak + drop * coefficient;
            self.level[c] = level;
            let over = level - self.threshold;
            // Keep the measured jump at the upper edge. The inner branch
            // sets the gain directly, the outer one compresses the excess.
            let position = over * self.inverse_width;
            let reduction = if position > 0.5 {
                over / level
            } else {
                (position + 0.5).max(0.).powi(2)
            };
            let target = 1. - self.slope * reduction;
            self.gain[c] += 0.1 * (target - self.gain[c]);
            // tanh(x) via a single exponential, bounded even at high makeup.
            let x = self.drive * input * self.gain[c];
            *sample = (self.limit * (1. - 2. / ((2. * x).exp() + 1.))) as f32;
        }
        frame
    }
}

#[derive(Default)]
pub(super) struct Gate {
    gain: f64,
    hold: u32,
    threshold: f32,
    attack: f64,
    release: f64,
    hold_samples: u32,
}
impl Processor for Gate {
    fn update(&mut self, p: &[f64], rate: u32) {
        self.threshold = 10_f32.powf(p[0] as f32 / 20.);
        self.attack = smoothing(p[1], rate);
        self.hold_samples = (p[2] * f64::from(rate) * 0.001).round() as u32;
        self.release = smoothing(p[3], rate);
    }
    fn apply(&mut self, frame: [f32; 2], _: &[f64], _: u32) -> [f32; 2] {
        let above = frame[0].abs().max(frame[1].abs()) >= self.threshold;
        let open = above || self.hold > 0;
        self.hold = if above {
            self.hold_samples
        } else {
            self.hold.saturating_sub(1)
        };
        self.gain = if open {
            1. + (self.gain - 1.) * self.attack
        } else {
            self.gain * self.release
        };
        frame.map(|v| v * self.gain as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compressor_has_independent_envelopes_and_soft_limit() {
        let p = [-16., 3., 15., 0., 440., 0., 0., -1.];
        let mut compressor = Compressor::default();
        compressor.update(&p, 48000);
        let limit = 10_f32.powf(-1. / 20.);
        let first = compressor.apply([0.5, 0.02], &p, 48000);
        assert!((first[1] - limit * (0.002 / limit).tanh()).abs() < 1e-6);
        for _ in 0..256 {
            compressor.apply([0.5, 0.02], &p, 48000);
        }
        let [l, r] = compressor.apply([0.5, 0.02], &p, 48000);
        let threshold = 10_f32.powf(-16. / 20.);
        let above = threshold + (0.5 - threshold) / 3.;
        assert!((l - limit * (above / limit).tanh()).abs() < 1e-6);
        assert!((r - limit * (0.02 / limit).tanh()).abs() < 1e-6);
    }

    #[test]
    fn gate_hold() {
        let mut gate = Gate::default();
        let p = [-20., 0., 2., 5.];
        gate.update(&p, 1000);
        assert_eq!(gate.apply([1.; 2], &p, 1000), [1.; 2]);
        for _ in 0..2 {
            assert_eq!(gate.apply([0.05; 2], &p, 1000), [0.05; 2]);
        }
        assert!(gate.apply([0.05; 2], &p, 1000)[0] < 0.05);
    }
}
