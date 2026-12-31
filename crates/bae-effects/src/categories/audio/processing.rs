use super::*;

pub(super) fn compressor() -> Builtin {
    let b = DefBuilder::stored("ADBE Aud Compressor");
    audio_control("audio-compressor", "压缩程序", b, &[])
}

pub(super) fn distortion() -> Builtin {
    let b = DefBuilder::stored("ADBE Aud Distortion");
    let mut fx = audio_control("audio-distortion", "扭曲", b, &[9, 10, 11, 12]);
    fx.info.param_options_zh.push((
        8,
        ["软剪辑", "硬剪辑", "饱和度 1", "饱和度 2", "电子管", "模糊"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    ));
    fx
}

pub(super) fn gate() -> Builtin {
    let b = DefBuilder::stored("ADBE Aud Gate");
    audio_control("audio-gate", "门", b, &[])
}

pub(super) fn modulator() -> Builtin {
    let b = DefBuilder::stored("ADBE Aud Modulator");
    let mut fx = audio_control("audio-modulator", "调制器", b, &[1]);
    fx.info.param_options_zh.push((
        1,
        ["正弦", "三角形"].into_iter().map(str::to_owned).collect(),
    ));
    fx
}

pub(super) fn tone() -> Builtin {
    let b = DefBuilder::stored("ADBE Aud Tone");
    let mut fx = audio_control("audio-tone", "音调", b, &[1]);
    fx.info.param_options_zh.push((
        1,
        ["正弦波", "三角波", "锯齿波", "方波", "白噪声"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    ));
    fx
}

pub(super) fn flange_chorus() -> Builtin {
    let b = DefBuilder::stored("ADBE Aud_Flange");
    audio_control("audio-flange-chorus", "变调与合声", b, &[6, 7])
}
