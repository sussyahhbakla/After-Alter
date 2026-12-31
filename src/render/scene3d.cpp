#include "render/scene3d.h"

namespace aa {

Material materialOf(Evaluator&, const Comp&, const Layer&, double) { return {}; }
SceneLight lightOf(Evaluator&, const Comp&, const Layer&, double) { return {}; }
std::vector<SceneLight> lightsOf(Evaluator&, const Comp&, double) { return {}; }

void renderScene(Image& dst, const Comp& c, const std::vector<SceneLayer>& layers, const Camera& cam,
                 const std::vector<SceneLight>&, const SceneOptions& o) {
  for (size_t i = layers.size(); i-- > 0;) {
    auto& l = layers[i];
    // Three corners are enough for an affine picture; the real implementation handles perspective.
    auto at = [&](double x, double y) { return cam.project(l.toWorld.apply({x, y, 0}), c).p; };
    Vec2 p = at(0, 0), q = at(1, 0) - p, r = at(0, 1) - p;
    Mat3 m = Mat3::scale(o.scale, o.scale) * Mat3{{q.x, r.x, p.x, q.y, r.y, p.y, 0, 0, 1}} * Mat3::scale(1 / l.imageScale, 1 / l.imageScale);
    if (!l.image || !m.invertible()) continue;
    CompositeOptions co;
    co.mode = l.blend;
    co.opacity = float(l.opacity);
    co.coverage = l.matte.get();
    co.preserveTransparency = l.preserveTransparency;
    co.linear = o.linear;
    co.clampColors = o.clampColors;
    composite(dst, warp(*l.image, m, dst.rect()), co);
  }
}

}  // namespace aa
