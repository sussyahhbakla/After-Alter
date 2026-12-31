use super::*;
use crate::catalog::DefBuilder;

fn mesh_warp() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE MESH WARP").build();
    rust_builtin(
        (
            Arc::new(Warp {
                def,
                kind: Kind::MeshWarp,
            }),
            labels,
        ),
        "mesh-warp",
        "网格变形",
        &["mesh-warp", "扭曲"],
    )
}

fn bezier_warp() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE BEZMESH").build();
    rust_builtin(
        (
            Arc::new(Warp {
                def,
                kind: Kind::BezierWarp,
            }),
            labels,
        ),
        "bezier-warp",
        "贝塞尔曲线变形",
        &["bezier-warp", "扭曲"],
    )
}

fn magnify() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE Magnify").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Warp {
                def,
                kind: Kind::Magnify,
            }),
            labels,
        ),
        "magnify",
        "放大",
        &["magnify", "扭曲"],
    );
    effect
        .info
        .param_options_zh
        .push((10, ["圆形", "正方形"].map(str::to_owned).to_vec()));
    effect.info.param_options_zh.push((
        11,
        ["无", "大小至放大率", "大小和羽化至放大率"]
            .map(str::to_owned)
            .to_vec(),
    ));
    effect
        .info
        .param_options_zh
        .push((8, ["标准", "柔和", "散布"].map(str::to_owned).to_vec()));
    effect.info.param_options_zh.push((
        12,
        [
            "无",
            "正常",
            "(-",
            "相加",
            "相乘",
            "滤色",
            "叠加",
            "柔光",
            "强光",
            "(-",
            "颜色减淡",
            "颜色加深",
            "(-",
            "变暗",
            "变亮",
            "差值",
            "排除",
            "(-",
            "色相",
            "饱和度",
            "颜色",
            "发光度",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect
}

fn warp() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE WRPMESH").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Warp {
                def,
                kind: Kind::Warp,
            }),
            labels,
        ),
        "warp",
        "变形",
        &["warp", "扭曲"],
    );
    effect.info.param_options_zh.push((
        1,
        [
            "弧",
            "下弧形",
            "上弧形",
            "弓形",
            "凸出",
            "下抽壳",
            "上抽壳",
            "标记",
            "波形",
            "鱼",
            "上升",
            "白点",
            "膨胀",
            "扭转",
            "挤压",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect
        .info
        .param_options_zh
        .push((2, ["水平", "垂直"].map(str::to_owned).to_vec()));
    effect
}

fn cc_power_pin() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Power Pin").build();
    rust_builtin(
        (
            Arc::new(super::super::Distortion {
                def,
                kind: super::super::Kind::PowerPin,
            }),
            labels,
        ),
        "cc-power-pin",
        "CC Power Pin",
        &["cc-power-pin", "透视定位"],
    )
}

fn cc_page_turn() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Page Turn").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Warp {
                def,
                kind: Kind::CcPageTurn,
            }),
            labels,
        ),
        "cc-page-turn",
        "CC Page Turn",
        &["cc-page-turn", "翻页"],
    );
    effect.info.param_options_zh.push((
        8,
        [
            "Classic UI",
            "(-",
            "Top Left Corner",
            "Top Right Corner",
            "Bottom Left Corner",
            "Bottom Right Corner",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect.info.param_options_zh.push((
        7,
        ["Front & Back Page", "Back Page", "Front Page"]
            .map(str::to_owned)
            .to_vec(),
    ));
    effect
}

fn cc_lens() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Lens").build();
    rust_builtin(
        (
            Arc::new(Warp {
                def,
                kind: Kind::CcLens,
            }),
            labels,
        ),
        "cc-lens",
        "CC Lens",
        &["cc-lens", "镜头"],
    )
}

fn cc_bend_it() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Bend It").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Warp {
                def,
                kind: Kind::CcBendIt,
            }),
            labels,
        ),
        "cc-bend-it",
        "CC Bend It",
        &["cc-bend-it", "弯曲"],
    );
    effect.info.param_options_zh.push((
        4,
        ["None", "Static", "Bend", "Mirror"]
            .map(str::to_owned)
            .to_vec(),
    ));
    effect
        .info
        .param_options_zh
        .push((5, ["Legal", "Extended"].map(str::to_owned).to_vec()));
    effect
}

fn cc_tiler() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Tiler").build();
    rust_builtin(
        (
            Arc::new(Warp {
                def,
                kind: Kind::CcTiler,
            }),
            labels,
        ),
        "cc-tiler",
        "CC Tiler",
        &["cc-tiler", "拼贴"],
    )
}

fn cc_griddler() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Griddler").build();
    rust_builtin(
        (
            Arc::new(Warp {
                def,
                kind: Kind::CcGriddler,
            }),
            labels,
        ),
        "cc-griddler",
        "CC Griddler",
        &["cc-griddler", "网格"],
    )
}

fn detail_preserving_upscale() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE Upscale").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Warp {
                def,
                kind: Kind::DetailPreservingUpscale,
            }),
            labels,
        ),
        "detail-preserving-upscale",
        "保留细节放大",
        &["detail-preserving-upscale", "扭曲"],
    );
    effect
        .info
        .param_options_zh
        .push((5, ["保留细节", "双立方"].map(str::to_owned).to_vec()));
    effect
}

pub(crate) fn entries() -> Vec<Builtin> {
    vec![
        mesh_warp(),
        bezier_warp(),
        magnify(),
        warp(),
        cc_power_pin(),
        cc_page_turn(),
        cc_lens(),
        cc_bend_it(),
        cc_tiler(),
        cc_griddler(),
        detail_preserving_upscale(),
    ]
}
