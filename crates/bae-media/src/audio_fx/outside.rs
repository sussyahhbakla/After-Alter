//! Effects on sound that somebody else brings: AE plug-ins (`PF_Cmd_AUDIO_RENDER`). They get
//! whole stretches of a layer's sound, not a sample at a time as BAE's own do.

use std::sync::{Arc, OnceLock};

use bae_model::{PrimPath, Stage};

/// A stretch of a layer's sound, in stereo samples of the layer's own time: of the layer before
/// it is stretched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundBlock {
    /// The first one, from the beginning of what the layer shows.
    pub start: i64,
    /// How many.
    pub count: i64,
    /// Where the layer ends.
    pub total: i64,
    /// Samples a second.
    pub rate: u32,
}

/// What a stretch of the sound was before the effect: `(start, count)`, left, right, left …
pub type Before<'a> = &'a mut dyn FnMut(i64, i64) -> Vec<f32>;

/// One use of such an effect.
pub trait SoundEffect: Send {
    /// What `block` sounds like with it: left, right, left …, as many as `block` has. An error
    /// is said once, and the sound goes on without the effect.
    fn render(&mut self, block: SoundBlock, before: Before<'_>) -> Result<Vec<f32>, String>;
}

/// An effect that was found on a layer.
pub struct Found {
    /// The effect.
    pub effect: Box<dyn SoundEffect>,
    /// It makes sound where there is none.
    pub makes_sound: bool,
    /// Changes with whatever changes the sound of it.
    pub content: String,
}

/// Who knows such effects.
pub trait SoundEffects: Send + Sync {
    /// Whether `match_name` is one.
    fn is_one(&self, match_name: &str) -> bool;
    /// The effect at `effect`, as it is in `stage` now; `None`: it is none of them.
    fn open(&self, stage: &Stage, effect: &PrimPath) -> Option<Found>;
}

static KNOWN: OnceLock<Arc<dyn SoundEffects>> = OnceLock::new();

/// From now on `effects` is asked about the effects BAE has none of its own for.
pub fn set_sound_effects(effects: Arc<dyn SoundEffects>) {
    let _ = KNOWN.set(effects);
}

pub(crate) fn is_one(match_name: &str) -> bool {
    KNOWN.get().is_some_and(|known| known.is_one(match_name))
}

pub(crate) fn open(stage: &Stage, effect: &PrimPath) -> Option<Found> {
    KNOWN.get()?.open(stage, effect)
}
