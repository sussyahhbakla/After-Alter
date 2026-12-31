use crate::catalog::DefBuilder;

pub(super) fn add_grain() -> DefBuilder {
    DefBuilder::stored("VISINF Grain Implant")
}

pub(super) fn match_grain() -> DefBuilder {
    DefBuilder::stored("VISINF Grain Duplication")
}

pub(super) fn remove_grain() -> DefBuilder {
    DefBuilder::stored("VISINF Grain Removal")
}

pub(crate) fn options(m: &str, id: u32) -> Option<&'static [&'static str]> {
    Some(match (m, id) {
        ("VISINF Grain Implant", 21) => &["预览", "混合遮罩", "最终输出"],
        ("VISINF Grain Implant", 27) => &[
            "[无]",
            "(-",
            "Eastman Color Neg II 100T (5247)",
            "Eastman EXR 100T (5248)",
            "Eastman Color Neg 100T (5254)",
            "Kodak Vision 200T (5274)",
            "Kodak Vision 250D (5246)",
            "Kodak Vision 320T (5277)",
            "Eastman Color High Speed Neg 400T (5294)",
            "Kodak Vision 500T (5279)",
            "Kodak Expression 500T (5284)",
            "Eastman EXR 500T (5296)",
            "Eastman EXR 50D (5245)",
            "Kodak Vision 800T (5289)",
            "Kodak SFX 200T",
        ],
        ("VISINF Grain Implant", 14) => &["胶片", "相乘", "相加", "滤色", "叠加"],
        ("VISINF Grain Implant", 63) => &["相乘", "滤色"],
        ("VISINF Grain Implant", 57) => &[
            "关闭",
            "(-",
            "RGB",
            "色相",
            "色度",
            "明亮度",
            "红色通道",
            "绿色通道",
            "蓝色通道",
        ],
        ("VISINF Grain Implant", 62) => &["强度", "Alpha", "反转强度", "反转 Alpha"],
        ("VISINF Grain Implant", 61) => &["居中", "伸缩以适合"],
        ("VISINF Grain Duplication", 2) => {
            &["预览", "杂色样本", "补偿范例", "混合遮罩", "最终输出"]
        }
        ("VISINF Grain Duplication", 29) => &["胶片", "相乘", "相加", "滤色", "叠加"],
        ("VISINF Grain Duplication", 18) => &["自动", "手动"],
        ("VISINF Grain Duplication", 153) => &["相乘", "滤色"],
        ("VISINF Grain Duplication", 147) => &[
            "关闭",
            "(-",
            "RGB",
            "色相",
            "色度",
            "明亮度",
            "红色通道",
            "绿色通道",
            "蓝色通道",
        ],
        ("VISINF Grain Duplication", 152) => &["强度", "Alpha", "反转强度", "反转 Alpha"],
        ("VISINF Grain Duplication", 151) => &["居中", "伸缩以适合"],
        ("VISINF Grain Removal", 15) => &["预览", "杂色样本", "混合遮罩", "最终输出"],
        ("VISINF Grain Removal", 59) => &["多通道", "单通道"],
        ("VISINF Grain Removal", 21) => &["自动", "手动"],
        ("VISINF Grain Removal", 72) => &["相乘", "滤色"],
        ("VISINF Grain Removal", 23) => &[
            "关闭",
            "(-",
            "RGB",
            "色相",
            "色度",
            "明亮度",
            "红色通道",
            "绿色通道",
            "蓝色通道",
        ],
        ("VISINF Grain Removal", 71) => &["强度", "Alpha", "反转强度", "反转 Alpha"],
        ("VISINF Grain Removal", 70) => &["居中", "伸缩以适合"],
        _ => return None,
    })
}
