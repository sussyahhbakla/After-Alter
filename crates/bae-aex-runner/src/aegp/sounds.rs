//! The AEGP Sound Data suite: samples a plug-in makes room for or is given.

// SDK constants are u32 on macOS and i32 on Windows: casts are uniform.
#![allow(clippy::unnecessary_cast)]

use std::collections::BTreeSet;
use std::ffi::c_void;
use std::sync::{Mutex, PoisonError};

use after_effects_sys as ae;

use super::{bad, fresh, ok};

struct Sound {
    format: ae::AEGP_SoundDataFormat,
    /// Samples of all channels, each its bytes (in 8 so that they are aligned).
    data: Vec<u64>,
    /// How many samples a channel has.
    samples: i32,
}

/// The sounds a plug-in has.
static LIVE: Mutex<BTreeSet<usize>> = Mutex::new(BTreeSet::new());

/// # Safety
/// `h` is not disposed of while it is used.
unsafe fn sound<'a>(h: ae::AEGP_SoundDataH) -> Option<&'a mut Sound> {
    let live = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
    let there = live.contains(&(h as usize));
    // SAFETY: a live one is a box from `new`.
    there.then(|| unsafe { &mut *h.cast::<Sound>() })
}

unsafe extern "C" fn new(
    format: *const ae::AEGP_SoundDataFormat,
    out: *mut ae::AEGP_SoundDataH,
) -> ae::A_Err {
    // SAFETY: the plug-in's format and out value.
    let (Some(format), Some(out)) = (unsafe { (format.as_ref(), fresh(out)) }) else {
        return bad();
    };
    keep(
        Sound {
            format: kept(*format),
            data: Vec::new(),
            samples: 0,
        },
        out,
    );
    ok()
}

/// As AE (26.2.1) keeps them: numbers after the point have 4 bytes, and what is no encoding is
/// whole numbers.
fn kept(mut format: ae::AEGP_SoundDataFormat) -> ae::AEGP_SoundDataFormat {
    let is = |v: u32| format.encoding as u32 == v;
    if is(ae::AEGP_SoundEncoding_FLOAT as u32) {
        format.bytes_per_sampleL = 4;
    } else if !(is(ae::AEGP_SoundEncoding_UNSIGNED_PCM as u32)
        || is(ae::AEGP_SoundEncoding_SIGNED_PCM as u32))
    {
        format.encoding = ae::AEGP_SoundEncoding_UNSIGNED_PCM as _;
    }
    format
}

fn keep(sound: Sound, out: &mut ae::AEGP_SoundDataH) {
    let made = Box::into_raw(Box::new(sound));
    let mut live = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
    live.insert(made as usize);
    *out = made.cast();
}

/// A sound of these samples (stereo, -1 to 1) in the form the plug-in wants.
pub(super) fn give(
    format: &ae::AEGP_SoundDataFormat,
    pcm: &[f32],
    out: &mut ae::AEGP_SoundDataH,
) -> ae::A_Err {
    let format = kept(*format);
    let (bytes, channels) = (format.bytes_per_sampleL, format.num_channelsL);
    if ![1, 2, 4].contains(&bytes) || ![1, 2].contains(&channels) {
        return bad();
    }
    let samples = pcm.len() / 2;
    let signed = format.encoding as u32 == ae::AEGP_SoundEncoding_SIGNED_PCM as u32;
    let made = crate::host::sound_form(pcm, samples, [bytes as i32, channels as i32], signed);
    let mut data = vec![0u64; made.len().div_ceil(8)];
    for (to, from) in data.iter_mut().zip(made.chunks(8)) {
        let mut eight = [0; 8];
        eight[..from.len()].copy_from_slice(from);
        *to = u64::from_ne_bytes(eight);
    }
    keep(
        Sound {
            format,
            data,
            samples: samples as i32,
        },
        out,
    );
    ok()
}

unsafe extern "C" fn dispose(h: ae::AEGP_SoundDataH) -> ae::A_Err {
    let mut live = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
    if !live.remove(&(h as usize)) {
        return bad();
    }
    // SAFETY: a box from `new`, disposed of once.
    drop(unsafe { Box::from_raw(h.cast::<Sound>()) });
    ok()
}

unsafe extern "C" fn format(
    h: ae::AEGP_SoundDataH,
    out: *mut ae::AEGP_SoundDataFormat,
) -> ae::A_Err {
    // SAFETY: the plug-in's sound and out value.
    match unsafe { (sound(h), fresh(out)) } {
        (Some(s), Some(out)) => {
            *out = s.format;
            ok()
        }
        _ => bad(),
    }
}

unsafe extern "C" fn lock(h: ae::AEGP_SoundDataH, out: *mut *mut c_void) -> ae::A_Err {
    // SAFETY: the plug-in's sound and out value.
    match unsafe { (sound(h), fresh(out)) } {
        (Some(s), Some(out)) => {
            if !s.data.is_empty() {
                *out = s.data.as_mut_ptr().cast();
            }
            ok()
        }
        _ => bad(),
    }
}

unsafe extern "C" fn unlock(h: ae::AEGP_SoundDataH) -> ae::A_Err {
    // SAFETY: the plug-in's sound.
    if unsafe { sound(h) }.is_some() {
        ok()
    } else {
        bad()
    }
}

unsafe extern "C" fn samples(h: ae::AEGP_SoundDataH, out: *mut ae::A_long) -> ae::A_Err {
    // SAFETY: the plug-in's sound and out value.
    match unsafe { (sound(h), fresh(out)) } {
        (Some(s), Some(out)) => {
            *out = s.samples as ae::A_long;
            ok()
        }
        _ => bad(),
    }
}

pub(super) static SUITE1: ae::AEGP_SoundDataSuite1 = ae::AEGP_SoundDataSuite1 {
    AEGP_NewSoundData: Some(new),
    AEGP_DisposeSoundData: Some(dispose),
    AEGP_GetSoundDataFormat: Some(format),
    AEGP_LockSoundDataSamples: Some(lock),
    AEGP_UnlockSoundDataSamples: Some(unlock),
    AEGP_GetNumSamples: Some(samples),
};
