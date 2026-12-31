// Optical flow: per-pixel motion between two frames. Used by Pixel Motion frame blending, Timewarp, Pixel Motion Blur,
// Warp Stabilizer and friends.
#pragma once
#include "core/image.h"

namespace aa {

/// (dx, dy) in pixels from each pixel of `a` to the matching place in `b`.
struct Flow {
  Plane x, y;
  bool empty() const { return x.empty(); }
};
struct FlowOptions {
  double detail = 40;       // 0..100: "Vector Detail", how fine the motion field is
  double smoothness = 75;   // 0..100
  int maxDisplacement = 0;  // pixels; 0 = a quarter of the image
};
Flow opticalFlow(const Image& a, const Image& b, const FlowOptions& o = {});

/// The picture at fraction t between frames a (t = 0) and b (t = 1), handling occlusions. Premultiplied.
Image interpolateFrames(const Image& a, const Image& b, const Flow& ab, const Flow& ba, double t);

}  // namespace aa
