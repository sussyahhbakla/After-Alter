use crate::{Builtin, catalog::DefBuilder, rust_builtin};
use std::sync::Arc;
pub(super) fn entry() -> Builtin {
    let (mut def, labels) = DefBuilder::stored("ADBE 3D Tracker").build();
    for p in &mut def.params {
        p.flags.hidden = matches!(p.id, 1 | 11 | 400 | 314 | 311 | 312 | 305);
    }
    let mut entry = rust_builtin(
        (Arc::new(super::track_points::TrackPoints(def)), labels),
        "camera-tracker",
        "3D 摄像机跟踪器",
        &["camera", "tracking", "跟踪"],
    );
    entry.info.param_options_zh = vec![
        (403, vec!["视图的固定角度", "变量缩放", "(-", "指定视角"]),
        (405, vec!["2D 源", "3D 已解析"]),
        (
            410,
            vec!["自动检测", "(-", "典型", "最平场景", "三脚架全景"],
        ),
    ]
    .into_iter()
    .map(|(k, s)| (k, s.into_iter().map(String::from).collect()))
    .collect();
    entry
}
