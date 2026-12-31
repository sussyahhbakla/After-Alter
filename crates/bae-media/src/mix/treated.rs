//! A layer whose sound needs block processing. AE (26.2.1) gives a plug-in one second of
//! the composition at a time, cut to where the layer is, in the layer's own time: the sound is
//! stretched afterwards. The parameters are the ones at the beginning of that second.

use std::sync::mpsc::{Receiver, sync_channel};

use bae_anim::LayerTiming;
use bae_model::Time;

use super::{Input, Sinc};
use crate::MediaError;
use crate::audio::sample_to_time;
use crate::audio_fx::outside::SoundBlock;
use crate::audio_fx::{Rack, Step};

/// Some of the sound there is after a step, in samples of the layer.
#[derive(Default)]
struct Kept {
    first: i64,
    data: Vec<f32>,
}

impl Kept {
    fn end(&self) -> i64 {
        self.first + self.data.len() as i64 / 2
    }

    fn get(&self, start: i64, count: i64) -> &[f32] {
        let from = (start - self.first) as usize * 2;
        &self.data[from..from + count as usize * 2]
    }

    /// Nothing from before `start` is needed any more but a second.
    fn forget(&mut self, start: i64, rate: u32) {
        let old = (start - i64::from(rate)).min(self.end()) - self.first;
        // (Not for a few samples.)
        if old > i64::from(rate) * 2 {
            self.data.drain(..old as usize * 2);
            self.first += old;
        }
    }
}

/// The layer's own sound, and the steps.
pub(super) struct Engine {
    pub input: Input,
    kernel: Option<Sinc>,
    steps: Vec<(Step, Kept)>,
    rate: u32,
    /// Where the layer ends, in its own time.
    total: i64,
    timing: LayerTiming,
}

impl Engine {
    /// The sound before the first step, at the mix's rate.
    fn source(&mut self, start: i64, count: i64) -> Result<Vec<f32>, MediaError> {
        let native = self.input.rate(self.rate);
        let step = native / f64::from(self.rate);
        let aligned = (step - 1.0).abs() < 1e-9;
        if !aligned && self.kernel.is_none() {
            self.kernel = Some(Sinc::new((1.0 / step).min(1.0)));
        }
        let kernel = self.kernel.as_ref().filter(|_| !aligned);
        let reach = kernel.map_or(0, Sinc::reach) as i64;
        let head = start as f64 * step;
        let base = (head.floor() as i64 - reach).max(0);
        let last = (head + count as f64 * step).ceil() as i64 + reach + 1;
        let channels = self.input.channels();
        let data = match last > base {
            true => self
                .input
                .read(base as u64, (last - base) as u64, self.rate)?,
            false => &[][..],
        };
        let frames = data.len() / channels.max(1);
        let mut out = Vec::with_capacity(count as usize * 2);
        for i in 0..count {
            let at = head + i as f64 * step - base as f64;
            let sample = if frames == 0 || at < -1e-5 || at >= frames as f64 {
                [0.0; 2]
            } else if let Some(kernel) = kernel {
                kernel.sample(data, channels, at.max(0.0))
            } else {
                let frame = (at.round() as usize).min(frames - 1) * channels;
                [data[frame], data[frame + 1.min(channels - 1)]]
            };
            out.extend(sample);
        }
        Ok(out)
    }

    /// What `count` samples from `start` on sound like after the first `steps` steps.
    fn after(&mut self, steps: usize, start: i64, count: i64) -> Result<Vec<f32>, MediaError> {
        let Some(at) = steps.checked_sub(1) else {
            return self.source(start, count);
        };
        let kept = &self.steps[at].1;
        let goes_on = (kept.first..=kept.end()).contains(&start);
        let from = if goes_on { kept.end() } else { start };
        let new = start + count - from;
        let made = match new > 0 {
            true => self.step(at, from, new)?,
            false => Vec::new(),
        };
        let kept = &mut self.steps[at].1;
        if goes_on {
            kept.data.extend(made);
        } else {
            *kept = Kept {
                first: start,
                data: made,
            };
        }
        let out = kept.get(start, count).to_vec();
        kept.forget(start, self.rate);
        Ok(out)
    }

