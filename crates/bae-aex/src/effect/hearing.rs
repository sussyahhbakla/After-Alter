//! Plug-ins that change a layer's sound (`PF_OutFlag_AUDIO_EFFECT_TOO`,
//! `PF_OutFlag_AUDIO_EFFECT_ONLY`): what the mix, for the preview and for files alike, asks of
//! them ([`bae_media::SoundEffects`]).

use std::cell::Cell;

use bae_aex_host::ipc::{Dialog, DialogAction, SoundBefore};
use bae_media::{Before, Found, SoundBlock, SoundEffect, SoundEffects};
use bae_model::{PrimType, Stage};

use super::dialog::{self, QuietRunner, Request};
use super::*;

/// What every mix asks.
struct PlugIns;

/// From now on the mixes of comps go through the plug-ins on their layers.
pub fn hear() {
    bae_media::set_sound_effects(Arc::new(PlugIns));
}

impl AexEffect {
    /// It changes the sound of a layer.
    pub fn changes_sound(&self) -> bool {
        let audio = &self.caps.audio;
        audio.effect_too || audio.effect_only
    }

    /// Its stretch of sound, in a runner that stays for a while: not the one that draws.
    pub(super) fn sound(
        &self,
        params: &EffectParams<'_>,
        mut dialog: Dialog,
        before: Before<'_>,
    ) -> Result<Vec<f32>, RunnerError> {
        // Two uses of one plug-in on a layer: the second one asks for the sound of the first
        // while it is at work, so each has a process.
        thread_local!(static WITHIN: Cell<usize> = const { Cell::new(0) });
        static RUNNERS: Mutex<Vec<QuietRunner>> = Mutex::new(Vec::new());
        let depth = WITHIN.replace(WITHIN.get() + 1);
        let _over = Within(&WITHIN);
        let runner = dialog::stays(&RUNNERS, &self.plugin, depth);
        let mut runner = runner.lock();
        let mut rounds = 0;
        loop {
            let runner = match &mut *runner {
                Some(runner) if runner.alive() => runner,
                gone => gone.insert(self.plugin.start_runner()?),
            };
            if runner.is_unseen() {
                dialog.owner = bae_aex_host::windows::unseen_owner();
            }
            let script = &mut |asked: &PluginScript| scripts::run(&self.plugin.name, asked);
            let before: SoundBefore<'_> = &mut *before;
            let path = self.plugin.path.clone();
            let effect = self.plugin.effect;
            let asks = match runner.sound(path, effect, dialog.clone(), script, before) {
                Err(RunnerError::NeedsSounds(asks)) => asks,
                done => return done,
            };
            // It listens to another layer too.
            rounds += 1;
            if rounds > crate::sound::MOST_ROUNDS {
                let why = "the plug-in asks for ever more sounds";
                return Err(RunnerError::Failed(why.into()));
            }
            dialog.context.sounds.extend(self.listen(params, &asks)?);
        }
    }

    /// The user hears that its sound is left out.
    fn sound_failed(&self, why: &str) {
        self.plugin
            .notice(NoticeKind::RenderFailed, format!("its sound: {why}"));
    }
}

/// The count of plug-ins at work on this thread, one less when it is dropped.
struct Within(&'static std::thread::LocalKey<Cell<usize>>);

impl Drop for Within {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}

/// One use of a plug-in in a mix.
struct Heard {
    /// The project as it was when the mix was made.
    stage: Stage,
    effect: PrimPath,
}

impl SoundEffect for Heard {
    fn render(&mut self, block: SoundBlock, before: Before<'_>) -> Result<Vec<f32>, String> {
        let SoundBlock {
            start,
            count,
            total,
            rate,
        } = block;
        let ancestor = |kind: &PrimType| {
            self.effect
                .ancestors()
                .find(|p| self.stage.prim(p).is_some_and(|v| v.is_a(kind)))
        };
        // AE has the parameters at the beginning of each stretch.
        let time = ancestor(&PrimType::LAYER)
            .and_then(|layer| {
                let view = self.stage.prim(&layer)?;
                let long = ancestor(&PrimType::COMP)
                    .and_then(|comp| self.stage.prim(&comp)?.value("duration")?.as_time())
                    .unwrap_or(Time::MAX);
                let timing = bae_anim::layer_timing(&view, long);
                let into = Time::from_seconds(start as f64 / f64::from(rate.max(1)));
                Some(timing.comp_time(into))
            })
            .ok_or("its layer is gone")?;
        let request = Request {
            effect: self.effect.clone(),
            time,
            action: DialogAction::Sound(bae_aex_host::ipc::SoundBlock {
                start,
                count,
                total,
                rate,
            }),
            step: None,
        };
        dialog::sound(&self.stage, request, before).inspect_err(|e| {
            let name = self.stage.prim(&self.effect);
            let name = name.and_then(|v| v.value("match_name")?.as_str());
            if let Some(fx) = name.and_then(dialog::find) {
                fx.sound_failed(e);
            }
        })
    }
}

impl SoundEffects for PlugIns {
    fn is_one(&self, match_name: &str) -> bool {
        dialog::find(match_name).is_some_and(|fx| fx.changes_sound())
    }

    fn open(&self, stage: &Stage, effect: &PrimPath) -> Option<Found> {
        let view = stage.prim(effect)?;
        let fx = dialog::find(view.value("match_name")?.as_str()?)?;
        if !fx.changes_sound() {
            return None;
        }
        let said = view.attr_names().into_iter();
        let said = said.map(|name| format!("{name} {:?}", view.attr(name)));
        Some(Found {
            makes_sound: fx.caps.audio.synthesizes,
            content: format!("{effect} {}", said.collect::<Vec<_>>().join("; ")),
            effect: Box::new(Heard {
                stage: stage.reading_copy(),
                effect: effect.clone(),
            }),
        })
    }
}
