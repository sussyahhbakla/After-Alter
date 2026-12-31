// Resolution-independent pictures: what shape layers and text produce, and what the renderer rasterises through a
// 2D matrix or a 3D camera.
#pragma once
#include <memory>
#include <vector>

#include "core/image.h"
#include "core/path.h"
#include "core/raster.h"
#include "model/project.h"

namespace aa {

struct Paint {
  enum class Kind : uint8_t { Solid, Linear, Radial } kind = Kind::Solid;
  Color color;                      // Solid
  GradientPtr gradient;             // Linear, Radial
  Vec2 start, end;                  // in `space` coordinates
  double highlightLength = 0;       // radial: percent, -100..100
  double highlightAngle = 0;        // radial: degrees
  Mat3 space;                       // gradient space -> layer space
};

struct DrawItem {
  Outline outline;                  // in its own space
  Mat3 matrix;                      // own space -> layer space; the pen is transformed too
  bool stroke = false;
  FillRule rule = FillRule::NonZero;
  StrokeStyle style;                // when stroking
  /// Variable width strokes (taper, wave) come as ready polygons in own space; used instead of outline and style.
  std::vector<Polyline> polygons;
  Paint paint;
  double opacity = 1;
  BlendMode blend = BlendMode::Normal;
  Vec2 blur;                        // Gaussian sigma in layer pixels
};

/// Items and nested drawings, painted in order: the first is at the back.
struct Drawing {
  struct Node {
    DrawItem item;
    std::shared_ptr<Drawing> group;  // when set, `item` only supplies opacity and blend, and the group is isolated
  };
  std::vector<Node> nodes;
  void add(DrawItem i) { nodes.push_back({std::move(i), nullptr}); }
  void add(Drawing d, double opacity, BlendMode blend) {
    Node n;
    n.item.opacity = opacity;
    n.item.blend = blend;
    n.group = std::make_shared<Drawing>(std::move(d));
    nodes.push_back(std::move(n));
  }
  bool empty() const { return nodes.empty(); }
};

/// Renders through `toBuffer` (layer space -> buffer space; may be a perspective map) over the pixels of `area`.
/// Premultiplied; the origin is area's corner.
Image draw(const Drawing& d, const Mat3& toBuffer, const RectI& area);
/// Bounds in layer space. With strokes and blur included, or the bare outlines only.
RectD drawingBounds(const Drawing& d, bool includeStrokes = true);

}  // namespace aa
