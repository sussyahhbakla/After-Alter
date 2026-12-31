#include "render/styles.h"

namespace aa {

bool hasStyles(const Layer&) { return false; }
StyledLayer applyStyles(Evaluator&, const Comp&, const Layer&, double, Image in, double, BlendMode mode) {
  StyledLayer r;
  r.passes.push_back({std::move(in), mode, 1.f});
  return r;
}

}  // namespace aa
