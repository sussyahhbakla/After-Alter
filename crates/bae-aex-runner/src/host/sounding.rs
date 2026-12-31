//! Effects on sound: PF_Cmd_AUDIO_SETUP, PF_Cmd_AUDIO_RENDER and PF_Cmd_AUDIO_SETDOWN, as
//! AE 26.2.1 sends them (asked with a plug-in of our own that writes down what it gets).
//!
//! A plug-in is told which stretch is wanted and may ask for more of the sound than that, or
//! for none of it. It always gets stereo floats at the rate of what is mixed, whatever it says
//! of the forms it takes. When it is over it gets no parameters.

use super::*;
use bae_aex_host::ipc::{Dialog, DialogResult, Pcm, SoundBlock};

/// The effects whose sound is made, the last used one at the end: what a plug-in keeps of its
/// sound from one stretch to the next is in its sequence data.
#[derive(Default)]
pub struct Sounding(Vec<Instance>);

/// How many of them are kept.
const KEPT: usize = 8;

/// The most a plug-in gets at once.
const MOST: i64 = 1 << 25;

// SAFETY: the pointers are the plug-in's own; everything is used on the thread that runs it.
unsafe impl Send for Sounding {}

fn form(rate: u32) -> ae::PF_SoundFormatInfo {
    ae::PF_SoundFormatInfo {
        rateF: f64::from(rate),
        num_channels: ae::PF_Channels_STEREO as _,
        format: ae::PF_SIGNED_FLOAT as _,
        sample_size: ae::PF_SSS_4 as _,
    }
}

impl Module {
    /// What `block` of the layer's sound is with the effect. `before`: what it is without,
    /// from this sample on, so many (stereo).
    pub fn sound(
        &self,
        sounding: &mut Sounding,
        dialog: Dialog,
        block: SoundBlock,
        before: &mut dyn FnMut(i64, i64) -> Option<Vec<f32>>,
    ) -> Result<DialogResult, Error> {
        let (when, size) = Self::when_of(&dialog);
        let kept = &dialog.context.kept;
        let all = &mut sounding.0;
        let known = all.iter().position(|i| i.id == dialog.instance);
        let mut known = known.map(|i| all.remove(i));
        if let Some(old) = known.take_if(|i| i.kept != kept.id) {
            self.forget(old);
        }
        let mut instance = match known {
            Some(instance) => instance,
            None => {
                let around = Some(Self::around(&dialog));
                self.instance_in(dialog.instance, &when, size, kept, around)?
            }
        };
        let sound = self
            .interactive_call(&instance, when, size, &dialog, dialog::Asks::none())
            .and_then(|mut call| {
                let result = self.sound_call(&mut call, when, block, before);
                instance.sequence = call.sequence;
                let wanted = call
                    .frame
                    .as_mut()
                    .map(|f| std::mem::take(&mut f.sounds_wanted));
                let result = self.end_frame(&mut call, result);
                match wanted.unwrap_or_default() {
                    asks if asks.is_empty() => result,
                    // It heard silence of another layer: again, with what it listens to.
                    asks => result.and(Err(Error::NeedsSounds(asks))),
                }
            });
        sounding.0.push(instance);
        if sounding.0.len() > KEPT {
            self.forget(sounding.0.remove(0));
        }
        Ok(DialogResult {
            sound: Some(Pcm(sound?)),
            ..DialogResult::default()
        })
    }

    /// Nobody listens to them any more.
    pub fn end_sound(&self, sounding: Sounding) {
        for instance in sounding.0 {
            self.forget(instance);
        }
    }

