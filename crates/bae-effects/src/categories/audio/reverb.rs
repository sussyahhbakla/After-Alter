use super::*;

pub(super) fn effect() -> Builtin {
    let builder = DefBuilder::stored("ADBE Aud Reverb");
    audio_control("reverb", "混响", builder, &[1])
}
