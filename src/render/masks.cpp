#include "render/masks.h"

#include "core/blur.h"
#include "core/raster.h"

namespace aa {

bool maskCoverage(Evaluator&, const Comp&, const Layer&, double, const Mat3&, const RectI&, Plane&) { return false; }
Plane pathCoverage(const PathData& path, const Mat3& m, const RectI& area, Vec2 feather, double) {
  Plane p = fillOutline({toContour(path)}, m, area);
  if (feather.x > 0 || feather.y > 0) p = gaussianBlur(p, feather.x * 0.3, feather.y * 0.3);
  return p;
}
PathData resolvedPath(const PathData& p) { return p; }

}  // namespace aa
