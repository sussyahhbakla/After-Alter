use crate::catalog::DefBuilder;

pub(super) fn definition() -> DefBuilder {
    DefBuilder::stored("ADBE SubspaceStabilizer")
}

pub(super) fn options() -> Vec<(u32, Vec<String>)> {
    vec![
        (19, ["平滑运动", "无运动"].map(str::to_owned).to_vec()),
        (
            28,
            ["位置", "位置、缩放、旋转", "透视", "子空间变形"]
                .map(str::to_owned)
                .to_vec(),
        ),
        (
            22,
            [
                "仅稳定",
                "稳定、裁剪",
                "稳定、裁剪、自动缩放",
                "稳定、人工合成边缘",
            ]
            .map(str::to_owned)
            .to_vec(),
        ),
        (37, ["自动减小", "增强减小"].map(str::to_owned).to_vec()),
        (
            47,
            [
                "稳定",
                "(-",
                "可逆稳定",
                "反向稳定",
                "向目标应用运动",
                "在原始图层上向目标应用运动",
            ]
            .map(str::to_owned)
            .to_vec(),
        ),
    ]
}
