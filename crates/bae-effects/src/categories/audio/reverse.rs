use super::*;

pub(super) fn effect() -> Builtin {
    let builder = DefBuilder::stored("ADBE Aud Reverse");
    audio_control("backwards", "倒放", builder, &[1])
}
