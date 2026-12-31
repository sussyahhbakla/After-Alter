// Anti-aliased polygon filling with exact area coverage.
#pragma once
#include "core/image.h"
#include "core/path.h"

namespace aa {

enum class FillRule : uint8_t { NonZero, EvenOdd };

/// Coverage 0..1 of the polygons over the pixel rectangle `r`; the result's origin is r's corner. Polygon
/// coordinates are in the same space as `r` and every polygon is treated as closed.
Plane rasterize(const std::vector<Polyline>& polys, const RectI& r, FillRule rule = FillRule::NonZero);

/// Transform, flatten and fill. Handles perspective matrices.
Plane fillOutline(const Outline& o, const Mat3& m, const RectI& r, FillRule rule = FillRule::NonZero);
/// Stroke in the outline's own space (so the pen is transformed too), then fill.
Plane strokeOutline(const Outline& o, const StrokeStyle& s, const Mat3& m, const RectI& r);

/// Paints `color` (straight) through a coverage plane onto a premultiplied image, "over" what is there.
void paint(Image& dst, const Plane& coverage, Px color);

}  // namespace aa
