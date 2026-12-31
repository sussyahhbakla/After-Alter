#include "fx/generate.h"

#include "render/blend.h"

namespace aa::fx {

Blending blendingMenu(const Ctx& c, int param) {
  const ParamDef* p = c.def ? c.def->param(param) : nullptr;
  const int i = c.i(param);
  if (!p || i < 1 || size_t(i) > p->choices.size()) return {};
  const std::string& s = p->choices[size_t(i - 1)];
  if (s == "None" || s == "Fill Only" || s == "Transparent") return {true, BlendMode::Normal};
  for (BlendMode m : {BlendMode::StencilAlpha, BlendMode::StencilLuma, BlendMode::Add, BlendMode::Multiply, BlendMode::Screen,
                      BlendMode::Overlay, BlendMode::SoftLight, BlendMode::HardLight, BlendMode::ColorDodge,
                      BlendMode::ColorBurn, BlendMode::Darken, BlendMode::Lighten, BlendMode::Difference,
                      BlendMode::Exclusion, BlendMode::Hue, BlendMode::Saturation, BlendMode::Color, BlendMode::Luminosity})
    if (s == blendModeName(m)) return {false, m};
  return {};
}

Image blendArt(const Ctx& c, Image layer, Image art, Blending b) {
  if (b.alone) return art;
  CompositeOptions o;
  o.mode = b.mode;
  o.clampColors = c.bpc < 32;
  composite(layer, art, o);
  return layer;
}

Image applyPaintStyle(const Ctx& c, Image layer, Image art, int style) {
  if (style == 2) return art;
  return blendArt(c, std::move(layer), std::move(art), {false, style == 3 ? BlendMode::StencilAlpha : BlendMode::Normal});
}

Px detail::blendInPlace(Px layer, Px color, Blending b, float opacity, bool clampColors) {
  if (b.alone) return {color.r, color.g, color.b, layer.a * opacity};
  Px q = b.mode == BlendMode::Normal ? color : blendColor(b.mode, color, layer);
  if (clampColors) { q.r = clamp01(q.r); q.g = clamp01(q.g); q.b = clamp01(q.b); }
  q.a = layer.a;
  return lerp(layer, q, opacity);
}

Image tinted(const Plane& coverage, Px color, float opacity) {
  Image out(coverage.rect(), false);
  out.premul = true;
  forEachPixelXY(out, [&](Px& p, int x, int y) {
    float a = coverage.at(x, y) * opacity;
    p = {color.r * a, color.g * a, color.b * a, a};
  });
  return out;
}

std::vector<MaskInfo> chosenMasks(Ctx& c, int pathParam, bool all) {
  std::vector<MaskInfo> r;
  const int want = c.i(pathParam);
  for (auto& m : c.masks())
    if (m.path && !m.path->v.empty() && (all || m.index == want)) r.push_back(std::move(m));
  return r;
}

Contour squareContour(const Ctx& c, const PathData& path) {
  Contour k = toContour(path);
  for (Vec2& p : k.pts) p.x *= c.par;
  return k;
}

namespace {

/// A dab with its fall-off worked out.
struct Brush {
  Vec2 center;
  double inner, outer;  // solid up to `inner`, nothing from `outer` on
  float strength;       // less than 1 for dabs smaller than a pixel
  float buildUp;        // 0: edges only anti-aliased, dabs join by the larger value; 1: soft edges build up
  Px paint;             // premultiplied
};
Brush brushOf(const Dab& d) {
  Brush b;
  b.center = d.center;
  double r = std::max(d.radius, 0.0), h = clamp01(d.hardness);
  double soft = r * (1 - h);
  b.inner = r * h;
  b.outer = r;
  b.strength = 1;
  if (soft < 1) {
    double mid = r - soft / 2;
    b.inner = mid - 0.5;
    b.outer = mid + 0.5;
    if (b.inner < 0) {
      // Thinner than a pixel: a full-width dab, paler in proportion to the width of the line it draws.
      b.strength = float(clamp01(2 * mid));
      b.inner = 0;
      b.outer = std::max(b.outer, 1.0);
    }
  }
  b.buildUp = float(clamp01(soft - 1));
  b.paint = premultiplied(d.color);
  return b;
}

}  // namespace

Image paintDabs(const Ctx& c, const std::vector<Dab>& dabs, const RectI& area) {
  Image out(area);
  out.premul = true;
  if (out.empty() || dabs.empty()) return out;
  std::vector<Brush> brushes;
  brushes.reserve(dabs.size());
  for (auto& d : dabs)
    if (d.radius > 0 && std::isfinite(d.center.x + d.center.y + d.radius)) brushes.push_back(brushOf(d));
  const double par = c.par > 0 ? c.par : 1;
  // While painting, `out` holds paint that hides what is below by coverage alone; `shape` how much paint there is.
  parallelRows(area.h(), [&](int y0, int y1) {
    std::vector<float> built(size_t(area.w()) * size_t(y1 - y0)), largest(built.size());
    for (auto& b : brushes) {
      const double cx = (b.center.x) / par - area.x0, cy = b.center.y - area.y0;
      const int top = std::max(y0, int(std::floor(clamp(cy - b.outer - 0.5, -1.0, 1e6))));
      const int bottom = std::min(y1, int(std::ceil(clamp(cy + b.outer + 0.5, -1.0, 1e6))));
      const double inner2 = b.inner * b.inner, outer2 = b.outer * b.outer, k = 1 / (b.outer - b.inner);
      for (int y = top; y < bottom; ++y) {
        const double dy = y + 0.5 - cy, room = outer2 - dy * dy;
        if (room <= 0) continue;
        const double half = std::sqrt(room) / par;
        const int x0 = int(std::max(0.0, std::floor(cx - half - 0.5))), x1 = int(std::min(double(area.w()), std::ceil(cx + half + 0.5)));
        Px* row = out.row(y);
        float* bu = built.data() + size_t(y - y0) * size_t(area.w());
        float* la = largest.data() + size_t(y - y0) * size_t(area.w());
        for (int x = x0; x < x1; ++x) {
          const double dx = (x + 0.5 - cx) * par, d2 = dx * dx + dy * dy;
          if (d2 >= outer2) continue;
          float d = b.strength;
          if (d2 > inner2) {
            float t = float((b.outer - std::sqrt(d2)) * k);
            d *= b.buildUp > 0 ? t + (t * t * (3 - 2 * t) - t) * b.buildUp : t;
          }
          row[x] = row[x] * (1 - d) + b.paint * d;
          bu[x] += (1 - bu[x]) * d;
          la[x] = std::max(la[x], d + ((bu[x] - d) * b.buildUp));
        }
      }
    }
    for (int y = y0; y < y1; ++y) {
      Px* row = out.row(y);
      const float* bu = built.data() + size_t(y - y0) * size_t(area.w());
      const float* la = largest.data() + size_t(y - y0) * size_t(area.w());
      for (int x = 0; x < area.w(); ++x)
        if (bu[x] > 0) row[x] = row[x] * (la[x] / bu[x]);
    }
  }, 32);
  return out;
}

}  // namespace aa::fx
