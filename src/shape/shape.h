// Shape layers: groups, paths, fills, strokes and path operations.
#pragma once
#include "render/drawing.h"
#include "render/evaluator.h"

namespace aa::shape {

/// The layer's contents at a time, in layer space.
Drawing build(Evaluator& ev, const Comp& c, const Layer& l, double compTime);

/// Path operations, also used by text, masks and effects. Distances are in the outline's units.
enum class Merge { Merge = 1, Add, Subtract, Intersect, Exclude };
Outline merge(const std::vector<Outline>& parts, Merge mode);
Outline offset(const Outline& o, double amount, Join join = Join::Round, double miterLimit = 4);
Outline trim(const Outline& o, double start01, double end01, double offset01, bool individually);

}  // namespace aa::shape
