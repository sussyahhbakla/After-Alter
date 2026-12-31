use super::*;
pub(super) fn effect() -> Builtin {
    let b = DefBuilder::stored("ADBE AudSpect");
    builtin("audio-spectrum", "音频频谱", b, &[1, 4])
}
