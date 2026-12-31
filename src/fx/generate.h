// What the Generate effects have in common: they draw something new and then put it together with the layer.
#pragma once
#include "core/path.h"
#include "fx/effect.h"
#include "model/project.h"

namespace aa::fx {

/// The choice made in an effect's own "Blending Mode" menu. Menus differ in length and order from effect to effect,
/// so the choice is read by its text ("Soft Light"), not by its number.
struct Blending {
  bool alone = false;  // "None", "Fill Only", "Transparent": the layer's own picture is dropped
  BlendMode mode = BlendMode::Normal;
};
Blending blendingMenu(const Ctx& c, int param);

/// Puts generated `art` over the layer. Alone, only the art is left; "Stencil Alpha" keeps the layer where the art is.
Image blendArt(const Ctx& c, Image layer, Image art, Blending b);
/// The "Composite On Original" checkbox.
inline Image compositeOnOriginal(const Ctx& c, Image layer, Image art, bool on) {
  return blendArt(c, std::move(layer), std::move(art), {!on, BlendMode::Normal});
}
/// The Stroke family's menu: 1 On Original Image, 2 On Transparent, 3 Reveal Original Image.
Image applyPaintStyle(const Ctx& c, Image layer, Image art, int style);

/// For effects that recolour the layer and keep its shape: `color(x, y)` returns the new straight colour of a pixel.
/// Alone, it replaces the picture and `opacity` thins out the layer's alpha; otherwise it is blended in with `opacity`.
template <class F> Image blendColorInPlace(const Ctx& c, Image layer, Blending b, float opacity, F&& color);

/// A premultiplied picture of one colour, as opaque as the coverage says. Same place as the plane.
Image tinted(const Plane& coverage, Px color, float opacity = 1);

/// The masks an effect with "Path" and "All Masks" parameters works on.
std::vector<MaskInfo> chosenMasks(Ctx& c, int pathParam, bool all);

/// Space in which circles are round: buffer pixels widened by the pixel aspect ratio.
inline Vec2 toSquare(const Ctx& c, Vec2 p) { return {p.x * c.par, p.y}; }
/// A mask's outline in that space.
Contour squareContour(const Ctx& c, const PathData& path);

/// Pixels whose centre is at `d` from an edge, negative inside: how much of them the shape covers. `feather` is the
/// full width of a soft edge centred on the outline; without it the edge is just anti-aliased.
inline float edgeCoverage(double d, double feather) {
  if (feather <= 1) return float(clamp01(0.5 - d));
  double t = clamp01(0.5 - d / feather);
  return float(t * t * (3 - 2 * t));
}

// --- Brushes: a row of round dabs, as painted by Stroke and Write-on -------------------------------------------------

struct Dab {
  Vec2 center;           // square space
  double radius = 1;     // buffer pixels
  double hardness = 1;   // 0..1: the part of the radius that is solid
  Px color{1, 1, 1, 1};  // straight; alpha is the paint's opacity
};
/// Paints the dabs in order. Overlapping dabs build up a soft brush's edge but never exceed the opacity of the paint,
/// and later paint covers earlier paint.
Image paintDabs(const Ctx& c, const std::vector<Dab>& dabs, const RectI& area);

// --- implementation ---

namespace detail {
Px blendInPlace(Px layer, Px color, Blending b, float opacity, bool clampColors);
}
template <class F> Image blendColorInPlace(const Ctx& c, Image layer, Blending b, float opacity, F&& color) {
  layer.toStraight();
  const bool clamped = c.bpc < 32;
  forEachPixelXY(layer, [&](Px& p, int x, int y) {
    if (p.a > 0) p = detail::blendInPlace(p, color(x, y), b, opacity, clamped);
  });
  return layer;
}

}  // namespace aa::fx
