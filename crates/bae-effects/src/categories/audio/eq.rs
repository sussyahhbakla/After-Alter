use super::*;

pub(super) fn effect() -> Builtin {
    let builder = DefBuilder::stored("ADBE Param EQ");
    audio_control("parametric-eq", "参数均衡", builder, &[1, 2, 6, 10])
}

pub(super) fn alias() -> Builtin {
    let builder = DefBuilder::stored("ADBE Aud BT");
    audio_control("bass-treble", "低音和高音", builder, &[])
}
