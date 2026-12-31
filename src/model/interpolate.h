// Keyframe maths: temporal easing, arc-length motion paths, path and orientation blending.
//
// Ported from py-aep's resolvers/interpolation.py (MIT, see THIRD_PARTY.md), which was fitted to After Effects 2026
// and reproduces it to about 1e-12. The order of the floating point operations is part of the algorithm: the arc
// length fit has near-ties that rounding decides, so do not "simplify" expressions here.
#pragma once
#include <array>
#include <vector>

#include "core/math.h"
#include "model/value.h"

namespace aa::interp {

inline constexpr double kDefaultInfluence = 100.0 / 6.0;  // percent

/// One side of a segment: `speed` in units per second and `influence` as a fraction of the span, or linear.
struct Side {
  bool linear = true;
  double speed = 0, influence = 0;
};

/// One dimension of a segment from v0 to v1 lasting `dt` seconds, evaluated `x` seconds in.
double easedValue(double v0, double v1, Side out, Side in, double dt, double x);

/// The sides a key inserted `x` seconds into a segment needs so that the curve stays exactly as it was.
/// Order: left key's out, new key's in, new key's out, right key's in.
std::array<Side, 4> splitSegment(double v0, double v1, Side out, Side in, double dt, double x);

/// 0..1 progress for values that ease as a whole (paths, gradients), where speed 1 means "along the chord".
double progress(Side out, Side in, double x01);
/// Likewise for Orientation, over a span of `dt` seconds.
double orientationProgress(Side out, Side in, double dt, double x);
/// Likewise for colours; speeds are in 0..255 units per second along the straight line of length `distance`.
double colorProgress(Side out, Side in, double dt, double distance, double x);
double colorDistance(const Value& a, const Value& b);

/// How After Effects measures a property's motion path. Values are multiplied by `scale` before measuring.
struct ArcMetric {
  double accuracy = 1e-4;
  std::array<double, 3> scale{1, 1, 1};
  double speedDivisor = 1;  // reported speed / measured speed
  bool operator==(const ArcMetric&) const = default;
};

/// A spatial segment's four control points.
using Curve3 = std::array<Vec3, 4>;
Vec3 pointOn(const Curve3& c, double t);
Vec3 derivativeOn(const Curve3& c, double t);

/// After Effects' arc-length model of one spatial segment.
class ArcSpline {
 public:
  ArcSpline(const Curve3& measured, double accuracy);
  double length = 0;
  /// The curve parameter at a distance from the start.
  double parameterAt(double distance) const;

 private:
  std::vector<Vec2> knots_;
};
/// Cached per thread; every frame of an animation asks for the same few.
const ArcSpline& arcSpline(const Curve3& measured, double accuracy);

/// Distance travelled `x` seconds into a span of `dt` seconds covering `distance`.
double distanceAt(Side out, Side in, double dt, double distance, double x);
/// The inverse: seconds at which `travelled` has been covered.
double timeAtDistance(Side out, Side in, double dt, double distance, double travelled);

/// De Casteljau split; tangents are relative to their points.
struct PathSplit { Vec3 leftOut, newIn, point, newOut, rightIn; };
PathSplit splitPath(const Curve3& c, double u);

/// Shortest-arc quaternion blend of two Orientation values in degrees.
Vec3 slerpOrientation(Vec3 a, Vec3 b, double t);

/// Blends two paths; the one with fewer vertices is subdivided first, as After Effects does.
PathData blendPaths(const PathData& a, const PathData& b, double t);
GradientData blendGradients(const GradientData& a, const GradientData& b, double t);

}  // namespace aa::interp
