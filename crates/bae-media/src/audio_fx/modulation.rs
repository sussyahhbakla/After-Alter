use super::Processor;
use super::outside::{Before, Found, SoundBlock, SoundEffect};
use bae_anim::Curve;
use std::f64::consts::TAU;

#[derive(Default)]
struct DelayLine {
    samples: Vec<[f32; 2]>,
    next: usize,
}
impl DelayLine {
    fn prepare(&mut self, rate: u32, seconds: f64) {
        self.samples
            .resize((f64::from(rate) * seconds).ceil() as usize + 2, [0.; 2]);
        self.samples.fill([0.; 2]);
        self.next = 0;
    }
    fn clear(&mut self) {
        self.samples.fill([0.; 2]);
        self.next = 0;
    }
    fn read(&self, delay: f64) -> [f32; 2] {
        let length = self.samples.len();
        let delay = delay.clamp(0., (length - 2) as f64);
        let whole = delay as usize;
        let near = if self.next >= whole {
            self.next - whole
        } else {
            self.next + length - whole
        };
        let far = if near == 0 { length - 1 } else { near - 1 };
        let weight = (delay - whole as f64) as f32;
        let a = self.samples[near];
        let b = self.samples[far];
        std::array::from_fn(|ch| a[ch] + (b[ch] - a[ch]) * weight)
    }
    fn advance(&mut self) {
        self.next += 1;
        if self.next == self.samples.len() {
            self.next = 0;
        }
    }
}

pub(super) const NAME: &str = "ADBE Aud Modulator";

pub(super) fn modulator(values: Vec<f64>, animated: Vec<(usize, Curve)>) -> Found {
    Found {
        content: format!("{NAME} {values:?} {animated:?}"),
        makes_sound: false,
        effect: Box::new(Modulator {
            values,
            animated,
            next: None,
            phase: 0.,
        }),
    }
}
struct Modulator {
    values: Vec<f64>,
    animated: Vec<(usize, Curve)>,
    next: Option<(i64, u32)>,
    phase: f64,
}

impl SoundEffect for Modulator {
    fn render(&mut self, block: SoundBlock, before: Before<'_>) -> Result<Vec<f32>, String> {
        // Pitch modulation reads on both sides of the current sample. Only the
        // ends of the layer are padded with silence, never a buffer boundary.
        let SoundBlock {
            start,
            count,
            total,
            rate,
        } = block;
        let reach = (i64::from(rate) + 49) / 50 + 1;
        let first = (start - reach).max(0);
        let end = (start + count + reach).min(total);
        let input = before(first, (end - first).max(0));
        let mut out = Vec::with_capacity(count as usize * 2);
        let mut at = start;
        while at < start + count {
            let tick = at - at.rem_euclid(32);
            for (index, curve) in &self.animated {
                if let Some(value) =
                    super::number(&curve.sample(crate::audio::sample_to_time(tick, rate)))
                {
                    self.values[*index] = value;
                }
            }
            let p = &self.values;
            let step = p[1] / f64::from(rate);
            if self.next != Some((at, rate)) {
                self.phase = (at as f64 * step).rem_euclid(1.);
            }
            let depth = p[2].clamp(0., 100.) * 0.0002 * f64::from(rate);
            let amp = p[3] * 0.005;
            let stop = (tick + 32).min(start + count);
            while at < stop {
                let (sine, cosine) = (TAU * self.phase).sin_cos();
                let osc = if p[0] as u32 == 2 {
                    4. * ((self.phase + 0.25).fract() - 0.5).abs() - 1.
                } else {
                    sine
                };
                let offset = osc * depth;
                let whole = offset.floor();
                let pos = (at - first + whole as i64) * 2;
                let weight = (offset - whole) as f32;
                let gain = (1. - amp * (1. - cosine)) as f32;
                for ch in 0..2 {
                    let i = pos + ch;
                    let a = input.get(i as usize).copied().unwrap_or(0.);
                    let b = input.get((i + 2) as usize).copied().unwrap_or(0.);
                    out.push((a + (b - a) * weight) * gain);
                }
                self.phase += step;
                if self.phase >= 1. {
                    self.phase -= 1.;
                }
                at += 1;
            }
            self.next = Some((at, rate));
        }
        Ok(out)
    }
}

#[derive(Default)]
pub(super) struct Chorus {
    line: DelayLine,
    phase: f64,
}
impl Processor for Chorus {
    fn prepare(&mut self, rate: u32, p: &[f64], animated: u32) {
        let separation = if animated & 1 != 0 { 500. } else { p[0] }.clamp(0., 500.);
        let voices = if animated & 2 != 0 { 32. } else { p[1] }
            .ceil()
            .clamp(0., 32.);
        self.line.prepare(rate, separation * (voices + 0.5) * 0.001);
    }
    fn clear_history(&mut self) -> bool {
        self.line.clear();
        true
    }
    fn seek(&mut self, t: f64, _: u32, _: f64, p: &[f64]) {
        self.phase = (t * p[2]).rem_euclid(1.);
    }
    fn apply(&mut self, frame: [f32; 2], p: &[f64], rate: u32) -> [f32; 2] {
        self.line.samples[self.line.next] = frame;
        let voices = p[1].clamp(0., 32.);
        let separation = p[0] * 0.001 * f64::from(rate);
        let stereo = p[6] >= 0.5;
        let wet = p[8] * 0.01 * if p[5] >= 0.5 { -1. } else { 1. };
        // Voices add at full level. A fractional voice fades in the next tap.
        let mut sum = [0.; 2];
        for i in 0..voices.ceil() as usize {
            let phase = self.phase + i as f64 * p[4] / 360.;
            let delay = separation * ((i + 1) as f64 + 0.005 * p[3] * (TAU * phase).sin());
            let tap = self.line.read(delay);
            let weight = (voices - i as f64).min(1.) as f32;
            for ch in 0..2 {
                if !stereo || i % 2 == ch {
                    sum[ch] += tap[ch] * weight;
                }
            }
        }
        let output =
            std::array::from_fn(|ch| frame[ch] * (p[7] * 0.01) as f32 + sum[ch] * wet as f32);
        self.phase = (self.phase + p[2] / f64::from(rate)).fract();
        self.line.advance();
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zero_depth_preserves_audio_and_full_tremolo_tracks_the_lfo() {
        let block = SoundBlock {
            start: 0,
            count: 4,
            total: 4,
            rate: 1000,
        };
        for (depth, expected) in [(0., [1.; 4]), (100., [1., 0.5, 0., 0.5])] {
            let mut fx = modulator(vec![1., 250., 0., depth], vec![]);
            let out = fx.effect.render(block, &mut |_, _| vec![1.; 8]).unwrap();
            for (sample, level) in out.as_chunks::<2>().0.iter().zip(expected) {
                assert!((sample[0] - level).abs() < 0.00001);
            }
        }
    }
    #[test]
    fn chorus_returns_delayed_impulse_in_phase_or_inverted() {
        for sign in [1., -1.] {
            let mut effect = Chorus::default();
            let p = [
                4.,
                1.,
                0.,
                0.,
                0.,
                if sign < 0. { 1. } else { 0. },
                0.,
                0.,
                100.,
            ];
            effect.prepare(1000, &p, 0);
            for i in 0..8 {
                let out = effect.apply(if i == 0 { [1., 0.] } else { [0.; 2] }, &p, 1000);
                assert_eq!(out, [if i == 4 { sign } else { 0. }, 0.]);
            }
        }
    }
}
