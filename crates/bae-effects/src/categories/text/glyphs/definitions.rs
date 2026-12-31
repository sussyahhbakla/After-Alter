use super::*;
use crate::catalog::DefBuilder;

pub(crate) fn timecode() -> Builtin {
    let (def, names) = DefBuilder::stored("ADBE Timecode").build();
    let mut fx = rust_builtin(
        (
            Arc::new(Counter {
                def,
                timecode: true,
            }),
            names,
        ),
        "timecode",
        "时间码",
        &["timecode", "时间码"],
    );
    fx.info.param_options_zh = vec![
        (
            2,
            [
                "SMPTE HH:MM:SS:FFF",
                "帧编号",
                "英尺 + 帧（35 毫米）",
                "英尺 + 帧（16 毫米）",
            ]
            .map(str::to_owned)
            .to_vec(),
        ),
        (9, ["图层源", "合成", "自定义"].map(str::to_owned).to_vec()),
    ];
    fx
}

pub(crate) fn numbers() -> Builtin {
    // AE's modal font dialog prevents its parameter table from being exported.
    let (def, names) = DefBuilder::stored("ADBE Numbers2").build();
    let mut fx = rust_builtin(
        (
            Arc::new(Counter {
                def,
                timecode: false,
            }),
            names,
        ),
        "numbers",
        "编号",
        &["numbers", "编号", "计数器"],
    );
    fx.info.param_options_zh = vec![
        (
            1,
            [
                "数字",
                "数字（前导零）",
                "时间码（30）",
                "时间码（25）",
                "时间码（24）",
                "时间",
                "数字日期",
                "短日期",
                "长日期",
                "十六进制",
            ]
            .map(str::to_owned)
            .to_vec(),
        ),
        (
            7,
            ["仅填充", "仅描边", "在描边上填充", "在填充上描边"]
                .map(str::to_owned)
                .to_vec(),
        ),
    ];
    fx
}
