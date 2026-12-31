//! What a comp or a piece of footage sounds like, for a plug-in that asks in idle time or while
//! the user works with it (AEGP_RenderNewItemSoundData). BAE mixes it as it does for a file.

// SDK constants are u32 on macOS and i32 on Windows: casts are uniform.
#![allow(clippy::unnecessary_cast)]

use std::sync::atomic::{AtomicU32, Ordering};

use after_effects_sys as ae;

use super::{Stub, bad, draws, fresh, idle, locked, script, sounds};

type E = ae::A_Err;

/// No more at once than ten minutes.
const LONGEST: f64 = 600.0;

fn seconds(time: &ae::A_Time) -> f64 {
    f64::from(time.value) / f64::from(time.scale.max(1))
}

/// # Safety
/// The plug-in's pointers.
unsafe fn rendered(
    item: ae::AEGP_ItemH,
    start: *const ae::A_Time,
    duration: *const ae::A_Time,
    format: *const ae::AEGP_SoundDataFormat,
    out: *mut ae::AEGP_SoundDataH,
) -> E {
    static NUMBER: AtomicU32 = AtomicU32::new(0);
    // SAFETY: as the caller says.
    let asked = unsafe {
        (
            start.as_ref(),
            duration.as_ref(),
            format.as_ref(),
            fresh(out),
        )
    };
    let (Some(start), Some(duration), Some(format), Some(out)) = asked else {
        return bad();
    };
    let Some((id, _)) = script::item_of(item) else {
        return bad();
    };
    if draws() {
        // (AE has it there too. BAE would have to mix it while a frame is drawn.)
        return locked();
    }
    let (start, duration) = (seconds(start), seconds(duration).clamp(0.0, LONGEST));
    let rate = format.sample_rateF.round().clamp(1.0, 384_000.0) as u32;
    let count = (duration * f64::from(rate) + 1e-6).floor() as usize;
    let file = std::env::temp_dir().join(format!(
        "bae-sound-{}-{}",
        std::process::id(),
        NUMBER.fetch_add(1, Ordering::Relaxed)
    ));
    let source = format!(
        "(function () {{ var o = {}; return o && o.__sound ? String(o.__sound({start}, {count}, \
         {rate}, {})) : ''; }})()",
        idle::comp_expr(id),
        idle::quoted(&file.to_string_lossy())
    );
    let said = idle::run(&source);
    let bytes = std::fs::read(&file).unwrap_or_default();
    let _ = std::fs::remove_file(&file);
    if let Err(e) = said {
        return e;
    }
    let (each, _) = bytes.as_chunks::<4>();
    let mut pcm: Vec<f32> = each.iter().map(|b| f32::from_le_bytes(*b)).collect();
    pcm.resize(count * 2, 0.0);
    sounds::give(format, &pcm, out)
}

/// The Render suite's.
pub(super) unsafe extern "C" fn of_render_suite(
    item: ae::AEGP_ItemH,
    start: *const ae::A_Time,
    duration: *const ae::A_Time,
    format: *const ae::AEGP_SoundDataFormat,
    _: ae::AEGP_RenderSuiteCheckForCancel,
    _: ae::AEGP_CancelRefcon,
    out: *mut ae::AEGP_SoundDataH,
) -> E {
    // SAFETY: the plug-in's.
    unsafe { rendered(item, start, duration, format, out) }
}

/// The Item suite's, before there was that one.
pub(super) unsafe extern "C" fn of_item_suite(
    item: ae::AEGP_ItemH,
    start: *const ae::A_Time,
    duration: *const ae::A_Time,
    format: *const ae::AEGP_SoundDataFormat,
    out: *mut ae::AEGP_SoundDataH,
) -> E {
    // SAFETY: the plug-in's.
    unsafe { rendered(item, start, duration, format, out) }
}

pub(super) fn slot_of_render_suite() -> Stub {
    slot!(
        of_render_suite,
        unsafe extern "C" fn(
            ae::AEGP_ItemH,
            *const ae::A_Time,
            *const ae::A_Time,
            *const ae::AEGP_SoundDataFormat,
            ae::AEGP_RenderSuiteCheckForCancel,
            ae::AEGP_CancelRefcon,
            *mut ae::AEGP_SoundDataH,
        ) -> E
    )
}
