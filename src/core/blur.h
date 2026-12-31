// Blurs used everywhere: effects, mask feather, layer styles, glows, shadows, text blur.
// Images must be premultiplied (a straight image is converted first). Radii are in buffer pixels.
#pragma once
#include "core/image.h"

namespace aa {

/// A true Gaussian. With Edge::Transparent and `grow`, the result is enlarged so that no visible tail is cut off.
Image gaussianBlur(const Image& in, double sigmaX, double sigmaY, Edge edge = Edge::Transparent, bool grow = true);
Plane gaussianBlur(const Plane& in, double sigmaX, double sigmaY, Edge edge = Edge::Transparent, bool grow = false);

/// Repeated box blur; `radius` may be fractional and the box is 2 * radius + 1 pixels wide. Three iterations look
/// close to Gaussian, one has hard edges.
Image boxBlur(const Image& in, double radiusX, double radiusY, int iterations = 1, Edge edge = Edge::Transparent,
              bool grow = true);
Plane boxBlur(const Plane& in, double radiusX, double radiusY, int iterations = 1, Edge edge = Edge::Transparent,
              bool grow = false);

/// Pixels a Gaussian of this sigma can visibly reach.
inline int gaussianReach(double sigma) { return sigma <= 0 ? 0 : int(std::ceil(sigma * 3.0)) + 1; }

}  // namespace aa
