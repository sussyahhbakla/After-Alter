use super::*;

pub(super) fn effect() -> Builtin {
    let builder = DefBuilder::stored("ADBE Aud Delay");
    audio_control("audio-delay", "延迟", builder, &[1])
}
