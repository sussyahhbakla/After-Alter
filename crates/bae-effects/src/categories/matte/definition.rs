use crate::catalog::DefBuilder;

pub(super) fn definition() -> DefBuilder {
    // AE 26 names the effect its tool applies "Object Matte" (BEE
    // ObjectMatteEffectName; zh 对象遮罩) and lists ADBE Samurai only under
    // _Obsolete, out of the Effects menu.
    DefBuilder::stored(bae_vision::ROTO)
}