    fn step(&mut self, at: usize, start: i64, count: i64) -> Result<Vec<f32>, MediaError> {
        let rate = self.rate;
        let time = |i: i64| sample_to_time(start + i, rate);
        // (Taken out: what comes before it is asked for meanwhile.)
        let mut step = std::mem::replace(&mut self.steps[at].0, Step::Own(Rack::default()));
        let mut failed = None;
        let out = match &mut step {
            Step::Own(rack) => self.after(at, start, count).map(|mut data| {
                rack.begin(start, start + count, rate, (time(0).as_seconds(), 1.0));
                for (i, frame) in data.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                    *frame = rack.process(*frame, rate, || time(i as i64));
                }
                data
            }),
            Step::Block { failed: true, .. } => self.after(at, start, count),
            Step::Block {
                effect,
                failed: fails,
            } => {
                let block = SoundBlock {
                    start,
                    count,
                    total: self.total,
                    rate,
                };
                let mut before = |start: i64, count: i64| {
                    let heard = self.after(at, start, count);
                    heard.unwrap_or_else(|e| {
                        failed.get_or_insert(e);
                        vec![0.0; count.max(0) as usize * 2]
                    })
                };
                match effect.render(block, &mut before) {
                    Ok(mut data) => {
                        data.resize(count as usize * 2, 0.0);
                        Ok(data)
                    }
                    Err(error) => {
                        tracing::warn!(%error, "an effect on sound is left out");
                        *fails = true;
                        self.after(at, start, count)
                    }
                }
            }
        };
        self.steps[at].0 = step;
        match failed {
            Some(e) => Err(e),
            None => out,
        }
    }

    /// The stretch around `sample` that is rendered at once: a second of the composition.
    fn block(&self, sample: i64) -> (i64, i64) {
        let rate = f64::from(self.rate);
        let layer = |second: f64| {
            let time = self.timing.layer_time(Time::from_seconds(second));
            (time.as_seconds() * rate).round() as i64
        };
        // Where the layer's own time is in the composition's.
        let origin = self.timing.start_time.as_seconds();
        let speed = layer(origin + 1.0) as f64 / rate;
        let (first, end) = if speed.is_finite() && speed > 0.0 {
            let second = (origin + sample as f64 / rate / speed + 1e-9).floor();
            let (mut a, mut b) = (layer(second), layer(second + 1.0));
            if sample >= b {
                (a, b) = (b, layer(second + 2.0));
            } else if sample < a {
                (a, b) = (layer(second - 1.0), a);
            }
            (a, b)
        } else {
            let second = sample.div_euclid(i64::from(self.rate));
            let first = second * i64::from(self.rate);
            (first, first + i64::from(self.rate))
        };
        (first.max(0), end.max(first.max(0) + 1))
    }
}

/// The engine back from its thread, with what it made from this sample on.
type Ahead = (Engine, i64, Result<Vec<f32>, MediaError>);

/// [`Engine`], and what it made.
pub(super) struct Treated {
    /// `None`: it is at work ([`Self::ahead`]).
    engine: Option<Engine>,
    /// Where the layer begins and ends, in its own time.
    range: (Time, Time),
    timing: LayerTiming,
    /// Left, right … from sample `first` on.
    ready: Kept,
    rate: u32,
    /// The next second is made while this one plays.
    pub live: bool,
    ahead: Option<Receiver<Ahead>>,
    /// Of the sound and the steps, as they were read.
    content: u64,
    out: Vec<f32>,
}

