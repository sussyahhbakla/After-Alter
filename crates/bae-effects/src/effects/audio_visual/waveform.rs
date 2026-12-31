use super::*;
pub(super) fn effect() -> Builtin {
    let b = DefBuilder::stored("ADBE AudWave");
    builtin("audio-waveform", "音频波形", b, &[1, 4])
}
