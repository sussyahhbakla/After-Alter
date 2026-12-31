// Invert.
#include "core/color.h"
#include "fx/effect.h"

namespace aa::fx {
namespace {

// NTSC YIQ, with I and Q centred on zero.
Px toYiq(Px p) {
  return {0.299f * p.r + 0.587f * p.g + 0.114f * p.b, 0.596f * p.r - 0.274f * p.g - 0.322f * p.b,
          0.211f * p.r - 0.523f * p.g + 0.312f * p.b, p.a};
}
Px fromYiq(Px y) {
  return {y.r + 0.956f * y.g + 0.621f * y.b, y.r - 0.272f * y.g - 0.647f * y.b, y.r - 1.106f * y.g + 1.703f * y.b, y.a};
}

Image invert(Ctx& c, Image in) {
  const int ch = c.i(1);
  const float mix = float(1 - c.f(2) / 100);
  in.toStraight();
  forEachPixel(in, [&](Px& p) {
    Px q = p;
    switch (ch) {
      case 1: q = {1 - p.r, 1 - p.g, 1 - p.b, p.a}; break;
      case 2: q.r = 1 - p.r; break;
      case 3: q.g = 1 - p.g; break;
      case 4: q.b = 1 - p.b; break;
      case 6: case 7: case 8: case 9: {
        Hsl h = rgbToHsl(p.r, p.g, p.b);
        if (ch == 6 || ch == 7) h.h = h.h < 0.5f ? h.h + 0.5f : h.h - 0.5f;
        if (ch == 6 || ch == 8) h.l = 1 - h.l;
        if (ch == 6 || ch == 9) h.s = 1 - h.s;
        q = hslToRgb(h, p.a);
        break;
      }
      case 11: case 12: case 13: case 14: {
        Px y = toYiq(p);
        if (ch == 11 || ch == 12) y.r = 1 - y.r;
        if (ch == 11 || ch == 13) y.g = -y.g;
        if (ch == 11 || ch == 14) y.b = -y.b;
        q = fromYiq(y);
        break;
      }
      case 16: q.a = 1 - p.a; break;
      default: break;
    }
    p = lerp(p, q, mix);
  });
  return in;
}

}  // namespace

AA_EFFECT("ADBE Invert", invert, Close, "", kStatic)

}  // namespace aa::fx
