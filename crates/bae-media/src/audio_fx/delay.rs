use super::Processor;

#[derive(Default)]
pub(super) struct Main {
    ring: Vec<[f32; 2]>,
    index: usize,
    delay: usize,
    amount: f32,
    feedback: f32,
    dry: f32,
    wet: f32,
}
impl Processor for Main {
    /// Five seconds of history, allocated once per rate (not on a seek).
    fn prepare(&mut self, rate: u32, p: &[f64], _: u32) {
        self.update(p, rate);
        self.ring = vec![[0.0; 2]; rate as usize * 5 + 2];
        self.index = 0;
    }
    fn clear_history(&mut self) -> bool {
        self.ring.fill([0.0; 2]);
        self.index = 0;
        true
    }
    fn update(&mut self, p: &[f64], rate: u32) {
        // The current sample counts as the first slot of the delay.
        let slots = (p[0].clamp(0.0, 5000.0) * f64::from(rate) * 0.001).round() as usize;
        self.delay = slots.saturating_sub(1);
        self.amount = (p[1] * 0.01) as f32;
        self.feedback = (p[2] * 0.01) as f32;
        self.dry = (p[3] * 0.01) as f32;
        self.wet = (p[4] * 0.01) as f32;
    }
    fn apply(&mut self, frame: [f32; 2], _: &[f64], _: u32) -> [f32; 2] {
        let delay = self.delay.max(1);
        let past = if self.index >= delay {
            self.index
        } else {
            self.index + self.ring.len()
        };
        let prev = self.ring[past - delay];
        let mut output = [0.; 2];
        for ch in 0..2 {
            let input = frame[ch];
            let feedback = self.feedback * prev[ch];
            // With no delay the tap is heard immediately and the sum feeds the next sample.
            let (echo, stored) = if self.delay == 0 {
                let tap = self.amount * input + feedback;
                (tap, input + tap)
            } else {
                (
                    self.amount * prev[ch],
                    (self.amount + self.feedback) * input + feedback,
                )
            };
            self.ring[self.index][ch] = stored.clamp(-64., 64.);
            output[ch] = input * self.dry + echo * self.wet;
        }
        self.index += 1;
        if self.index == self.ring.len() {
            self.index = 0;
        }
        output
    }
}
#[test]
fn impulse_and_feedback_arrive_at_the_requested_samples() {
    let mut delay = Main::default();
    let p = [10.0, 100.0, 50.0, 0.0, 100.0];
    delay.prepare(1000, &p, 0);
    for n in 0..22 {
        let out = delay.apply(if n == 0 { [1.0, 0.0] } else { [0.0; 2] }, &p, 1000);
        assert_eq!(
            out,
            [
                match n {
                    9 => 1.5,
                    18 => 0.75,
                    _ => 0.0,
                },
                0.0
            ]
        );
    }
}
