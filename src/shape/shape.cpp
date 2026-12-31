#include "shape/shape.h"

namespace aa::shape {

Drawing build(Evaluator&, const Comp&, const Layer&, double) { return {}; }
Outline merge(const std::vector<Outline>& parts, Merge) {
  Outline r;
  for (auto& p : parts) r.insert(r.end(), p.begin(), p.end());
  return r;
}
Outline offset(const Outline& o, double, Join, double) { return o; }
Outline trim(const Outline& o, double, double, double, bool) { return o; }

}  // namespace aa::shape
