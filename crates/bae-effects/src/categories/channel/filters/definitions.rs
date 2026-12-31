use super::*;
use crate::catalog::DefBuilder;

fn arithmetic() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE Arithmetic").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                mode: 1,
                shader: &BLEND,
                read: unchanged,
                inputs: &[],
                bounds: unchanged,
            }),
            labels,
        ),
        "arithmetic",
        "算术",
        &["arithmetic", "算术"],
    );
    effect.info.param_options_zh.push((
        1,
        [
            "与",
            "或",
            "异或",
            "相加",
            "相减",
            "差值",
            "最小值",
            "最大值",
            "上界",
            "下界",
            "限制",
            "相乘",
            "滤色",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect
}

fn blend() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE Blend").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                mode: 2,
                shader: &BLEND,
                read: unchanged,
                inputs: &[(1, false)],
                bounds: unchanged,
            }),
            labels,
        ),
        "blend",
        "混合",
        &["blend", "混合"],
    );
    effect.info.param_options_zh.push((
        2,
        ["交叉淡化", "仅颜色", "仅色调", "仅变暗", "仅变亮"]
            .map(str::to_owned)
            .to_vec(),
    ));
    effect
        .info
        .param_options_zh
        .push((4, ["居中", "伸缩以适合"].map(str::to_owned).to_vec()));
    effect
}

