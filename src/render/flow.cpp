#include "render/flow.h"

namespace aa {

Flow opticalFlow(const Image& a, const Image&, const FlowOptions&) { return {Plane(a.width(), a.height()), Plane(a.width(), a.height())}; }
Image interpolateFrames(const Image& a, const Image& b, const Flow&, const Flow&, double t) {
  Image r = a.clone(), q = b.clone();
  r.toPremul();
  q.toPremul();
  for (int y = 0; y < r.height(); ++y)
    for (int x = 0; x < r.width(); ++x) r.at(x, y) = lerp(r.at(x, y), q.get(x, y), float(t));
  return r;
}

}  // namespace aa