    fn sound_call(
        &self,
        call: &mut Call,
        when: When,
        block: SoundBlock,
        before: &mut dyn FnMut(i64, i64) -> Option<Vec<f32>>,
    ) -> Result<Vec<f32>, Error> {
        let mut data = self.frame_in_data(call, when);
        let frame = call.frame.as_mut().unwrap();
        let mut list: Vec<_> = frame
            .defs
            .iter_mut()
            .map(|d| d as *mut _)
            .chain([std::ptr::null_mut()])
            .collect();
        let count = block.count.clamp(0, MOST);
        let world = |samples: &mut [f32]| ae::PF_SoundWorld {
            fi: form(block.rate),
            num_samples: (samples.len() / 2) as _,
            dataP: samples.as_mut_ptr().cast(),
        };
        let nothing = ae::PF_SoundWorld {
            dataP: std::ptr::null_mut(),
            ..world(&mut [])
        };
        // SAFETY: all-zero is a valid PF_OutData.
        let zeroed = || unsafe { std::mem::zeroed::<ae::PF_OutData>() };
        let asked = |dest_snd| ae::PF_OutData {
            start_sampL: block.start as _,
            dur_sampL: count as _,
            dest_snd,
            ..zeroed()
        };
        data.start_sampL = block.start as _;
        data.dur_sampL = count as _;
        data.total_sampL = block.total.min(i64::from(i32::MAX)) as _;
        data.src_snd = nothing;
        let null = std::ptr::null_mut::<c_void>();
        let run = |cmd: u32, name, data: &mut ae::PF_InData, list: &mut [_], out| {
            let done = self.run_with(cmd, name, data, list.as_mut_ptr(), null.cast(), null, out)?;
            data.sequence_data = done.sequence_data;
            Ok::<_, Error>(done)
        };
        let setup = ae::PF_Cmd_AUDIO_SETUP as u32;
        let ready = run(setup, "AUDIO_SETUP", &mut data, &mut list, asked(nothing))?;
        data.frame_data = ready.frame_data;
        // What it wants of the sound: not from before the layer begins.
        let (start, end) = (
            i64::from(ready.start_sampL),
            i64::from(ready.start_sampL) + i64::from(ready.dur_sampL),
        );
        let start = start.max(0);
        let wanted = (end - start).clamp(0, MOST);
        let mut heard = match wanted {
            0 => Vec::new(),
            _ => before(start, wanted).unwrap_or_default(),
        };
        heard.resize(wanted as usize * 2, 0.0);
        // (Never no pointer, also when there is nothing at it.)
        heard.reserve(2);
        (data.start_sampL, data.dur_sampL) = (start as _, wanted as _);
        data.src_snd = world(&mut heard);
        let mut made = vec![0.0f32; count as usize * 2];
        let render = ae::PF_Cmd_AUDIO_RENDER as u32;
        let out = asked(world(&mut made));
        let rendered = run(render, "AUDIO_RENDER", &mut data, &mut list, out);
        if let Ok(done) = &rendered {
            data.frame_data = done.frame_data;
        }
        list.fill(std::ptr::null_mut());
        (data.start_sampL, data.dur_sampL, data.total_sampL) = (0, 0, 0);
        // SAFETY: all-zero is a valid PF_SoundWorld.
        data.src_snd = unsafe { std::mem::zeroed() };
        let setdown = ae::PF_Cmd_AUDIO_SETDOWN as u32;
        let over = run(setdown, "AUDIO_SETDOWN", &mut data, &mut list, zeroed());
        let sequence = data.sequence_data;
        // SAFETY: the call of these commands.
        unsafe { super::call(data.effect_ref) }.sequence = sequence;
        rendered?;
        over?;
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use super::super::dialog::tests::{dialog, set_up};
    use super::*;
    use bae_aex_host::ipc::DialogAction;

    /// Adds the sound from a thousand samples before to its own, by the slider; counts its
    /// stretches in its sequence data and says the number with the last sample. With the
    /// slider at 0 it wants nothing and makes a constant; at 9 it listens to its own layer.
    unsafe extern "C" fn echo(
        cmd: ae::PF_Cmd,
        in_data: *mut ae::PF_InData,
        out_data: *mut ae::PF_OutData,
        params: ae::PF_ParamList,
        _: *mut ae::PF_LayerDef,
        _: *mut c_void,
    ) -> ae::PF_Err {
        const BEFORE: i32 = 1000;
        // SAFETY: the host's structs of each command.
        unsafe {
            let (i, o) = (&mut *in_data, &mut *out_data);
            let slider = || (**params.add(1)).u.fs_d.value as f32;
            match cmd as u32 {
                c if c == ae::PF_Cmd_GLOBAL_SETUP as u32 => {
                    o.out_flags = ae::PF_OutFlag_AUDIO_EFFECT_TOO as _;
                }
                c if c == ae::PF_Cmd_PARAMS_SETUP as u32 => {
                    let mut slider: ae::PF_ParamDef = std::mem::zeroed();
                    slider.param_type = ae::PF_Param_FLOAT_SLIDER;
                    i.inter.add_param.unwrap()(i.effect_ref, -1, &mut slider);
                    o.num_params = 2;
                }
                c if c == ae::PF_Cmd_SEQUENCE_SETUP as u32 => {
                    o.sequence_data = kept::packed(&[0]);
                }
                c if c == ae::PF_Cmd_AUDIO_SETUP as u32 => {
                    assert_eq!((i.start_sampL, i.dur_sampL), (o.start_sampL, o.dur_sampL));
                    assert_eq!((i.src_snd.num_samples, i.total_sampL), (0, 96_000));
                    assert!(i.src_snd.dataP.is_null() && o.dest_snd.fi.rateF == 48_000.0);
                    o.frame_data = new_handle(4);
                    if slider() == 0.0 {
                        o.dur_sampL = 0;
                    } else {
                        o.start_sampL -= BEFORE;
                        o.dur_sampL += BEFORE;
                    }
                }
                c if c == ae::PF_Cmd_AUDIO_RENDER as u32 => {
                    assert!(!i.frame_data.is_null() && !i.src_snd.dataP.is_null());
                    let (from, to) = (&i.src_snd, &o.dest_snd);
                    assert_eq!(from.num_samples, i.dur_sampL);
                    let read = |n: i32| {
                        let at = (0..from.num_samples).contains(&n);
                        let p = from.dataP.cast::<[f32; 2]>();
                        if at { *p.add(n as usize) } else { [0.0; 2] }
                    };
                    let made = std::slice::from_raw_parts_mut(
                        to.dataP.cast::<[f32; 2]>(),
                        to.num_samples as usize,
                    );
                    let extra = o.start_sampL - i.start_sampL;
                    for (n, s) in made.iter_mut().enumerate() {
                        let n = n as i32 + extra;
                        let (now, then) = (read(n), read(n - BEFORE));
                        *s = match slider() {
                            0.0 => [0.5; 2],
                            by => [0, 1].map(|c| now[c] + then[c] * by),
                        };
                    }
                    let count = &mut block(i.sequence_data).unwrap().bytes_mut()[0];
                    *count += 1;
                    made.last_mut().unwrap()[1] = f32::from(*count);
                    if slider() == 9.0 {
                        let mut sound = std::ptr::null_mut();
                        let ask = i.inter.checkout_layer_audio.unwrap();
                        let e = ask(
                            i.effect_ref,
                            0,
                            0,
                            100,
                            100,
                            48_000 << 16,
                            4,
                            2,
                            2,
                            &mut sound,
                        );
                        assert_eq!(e, 0);
                        i.inter.checkin_layer_audio.unwrap()(i.effect_ref, sound);
                    }
                }
                c if c == ae::PF_Cmd_AUDIO_SETDOWN as u32 => {
                    assert!((*params.add(1)).is_null() && i.src_snd.num_samples == 0);
                    host_dispose_handle(i.frame_data);
                    o.frame_data = std::ptr::null_mut();
                }
                _ => {}
            }
        }
        0
    }

    #[test]
    fn a_plug_in_changes_sound_as_in_ae() {
        let module = set_up("Echo", echo);
        let mut sounding = Sounding::default();
        let mut asked = Vec::new();
        let mut ask = |start, value: f64| {
            let block = SoundBlock {
                start,
                count: 24_000,
                total: 96_000,
                rate: 48_000,
            };
            let question = dialog(DialogAction::Sound(block), vec![ParamValue::Float(value)]);
            let mut before = |start: i64, count: i64| {
                asked.push((start, count));
                Some(
                    (start..start + count)
                        .flat_map(|n| [n as f32, 0.0])
                        .collect(),
                )
            };
            module.sound(&mut sounding, question, block, &mut before)
        };
        let mut sound = |start, value| ask(start, value).unwrap().sound.unwrap().0;
        // Nothing comes before the layer.
        let first = sound(0, 2.0);
        assert_eq!(
            (first.len(), first[2], first[4000 * 2]),
            (48_000, 1.0, 4000.0 + 6000.0)
        );
        let second = sound(24_000, 2.0);
        assert_eq!(second[0], 24_000.0 + 46_000.0);
        // It is the same one, and knows of the stretch before.
        assert_eq!((first[47_999], second[47_999]), (1.0, 2.0));
        assert_eq!(sound(48_000, 0.0)[..4], [0.5; 4]);
        let wants = ask(0, 9.0);
        assert!(matches!(wants, Err(Error::NeedsSounds(asks)) if asks.len() == 1));
        assert_eq!(asked, [(0, 24_000), (23_000, 25_000), (0, 24_000)]);
        module.end_sound(sounding);
    }
}
