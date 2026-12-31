// Vector outlines: conversion from property paths, flattening, measuring, trimming, dashing and stroking.
// Coordinates are whatever space the caller works in; transform before flattening so curves stay smooth on screen.
#pragma once
#include <vector>

#include "core/math.h"

namespace aa {

struct PathData;

/// One sub-path of cubic segments: p0, then (c1, c2, p) per segment. A closed contour repeats p0 at the end.
struct Contour {
  std::vector<Vec2> pts;
  bool closed = true;
  size_t segments() const { return pts.size() < 4 ? 0 : (pts.size() - 1) / 3; }
  void moveTo(Vec2 p) { pts = {p}; }
  void lineTo(Vec2 p) {
    Vec2 a = pts.back();
    pts.push_back(lerp(a, p, 1.0 / 3)); pts.push_back(lerp(a, p, 2.0 / 3)); pts.push_back(p);
  }
  void cubicTo(Vec2 c1, Vec2 c2, Vec2 p) { pts.push_back(c1); pts.push_back(c2); pts.push_back(p); }
  void close();  // adds a closing line if the last point is not p0
  void reverse();
};
using Outline = std::vector<Contour>;

Contour toContour(const PathData& p);
PathData toPathData(const Contour& c);
/// Affine maps are exact. For perspective, flatten first and transform the points.
Outline transformed(const Outline& o, const Mat3& m);
RectD bounds(const Outline& o);  // tight, including curve extrema; empty() when there is nothing

using Polyline = std::vector<Vec2>;  // closed ones do not repeat the first point
/// `tolerance` is the largest distance allowed between the curve and the lines, in the outline's units.
Polyline flatten(const Contour& c, double tolerance = 0.05);

/// Arc-length queries on a contour.
class PathMeasure {
 public:
  explicit PathMeasure(const Contour& c);
  double length() const { return total_; }
  struct At { Vec2 point, tangent; size_t segment; double t; };
  At at(double distance) const;  // clamps to the ends
  /// The part between two distances (a < b), as an open contour. Closed contours may wrap past their start.
  Contour slice(double a, double b) const;

 private:
  void locate(double d, size_t& seg, double& t) const;
  Contour c_;
  std::vector<double> start_;               // distance at which each segment starts
  std::vector<std::array<double, 33>> table_;  // cumulative length within a segment at 32 equal parameter steps
  double total_ = 0;
};

enum class Cap : uint8_t { Butt = 1, Round = 2, Square = 3 };    // numbered as After Effects does
enum class Join : uint8_t { Miter = 1, Round = 2, Bevel = 3 };
struct StrokeStyle {
  double width = 1;
  Cap cap = Cap::Butt;
  Join join = Join::Miter;
  double miterLimit = 4;
  std::vector<double> dashes;  // on, off, on, off... empty = solid
  double dashOffset = 0;
};
Outline dashed(const Outline& o, const std::vector<double>& pattern, double offset);
/// Polygons covering the stroke; fill them together with FillRule::NonZero. All wind the same way.
std::vector<Polyline> strokePolygons(const Outline& o, const StrokeStyle& s, double tolerance = 0.05);

// Ready-made shapes, starting and turning the way After Effects draws them (`reversed` = its "reverse direction").
Contour ellipseContour(Vec2 center, Vec2 radii, bool reversed = false);
Contour rectContour(Vec2 center, Vec2 size, double roundness = 0, bool reversed = false);

}  // namespace aa
