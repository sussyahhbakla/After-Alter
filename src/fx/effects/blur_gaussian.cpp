// Gaussian Blur, its legacy version, Fast Blur and Fast Box Blur.
#include "core/blur.h"
#include "fx/effect.h"

namespace aa::fx {
namespace {

/// Blurriness b looks like a Gaussian whose sigma is 0.3 * b.
constexpr double kSigmaPerBlurriness = 0.3;
struct Dims { double x, y; };
Dims dims(int menu) { return {menu == 3 ? 0.0 : 1.0, menu == 2 ? 0.0 : 1.0}; }  // 1 both, 2 horizontal, 3 vertical

Image gaussian(Ctx& c, Image in) {
  Dims d = dims(c.i(2));
  double s = c.len(1) * kSigmaPerBlurriness;
  return gaussianBlur(in, s * d.x / c.par, s * d.y, c.b(3) ? Edge::Clamp : Edge::Transparent);
}
Image gaussianLegacy(Ctx& c, Image in) {
  Dims d = dims(c.i(2));
  double s = c.len(1) * kSigmaPerBlurriness;
  return gaussianBlur(in, s * d.x / c.par, s * d.y);
}
Image fastBox(Ctx& c, Image in) {
  Dims d = dims(c.i(3));
  return boxBlur(in, c.len(1) * d.x / c.par, c.len(1) * d.y, clamp(c.i(2), 1, 50), c.b(4) ? Edge::Clamp : Edge::Transparent);
}

}  // namespace

AA_EFFECT("ADBE Gaussian Blur 2", gaussian, Close, "", kStatic)
AA_EFFECT("ADBE Gaussian Blur", gaussianLegacy, Close, "", kStatic)
AA_EFFECT("ADBE Fast Blur", gaussian, Close, "Always uses best quality", kStatic)
AA_EFFECT("ADBE Box Blur2", fastBox, Close, "", kStatic)
AA_EFFECT("ADBE Box Blur", fastBox, Close, "", kStatic)

}  // namespace aa::fx
