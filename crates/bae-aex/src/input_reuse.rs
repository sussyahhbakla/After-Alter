//! A plug-in's input that is already in its runner's frame memory.
//!
//! Dragging a parameter renders the same frame again and again: the layer
//! before the effect does not change, and converting it into the frame
//! memory every time is wasted (up to a few milliseconds a frame at 4K). It
//! is converted again only when anything about it changed: the picture, the
//! runner process, the memory, where it lies in it, its depth, size or
//! alpha.
//!
//! Plug-ins read their input; one that says it writes it
//! (`PF_OutFlag_I_WRITE_INPUT_BUFFER`) always gets it written. Whether one
//! that does not say so wrote it all the same is checked after every frame
//! on rows spread over the input; one seen doing so gets its input written
//! every frame from then on.

use bae_aex_host::ipc::Depth;
use bae_render::ImageAlpha;

/// Everything that makes the input in the frame memory the one a frame asks
/// for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct InputKey {
    /// The picture ([`bae_render::GpuImage::content_key`]).
    pub content: u64,
    /// The runner process.
    pub runner: u32,
    /// Its frame memory ([`bae_aex_host::ipc::FrameMemory::id`]).
    pub memory: u64,
    /// Where the input lies in it.
    pub at: (usize, usize),
    pub depth: Depth,
    pub size: [u32; 2],
    pub alpha: ImageAlpha,
    pub hidden_colors: bool,
    /// The texel of it that comes first.
    pub from: [i32; 2],
}

/// The input last put into a runner's frame memory, and what its sampled
/// rows held then.
#[derive(Default)]
pub(crate) struct LastInput {
    held: Option<(InputKey, u64)>,
    // Other times of the same layer, in frame memory order. No pixels kept.
    times: Vec<(InputKey, u64)>,
}

impl LastInput {
    /// Whether the frame memory still holds `key`'s input.
    pub fn holds(&self, key: &InputKey) -> bool {
        self.sample_for(key).is_some()
    }

    /// Reused regions were already checked after the previous render.
    pub fn sample_for(&self, key: &InputKey) -> Option<u64> {
        let (held, sample) = if key.at.0 == 0 {
            self.held?
        } else {
            let i = self
                .times
                .binary_search_by_key(&key.at, |(k, _)| k.at)
                .ok()?;
            self.times[i]
        };
        (held == *key).then_some(sample)
    }

    /// Something else used the frame memory, or the runner changed.
    pub fn forget(&mut self) {
        self.held = None;
        self.times.clear();
    }

    /// The frame memory now holds `key`'s input; `sample` of it.
    pub fn hold(&mut self, key: InputKey, sample: u64) {
        if key.at.0 == 0 {
            self.held = Some((key, sample));
        } else {
            self.times.push((key, sample));
        }
    }

    /// Keep a sliding window of equal-sized pictures at their previous
    /// offsets. Only the time travels with its picture. The runner looks
    /// each up by time, and the final reuse check still compares the full key.
    pub fn align(&self, keys: &mut [InputKey], mut swap: impl FnMut(usize, usize)) {
        if self.times.is_empty() || keys.len() < 2 || keys.iter().any(|k| k.size != keys[0].size) {
            return;
        }
        let mut slots: std::collections::HashMap<_, _> = self
            .times
            .iter()
            .zip(keys.iter())
            .enumerate()
            .filter_map(|(i, ((old, _), new))| (old.at == new.at).then_some((old.content, i)))
            .collect();
        for i in 0..keys.len() {
            while let Some(to) = slots.remove(&keys[i].content) {
                if i == to {
                    break;
                }
                let (a, b) = (keys[i].at, keys[to].at);
                keys.swap(i, to);
                keys[i].at = a;
                keys[to].at = b;
                swap(i, to);
            }
        }
    }

    /// Check the other inputs before retaining them for the next render.
    pub fn times_unchanged(&self, mut sample: impl FnMut(&InputKey) -> u64) -> bool {
        self.times.iter().all(|(k, before)| sample(k) == *before)
    }

    /// After the plug-in rendered: whether its input is as it was (`sample`
    /// now). One that changed is forgotten, and written again next time.
    pub fn unchanged(&mut self, sample: u64) -> bool {
        match self.held {
            Some((_, before)) if before == sample => true,
            Some(_) => {
                self.held = None;
                false
            }
            None => true,
        }
    }
}

/// Rows sampled of an input.
const SAMPLED_ROWS: usize = 16;

