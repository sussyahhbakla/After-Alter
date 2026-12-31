use super::*;
use crate::{Builtin, catalog::DefBuilder, rust_builtin};
use std::sync::Arc;

pub(crate) fn radio_waves() -> Builtin {
    let (def, names) = DefBuilder::stored("APC Radio Waves").build();
    let mut fx = rust_builtin(
        (Arc::new(RadioWaves { def }), names),
        "radio-waves",
        "无线电波",
        &["Radio Waves", "波纹"],
    );
    fx.info.param_options_zh.extend([
        (6, vec!["生成".into(), "每帧".into()]),
        (2, vec!["多边形".into(), "图像等高线".into(), "蒙版".into()]),
        (
            22,
            vec![
                "强度".into(),
                "红色".into(),
                "绿色".into(),
                "蓝色".into(),
                "Alpha".into(),
                "色相".into(),
                "亮度".into(),
                "饱和度".into(),
                "值".into(),
            ],
        ),
        (
            48,
            vec![
                "正方形".into(),
                "三角形".into(),
                "出点锯齿".into(),
                "入点锯齿".into(),
                "高斯分布".into(),
                "铃铛".into(),
                "曲线".into(),
            ],
        ),
    ]);
    fx
}

pub(crate) fn paint_bucket() -> Builtin {
    let (def, names) = DefBuilder::stored("ADBE Paint Bucket").build();
    let mut fx = rust_builtin(
        (Arc::new(PaintBucket { def }), names),
        "paint-bucket",
        "油漆桶",
        &["Paint Bucket", "油漆"],
    );
    fx.info.param_options_zh.extend([
        (
            4,
            vec![
                "颜色和 Alpha".into(),
                "直接颜色".into(),
                "(-".into(),
                "透明度".into(),
                "不透明度".into(),
                "Alpha 通道".into(),
            ],
        ),
        (
            8,
            vec![
                "消除锯齿".into(),
                "羽化".into(),
                "扩展".into(),
                "阻塞".into(),
                "描边".into(),
            ],
        ),
        (
            11,
            vec![
                "仅填充".into(),
                "正常".into(),
                "模板 Alpha".into(),
                "(-".into(),
                "相加".into(),
                "相乘".into(),
                "滤色".into(),
                "叠加".into(),
                "柔光".into(),
                "强光".into(),
                "(-".into(),
                "颜色减淡".into(),
                "颜色加深".into(),
                "(-".into(),
                "变暗".into(),
                "变亮".into(),
                "差值".into(),
                "排除".into(),
                "(-".into(),
                "色相".into(),
                "饱和度".into(),
                "颜色".into(),
                "发光度".into(),
            ],
        ),
    ]);
    fx
}

pub(crate) fn cc_light_rays() -> Builtin {
    let (def, names) = DefBuilder::stored("CC Light Rays").build();
    let mut fx = rust_builtin(
        (Arc::new(LightRays { def }), names),
        "cc-light-rays",
        "CC Light Rays",
        &["CC Light Rays", "光线"],
    );
    fx.info.param_options_zh.extend([
        (5, vec!["Round".into(), "Square".into()]),
        (
            9,
            vec![
                "None".into(),
                "Add".into(),
                "Lighten".into(),
                "Screen".into(),
            ],
        ),
    ]);
    fx
}

pub(crate) fn cc_light_burst_2_5() -> Builtin {
    let (def, names) = DefBuilder::stored("CC Light Burst 2.5").build();
    let mut fx = rust_builtin(
        (Arc::new(LightBurst { def }), names),
        "cc-light-burst-2-5",
        "CC Light Burst 2.5",
        &["CC Light Burst 2.5", "放射"],
    );
    fx.info
        .param_options_zh
        .extend([(4, vec!["Straight".into(), "Fade".into(), "Center".into()])]);
    fx
}

pub(crate) fn eyedropper_fill() -> Builtin {
    let (mut def, names) = DefBuilder::stored("ADBE Eyedropper Fill").build();
    def.params[0].flags.relative_default = true;
    let mut fx = rust_builtin(
        (Arc::new(eyedropper::EyedropperFill { def }), names),
        "eyedropper-fill",
        "吸管填充",
        &["Eyedropper Fill", "取色"],
    );
    fx.info.param_options_zh.push((
        3,
        ["跳过空白", "全部", "全部预乘", "包括 Alpha"]
            .map(str::to_owned)
            .into(),
    ));
    fx
}