fn calculations() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE Calculations").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                mode: 3,
                shader: &BLEND,
                read: unchanged,
                inputs: &[(6, true)],
                bounds: unchanged,
            }),
            labels,
        ),
        "calculations",
        "计算",
        &["calculations", "计算"],
    );
    effect.info.param_options_zh.push((
        2,
        ["RGBA", "灰色", "红色", "绿色", "蓝色", "Alpha"]
            .map(str::to_owned)
            .to_vec(),
    ));
    effect.info.param_options_zh.push((
        7,
        ["RGBA", "灰色", "红色", "绿色", "蓝色", "Alpha"]
            .map(str::to_owned)
            .to_vec(),
    ));
    effect.info.param_options_zh.push((
        12,
        [
            "正常",
            "复制",
            "(-",
            "变暗",
            "相乘",
            "颜色加深",
            "传统颜色加深",
            "(-",
            "相加",
            "变亮",
            "滤色",
            "颜色减淡",
            "传统颜色减淡",
            "(-",
            "叠加",
            "柔光",
            "强光",
            "线性光",
            "亮光",
            "点光",
            "(-",
            "差值",
            "传统差值",
            "排除",
            "(-",
            "色相",
            "饱和度",
            "颜色",
            "发光度",
            "(-",
            "模板 Alpha",
            "模板亮度",
            "轮廓 Alpha",
            "轮廓亮度",
            "(-",
            "Alpha 添加",
            "冷光添加",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect
}

fn channel_combiner() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE Channel Combiner").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                mode: 0,
                shader: &CHANNEL_COMBINER,
                read: unchanged,
                inputs: &[(3, true)],
                bounds: unchanged,
            }),
            labels,
        ),
        "channel-combiner",
        "通道合成器",
        &["channel-combiner", "通道合成器"],
    );
    effect.info.param_options_zh.push((
        5,
        [
            "RGB 到 HLS",
            "HLS 到 RGB",
            "RGB 到 YUV",
            "YUV 到 RGB",
            "直接到预乘",
            "(-",
            "红色",
            "绿色",
            "蓝色",
            "Alpha",
            "(-",
            "色相",
            "亮度",
            "明亮度",
            "饱和度",
            "饱和度（合成）",
            "(-",
            "RGB 最小值",
            "RGB 最大值",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect.info.param_options_zh.push((
        6,
        [
            "红色",
            "绿色",
            "蓝色",
            "Alpha",
            "(-",
            "色相",
            "亮度",
            "饱和度",
            "(-",
            "仅红色",
            "仅绿色",
            "仅蓝色",
            "仅 Alpha",
            "(-",
            "仅色相",
            "仅亮度",
            "仅饱和度",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect
}

fn compound_arithmetic() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE Compound Arithmetic").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                mode: 4,
                shader: &BLEND,
                read: unchanged,
                inputs: &[(1, true)],
                bounds: unchanged,
            }),
            labels,
        ),
        "compound-arithmetic",
        "复合运算",
        &["compound-arithmetic", "复合运算"],
    );
    effect.info.param_options_zh.push((
        2,
        [
            "复制",
            "相加",
            "相减",
            "相乘",
            "差值",
            "与",
            "或",
            "异或",
            "变亮",
            "变暗",
            "最小值",
            "最大值",
            "滤色",
            "叠加",
            "强光",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect
        .info
        .param_options_zh
        .push((3, ["RGB", "ARGB", "Alpha"].map(str::to_owned).to_vec()));
    effect
        .info
        .param_options_zh
        .push((4, ["剪切", "回绕", "缩放"].map(str::to_owned).to_vec()));
    effect
}

fn set_channels() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE Set Channels").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                mode: 0,
                shader: &SET_CHANNELS,
                read: unchanged,
                inputs: &[(1, false), (3, false), (5, false), (7, false)],
                bounds: unchanged,
            }),
            labels,
        ),
        "set-channels",
        "设置通道",
        &["set-channels", "设置通道"],
    );
    effect.info.param_options_zh.push((
        2,
        [
            "红色",
            "绿色",
            "蓝色",
            "Alpha",
            "明亮度",
            "色相",
            "亮度",
            "饱和度",
            "完全",
            "关闭",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect.info.param_options_zh.push((
        4,
        [
            "红色",
            "绿色",
            "蓝色",
            "Alpha",
            "明亮度",
            "色相",
            "亮度",
            "饱和度",
            "完全",
            "关闭",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect.info.param_options_zh.push((
        6,
        [
            "红色",
            "绿色",
            "蓝色",
            "Alpha",
            "明亮度",
            "色相",
            "亮度",
            "饱和度",
            "完全",
            "关闭",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect.info.param_options_zh.push((
        8,
        [
            "红色",
            "绿色",
            "蓝色",
            "Alpha",
            "明亮度",
            "色相",
            "亮度",
            "饱和度",
            "完全",
            "关闭",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect
}

fn cc_composite() -> Builtin {
    let (def, labels) = DefBuilder::stored("CS Composite").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                def,
                mode: 5,
                shader: &BLEND,
                read: unchanged,
                inputs: &[(4, true)],
                bounds: unchanged,
            }),
            labels,
        ),
        "cc-composite",
        "CC Composite",
        &["cc-composite", "合成"],
    );
    effect.info.param_options_zh.push((
        2,
        [
            "Copy",
            "Behind",
            "In front",
            "(-",
            "Darken",
            "Multiply",
            "Linear Burn",
            "Color Burn",
            "Classic Color Burn",
            "(-",
            "Add",
            "Lighten",
            "Screen",
            "Linear Dodge",
            "Color Dodge",
            "Classic Color Dodge",
            "(-",
            "Overlay",
            "Soft Light",
            "Hard Light",
            "Linear Light",
            "Vivid Light",
            "Pin Light",
            "Hard Mix",
            "(-",
            "Difference",
            "Classic Difference",
            "Exclusion",
            "(-",
            "Hue",
            "Saturation",
            "Color",
            "Luminosity",
            "(-",
            "Stencil Alpha",
            "Stencil Luma",
            "Silhouette Alpha",
            "Silhouette Luma",
            "(-",
            "Add Alpha",
            "Luminescent Premul",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect
}

pub(crate) fn entries() -> Vec<Builtin> {
    vec![
        arithmetic(),
        blend(),
        calculations(),
        channel_combiner(),
        compound_arithmetic(),
        set_channels(),
        cc_composite(),
    ]
}
