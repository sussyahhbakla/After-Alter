//! AE's Stereo 3D Controls (`ADBE Stereo 3D Controls`): the parameters the
//! stereo 3D rig's eye cameras read by expression (Layer > Camera > Create
//! Stereo 3D Rig puts it on the rig's Stereo 3D Controls layer). It draws
//! nothing.

use crate::categories::controls::Control;
use crate::{Builtin, catalog::DefBuilder, rust_builtin};
use std::sync::Arc;

pub(super) fn builtin() -> Builtin {
    let (def, labels) = DefBuilder::stored("ADBE Stereo 3D Controls").build();
    rust_builtin(
        (Arc::new(Control(def)), labels),
        "stereo-3d-controls",
        "立体 3D 控件",
        &["Stereo 3D Controls", "stereo", "立体"],
    )
}
