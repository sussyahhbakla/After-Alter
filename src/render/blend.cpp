#include "render/blend.h"

#include "core/color.h"
#include "core/noise.h"
#include "core/parallel.h"

namespace aa {
namespace {

// Separable modes: f(source, backdrop).
inline float colorBurn(float s, float b) { return b >= 1 ? 1.f : s <= 0 ? 0.f : 1 - std::min(1.f, (1 - b) / s); }
inline float colorDodge(float s, float b) { return b <= 0 ? 0.f : s >= 1 ? 1.f : std::min(1.f, b / (1 - s)); }
inline float hardLight(float s, float b) { return s <= 0.5f ? 2 * s * b : 1 - 2 * (1 - s) * (1 - b); }
inline float softLight(float s, float b) {
  // Photoshop's formula, which After Effects uses.
  if (s <= 0.5f) return 2 * s * b + b * b * (1 - 2 * s);
  return 2 * b * (1 - s) + std::sqrt(std::max(b, 0.f)) * (2 * s - 1);
}
inline float vividLight(float s, float b) {
  return s <= 0.5f ? colorBurn(2 * s, b) : colorDodge(2 * s - 1, b);
}
inline float pinLight(float s, float b) { return s <= 0.5f ? std::min(b, 2 * s) : std::max(b, 2 * s - 1); }

template <class F> inline Px each(Px s, Px b, F f) { return {f(s.r, b.r), f(s.g, b.g), f(s.b, b.b), s.a}; }

Px blendOne(BlendMode m, Px s, Px b) {
  using B = BlendMode;
  switch (m) {
    case B::Multiply: return each(s, b, [](float x, float y) { return x * y; });
    case B::Screen: return each(s, b, [](float x, float y) { return x + y - x * y; });
    case B::Overlay: return each(s, b, [](float x, float y) { return hardLight(y, x); });
    case B::SoftLight: return each(s, b, softLight);
    case B::HardLight: return each(s, b, hardLight);
    case B::Darken: return each(s, b, [](float x, float y) { return std::min(x, y); });
    case B::Lighten: return each(s, b, [](float x, float y) { return std::max(x, y); });
    case B::Difference: case B::ClassicDifference: return each(s, b, [](float x, float y) { return std::abs(x - y); });
    case B::Exclusion: return each(s, b, [](float x, float y) { return x + y - 2 * x * y; });
    case B::ColorBurn: case B::ClassicColorBurn: return each(s, b, colorBurn);
    case B::ColorDodge: case B::ClassicColorDodge: return each(s, b, colorDodge);
    case B::Add: case B::LinearDodge: return each(s, b, [](float x, float y) { return x + y; });
    case B::LinearBurn: return each(s, b, [](float x, float y) { return std::max(x + y - 1, 0.f); });
    case B::LinearLight: return each(s, b, [](float x, float y) { return y + 2 * x - 1; });
    case B::VividLight: return each(s, b, vividLight);
    case B::PinLight: return each(s, b, pinLight);
    case B::HardMix: return each(s, b, [](float x, float y) { return x + y >= 1 ? 1.f : 0.f; });
    case B::Subtract: return each(s, b, [](float x, float y) { return y - x; });
    case B::Divide: return each(s, b, [](float x, float y) { return x <= 0 ? (y <= 0 ? 0.f : 1.f) : y / x; });
    case B::DarkerColor: return lum(s) <= lum(b) ? s : Px{b.r, b.g, b.b, s.a};
    case B::LighterColor: return lum(s) >= lum(b) ? s : Px{b.r, b.g, b.b, s.a};
    case B::Hue: { Px c = setLum(setSat(s, sat(b)), lum(b)); c.a = s.a; return c; }
    case B::Saturation: { Px c = setLum(setSat(b, sat(s)), lum(b)); c.a = s.a; return c; }
    case B::Color: { Px c = setLum(s, lum(b)); c.a = s.a; return c; }
    case B::Luminosity: { Px c = setLum(b, lum(s)); c.a = s.a; return c; }
    default: return s;
  }
}

inline float cl(float v) { return v < 0 ? 0.f : v > 1 ? 1.f : v; }
inline Px toLin(Px p) { return {srgbToLinear(p.r), srgbToLinear(p.g), srgbToLinear(p.b), p.a}; }
inline Px toGam(Px p) { return {linearToSrgb(p.r), linearToSrgb(p.g), linearToSrgb(p.b), p.a}; }

}  // namespace

Px blendColor(BlendMode m, Px s, Px b) { return blendOne(m, s, b); }

void composite(Image& dst, const Image& srcIn, const CompositeOptions& o) {
  using B = BlendMode;
  Image tmp;
  const Image* src = &srcIn;
  if (!srcIn.premul) {
    tmp = srcIn.clone();
    tmp.toPremul();
    src = &tmp;
  }
  dst.toPremul();
  const bool stencil = o.mode == B::StencilAlpha || o.mode == B::StencilLuma;
  // A stencil also clears everything outside its own layer.
  RectI area = stencil ? dst.rect() : dst.rect().intersect(src->rect());
  if (area.empty()) return;
  const bool plain = o.mode == B::Normal && !o.preserveTransparency && !o.linear && o.channels[0] && o.channels[1] && o.channels[2];
  const bool allChannels = o.channels[0] && o.channels[1] && o.channels[2];

  parallelRows(area.h(), [&](int r0, int r1) {
    for (int y = area.y0 + r0; y < area.y0 + r1; ++y) {
      Px* d = dst.row(y - dst.oy) - dst.ox;
      const int sy = y - src->oy;
      const bool inRow = sy >= 0 && sy < src->height();
      const Px* s = inRow ? src->row(sy) : nullptr;
      const int cy = o.coverage ? y - o.coverage->oy : 0;
      for (int x = area.x0; x < area.x1; ++x) {
        const int sx = x - src->ox;
        Px p = inRow && sx >= 0 && sx < src->width() ? s[sx] : Px{};
        float k = o.opacity;
        if (o.coverage) k *= o.coverage->get(x - o.coverage->ox, cy);
        Px& q = d[x];
        if (plain) {
          p = p * k;
          q = p + q * (1 - p.a);
          continue;
        }
        switch (o.mode) {
          case B::StencilAlpha: q = q * (1 - k + k * p.a); continue;
          case B::StencilLuma: q = q * (1 - k + k * cl(luma(p))); continue;
          case B::SilhouetteAlpha: q = q * (1 - p.a * k); continue;
          case B::SilhouetteLuma: q = q * (1 - cl(luma(p)) * k); continue;
          case B::AlphaAdd: {
            // Complementary edges add up to solid instead of leaving a seam.
            p = p * k;
            float a = p.a + q.a;
            q = p + q;
            if (a > 1) q = q * (1 / a);
            continue;
          }
          case B::LuminescentPremul: {
            // The source keeps the colour that lies outside its alpha, so glows stay bright.
            Px c = p * k;
            q = {c.r + q.r * (1 - c.a), c.g + q.g * (1 - c.a), c.b + q.b * (1 - c.a), c.a + q.a * (1 - c.a)};
            continue;
          }
          case B::Dissolve: case B::DancingDissolve: {
            float a = p.a * k;
            if (a <= 0 || float(rand01(uint32_t(x), uint32_t(y), o.seed, 0xD155)) >= a) continue;
            Px c = unpremultiplied(p);
            c.a = 1;
            q = o.preserveTransparency ? premultiplied({c.r, c.g, c.b, q.a}) : c;
            continue;
          }
          default: break;
        }
        const float as = p.a * k, ab = q.a;
        if (as <= 0 && p.r == 0 && p.g == 0 && p.b == 0) continue;
        Px cs = unpremultiplied(p), cb = unpremultiplied(q);
        if (o.linear) { cs = toLin(cs); cb = toLin(cb); }
        Px m = o.mode == B::Normal ? cs : blendOne(o.mode, cs, cb);
        if (o.clampColors) { m.r = cl(m.r); m.g = cl(m.g); m.b = cl(m.b); }
        // Where the backdrop is transparent the source shows unblended.
        Px mixed = {cs.r + (m.r - cs.r) * ab, cs.g + (m.g - cs.g) * ab, cs.b + (m.b - cs.b) * ab, 1};
        if (!allChannels) {
          if (!o.channels[0]) mixed.r = cb.r;
          if (!o.channels[1]) mixed.g = cb.g;
          if (!o.channels[2]) mixed.b = cb.b;
        }
        const float ao = o.preserveTransparency ? ab : as + ab * (1 - as);
        Px c;
        if (o.preserveTransparency) {
          c = {cb.r + (mixed.r - cb.r) * as, cb.g + (mixed.g - cb.g) * as, cb.b + (mixed.b - cb.b) * as, 1};
        } else if (ao > 0) {
          float w = as / ao;
          c = {cb.r + (mixed.r - cb.r) * w, cb.g + (mixed.g - cb.g) * w, cb.b + (mixed.b - cb.b) * w, 1};
        }
        if (o.linear) c = toGam(c);
        q = {c.r * ao, c.g * ao, c.b * ao, ao};
      }
    }
  });
}

BlendMode shapeBlendMode(int menu) {
  using B = BlendMode;
  static const B t[] = {B::Normal, B::Normal, B::Normal, B::Darken, B::Multiply, B::ColorBurn, B::LinearBurn, B::DarkerColor,
                        B::Normal, B::Lighten, B::Screen, B::ColorDodge, B::LinearDodge, B::LighterColor,
                        B::Normal, B::Overlay, B::SoftLight, B::HardLight, B::LinearLight, B::VividLight, B::PinLight, B::HardMix,
                        B::Normal, B::Difference, B::Exclusion, B::Normal, B::Hue, B::Saturation, B::Color, B::Luminosity};
  return menu >= 0 && menu < int(std::size(t)) ? t[menu] : B::Normal;
}

BlendMode styleBlendMode(int menu) {
  using B = BlendMode;
  static const B t[] = {B::Normal, B::Normal, B::Dissolve, B::Normal, B::Darken, B::Multiply, B::ColorBurn, B::LinearBurn,
                        B::DarkerColor, B::Normal, B::Lighten, B::Screen, B::ColorDodge, B::LinearDodge, B::LighterColor,
                        B::Normal, B::Overlay, B::SoftLight, B::HardLight, B::VividLight, B::LinearLight, B::PinLight, B::HardMix,
                        B::Normal, B::Difference, B::Exclusion, B::Normal, B::Hue, B::Saturation, B::Color, B::Luminosity,
                        B::Normal, B::Subtract, B::Divide};
  return menu >= 0 && menu < int(std::size(t)) ? t[menu] : B::Normal;
}

}  // namespace aa
