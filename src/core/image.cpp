#include "core/image.h"

#include <vector>

#include "core/parallel.h"

namespace aa {

void Image::fill(Px c) {
  parallelRows(h_, [&](int y0, int y1) { std::fill(row(y0), row(y0) + size_t(y1 - y0) * size_t(w_), c); }, 64);
}

Image& Image::toPremul() {
  if (premul) return *this;
  parallelRows(h_, [&](int y0, int y1) {
    Px* p = row(y0);
    for (size_t n = size_t(y1 - y0) * size_t(w_); n--; ++p) { p->r *= p->a; p->g *= p->a; p->b *= p->a; }
  }, 64);
  premul = true;
  return *this;
}

Image& Image::toStraight() {
  if (!premul) return *this;
  parallelRows(h_, [&](int y0, int y1) {
    Px* p = row(y0);
    for (size_t n = size_t(y1 - y0) * size_t(w_); n--; ++p) {
      if (p->a > 0.f && p->a != 1.f) {
        float k = 1.f / p->a;
        p->r *= k; p->g *= k; p->b *= k;
      }
    }
  }, 64);
  premul = false;
  return *this;
}

Image Image::recanvas(const RectI& r) const {
  Image out(r);
  out.premul = premul;
  RectI c = r.intersect(rect());
  if (c.empty()) return out;
  parallelRows(c.h(), [&](int y0, int y1) {
    for (int y = y0; y < y1; ++y)
      std::memcpy(out.row(c.y0 + y - r.y0) + (c.x0 - r.x0), row(c.y0 + y - oy) + (c.x0 - ox), size_t(c.w()) * sizeof(Px));
  }, 64);
  return out;
}

RectI Image::contentBounds() const {
  int x0 = w_, x1 = -1, y0 = h_, y1 = -1;
  for (int y = 0; y < h_; ++y) {
    const Px* p = row(y);
    int l = 0;
    while (l < w_ && !(p[l].a > 0.f)) ++l;
    if (l == w_) continue;
    int r = w_ - 1;
    while (!(p[r].a > 0.f)) --r;
    x0 = std::min(x0, l); x1 = std::max(x1, r);
    y0 = std::min(y0, y); y1 = y;
  }
  if (y1 < 0) return {};
  return {ox + x0, oy + y0, ox + x1 + 1, oy + y1 + 1};
}

// --- point sampling ----------------------------------------------------------

namespace {

inline Px fetch(const Image& im, int x, int y, Edge e) {
  if (x >= 0 && y >= 0 && x < im.width() && y < im.height()) return im.row(y)[x];
  if (e == Edge::Transparent) return {};
  return im.at(edgeIndex(x, im.width(), e), edgeIndex(y, im.height(), e));
}

/// Catmull-Rom weights for a sample `t` past the second of four taps.
inline void cubicWeights(float t, float w[4]) {
  float t2 = t * t, t3 = t2 * t;
  w[0] = 0.5f * (-t3 + 2 * t2 - t);
  w[1] = 0.5f * (3 * t3 - 5 * t2 + 2);
  w[2] = 0.5f * (-3 * t3 + 4 * t2 + t);
  w[3] = 0.5f * (t3 - t2);
}

}  // namespace

Px sampleBilinear(const Image& im, double x, double y, Edge e) {
  if (im.empty() || !std::isfinite(x) || !std::isfinite(y)) return {};
  x -= 0.5; y -= 0.5;
  double fx = std::floor(x), fy = std::floor(y);
  if (std::abs(fx) > 1e8 || std::abs(fy) > 1e8) return {};
  int i = int(fx), j = int(fy);
  float u = float(x - fx), v = float(y - fy);
  if (i >= 0 && j >= 0 && i + 1 < im.width() && j + 1 < im.height()) {
    const Px *a = im.row(j) + i, *b = im.row(j + 1) + i;
    return lerp(lerp(a[0], a[1], u), lerp(b[0], b[1], u), v);
  }
  return lerp(lerp(fetch(im, i, j, e), fetch(im, i + 1, j, e), u),
              lerp(fetch(im, i, j + 1, e), fetch(im, i + 1, j + 1, e), u), v);
}

Px sampleBicubic(const Image& im, double x, double y, Edge e) {
  if (im.empty() || !std::isfinite(x) || !std::isfinite(y)) return {};
  x -= 0.5; y -= 0.5;
  double fx = std::floor(x), fy = std::floor(y);
  if (std::abs(fx) > 1e8 || std::abs(fy) > 1e8) return {};
  int i = int(fx) - 1, j = int(fy) - 1;
  float wx[4], wy[4];
  cubicWeights(float(x - fx), wx);
  cubicWeights(float(y - fy), wy);
  Px s{};
  for (int b = 0; b < 4; ++b) {
    Px r{};
    for (int a = 0; a < 4; ++a) r += fetch(im, i + a, j + b, e) * wx[a];
    s += r * wy[b];
  }
  // Overshoot is right for colour detail but never for coverage: negative or >1 alpha would leave halos.
  s.a = clamp01(s.a);
  s.r = std::max(s.r, 0.f); s.g = std::max(s.g, 0.f); s.b = std::max(s.b, 0.f);
  return s;
}

float samplePlane(const Plane& p, double x, double y, Edge e) {
  if (p.empty() || !std::isfinite(x) || !std::isfinite(y)) return 0;
  x -= 0.5; y -= 0.5;
  double fx = std::floor(x), fy = std::floor(y);
  if (std::abs(fx) > 1e8 || std::abs(fy) > 1e8) return 0;
  auto g = [&](int i, int j) {
    i = edgeIndex(i, p.width(), e); j = edgeIndex(j, p.height(), e);
    return i < 0 || j < 0 ? 0.f : p.at(i, j);
  };
  int i = int(fx), j = int(fy);
  float u = float(x - fx), v = float(y - fy);
  return lerp(lerp(g(i, j), g(i + 1, j), u), lerp(g(i, j + 1), g(i + 1, j + 1), u), v);
}

// --- resampling ---------------------------------------------------------------

namespace {

/// Halves one axis by averaging pairs. An odd last column/row averages with transparency, which keeps the image's
/// extent exactly twice the reduced one.
Image halve(const Image& s, bool horizontal) {
  Image d(horizontal ? (s.width() + 1) / 2 : s.width(), horizontal ? s.height() : (s.height() + 1) / 2, false);
  d.premul = s.premul;
  parallelRows(d.height(), [&](int y0, int y1) {
    for (int y = y0; y < y1; ++y) {
      Px* o = d.row(y);
      if (horizontal) {
        const Px* p = s.row(y);
        int full = s.width() / 2;
        for (int x = 0; x < full; ++x) o[x] = (p[2 * x] + p[2 * x + 1]) * 0.5f;
        if (s.width() & 1) o[full] = p[s.width() - 1] * 0.5f;
      } else {
        const Px* p = s.row(2 * y);
        if (2 * y + 1 < s.height()) {
          const Px* q = s.row(2 * y + 1);
          for (int x = 0; x < d.width(); ++x) o[x] = (p[x] + q[x]) * 0.5f;
        } else {
          for (int x = 0; x < d.width(); ++x) o[x] = p[x] * 0.5f;
        }
      }
    }
  });
  return d;
}

bool nearInteger(double v) { return std::abs(v - std::round(v)) < 1e-6; }

}  // namespace

Image warp(const Image& srcIn, const Mat3& m, const RectI& dst, Filter f, Edge e) {
  Image out(dst);
  out.premul = true;
  if (dst.empty() || srcIn.empty() || !m.invertible()) return out;

  Image converted;
  const Image* src = &srcIn;
  if (!srcIn.premul) {
    converted = srcIn.clone();
    converted.toPremul();
    src = &converted;
  }

  // Whole-pixel moves copy exactly, so an unscaled layer stays pixel-perfect.
  if (e == Edge::Transparent && m.isAffine() && m.m[0] == 1 && m.m[4] == 1 && m.m[1] == 0 && m.m[3] == 0 &&
      nearInteger(m.m[2]) && nearInteger(m.m[5])) {
    int dx = int(std::lround(m.m[2])), dy = int(std::lround(m.m[5]));
    Image r = src->recanvas(dst.translated(-dx, -dy));
    r.ox = dst.x0; r.oy = dst.y0;
    r.premul = true;
    return r;
  }

  // Reduce the source until no step skips more than one of its pixels, then finish with supersampling.
  Mat3 toDst = m * Mat3::translate(src->ox, src->oy);  // image-local source -> destination space
  double shrinkX = 1, shrinkY = 1;
  {
    RectD sr{0, 0, double(src->width()), double(src->height())};
    // Scale at the source centre and corners; use the largest so detail is never thrown away needlessly.
    auto scaleAt = [&](Vec2 p, bool xAxis) {
      Vec2 a = toDst.apply(p), b = toDst.apply(p + (xAxis ? Vec2{1, 0} : Vec2{0, 1}));
      return distance(a, b);
    };
    double sx = 0, sy = 0;
    for (Vec2 p : {sr.center(), Vec2{0, 0}, Vec2{sr.x1, 0}, Vec2{sr.x1, sr.y1}, Vec2{0, sr.y1}}) {
      if (!m.isAffine() && (m.m[6] * p.x + m.m[7] * p.y + m.m[8]) * m.m[8] <= 0) continue;
      sx = std::max(sx, scaleAt(p, true));
      sy = std::max(sy, scaleAt(p, false));
    }
    shrinkX = sx > 0 ? sx : 1;
    shrinkY = sy > 0 ? sy : 1;
  }
  Image reduced;
  double fx = 1, fy = 1;  // source pixels per reduced pixel
  if (f != Filter::Nearest) {
    while (shrinkX * fx <= 0.5 && src->width() > 1) {
      reduced = halve(*src, true);
      src = &reduced;
      fx *= 2;
    }
    while (shrinkY * fy <= 0.5 && src->height() > 1) {
      reduced = halve(*src, false);
      src = &reduced;
      fy *= 2;
    }
  }
  toDst = toDst * Mat3::scale(fx, fy);
  Mat3 inv = toDst.inverse();
  int ss = f != Filter::Nearest && std::min(shrinkX * fx, shrinkY * fy) < 0.98 ? 2 : 1;

  // Only visit the part of the destination the source can reach.
  RectI box = dst;
  if (e == Edge::Transparent && m.isAffine())
    box = dst.intersect(toDst.mapRect({-2, -2, src->width() + 2.0, src->height() + 2.0}).roundOut());
  if (box.empty()) return out;

  const double a = inv.m[0], b = inv.m[1], c = inv.m[2], d = inv.m[3], g = inv.m[4], h = inv.m[5];
  const double p = inv.m[6], q = inv.m[7], r = inv.m[8];
  const bool affine = m.isAffine();
  const float norm = 1.f / float(ss * ss);
  parallelRows(box.h(), [&](int y0, int y1) {
    for (int y = box.y0 + y0; y < box.y0 + y1; ++y) {
      Px* o = out.row(y - dst.y0) - dst.x0;
      for (int x = box.x0; x < box.x1; ++x) {
        Px sum{};
        for (int k = 0; k < ss * ss; ++k) {
          double X = x + (k % ss + 0.5) / ss, Y = y + (k / ss + 0.5) / ss;
          double u = a * X + b * Y + c, v = d * X + g * Y + h;
          if (!affine) {
            double w = p * X + q * Y + r;
            if (w <= 1e-12) continue;  // behind the viewer
            u /= w; v /= w;
          }
          switch (f) {
            case Filter::Nearest: sum += sampleNearest(*src, u, v, e); break;
            case Filter::Bilinear: sum += sampleBilinear(*src, u, v, e); break;
            case Filter::Bicubic: sum += sampleBicubic(*src, u, v, e); break;
          }
        }
        o[x] = ss == 1 ? sum : sum * norm;
      }
    }
  }, 8);
  return out;
}

Image resize(const Image& src, int w, int h) {
  Image out(w, h, false);
  out.premul = true;
  if (out.empty()) return out;
  if (src.empty()) { out.fill({}); out.premul = src.premul; return out; }

  Image tmp;
  const Image* s = &src;
  if (!src.premul) { tmp = src.clone(); tmp.toPremul(); s = &tmp; }

  // Separable filter: a box as wide as the shrink factor, or a tent when enlarging.
  struct Tap { int first; std::vector<float> w; };
  auto taps = [](int from, int to) {
    std::vector<Tap> t(static_cast<size_t>(to));
    double k = double(from) / to;
    for (int i = 0; i < to; ++i) {
      Tap& q = t[size_t(i)];
      if (k > 1) {
        double a = i * k, b = (i + 1) * k;
        q.first = int(a);
        for (int j = q.first; j < b && j < from; ++j) q.w.push_back(float((std::min(b, j + 1.0) - std::max(a, double(j))) / k));
      } else {
        double c = (i + 0.5) * k - 0.5;
        int j = int(std::floor(c));
        float f = float(c - j);
        if (j < 0) { q.first = 0; q.w = {1.f}; }
        else if (j + 1 >= from) { q.first = from - 1; q.w = {1.f}; }
        else { q.first = j; q.w = {1.f - f, f}; }
      }
    }
    return t;
  };
  auto tx = taps(s->width(), w), ty = taps(s->height(), h);
  Image mid(w, s->height(), false);
  parallelRows(s->height(), [&](int y0, int y1) {
    for (int y = y0; y < y1; ++y) {
      const Px* p = s->row(y);
      Px* o = mid.row(y);
      for (int x = 0; x < w; ++x) {
        const Tap& t = tx[size_t(x)];
        Px sum{};
        for (size_t j = 0; j < t.w.size(); ++j) sum += p[size_t(t.first) + j] * t.w[j];
        o[x] = sum;
      }
    }
  });
  parallelRows(h, [&](int y0, int y1) {
    for (int y = y0; y < y1; ++y) {
      const Tap& t = ty[size_t(y)];
      Px* o = out.row(y);
      std::fill(o, o + w, Px{});
      for (size_t j = 0; j < t.w.size(); ++j) {
        const Px* p = mid.row(t.first + int(j));
        for (int x = 0; x < w; ++x) o[x] += p[x] * t.w[j];
      }
    }
  });
  if (!src.premul) out.toStraight();
  return out;
}

}  // namespace aa
