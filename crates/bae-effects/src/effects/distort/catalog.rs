//! AE 26 parameter disk IDs and scripting values. Points are recorded against
//! the 640 × 360 layer used for the reference dump.
use super::*;
use crate::catalog::DefBuilder;

fn transform() -> DefBuilder {
    DefBuilder::stored("ADBE Geometry2")
}

fn turbulent_displace() -> DefBuilder {
    DefBuilder::stored("ADBE Turbulent Displace")
}

fn wave_warp() -> DefBuilder {
    DefBuilder::stored("ADBE Wave Warp")
}

fn bulge() -> DefBuilder {
    DefBuilder::stored("ADBE Bulge")
}

fn twirl() -> DefBuilder {
    DefBuilder::stored("ADBE Twirl")
}

fn polar_coordinates() -> DefBuilder {
    DefBuilder::stored("ADBE Polar Coordinates")
}

fn corner_pin() -> DefBuilder {
    DefBuilder::stored("ADBE Corner Pin")
}

fn offset() -> DefBuilder {
    DefBuilder::stored("ADBE Offset")
}

fn mirror() -> DefBuilder {
    DefBuilder::stored("ADBE Mirror")
}

fn spherize() -> DefBuilder {
    DefBuilder::stored("ADBE Spherize")
}

fn ripple() -> DefBuilder {
    DefBuilder::stored("ADBE Ripple")
}

fn optics_compensation() -> DefBuilder {
    DefBuilder::stored("ADBE Optics Compensation")
}

pub(crate) fn entries() -> Vec<Builtin> {
    [
        (Kind::Transform, transform(), "transform", "变换"),
        (
            Kind::TurbulentDisplace,
            turbulent_displace(),
            "turbulent-displace",
            "湍流置换",
        ),
        (Kind::WaveWarp, wave_warp(), "wave-warp", "波形变形"),
        (Kind::Bulge, bulge(), "bulge", "凸出"),
        (Kind::Twirl, twirl(), "twirl", "旋转扭曲"),
        (
            Kind::PolarCoordinates,
            polar_coordinates(),
            "polar-coordinates",
            "极坐标",
        ),
        (Kind::CornerPin, corner_pin(), "corner-pin", "边角定位"),
        (Kind::Offset, offset(), "offset", "偏移"),
        (Kind::Mirror, mirror(), "mirror", "镜像"),
        (Kind::Spherize, spherize(), "spherize", "球面化"),
        (Kind::Ripple, ripple(), "ripple", "波纹"),
        (
            Kind::OpticsCompensation,
            optics_compensation(),
            "optics-compensation",
            "光学补偿",
        ),
    ]
    .into_iter()
    .map(|(kind, b, id, zh)| {
        let (def, names) = b.reference_points().build();
        rust_builtin(
            (Arc::new(Distortion { kind, def }), names),
            id,
            zh,
            &[id, zh],
        )
    })
    .collect()
}
/// Chinese popup labels in AE menu order.
pub fn options_zh(name: &str, id: u32) -> Option<&'static [&'static str]> {
    Some(match (name, id) {
        ("ADBE Geometry2", 12) => &["双线性", "双立方"],
        ("ADBE Turbulent Displace", 1) => &[
            "湍流",
            "凸出",
            "扭转",
            "(-",
            "湍流较平滑",
            "凸出较平滑",
            "扭转较平滑",
            "(-",
            "垂直置换",
            "水平置换",
            "交叉置换",
        ],
        ("ADBE Turbulent Displace", 12) => &[
            "无",
            "(-",
            "全部固定",
            "水平固定",
            "垂直固定",
            "左侧固定",
            "右侧固定",
            "顶部固定",
            "底部固定",
            "(-",
            "锁定全部固定",
            "锁定水平固定",
            "锁定垂直固定",
            "锁定左侧固定",
            "锁定右侧固定",
            "锁定顶部固定",
            "锁定底部固定",
        ],
        ("ADBE Turbulent Displace", 14) => &["低", "高"],
        ("ADBE Wave Warp", 1) => &[
            "正弦",
            "正方形",
            "三角形",
            "锯齿",
            "圆形",
            "半圆形",
            "非圆形",
            "杂色",
            "平滑杂色",
        ],
        ("ADBE Wave Warp", 6) => &[
            "无",
            "全部边缘",
            "居中",
            "(-",
            "左侧边缘",
            "顶部边缘",
            "右侧边缘",
            "底部边缘",
            "(-",
            "水平边缘",
            "垂直边缘",
        ],
        ("ADBE Wave Warp", 8) => &["低", "中", "高"],
        ("ADBE Bulge", 6) => &["低", "高"],
        ("ADBE Polar Coordinates", 2) => &["矩形到极线", "极线到矩形"],
        ("ADBE Ripple", 3) => &["不对称", "对称"],
        ("ADBE Optics Compensation", 3) => &["水平", "垂直", "对角"],
        ("ADBE Optics Compensation", 6) => &["关闭", "最大 2X", "最大 4X", "无限"],
        _ => return None,
    })
}
