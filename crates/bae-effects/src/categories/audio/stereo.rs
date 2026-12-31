use super::*;

pub(super) fn effect() -> Builtin {
    let builder = DefBuilder::stored("ADBE Aud Stereo Mixer");
    audio_control("stereo-mixer", "立体声混合器", builder, &[5])
}
