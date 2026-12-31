// Layer styles: Photoshop's drop shadows, glows, bevels, overlays and strokes, applied after a layer's effects and
// transform.
#pragma once
#include "render/blend.h"
#include "render/evaluator.h"

namespace aa {

/// How a layer goes onto the comp, once its styles are known. Styles have blend modes of their own that act on the
/// comp below, so they are composited rather than baked into the layer.
struct StyledLayer {
  struct Pass {
    Image image;               // premultiplied, buffer space
    BlendMode mode = BlendMode::Normal;
    float opacity = 1;
  };
  std::vector<Pass> passes;    // back to front; includes the layer itself, already at fill opacity
};

/// True when any style is switched on or the blending options differ from the defaults.
bool hasStyles(const Layer& l);
/// `in` is the finished layer in comp buffer space; `scale` is the render resolution times the layer's own scale when
/// styles follow it (they do not in After Effects, so this is just the resolution). `mode` is the layer's blend mode.
StyledLayer applyStyles(Evaluator& ev, const Comp& c, const Layer& l, double compTime, Image in, double scale, BlendMode mode);

}  // namespace aa
