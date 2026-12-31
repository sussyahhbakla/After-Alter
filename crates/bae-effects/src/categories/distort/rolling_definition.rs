use crate::catalog::DefBuilder;

pub(super) fn definition() -> DefBuilder {
    DefBuilder::stored("ADBE Rolling Shutter")
}

pub(super) fn options() -> Vec<(u32, Vec<String>)> {
    vec![
        (
            2,
            [
                "顶层 -> 底部",
                "底部 -> 顶层",
                "左边 -> 右边",
                "右边 -> 左边",
            ]
            .map(str::to_owned)
            .to_vec(),
        ),
        (4, ["变形", "像素运动"].map(str::to_owned).to_vec()),
    ]
}
