use crate::catalog::DefBuilder;

pub(super) fn lens() -> DefBuilder {
    DefBuilder::stored("ADBE Camera Lens Blur")
}

pub(super) fn bilateral() -> DefBuilder {
    DefBuilder::stored("ADBE Bilateral")
}

pub(super) fn smart() -> DefBuilder {
    DefBuilder::stored("ADBE Smart Blur")
}

pub(super) fn channel() -> DefBuilder {
    DefBuilder::stored("ADBE Channel Blur")
}

pub(super) fn radial() -> DefBuilder {
    DefBuilder::stored("CC Radial Blur")
}

pub(super) fn radial_fast() -> DefBuilder {
    DefBuilder::stored("CC Radial Fast Blur")
}

pub(super) fn vector() -> DefBuilder {
    DefBuilder::stored("CC Vector Blur")
}

pub(super) fn cross() -> DefBuilder {
    DefBuilder::stored("CS CrossBlur")
}

pub(crate) fn options(m: &str, id: u32) -> Option<&'static [&'static str]> {
    Some(match (m, id) {
        ("ADBE Camera Lens Blur", 3) => &[
            "三角形",
            "正方形",
            "五边形",
            "六边形",
            "七边形",
            "八边形",
            "九边形",
            "十边形",
        ],
        ("ADBE Camera Lens Blur", 11) => &["明亮度", "红色", "绿色", "蓝色", "Alpha"],
        ("ADBE Camera Lens Blur", 12) => &["图居中", "拉伸图以适合"],
        ("ADBE Smart Blur", 3) => &["正常", "仅限边缘", "叠加边缘"],
        ("ADBE Channel Blur", 6) => &["水平和垂直", "水平", "垂直"],
        ("CC Radial Blur", 1) => &[
            "Straight Zoom",
            "Fading Zoom",
            "Centered Zoom",
            "(-",
            "Rotate",
            "Scratch",
            "Rotate Fading",
        ],
        ("CC Radial Fast Blur", 3) => &["Standard", "Brightest", "Darkest"],
        ("CC Vector Blur", 1) => &[
            "Natural",
            "Constant Length",
            "Perpendicular",
            "Direction Center",
            "Direction Fading",
        ],
        ("CC Vector Blur", 6) => &[
            "Red",
            "Green",
            "Blue",
            "Alpha",
            "Luminance",
            "Lightness",
            "Hue",
            "Saturation",
        ],
        ("CS CrossBlur", 3) => &["Blend", "Add", "Screen", "Multiply", "Lighten", "Darken"],
        _ => return None,
    })
}