impl Treated {
    /// `range`: of the layer's own time.
    pub fn new(
        input: Input,
        steps: Vec<Step>,
        range: (Time, Time),
        timing: LayerTiming,
        steps_content: String,
    ) -> Self {
        use std::hash::{Hash as _, Hasher as _};
        let mut h = std::hash::DefaultHasher::new();
        steps_content.hash(&mut h);
        input.content(&mut h);
        Treated {
            engine: Some(Engine {
                input,
                kernel: None,
                steps: steps.into_iter().map(|s| (s, Kept::default())).collect(),
                rate: 0,
                total: 0,
                timing,
            }),
            range,
            timing,
            ready: Kept::default(),
            rate: 0,
            live: false,
            ahead: None,
            content: h.finish(),
            out: Vec::new(),
        }
    }

    /// For [`super::AudioMix::content`].
    pub fn content(&self, h: &mut std::hash::DefaultHasher) {
        use std::hash::Hash as _;
        (3, self.content).hash(h);
    }

    /// The layer's own sound, unless it is at work.
    pub fn input(&mut self) -> Option<&mut Input> {
        self.engine.as_mut().map(|e| &mut e.input)
    }

    /// The first and the last sample there are, at `rate`.
    fn ends(&self, rate: u32) -> (i64, i64) {
        let sample = |time: Time| (time.as_seconds() * f64::from(rate)).round() as i64;
        let (first, end) = (sample(self.range.0), sample(self.range.1));
        // (A layer that is stretched is read a little beyond its ends.)
        let second = self.timing.layer_time(Time::ONE_SECOND) - self.timing.layer_time(Time::ZERO);
        let beyond = if second == Time::ONE_SECOND { 0 } else { 4 };
        ((first - beyond).max(0), end + beyond)
    }

    fn at_home(&mut self) -> &mut Engine {
        if let Some(ahead) = self.ahead.take() {
            match ahead.recv() {
                Ok((engine, first, made)) => {
                    self.engine = Some(engine);
                    if let Ok(made) = made {
                        self.add(first, made);
                    }
                }
                Err(_) => tracing::error!("the thread of an effect on sound is gone"),
            }
        }
        self.engine.get_or_insert_with(|| Engine {
            input: Input::Silence,
            kernel: None,
            steps: Vec::new(),
            rate: 0,
            total: 0,
            timing: self.timing,
        })
    }

    fn add(&mut self, first: i64, made: Vec<f32>) {
        if first == self.ready.end() {
            self.ready.data.extend(made);
        } else {
            self.ready = Kept { first, data: made };
        }
    }

    /// Interleaved stereo from sample `start` of the layer on, silence where it is not.
    pub fn read(&mut self, start: u64, count: u64, rate: u32) -> Result<&[f32], MediaError> {
        let (first, end) = self.ends(rate);
        let (start, count) = (start as i64, count as i64);
        let (a, b) = (start.max(first), (start + count).min(end));
        self.out.clear();
        self.out.resize(count as usize * 2, 0.0);
        if a >= b {
            return Ok(&self.out);
        }
        let total = (self.range.1.as_seconds() * f64::from(rate)).round() as i64;
        if self.rate != rate {
            let engine = self.at_home();
            (engine.rate, engine.kernel, engine.total) = (rate, None, total);
            engine
                .steps
                .iter_mut()
                .for_each(|(_, kept)| *kept = Kept::default());
            self.ready = Kept::default();
            self.rate = rate;
        }
        if !(self.ready.first..=self.ready.end()).contains(&a) {
            // From the beginning of that second on.
            let (begins, _) = self.at_home().block(a);
            self.ready = Kept {
                first: begins.max(first),
                data: Vec::new(),
            };
        }
        while self.ready.end() < b {
            if self.ahead.is_some() {
                self.at_home();
                continue;
            }
            let from = self.ready.end();
            let engine = self.at_home();
            let to = engine.block(from).1.min(end);
            let made = engine.after(engine.steps.len(), from, to - from)?;
            self.add(from, made);
        }
        let from = (a - start) as usize * 2;
        let part = self.ready.get(a, b - a);
        self.out[from..from + part.len()].copy_from_slice(part);
        self.ready.forget(a, rate);
        self.look_ahead(end);
        Ok(&self.out)
    }

