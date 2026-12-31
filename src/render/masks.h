// Layer masks: which part of a layer shows.
#pragma once
#include "core/image.h"
#include "render/evaluator.h"

namespace aa {

/// Combined coverage of a layer's masks over the buffer rectangle `area` (render resolution, origin included), or
/// nothing when the layer has no mask that does anything. `toBuffer` maps layer space to buffer space.
/// Handles modes, opacity, inversion, expansion, feather (also per-vertex) and RotoBezier paths.
bool maskCoverage(Evaluator& ev, const Comp& c, const Layer& l, double compTime, const Mat3& toBuffer,
                  const RectI& area, Plane& out);

/// Coverage of one path with feather and expansion, for effects that draw with masks (Fill, Compositing Options).
/// Feather is the full width of the soft edge in buffer pixels, expansion likewise in buffer pixels.
Plane pathCoverage(const PathData& path, const Mat3& toBuffer, const RectI& area, Vec2 feather = {}, double expansion = 0);

/// Straight or curved, with RotoBezier tangents worked out.
PathData resolvedPath(const PathData& p);

}  // namespace aa
