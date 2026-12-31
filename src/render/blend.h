// The 38 blend modes.
#pragma once
#include "core/image.h"
#include "model/project.h"

namespace aa {

/// Blends straight source colour over straight backdrop colour, before alpha is applied. Only for modes that work on
/// colour; Dissolve, stencils, silhouettes, Alpha Add and Luminescent Premul are handled by composite().
Px blendColor(BlendMode m, Px src, Px backdrop);

struct CompositeOptions {
  BlendMode mode = BlendMode::Normal;
  float opacity = 1;
  const Plane* coverage = nullptr;     // extra per-pixel opacity in dst space (track matte), or null
  bool preserveTransparency = false;   // "T" switch: keep the backdrop's alpha
  bool linear = false;                 // "Blend Colors Using 1.0 Gamma"
  bool clampColors = false;            // 8 and 16 bpc projects
  uint32_t seed = 0;                   // Dissolve pattern; Dancing Dissolve passes the frame number
  bool channels[3] = {true, true, true};  // layer style "Advanced Blending" channel switches
};
/// Composites premultiplied `src` onto premultiplied `dst`, matching pixels by origin (ox, oy).
void composite(Image& dst, const Image& src, const CompositeOptions& o = {});

/// Menu numbers used by shape items and inter-character blending (1 = Normal, 4 = Multiply, ...).
BlendMode shapeBlendMode(int menu);
/// Menu numbers used by layer styles ("dropShadow/mode2": 5 = Multiply, 11 = Screen, ...).
BlendMode styleBlendMode(int menu);

}  // namespace aa
