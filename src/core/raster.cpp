#include "core/raster.h"

#include "core/parallel.h"

namespace aa {
namespace {

/// Adds one edge's signed area to an accumulation row set covering rows [y0, y1) of a w-pixel-wide window. After a
/// running sum along x, each cell holds winding-weighted coverage. (The method of font-rs / stb_truetype.)
void addEdge(std::vector<float>& acc, int w, int y0, int y1, Vec2 a, Vec2 b) {
  if (a.y == b.y) return;
  double dir = 1;
  if (a.y > b.y) { std::swap(a, b); dir = -1; }
  if (b.y <= y0 || a.y >= y1) return;
  double dxdy = (b.x - a.x) / (b.y - a.y), x = a.x;
  if (a.y < y0) { x += (y0 - a.y) * dxdy; a.y = y0; }
  double yEnd = std::min(b.y, double(y1));
  for (int y = int(std::floor(a.y)); y < yEnd; ++y) {
    double top = std::max(a.y, double(y)), bottom = std::min(yEnd, double(y + 1)), dy = bottom - top;
    if (dy <= 0) continue;
    double xn = x + dxdy * dy, d = dy * dir;
    double x0 = std::min(x, xn), x1 = std::max(x, xn);
    x = xn;
    float* row = acc.data() + size_t(y - y0) * size_t(w + 2);
    if (x1 <= 0) { row[0] += float(d); continue; }  // left of the window: covers the whole row
    if (x0 >= w) continue;
    if (x0 < 0 || x1 > w) {
      // Split at the window's sides so that what is outside is clamped, not lost.
      double span = x1 - x0, in0 = std::max(x0, 0.0), in1 = std::min(x1, double(w));
      if (x0 < 0) row[0] += float(d * (0 - x0) / span);
      d *= (in1 - in0) / span;
      x0 = in0; x1 = in1;
      if (x1 <= x0) continue;
    }
    int i0 = int(x0);
    double fi0 = i0;
    int i1 = int(std::ceil(x1));
    if (i1 <= i0 + 1) {
      double mid = 0.5 * (x0 + x1) - fi0;  // the edge stays within one pixel column
      row[i0] += float(d * (1 - mid));
      row[i0 + 1] += float(d * mid);
    } else {
      double s = 1 / (x1 - x0), f0 = 1 - (x0 - fi0), a0 = 0.5 * s * f0 * f0, f1 = x1 - i1 + 1, am = 0.5 * s * f1 * f1;
      row[i0] += float(d * a0);
      if (i1 == i0 + 2) {
        row[i0 + 1] += float(d * (1 - a0 - am));
      } else {
        double a1 = s * (1.5 - (x0 - fi0));
        row[i0 + 1] += float(d * (a1 - a0));
        for (int i = i0 + 2; i < i1 - 1; ++i) row[i] += float(d * s);
        double a2 = a1 + (i1 - i0 - 3) * s;
        row[i1 - 1] += float(d * (1 - a2 - am));
      }
      row[i1] += float(d * am);
    }
  }
}

}  // namespace

Plane rasterize(const std::vector<Polyline>& polys, const RectI& r, FillRule rule) {
  Plane out(r);
  if (r.empty()) return out;
  struct Edge2 { Vec2 a, b; };
  std::vector<Edge2> edges;
  double top = 1e30, bottom = -1e30;
  Vec2 o{double(r.x0), double(r.y0)};
  for (auto& p : polys) {
    size_t n = p.size();
    if (n < 2) continue;
    for (size_t i = 0; i < n; ++i) {
      Vec2 a = p[i] - o, b = p[(i + 1) % n] - o;
      if (!std::isfinite(a.x + a.y + b.x + b.y) || a.y == b.y) continue;
      edges.push_back({a, b});
      top = std::min({top, a.y, b.y});
      bottom = std::max({bottom, a.y, b.y});
    }
  }
  if (edges.empty()) return out;
  int y0 = clamp(int(std::floor(clamp(top, -1e9, 1e9))), 0, r.h()), y1 = clamp(int(std::ceil(clamp(bottom, -1e9, 1e9))), 0, r.h());
  if (y0 >= y1) return out;
  const int w = r.w();
  parallelRows(y1 - y0, [&](int b0, int b1) {
    int from = y0 + b0, to = y0 + b1;
    std::vector<float> acc(size_t(w + 2) * size_t(to - from), 0.f);
    for (auto& e : edges) addEdge(acc, w, from, to, e.a, e.b);
    for (int y = from; y < to; ++y) {
      const float* s = acc.data() + size_t(y - from) * size_t(w + 2);
      float* d = out.row(y);
      double sum = 0;
      for (int x = 0; x < w; ++x) {
        sum += double(s[x]);
        auto c = float(std::abs(sum));
        if (rule == FillRule::EvenOdd) {
          c = std::fmod(c, 2.f);
          if (c > 1) c = 2 - c;
        }
        d[x] = c < 1e-5f ? 0.f : c > 0.99999f ? 1.f : c;
      }
    }
  }, 32);
  return out;
}

Plane fillOutline(const Outline& o, const Mat3& m, const RectI& r, FillRule rule) {
  std::vector<Polyline> polys;
  if (m.isAffine()) {
    for (auto& c : transformed(o, m)) polys.push_back(flatten(c, 0.03));
  } else {
    for (auto& c : o) {
      polys.push_back(flatten(c, 0.01));
      for (auto& p : polys.back()) p = m.apply(p);
    }
  }
  return rasterize(polys, r, rule);
}

Plane strokeOutline(const Outline& o, const StrokeStyle& s, const Mat3& m, const RectI& r) {
  // Flattening happens before the transform, so allow for how much it magnifies.
  double k = std::sqrt(std::abs(m(0, 0) * m(1, 1) - m(0, 1) * m(1, 0)));
  auto polys = strokePolygons(o, s, 0.03 / clamp(k, 1e-3, 1e3));
  double flip = m(0, 0) * m(1, 1) - m(0, 1) * m(1, 0);
  for (auto& p : polys) {
    for (auto& q : p) q = m.apply(q);
    if (flip < 0) std::reverse(p.begin(), p.end());
  }
  return rasterize(polys, r, FillRule::NonZero);
}

void paint(Image& dst, const Plane& cov, Px c) {
  dst.toPremul();
  Px p = premultiplied(c);
  RectI r = dst.rect().intersect(cov.rect());
  for (int y = r.y0; y < r.y1; ++y) {
    Px* d = dst.row(y - dst.oy) + (r.x0 - dst.ox);
    const float* k = cov.row(y - cov.oy) + (r.x0 - cov.ox);
    for (int x = 0; x < r.w(); ++x) {
      if (k[x] <= 0) continue;
      Px s = p * k[x];
      d[x] = s + d[x] * (1 - s.a);
    }
  }
}

}  // namespace aa