/// A fingerprint of an input of `rows` rows of `row_bytes` at `bytes`: rows
/// spread over all of it.
///
/// # Safety
/// `bytes` is valid for `rows * row_bytes` bytes.
pub(crate) unsafe fn sample(bytes: *const u8, row_bytes: usize, rows: usize) -> u64 {
    // (Eight bytes at a time; a change anywhere in a sampled row changes it.)
    let mix = |h: u64, w: u64| (h ^ w).wrapping_mul(0x0100_0000_01b3).rotate_left(29);
    let mut hash = mix(0xcbf2_9ce4_8422_2325, rows as u64);
    let step = rows.div_ceil(SAMPLED_ROWS).max(1);
    for row in (0..rows).step_by(step) {
        // SAFETY: a whole row inside the input, as the caller accepts.
        let bytes = unsafe { std::slice::from_raw_parts(bytes.add(row * row_bytes), row_bytes) };
        let (words, rest) = bytes.as_chunks::<8>();
        for w in words {
            hash = mix(hash, u64::from_le_bytes(*w));
        }
        for b in rest {
            hash = mix(hash, u64::from(*b));
        }
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> InputKey {
        InputKey {
            content: 7,
            runner: 100,
            memory: 1,
            at: (0, 64 * 4),
            depth: Depth::Eight,
            size: [16, 4],
            alpha: ImageAlpha::Premultiplied,
            hidden_colors: false,
            from: [0, 0],
        }
    }

    /// The frame memory as a runner holds it, and the input BAE puts there.
    struct Frames {
        memory: Vec<u8>,
        last: LastInput,
        writes: usize,
    }

    impl Frames {
        /// One frame of `input` (the picture `content`), by a plug-in that
        /// writes into its input when `scribbles`; what it read.
        fn frame(&mut self, content: u64, input: &[u8], writes_input: bool) -> Vec<u8> {
            let key = InputKey { content, ..key() };
            if !self.last.holds(&key) {
                self.memory.copy_from_slice(input);
                self.writes += 1;
                // SAFETY: the memory's own bytes.
                let s = unsafe { sample(self.memory.as_ptr(), 64, 4) };
                self.last.hold(key, s);
            }
            let read = self.memory.clone();
            if writes_input {
                self.memory[64 * 2 + 5] ^= 0xFF;
            }
            // SAFETY: as above.
            let now = unsafe { sample(self.memory.as_ptr(), 64, 4) };
            self.last.unchanged(now);
            read
        }
    }

    #[test]
    fn overlapping_times_survive_a_change_of_main_input() {
        let earlier = InputKey {
            content: 8,
            at: (512, 768),
            ..key()
        };
        let later = InputKey {
            content: 9,
            at: (1024, 1280),
            ..key()
        };
        let mut last = LastInput::default();
        last.hold(key(), 1);
        last.hold(earlier, 2);
        last.hold(later, 3);

        let next = InputKey {
            content: 10,
            ..key()
        };
        assert!(!last.holds(&next));
        assert!(last.holds(&earlier));
        assert!(last.holds(&later));
        assert!(last.holds(&key()));
        assert!(!last.holds(&InputKey {
            memory: 2,
            ..earlier
        }));
        assert!(!last.holds(&InputKey {
            at: later.at,
            ..earlier
        }));
        last.forget();
        assert!(!last.holds(&earlier));
    }

    #[test]
    fn sliding_times_stay_in_place_and_are_checked_for_writes() {
        let mut last = LastInput::default();
        let mut keys = [0, 1, 2].map(|i| InputKey {
            content: i as u64,
            at: ((i + 1) * 512, (i + 1) * 512 + 256),
            ..key()
        });
        for k in keys {
            last.hold(k, k.content);
        }
        let mut times = [1, 2, 3];
        for (k, t) in keys.iter_mut().zip(times) {
            k.content = t;
        }
        last.align(&mut keys, |a, b| times.swap(a, b));
        assert_eq!(times, [3, 1, 2]);
        assert_eq!(keys.map(|k| last.holds(&k)), [false, true, true]);
        assert!(last.times_unchanged(|k| k.content));
        assert!(!last.times_unchanged(|k| if k.content == 2 { 99 } else { k.content }));
        assert!(!last.holds(&InputKey {
            hidden_colors: true,
            ..keys[1]
        }));
    }

    /// Dragging: the same input is written once; another picture, process,
    /// place, depth, size or alpha writes it again.
    #[test]
    fn the_same_input_is_written_once() {
        let mut last = LastInput::default();
        assert!(!last.holds(&key()));
        last.hold(key(), 1);
        assert!(last.holds(&key()));
        for other in [
            InputKey {
                content: 8,
                ..key()
            },
            InputKey {
                runner: 101,
                ..key()
            },
            InputKey { memory: 2, ..key() },
            InputKey {
                at: (64, 64 * 5),
                ..key()
            },
            InputKey {
                depth: Depth::Sixteen,
                ..key()
            },
            InputKey {
                size: [16, 5],
                ..key()
            },
            InputKey {
                alpha: ImageAlpha::Straight,
                ..key()
            },
        ] {
            assert!(!last.holds(&other), "{other:?}");
        }
        last.forget();
        assert!(!last.holds(&key()));
    }

    /// A plug-in that writes into its input without saying so: the next frame
    /// gets its input written again and reads it as it is.
    #[test]
    fn an_input_the_plug_in_wrote_is_written_again() {
        let input: Vec<u8> = (0..64 * 4).map(|i| i as u8).collect();
        let mut frames = Frames {
            memory: vec![0; 64 * 4],
            last: LastInput::default(),
            writes: 0,
        };
        // Reading only: written once for three frames.
        for _ in 0..3 {
            assert_eq!(frames.frame(7, &input, false), input);
        }
        assert_eq!(frames.writes, 1);
        // Writing into it: every frame still reads the input as it is; the
        // first, which found it intact, did not need it written again.
        for _ in 0..3 {
            assert_eq!(frames.frame(7, &input, true), input);
        }
        assert_eq!(frames.writes, 3);
        // Another picture.
        let other: Vec<u8> = input.iter().map(|b| b.wrapping_add(1)).collect();
        assert_eq!(frames.frame(8, &other, false), other);
        assert_eq!(frames.writes, 4);
    }
}
