use super::*;

pub(super) fn effect() -> Builtin {
    let builder = DefBuilder::stored("ADBE Aud HiLo");
    audio_control("high-low-pass", "高通/低通", builder, &[1])
}
