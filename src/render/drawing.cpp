#include "render/drawing.h"

#include "core/blur.h"
#include "core/parallel.h"
#include "render/blend.h"

namespace aa {
namespace {

RectD itemBounds(const DrawItem& i, bool strokes) {
  RectD r = RectD::none();
  if (!i.polygons.empty()) {
    for (auto& poly : i.polygons)
      for (Vec2 p : poly) r.add(i.matrix.apply(p));
  } else if (!i.stroke || !strokes) {
    r = bounds(transformed(i.outline, i.matrix));
  } else {
    RectD b = bounds(i.outline);
    if (!(b.x1 >= b.x0)) return RectD::none();
    double k = i.style.width / 2 * (i.style.join == Join::Miter ? std::max(1.0, i.style.miterLimit) : 1.5);
    b = {b.x0 - k, b.y0 - k, b.x1 + k, b.y1 + k};
    r = i.matrix.mapRect(b);
  }
  if (strokes && (i.blur.x > 0 || i.blur.y > 0)) {
    double gx = 3 * i.blur.x + 1, gy = 3 * i.blur.y + 1;
    r = {r.x0 - gx, r.y0 - gy, r.x1 + gx, r.y1 + gy};
  }
  return r;
}

/// Gradient position 0..1 of a point in gradient space.
struct Shader {
  const Paint& p;
  Mat3 back;  // buffer -> gradient space
  Vec2 axis;
  double len2 = 0, radius = 0;
  Vec2 focus;
  std::vector<Px> lut;

  Shader(const Paint& paint, const Mat3& toBuffer) : p(paint) {
    if (p.kind == Paint::Kind::Solid) return;
    back = (toBuffer * p.space).inverse();
    axis = p.end - p.start;
    len2 = dot(axis, axis);
    radius = std::sqrt(len2);
    double h = clamp(p.highlightLength / 100, -0.99, 0.99);
    double a = std::atan2(axis.y, axis.x) + deg2rad(p.highlightAngle);
    focus = p.start + Vec2{std::cos(a), std::sin(a)} * (radius * h);
    lut.resize(1025);
    static const GradientData fallback = GradientData::blackToWhite();
    const GradientData& g = p.gradient ? *p.gradient : fallback;
    for (int i = 0; i <= 1024; ++i) lut[size_t(i)] = toPx(g.at(i / 1024.0));
  }
  Px at(double x, double y) const {
    if (p.kind == Paint::Kind::Solid) return toPx(p.color);
    Vec2 q = back.apply({x, y});
    double t;
    if (len2 <= 0) t = 1;
    else if (p.kind == Paint::Kind::Linear) t = dot(q - p.start, axis) / len2;
    else {
      // Rays leave the focus and reach 1 where they meet the circle around `start`.
      Vec2 d = q - focus, f = focus - p.start;
      double a = dot(d, d), b = dot(f, d), c = dot(f, f) - len2;
      if (a <= 0) t = 0;
      else {
        double k = (-b + std::sqrt(std::max(0.0, b * b - a * c))) / a;  // focus + k * d lies on the circle
        t = k > 0 ? 1 / k : 1;
      }
    }
    double u = clamp01(t) * 1024;
    auto i = std::min(size_t(u), size_t(1023));
    return lerp(lut[i], lut[i + 1], float(u - double(i)));
  }
};

void paintItem(Image& dst, const DrawItem& i, const Mat3& toBuffer) {
  Mat3 m = toBuffer * i.matrix;
  double sx = 0, sy = 0;
  if (i.blur.x > 0 || i.blur.y > 0) {
    sx = i.blur.x * std::hypot(toBuffer(0, 0), toBuffer(1, 0));
    sy = i.blur.y * std::hypot(toBuffer(0, 1), toBuffer(1, 1));
  }
  // Only touch the part of the canvas the item can reach.
  RectI area = dst.rect();
  if (toBuffer.isAffine()) {
    RectD b = itemBounds(i, true);
    if (!(b.x1 >= b.x0)) return;
    RectD q = toBuffer.mapRect(b);
    area = area.intersect(RectD{q.x0 - 1, q.y0 - 1, q.x1 + 1, q.y1 + 1}.roundOut());
    if (area.empty()) return;
  }
  RectI work = area.expanded(gaussianReach(sx), gaussianReach(sy));
  Plane cov;
  if (!i.polygons.empty()) {
    std::vector<Polyline> polys = i.polygons;
    for (auto& poly : polys)
      for (Vec2& p : poly) p = m.apply(p);
    cov = rasterize(polys, work, FillRule::NonZero);
  } else {
    cov = i.stroke ? strokeOutline(i.outline, i.style, m, work) : fillOutline(i.outline, m, work, i.rule);
  }
  if (sx > 0 || sy > 0) cov = gaussianBlur(cov, sx, sy);

  if (i.blend == BlendMode::Normal && i.paint.kind == Paint::Kind::Solid) {
    Px c = toPx(i.paint.color);
    c.a *= float(i.opacity);
    paint(dst, cov, c);
    return;
  }
  Shader shader(i.paint, toBuffer);
  Image layer(area, false);
  layer.premul = true;
  parallelRows(area.h(), [&](int y0, int y1) {
    for (int y = y0; y < y1; ++y) {
      Px* r = layer.row(y);
      const float* c = cov.row(y + area.y0 - work.y0) + (area.x0 - work.x0);
      for (int x = 0; x < area.w(); ++x) {
        if (c[x] <= 0) { r[x] = {}; continue; }
        Px p = shader.at(area.x0 + x + 0.5, area.y0 + y + 0.5);
        p.a *= c[x] * float(i.opacity);
        r[x] = premultiplied(p);
      }
    }
  });
  CompositeOptions o;
  o.mode = i.blend;
  composite(dst, layer, o);
}

void drawInto(Image& dst, const Drawing& d, const Mat3& toBuffer) {
  for (auto& n : d.nodes) {
    if (!n.group) {
      paintItem(dst, n.item, toBuffer);
    } else if (n.item.opacity >= 1 && n.item.blend == BlendMode::Normal) {
      drawInto(dst, *n.group, toBuffer);
    } else if (n.item.opacity > 0) {
      Image layer(dst.rect());
      layer.premul = true;
      drawInto(layer, *n.group, toBuffer);
      CompositeOptions o;
      o.mode = n.item.blend;
      o.opacity = float(n.item.opacity);
      composite(dst, layer, o);
    }
  }
}

}  // namespace

Image draw(const Drawing& d, const Mat3& toBuffer, const RectI& area) {
  Image im(area);
  im.premul = true;
  drawInto(im, d, toBuffer);
  return im;
}

RectD drawingBounds(const Drawing& d, bool strokes) {
  RectD r = RectD::none();
  for (auto& n : d.nodes) {
    RectD b = n.group ? drawingBounds(*n.group, strokes) : itemBounds(n.item, strokes);
    if (b.x1 >= b.x0) r = r.unite(b);
  }
  return r.x1 >= r.x0 ? r : RectD{};
}

}  // namespace aa
