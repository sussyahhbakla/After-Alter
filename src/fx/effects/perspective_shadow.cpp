// Drop Shadow.
#include "core/blur.h"
#include "fx/effect.h"

namespace aa::fx {
namespace {

Image dropShadow(Ctx& c, Image in) {
  in.toPremul();
  const Px color = c.px(1);
  const float opacity = float(clamp01(c.f(2) / 255));  // stored 0..255, shown as a percentage
  const double a = deg2rad(c.angle(3)), dist = c.len(4), sigma = c.len(5) * 0.3;
  // 0 degrees points up and angles run clockwise.
  const Vec2 off{std::sin(a) * dist / c.par, -std::cos(a) * dist};

  Image shadow = in.like();
  for (int y = 0; y < in.height(); ++y)
    for (int x = 0; x < in.width(); ++x) shadow.at(x, y) = premultiplied({color.r, color.g, color.b, in.at(x, y).a * opacity});
  if (sigma > 0) shadow = gaussianBlur(shadow, sigma / c.par, sigma);

  // Move by whole pixels plus a sub-pixel remainder.
  RectD moved{shadow.ox + off.x, shadow.oy + off.y, shadow.ox + shadow.width() + off.x, shadow.oy + shadow.height() + off.y};
  RectI area = in.rect().unite(moved.roundOut());
  Image out = warp(shadow, Mat3::translate(off), area);
  if (c.b(6)) return out;
  parallelRows(in.height(), [&](int y0, int y1) {
    for (int y = y0; y < y1; ++y) {
      Px* o = out.row(y + in.oy - out.oy) + (in.ox - out.ox);
      const Px* s = in.row(y);
      for (int x = 0; x < in.width(); ++x) o[x] = s[x] + o[x] * (1 - s[x].a);
    }
  });
  return out;
}

}  // namespace

AA_EFFECT("ADBE Drop Shadow", dropShadow, Close, "", kStatic)

}  // namespace aa::fx
