use crate::catalog::DefBuilder;
use bae_model::EffectDef;

pub(super) fn definition() -> (EffectDef, Vec<(u32, String)>) {
    let (mut def, names) = DefBuilder::stored("APC Colorama").build();
    let preset = def.params.iter_mut().find(|p| p.id == 10).unwrap();
    preset.flags.cannot_animate = true;
    preset.flags.cannot_time_vary = true;
    (def, names)
}

pub(crate) fn options_zh(id: u32) -> Option<&'static [&'static str]> {
    Some(match id {
        2 | 6 => &[
            "强度",
            "红色",
            "绿色",
            "蓝色",
            "色相",
            "亮度",
            "饱和度",
            "值",
            "Alpha",
            "零",
        ],
        40 => &["回绕", "固定", "平均", "滤色"],
        10 => &[
            "[无]",
            "Alpha 渐变",
            "色相循环",
            "反向",
            "渐变红色",
            "渐变绿色",
            "渐变蓝色",
            "渐变灰色",
            "RGB",
            "饱和度渐变",
            "曝光过度红色",
            "曝光过度绿色",
            "曝光过度蓝色",
            "曝光过度灰色",
            "(-",
            "Carribean",
            "粘土",
            "铜色",
            "深海洋",
            "陶器",
            "火焰",
            "火和烟",
            "金色 1",
            "金色 2",
            "花岗岩",
            "地平线",
            "皮革",
            "发霉",
            "生苔",
            "星条光辉",
            "锈",
            "深褐色 1",
            "深褐色 2",
            "石龙子",
            "夕阳余晖",
        ],
        16 => &[
            "全部",
            "红色",
            "绿色",
            "蓝色",
            "RG",
            "GB",
            "RB",
            "色相",
            "亮度",
            "饱和度",
            "HL",
            "LS",
            "HS",
            "无",
        ],
        26 => &["关", "RGB", "色相", "色度"],
        30 => &["关", "强度", "Alpha", "反转强度", "反转 Alpha"],
        _ => return None,
    })
}