    /// Has the next second made while this one plays.
    fn look_ahead(&mut self, end: i64) {
        let from = self.ready.end();
        if !self.live || self.ahead.is_some() || from >= end {
            return;
        }
        let Some(mut engine) = self.engine.take() else {
            return;
        };
        let to = engine.block(from).1.min(end);
        let (send, receive) = sync_channel(1);
        let started = std::thread::Builder::new()
            .name("bae-audio-plugin".into())
            .spawn(move || {
                bae_platform::sound::raise_priority();
                let made = engine.after(engine.steps.len(), from, to - from);
                let _ = send.send((engine, from, made));
            });
        // (Without the thread it is gone; that is said when it is asked next.)
        if started.is_ok() {
            self.ahead = Some(receive);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::AudioMix;
    use super::*;
    use crate::audio_fx::outside::{Before, Found, SoundEffect, SoundEffects, set_sound_effects};
    use bae_model::{AuthorId, CommandRegistry, PrimPath, Stage, Value};
    use parking_lot::Mutex;
    use serde_json::json;
    use std::sync::Arc;

    const RATE: u32 = 48_000;

    /// "TEST Half" halves the sound, "TEST Early" halves it too and asks for a thousand
    /// samples more, "TEST Tone" makes a constant one, "TEST Broken" fails. What each was asked.
    struct Fake;

    static ASKED: Mutex<Vec<(String, SoundBlock)>> = Mutex::new(Vec::new());

    struct One(String);

    impl SoundEffect for One {
        fn render(&mut self, block: SoundBlock, before: Before<'_>) -> Result<Vec<f32>, String> {
            ASKED.lock().push((self.0.clone(), block));
            let extra = match self.0.as_str() {
                "TEST Early" => block.start.min(1000),
                "TEST Broken" => return Err("broken".into()),
                "TEST Tone" => return Ok(vec![0.25; block.count as usize * 2]),
                _ => 0,
            };
            let heard = before(block.start - extra, block.count + extra);
            assert_eq!(heard.len() as i64, (block.count + extra) * 2);
            Ok(heard[extra as usize * 2..]
                .iter()
                .map(|v| v / 2.0)
                .collect())
        }
    }

    impl SoundEffects for Fake {
        fn is_one(&self, match_name: &str) -> bool {
            match_name.starts_with("TEST ")
        }

        fn open(&self, stage: &Stage, effect: &PrimPath) -> Option<Found> {
            let name = stage
                .prim(effect)?
                .value("match_name")?
                .as_str()?
                .to_owned();
            self.is_one(&name).then(|| Found {
                makes_sound: name == "TEST Tone",
                content: name.clone(),
                effect: Box::new(One(name)),
            })
        }
    }

    struct Scene {
        stage: Stage,
        commands: CommandRegistry,
        _folder: tempfile::TempDir,
    }

    fn seconds(s: f64) -> Value {
        Value::Time(Time::from_seconds(s))
    }

    /// The sample a file of these scenes has at `i`.
    fn ramp(i: i64) -> f32 {
        (i % 3000) as f32 / 6000.0
    }

    impl Scene {
        /// A comp of three seconds with a layer: two seconds of a ramp at `rate`, and `effects`.
        fn new(rate: u32, effects: &[&str]) -> Self {
            set_sound_effects(Arc::new(Fake));
            let folder = tempfile::tempdir().unwrap();
            let file = folder.path().join("ramp.wav");
            let mut wav = crate::wav::WavWriter::create(&file, rate).unwrap();
            let samples: Vec<[f32; 2]> = (0..i64::from(rate) * 2)
                .map(|i| [ramp(i), -ramp(i)])
                .collect();
            wav.write(&samples).unwrap();
            wav.finish().unwrap();
            let mut s = Scene {
                stage: Stage::new(),
                commands: CommandRegistry::with_builtins(),
                _folder: folder,
            };
            for (path, kind) in [
                ("/main", "Comp"),
                ("/main/layers", "Folder"),
                ("/main/layers/clip", "Layer"),
                ("/main/layers/clip/effects", "Folder"),
                ("/item", "Asset"),
            ] {
                s.run("prim.create", json!({"path": path, "prim_type": kind}));
            }
            s.set("/main", "duration", seconds(3.0));
            s.set("/item", "kind", Value::Enum("footage".into()));
            s.set("/item", "has_audio", Value::Bool(true));
            let file = file.to_string_lossy().into_owned();
            s.set("/item", "file:original", Value::String(file));
            s.set("/item", "duration", seconds(2.0));
            let clip = "/main/layers/clip";
            s.set(clip, "kind", Value::Enum("footage".into()));
            let item = PrimPath::new("/item").unwrap();
            s.set(clip, "source", Value::PrimRef(item));
            for (i, name) in effects.iter().enumerate() {
                let path = format!("{clip}/effects/e{i}");
                s.run("prim.create", json!({"path": path, "prim_type": "Effect"}));
                s.set(&path, "match_name", Value::String((*name).into()));
            }
            s
        }

        fn run(&mut self, id: &str, params: serde_json::Value) {
            let user = AuthorId::new("user:test").unwrap();
            self.commands
                .execute(&mut self.stage, &user, id, params)
                .unwrap();
        }

        fn set(&mut self, path: &str, attr: &str, value: Value) {
            let params = json!({"path": path, "attr": attr, "value": value});
            self.run("attr.set", params);
        }

        fn mix(&self) -> AudioMix {
            AudioMix::from_stage(&self.stage, &PrimPath::new("/main").unwrap())
        }

        /// The left samples from `start` on, `block` at a time, and what was asked meanwhile.
        fn heard(&self, start: i64, count: usize, block: usize) -> (Vec<f32>, Vec<Asked>) {
            // (Tests run side by side.)
            static ONE: Mutex<()> = Mutex::new(());
            let _one = ONE.lock();
            ASKED.lock().clear();
            let mut mix = self.mix();
            let mut out = vec![[0.0; 2]; count];
            for (i, part) in out.chunks_mut(block).enumerate() {
                mix.render(start + (i * block) as i64, RATE, part).unwrap();
            }
            let asked = std::mem::take(&mut *ASKED.lock());
            let asked = asked.into_iter();
            let asked = asked.map(|(name, b)| (name, b.start, b.count, b.total));
            (out.iter().map(|s| s[0]).collect(), asked.collect())
        }
    }

    type Asked = (String, i64, i64, i64);

    fn asked(name: &str, start: i64, count: i64, total: i64) -> Asked {
        (name.into(), start, count, total)
    }

    /// A layer that begins half a second into the comp: its first half second, then a whole one
    /// (AE 26.2.1), whatever the size of what is mixed; and each of a plug-in's before BAE's own
    /// level.
    #[test]
    fn a_plug_in_gets_the_sound_by_seconds_of_the_comp() {
        let mut s = Scene::new(RATE, &["TEST Half"]);
        s.set("/main/layers/clip", "start_time", seconds(0.5));
        s.set("/main/layers/clip", "in_point", seconds(0.5));
        s.set("/main/layers/clip", "out_point", seconds(2.5));
        let (heard, blocks) = s.heard(0, 60_000, 512);
        assert_eq!(
            blocks,
            [
                asked("TEST Half", 0, 24_000, 96_000),
                asked("TEST Half", 24_000, 48_000, 96_000)
            ]
        );
        assert!(heard[..24_000].iter().all(|v| *v == 0.0));
        for (i, v) in heard[24_000..].iter().enumerate() {
            assert!((v - ramp(i as i64) / 2.0).abs() < 1e-4, "{i}: {v}");
        }
        // From the middle of a second on: that second is made from its beginning.
        let (later, blocks) = s.heard(50_000, 10_000, 1_000);
        assert_eq!(blocks, [asked("TEST Half", 24_000, 48_000, 96_000)]);
        assert_eq!(later, heard[50_000..]);
    }

    /// Two in a row, the second asking for sound from before its stretch: what the first one
    /// made already is not made again. A trimmed layer is only asked for where it is.
    #[test]
    fn plug_ins_go_one_after_the_other() {
        let mut s = Scene::new(RATE, &["TEST Half", "TEST Early"]);
        s.set("/main/layers/clip", "in_point", seconds(0.3));
        s.set("/main/layers/clip", "out_point", seconds(1.8));
        let (heard, blocks) = s.heard(0, 96_000, 4_096);
        assert_eq!(
            blocks,
            [
                asked("TEST Early", 14_400, 33_600, 86_400),
                asked("TEST Half", 13_400, 34_600, 86_400),
                asked("TEST Early", 48_000, 38_400, 86_400),
                asked("TEST Half", 48_000, 38_400, 86_400)
            ]
        );
        for (i, v) in heard.iter().enumerate() {
            let there = (14_400..86_400).contains(&i);
            let expected = if there { ramp(i as i64) / 4.0 } else { 0.0 };
            assert!((v - expected).abs() < 1e-4, "{i}: {v}");
        }
    }

    /// One that makes sound does so on a layer without any, one that fails is left out, and
    /// BAE's own effects keep their place in between.
    #[test]
    fn a_plug_in_may_make_the_sound_or_fail() {
        let mut s = Scene::new(RATE, &["TEST Half", "TEST Tone", "TEST Broken"]);
        s.set("/item", "has_audio", Value::Bool(false));
        let (heard, blocks) = s.heard(0, 60_000, 6_000);
        assert!(heard.iter().all(|v| *v == 0.25));
        assert_eq!(blocks.iter().filter(|b| b.0 == "TEST Broken").count(), 1);
        let content = s.mix().content();
        s.set(
            "/main/layers/clip/effects/e2",
            "enabled",
            Value::Bool(false),
        );
        assert_ne!(s.mix().content(), content);
        s.set(
            "/main/layers/clip/effects/e1",
            "enabled",
            Value::Bool(false),
        );
        assert!(s.mix().is_empty(), "nothing to halve");
    }

    /// Twice as slow: the plug-in has the layer's own second half as long, and the sound is
    /// stretched after it. A file of another rate comes at the mix's.
    #[test]
    fn a_layer_is_stretched_after_its_plug_ins() {
        let mut s = Scene::new(24_000, &["TEST Half"]);
        s.set("/main/layers/clip", "stretch", Value::Float(200.0));
        s.set("/main/layers/clip", "out_point", seconds(3.0));
        let (heard, blocks) = s.heard(0, 100_000, 10_000);
        assert_eq!(blocks[0], asked("TEST Half", 0, 24_000, 72_000));
        assert_eq!(blocks[1], asked("TEST Half", 24_000, 24_000, 72_000));
        // (The ramp's own slope, not where it jumps.)
        for i in [4_000, 5_000, 40_000, 50_000] {
            let expected = ramp(i / 4) / 2.0;
            let v = heard[i as usize];
            assert!((v - expected).abs() < 2e-3, "{i}: {v}, not {expected}");
        }
    }

    /// While it plays the next second is made ahead, and it sounds the same.
    #[test]
    fn it_is_made_ahead_while_it_plays() {
        let s = Scene::new(RATE, &["TEST Half"]);
        let (heard, _) = s.heard(0, 90_000, 512);
        let mut mix = s.mix();
        mix.prepare(RATE);
        let mut live = vec![[0.0; 2]; 90_000];
        mix.open_now(Time::ZERO, Time::from_seconds(2.0));
        for (i, part) in live.chunks_mut(512).enumerate() {
            mix.render((i * 512) as i64, RATE, part).unwrap();
        }
        let off = live
            .iter()
            .zip(&heard)
            .filter(|(a, b)| (a[0] - **b).abs() > 1e-4);
        assert_eq!(off.count(), 0);
    }
}
