//! One persistent decoder per active playhead. Queue decoder-owned images,
//! not RGB copies. A seek invalidates both the queue and the in-flight read.
use super::reader::{Image, Reader};
use crate::{FrameRate, MediaError, VideoInfo, library::READ_AHEAD_SKIP};
use parking_lot::{Condvar, Mutex};
use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

struct State {
    head: Option<i64>,
    generation: u64,
    ready: VecDeque<Result<Image, MediaError>>,
    capacity: usize,
    /// The decoder holds two pictures more: fewer are made ahead, its surfaces are as many.
    uneven: bool,
    stop: bool,
}
impl State {
    fn lookahead(&self) -> usize {
        super::LOOKAHEAD - usize::from(self.uneven)
    }

    // An interrupt can reach the asynchronous worker after the caller
    // already received its picture. Never deliver that stale cancellation
    // to the next demand, even if the new picture is close to the cursor.
    fn continues(&self, index: i64, interrupted: bool) -> bool {
        !interrupted
            && self
                .head
                .is_some_and(|head| (0..=READ_AHEAD_SKIP).contains(&index.saturating_sub(head)))
    }
}

/// The decoding thread is gone (it could not start, or panicked): unlike a
/// read that was interrupted, the next one gets no further.
fn stopped() -> MediaError {
    MediaError::Platform {
        framework: "FFmpeg",
        message: "the decoder stopped".into(),
    }
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    cancel: Arc<AtomicBool>,
}
pub(super) struct Queue {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
    decoder: Option<Decoder>,
    count: Option<u64>,
}
/// Each picture belongs to the frame it is nearest to; a frame with none shows the one before,
/// one with several the last of them, whichever way the decoder got there (as Media Foundation's
/// reader has it).
struct Decoder {
    reader: Reader,
    /// The frame after the one that was asked for last: only that is read on to.
    next: Option<i64>,
    rate: FrameRate,
    /// Pictures are counted from here on: how much longer the first one is shown (writers put
    /// the sound encoder's delay there), in seconds.
    wait: f64,
    /// Some frames have no picture or several (recorded screens, telephones): the second one of
    /// a frame is looked for.
    uneven: bool,
    /// The last picture that is due, and one that was read and is not. The decoder's surfaces are
    /// few: that one is in the queue or with its reader as well, but where the frames are uneven,
    /// and there the queue is shorter ([`State::uneven`]).
    last: Option<(i64, Image)>,
    ahead: Option<(i64, Image)>,
    /// `last` is the last one of the movie: it stays.
    ended: bool,
    /// The stream is to be one without times.
    #[cfg(test)]
    timeless: bool,
}
impl Decoder {
    /// Rates as the file has them: its pictures by its length, and the one that fits them all.
    fn new(reader: Reader, rate: FrameRate, wait: f64) -> Self {
        let stream = reader.stream();
        let even = |of: f64| (rate.as_f64() / of - 1.0).abs() < 1e-3;
        Self {
            uneven: stream.guessed.valid() && !even(stream.guessed.seconds()),
            reader,
            next: Some(0),
            rate,
            wait,
            last: None,
            ahead: None,
            ended: false,
            #[cfg(test)]
            timeless: false,
        }
    }
    /// The picture at frame `index`, and whether one was decoded for it.
    fn advance(&mut self, index: i64) -> Result<(Image, bool), MediaError> {
        let decoded = match self.next.take() == Some(index) {
            true => self.read_on(index)?,
            false => self.jump(index)?,
        };
        self.next = index.checked_add(1);
        match self.last.as_ref().or(self.ahead.as_ref()) {
            Some((_, image)) => Ok((image.again()?, decoded)),
            None => Err(MediaError::decode(&self.reader.path, "end of video")),
        }
    }
    /// Reads to `index` from the keyframe before it. The files are searched by the times at which
    /// pictures are decoded: the one that is found can be shown later than `index`, and then it is
    /// looked for farther back.
    fn jump(&mut self, index: i64) -> Result<bool, MediaError> {
        let mut back = 0;
        loop {
            let from = (index - back).max(0);
            (self.last, self.ahead, self.ended) = (None, None, false);
            self.reader
                .seek(from as f64 * self.frame_seconds() + self.wait)?;
            let decoded = self.read_on(index)?;
            if self.last.is_some() || from == 0 {
                return Ok(decoded);
            }
            back = (back * 4).max(8);
        }
    }
    /// Reads until `last` is what frame `index` shows; whether a picture was decoded for it.
    fn read_on(&mut self, index: i64) -> Result<bool, MediaError> {
        if let Some((frame, image)) = self.ahead.take_if(|(frame, _)| *frame <= index) {
            self.last = Some((frame, image));
        }
        let due = |last: &Option<(i64, Image)>| last.as_ref().is_some_and(|(at, _)| *at == index);
        let mut decoded = false;
        while !self.ended && self.ahead.is_none() && (self.uneven || !due(&self.last)) {
            if !self.reader.next()? {
                self.ended = true;
                break;
            }
            decoded = true;
            let seconds = self.reader.seconds().map(|at| match at >= 0.0 {
                true => (at - self.wait).max(0.0),
                false => at,
            });
            #[cfg(test)]
            let seconds = seconds.filter(|_| !self.timeless);
            let frame = match seconds {
                Some(at) => (at / self.frame_seconds()).round() as i64,
                // (A stream without times: one after the other.)
                None => self.last.as_ref().map_or(index, |(before, _)| before + 1),
            };
            let image = self.reader.take_image()?;
            if frame > index {
                // (A movie whose header does not tell. After a jump it can be the keyframe alone.)
                self.uneven |= self.last.is_some();
                self.ahead = Some((frame, image));
            } else {
                self.last = Some((frame, image));
            }
        }
        Ok(decoded)
    }
    fn frame_seconds(&self) -> f64 {
        self.rate.den as f64 / self.rate.num as f64
    }
    /// Frame `index` by a new reader that does without the graphics card.
    fn in_software(&mut self, index: i64) -> Result<Image, MediaError> {
        let path = &self.reader.path;
        let reader = Reader::open(path, 0, false, self.reader.cancel.clone())?;
        *self = Self::new(reader, self.rate, self.wait);
        self.advance(index).map(|(image, _)| image)
    }
    fn read(&mut self, index: i64) -> Result<Image, MediaError> {
        let _timer = crate::timing::Timed::new(crate::timing::Stage::Decode);
        let sequential = self.next == Some(index) && index > 0;
        let start = std::time::Instant::now();
        match self.advance(index) {
            Err(MediaError::Canceled) => Err(MediaError::Canceled),
            Err(_) if self.reader.hardware => self.in_software(index),
            Ok((image, decoded)) => {
                if sequential && decoded {
                    super::admission::observe(
                        self.reader.params(),
                        self.reader.hardware,
                        start.elapsed(),
                    );
                }
                Ok(image)
            }
            Err(error) => Err(error),
        }
    }
    fn run(mut self, shared: &Shared, count: Option<u64>) {
        let mut state = shared.state.lock();
        loop {
            if state.stop {
                return;
            }
            let target = state
                .head
                .and_then(|n| n.checked_add(state.ready.len() as i64));
            let Some(index) = target.filter(|n| {
                state.ready.len() < state.capacity
                    && !state.ready.back().is_some_and(Result::is_err)
                    && count.is_none_or(|len| (*n as u64) < len)
            }) else {
                shared.wake.wait(&mut state);
                continue;
            };
            let generation = state.generation;
            shared.cancel.store(false, Ordering::Release);
            drop(state);
            let frame = self.read(index);
            state = shared.state.lock();
            state.uneven = self.uneven;
            state.capacity = state.capacity.min(state.lookahead());
            if state.generation == generation && !state.stop {
                state.ready.push_back(frame);
                shared.wake.notify_one();
            } else {
                self.next = None;
            }
        }
    }
}

