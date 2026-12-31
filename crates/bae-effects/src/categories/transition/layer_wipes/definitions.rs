use super::*;
use crate::{Builtin, catalog::DefBuilder, rust_builtin};
use std::sync::Arc;

pub(crate) fn card_wipe() -> Builtin {
    let (def, names) = DefBuilder::stored("APC CardWipeCam").build();
    let mut fx = rust_builtin(
        (
            Arc::new(LayerWipe {
                def,
                mode: Mode::CardWipe,
            }),
            names,
        ),
        "card-wipe",
        "卡片擦除",
        &["Card Wipe", "卡片"],
    );
    fx.info.param_options_zh.extend([
        (8, vec!["独立".into(), "列数受行数控制".into()]),
        (16, vec!["X".into(), "Y".into(), "随机".into()]),
        (18, vec!["正向".into(), "反向".into(), "随机".into()]),
        (
            20,
            vec![
                "从左到右".into(),
                "从右到左".into(),
                "自上而下".into(),
                "自下而上".into(),
                "左上到右下".into(),
                "右上到左下".into(),
                "左下到右上".into(),
                "右下到左上".into(),
                "渐变".into(),
            ],
        ),
        (
            28,
            vec!["摄像机位置".into(), "边角定位".into(), "合成摄像机".into()],
        ),
        (
            42,
            vec![
                "旋转 XYZ，位置".into(),
                "旋转 XZY，位置".into(),
                "旋转 YXZ，位置".into(),
                "旋转 YZX，位置".into(),
                "旋转 ZXY，位置".into(),
                "旋转 ZYX，位置".into(),
                "位置，旋转 XYZ".into(),
                "位置，旋转 XZY".into(),
                "位置，旋转 YXZ".into(),
                "位置，旋转 YZX".into(),
                "位置，旋转 ZXY".into(),
                "位置，旋转 ZYX".into(),
            ],
        ),
        (
            64,
            vec!["点光源".into(), "远光源".into(), "首选合成灯光".into()],
        ),
    ]);
    fx
}

pub(crate) fn cc_image_wipe() -> Builtin {
    let (def, names) = DefBuilder::stored("CC Image Wipe").build();
    let mut fx = rust_builtin(
        (
            Arc::new(LayerWipe {
                def,
                mode: Mode::CcImageWipe,
            }),
            names,
        ),
        "cc-image-wipe",
        "CC Image Wipe",
        &["CC Image Wipe", "图像"],
    );
    fx.info.param_options_zh.extend([(
        6,
        vec![
            "Red".into(),
            "Green".into(),
            "Blue".into(),
            "Alpha".into(),
            "Luminance".into(),
            "Lightness".into(),
            "Hue".into(),
            "Saturation".into(),
        ],
    )]);
    fx
}