impl Queue {
    pub fn new(reader: Reader, video: &VideoInfo, wait: f64) -> Self {
        let cancel = reader.cancel.clone();
        let decoder = Decoder::new(reader, video.frame_rate.unwrap(), wait);
        Self {
            shared: Arc::new(Shared {
                state: Mutex::new(State {
                    head: None,
                    generation: 0,
                    ready: VecDeque::new(),
                    capacity: 1,
                    uneven: decoder.uneven,
                    stop: false,
                }),
                wake: Condvar::new(),
                cancel,
            }),
            worker: None,
            decoder: Some(decoder),
            count: video.frame_count,
        }
    }
    pub fn cancel(&self) -> Arc<AtomicBool> {
        self.shared.cancel.clone()
    }
    pub fn get(&mut self, index: i64) -> Result<Image, MediaError> {
        if let Some(decoder) = self.decoder.take() {
            let shared = self.shared.clone();
            let count = self.count;
            self.worker = Some(
                std::thread::Builder::new()
                    .name("bae-video-decode".into())
                    .spawn(move || {
                        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            decoder.run(&shared, count)
                        }));
                        if result.is_err() {
                            shared.state.lock().stop = true;
                            shared.wake.notify_all();
                        }
                    })
                    .map_err(|e| MediaError::Unsupported(e.to_string()))?,
            );
        }
        if self.worker.is_none() {
            return Err(stopped());
        }
        let mut state = self.shared.state.lock();
        // A late presentation may skip a few frames. Consume the queued
        // pictures (including the in-flight one) instead of flushing every
        // playhead and decoding its GOP again. A seek still cancels now.
        let continuing = state.continues(index, self.shared.cancel.load(Ordering::Acquire));
        if !continuing {
            self.shared.cancel.store(true, Ordering::Release);
            state.generation = state.generation.wrapping_add(1);
            state.ready.clear();
            state.head = Some(index);
            state.capacity = 1;
        } else {
            state.capacity = state.lookahead();
        }
        loop {
            self.shared.wake.notify_one();
            while state.ready.is_empty() && !state.stop {
                self.shared.wake.wait(&mut state);
            }
            let frame = state.ready.pop_front().ok_or_else(stopped)?;
            if frame.is_err() {
                state.head = None;
                return frame;
            }
            let current = state.head.expect("queued picture has a frame index");
            state.head = current.checked_add(1);
            if current == index {
                // One random request alone does not establish playback.
                if !continuing {
                    state.capacity = 0;
                }
                self.shared.wake.notify_one();
                return frame;
            }
        }
    }
}
impl Drop for Queue {
    fn drop(&mut self) {
        self.shared.state.lock().stop = true;
        self.shared.cancel.store(true, Ordering::Release);
        self.shared.wake.notify_all();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decoder_budget_queue_skips_nearby_frames_but_not_across_interrupts() {
        let state = State {
            head: Some(10),
            generation: 1,
            ready: VecDeque::new(),
            capacity: super::super::LOOKAHEAD,
            uneven: false,
            stop: false,
        };
        assert!(state.continues(10, false));
        assert!(state.continues(13, false));
        assert!(!state.continues(10, true));
        assert!(!state.continues(13, true));
        assert!(!state.continues(9, false));
        assert!(!state.continues(19, false));
    }

    fn opened(name: &str) -> Decoder {
        assert!(super::super::installed());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let cancel = Arc::new(AtomicBool::new(false));
        let reader = Reader::open(&path.join(name), 0, false, cancel).unwrap();
        let rate = reader.stream().rate;
        Decoder::new(
            reader,
            FrameRate::new(rate.num as u32, rate.den as u32),
            0.0,
        )
    }

    /// Pictures that come without a time are a frame each: looking for a second one of a frame
    /// ends with the next picture, not with the movie.
    #[test]
    #[cfg_attr(
        not(all(target_os = "linux", feature = "movie-tests")),
        ignore = "needs the decoder component in a BAE_HOME of its own"
    )]
    fn pictures_without_times_follow_one_another() {
        for uneven in [false, true] {
            let mut decoder = opened("h264-192x128.mp4");
            (decoder.uneven, decoder.timeless) = (uneven, true);
            for index in 0..47 {
                decoder.advance(index).unwrap();
                assert_eq!(decoder.last.as_ref().unwrap().0, index, "uneven: {uneven}");
                assert!(!decoder.ended, "uneven: {uneven}, {index}");
            }
        }
    }

    /// Without the graphics card it goes on where it was, not at the start.
    #[test]
    #[cfg_attr(
        not(all(target_os = "linux", feature = "movie-tests")),
        ignore = "needs the decoder component in a BAE_HOME of its own"
    )]
    fn software_goes_on_at_the_frame_that_failed() {
        let mut decoder = opened("h264-192x128.mp4");
        for index in 0..30 {
            decoder.advance(index).unwrap();
        }
        decoder.in_software(30).unwrap();
        assert_eq!(decoder.last.as_ref().unwrap().0, 30);
        decoder.advance(31).unwrap();
        assert_eq!(decoder.last.as_ref().unwrap().0, 31);
    }
}
