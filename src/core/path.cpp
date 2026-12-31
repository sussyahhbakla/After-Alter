#include "core/path.h"

#include "model/value.h"

namespace aa {
namespace {
Vec2 bez(const Vec2* p, double t) {
  double m = 1 - t;
  return p[0] * (m * m * m) + p[1] * (3 * m * m * t) + p[2] * (3 * m * t * t) + p[3] * (t * t * t);
}
Vec2 bezTangent(const Vec2* p, double t) {
  double m = 1 - t;
  Vec2 d = (p[1] - p[0]) * (m * m) + (p[2] - p[1]) * (2 * m * t) + (p[3] - p[2]) * (t * t);
  if (dot(d, d) < 1e-18) d = t < 0.5 ? p[2] - p[0] : p[3] - p[1];
  if (dot(d, d) < 1e-18) d = p[3] - p[0];
  return d.normalized();
}
/// The [a, b] part of a cubic.
std::array<Vec2, 4> subCubic(const Vec2* p, double a, double b) {
  auto blossom = [p](double u, double v, double w) {
    Vec2 x = lerp(p[0], p[1], u), y = lerp(p[1], p[2], u), z = lerp(p[2], p[3], u);
    return lerp(lerp(x, y, v), lerp(y, z, v), w);
  };
  return {blossom(a, a, a), blossom(a, a, b), blossom(a, b, b), blossom(b, b, b)};
}
bool straight(const Vec2* p) {
  Vec2 d = p[3] - p[0];
  double l = d.length();
  if (l < 1e-12) return (p[1] - p[0]).length() < 1e-9 && (p[2] - p[0]).length() < 1e-9;
  return std::abs(cross(d, p[1] - p[0])) / l < 1e-9 && std::abs(cross(d, p[2] - p[0])) / l < 1e-9;
}
}  // namespace

void Contour::close() {
  if (!pts.empty() && distance(pts.front(), pts.back()) > 1e-9) lineTo(pts.front());
  else if (pts.size() > 1) pts.back() = pts.front();
  closed = true;
}
void Contour::reverse() { std::reverse(pts.begin(), pts.end()); }

Contour toContour(const PathData& p) {
  Contour c;
  c.closed = p.closed;
  if (p.v.empty()) return c;
  c.moveTo(p.v[0]);
  size_t n = p.v.size();
  for (size_t i = 0; i + 1 < n; ++i) c.cubicTo(p.v[i] + p.out[i], p.v[i + 1] + p.in[i + 1], p.v[i + 1]);
  if (p.closed && n > 1) c.cubicTo(p.v[n - 1] + p.out[n - 1], p.v[0] + p.in[0], p.v[0]);
  return c;
}

PathData toPathData(const Contour& c) {
  PathData p;
  p.closed = c.closed;
  size_t segs = c.segments();
  if (segs == 0) {
    if (!c.pts.empty()) p.add(c.pts[0]);
    return p;
  }
  for (size_t i = 0; i <= segs; ++i) {
    Vec2 v = c.pts[i * 3];
    Vec2 in = i > 0 ? c.pts[i * 3 - 1] - v : Vec2{}, out = i < segs ? c.pts[i * 3 + 1] - v : Vec2{};
    p.add(v, in, out);
  }
  if (c.closed && p.v.size() > 1 && distance(p.v.front(), p.v.back()) < 1e-9) {
    p.in.front() = p.in.back();
    p.v.pop_back(); p.in.pop_back(); p.out.pop_back();
  }
  return p;
}

Outline transformed(const Outline& o, const Mat3& m) {
  Outline r = o;
  for (auto& c : r)
    for (auto& p : c.pts) p = m.apply(p);
  return r;
}

RectD bounds(const Outline& o) {
  RectD r = RectD::none();
  for (auto& c : o) {
    if (c.pts.size() == 1) r.add(c.pts[0]);
    for (size_t s = 0; s < c.segments(); ++s) {
      const Vec2* p = &c.pts[s * 3];
      r.add(p[0]); r.add(p[3]);
      for (int axis = 0; axis < 2; ++axis) {
        auto v = [&](int i) { return axis ? p[i].y : p[i].x; };
        double a = -v(0) + 3 * v(1) - 3 * v(2) + v(3), b = 2 * (v(0) - 2 * v(1) + v(2)), k = v(1) - v(0);
        auto tryT = [&](double t) { if (t > 0 && t < 1) r.add(bez(p, t)); };
        if (std::abs(a) < 1e-12) { if (std::abs(b) > 1e-12) tryT(-k / b); }
        else if (double d = b * b - 4 * a * k; d >= 0) {
          double q = std::sqrt(d);
          tryT((-b + q) / (2 * a));
          tryT((-b - q) / (2 * a));
        }
      }
    }
  }
  return r.x0 > r.x1 ? RectD{} : r;
}

Polyline flatten(const Contour& c, double tol) {
  Polyline out;
  if (c.pts.empty()) return out;
  out.push_back(c.pts[0]);
  for (size_t s = 0; s < c.segments(); ++s) {
    const Vec2* p = &c.pts[s * 3];
    if (straight(p)) { out.push_back(p[3]); continue; }
    // Largest second difference bounds the deviation of n equal steps.
    double d = std::max((p[0] - p[1] * 2 + p[2]).length(), (p[1] - p[2] * 2 + p[3]).length());
    int n = clamp(int(std::ceil(std::sqrt(0.75 * d / std::max(tol, 1e-6)))), 1, 500);
    for (int i = 1; i < n; ++i) out.push_back(bez(p, double(i) / n));
    out.push_back(p[3]);
  }
  if (c.closed && out.size() > 1 && distance(out.front(), out.back()) < 1e-9) out.pop_back();
  return out;
}

PathMeasure::PathMeasure(const Contour& c) : c_(c) {
  for (size_t s = 0; s < c_.segments(); ++s) {
    start_.push_back(total_);
    const Vec2* p = &c_.pts[s * 3];
    std::array<double, 33> t{};
    Vec2 prev = p[0];
    for (int i = 1; i <= 32; ++i) {
      Vec2 q = bez(p, i / 32.0), mid = bez(p, (i - 0.5) / 32.0);
      // Chord through the midpoint, Richardson-corrected: much closer to the true arc than the plain chord.
      double one = distance(prev, q), two = distance(prev, mid) + distance(mid, q);
      t[size_t(i)] = t[size_t(i - 1)] + two + (two - one) / 3;
      prev = q;
    }
    total_ += t[32];
    table_.push_back(t);
  }
}

void PathMeasure::locate(double d, size_t& seg, double& t) const {
  auto it = std::upper_bound(start_.begin(), start_.end(), d);
  seg = it == start_.begin() ? 0 : size_t(it - start_.begin()) - 1;
  auto& tb = table_[seg];
  double x = clamp(d - start_[seg], 0.0, tb[32]);
  auto k = size_t(std::upper_bound(tb.begin(), tb.end(), x) - tb.begin());
  if (k > 32) { t = 1; return; }
  double span = tb[k] - tb[k - 1];
  t = (double(k - 1) + (span > 0 ? (x - tb[k - 1]) / span : 0)) / 32.0;
}

PathMeasure::At PathMeasure::at(double d) const {
  if (table_.empty()) return {c_.pts.empty() ? Vec2{} : c_.pts[0], {1, 0}, 0, 0};
  size_t s;
  double t;
  locate(clamp(d, 0.0, total_), s, t);
  const Vec2* p = &c_.pts[s * 3];
  return {bez(p, t), bezTangent(p, t), s, t};
}

Contour PathMeasure::slice(double a, double b) const {
  Contour r;
  r.closed = false;
  if (table_.empty() || b <= a) return r;
  auto append = [&](double from, double to) {
    size_t s0, s1;
    double t0, t1;
    locate(from, s0, t0);
    locate(to, s1, t1);
    for (size_t s = s0; s <= s1; ++s) {
      double u = s == s0 ? t0 : 0, v = s == s1 ? t1 : 1;
      if (v - u < 1e-9 && s0 != s1) continue;
      auto q = subCubic(&c_.pts[s * 3], u, v);
      if (r.pts.empty()) r.moveTo(q[0]);
      r.cubicTo(q[1], q[2], q[3]);
    }
  };
  if (!c_.closed) { append(clamp(a, 0.0, total_), clamp(b, 0.0, total_)); return r; }
  if (b - a >= total_ - 1e-9) b = a + total_;
  double shift = std::floor(a / total_) * total_;
  a -= shift; b -= shift;
  if (b <= total_ + 1e-9) append(a, std::min(b, total_));
  else { append(a, total_); append(0, b - total_); }
  return r;
}

Outline dashed(const Outline& o, const std::vector<double>& patternIn, double offset) {
  std::vector<double> pattern = patternIn;
  if (pattern.size() % 2) pattern.insert(pattern.end(), patternIn.begin(), patternIn.end());
  double period = 0;
  for (double& d : pattern) { d = std::max(d, 0.0); period += d; }
  if (period <= 1e-6) return o;
  Outline out;
  for (auto& c : o) {
    PathMeasure m(c);
    if (m.length() <= 0) continue;
    if (m.length() / period > 20000) { out.push_back(c); continue; }  // finer than any pixel grid
    double phase = wrap(offset, period);
    size_t i = 0;
    while (phase >= pattern[i] && i + 1 < pattern.size()) { phase -= pattern[i]; ++i; }
    double pos = 0, left = pattern[i] - phase;
    bool startsOn = i % 2 == 0;
    size_t first = out.size();
    while (pos < m.length() - 1e-9) {
      double end = std::min(pos + left, m.length());
      if (i % 2 == 0 && (end > pos || left == 0)) out.push_back(m.slice(pos, std::max(end, pos + 1e-6)));
      pos = end;
      i = (i + 1) % pattern.size();
      left = pattern[i];
      if (left == 0 && i % 2 == 1) continue;
    }
    // On a closed path the last dash runs on into the first one.
    if (c.closed && startsOn && out.size() > first + 1 && distance(out.back().pts.back(), out[first].pts.front()) < 1e-6) {
      auto& head = out[first].pts;
      out.back().pts.insert(out.back().pts.end(), head.begin() + 1, head.end());
      out[first] = std::move(out.back());
      out.pop_back();
    }
  }
  return out;
}

std::vector<Polyline> strokePolygons(const Outline& src, const StrokeStyle& s, double tol) {
  std::vector<Polyline> out;
  const double r = s.width / 2;
  if (r <= 0) return out;
  auto emit = [&](Polyline p) {
    double area = 0;
    for (size_t i = 0; i < p.size(); ++i) area += cross(p[i], p[(i + 1) % p.size()]);
    if (std::abs(area) < 1e-14) return;
    if (area < 0) std::reverse(p.begin(), p.end());
    out.push_back(std::move(p));
  };
  auto fan = [&](Vec2 c, double a0, double sweep) {  // a pie slice of the pen
    int n = std::max(1, int(std::ceil(std::abs(sweep) / (2 * std::acos(clamp(1 - tol / r, -1.0, 0.99999))))));
    Polyline p{c};
    for (int i = 0; i <= n; ++i) {
      double a = a0 + sweep * i / n;
      p.push_back({c.x + r * std::cos(a), c.y + r * std::sin(a)});
    }
    emit(std::move(p));
  };
  auto one = [&](const Contour& c) {
    Polyline raw = flatten(c, tol), p;
    for (Vec2 q : raw)
      if (p.empty() || distance(p.back(), q) > 1e-7) p.push_back(q);
    if (c.closed && p.size() > 1 && distance(p.front(), p.back()) <= 1e-7) p.pop_back();
    if (p.empty()) return;
    if (p.size() == 1) {  // a dot: only round and square caps draw anything
      if (s.cap == Cap::Round) fan(p[0], 0, 2 * kPi);
      else if (s.cap == Cap::Square) emit({p[0] + Vec2{-r, -r}, p[0] + Vec2{r, -r}, p[0] + Vec2{r, r}, p[0] + Vec2{-r, r}});
      return;
    }
    size_t n = p.size(), segs = c.closed ? n : n - 1;
    std::vector<Vec2> dir(segs);
    for (size_t i = 0; i < segs; ++i) dir[i] = (p[(i + 1) % n] - p[i]).normalized();
    for (size_t i = 0; i < segs; ++i) {
      Vec2 a = p[i], b = p[(i + 1) % n], q = dir[i].perp() * r;
      if (!c.closed && s.cap == Cap::Square) {
        if (i == 0) a -= dir[i] * r;
        if (i + 1 == segs) b += dir[i] * r;
      }
      emit({a + q, b + q, b - q, a - q});
    }
    auto join = [&](Vec2 at, Vec2 d0, Vec2 d1, bool smooth) {
      double turn = cross(d0, d1), along = dot(d0, d1);
      if (std::abs(turn) < 1e-9 && along > 0) return;
      double side = turn > 0 ? -1 : 1;  // the outside of the bend
      Vec2 a = at + d0.perp() * (r * side), b = at + d1.perp() * (r * side);
      if (s.join == Join::Round && !smooth) {
        double a0 = std::atan2(a.y - at.y, a.x - at.x), sweep = std::atan2(turn, along);
        if (std::abs(turn) < 1e-9) sweep = kPi;
        fan(at, a0, sweep);
        return;
      }
      if (s.join == Join::Miter || smooth) {
        double cosHalf = std::sqrt(std::max(0.0, (1 + along) / 2));  // miter length / width = 1 / cosHalf
        if (cosHalf > 1e-6 && (smooth || 1 / cosHalf <= s.miterLimit)) {
          Vec2 mid = (d0.perp() + d1.perp()).normalized() * (side * r / cosHalf);
          emit({at, a, at + mid, b});
          return;
        }
      }
      emit({at, a, b});
    };
    // Bends inside a flattened curve are not corners: always fill them smoothly whatever the join style.
    std::vector<Vec2> corners;
    for (size_t k = 0; k < c.pts.size(); k += 3) corners.push_back(c.pts[k]);
    size_t ci = 0;
    auto isCorner = [&](Vec2 q) {
      for (size_t k = 0; k < corners.size(); ++k) {
        size_t j = (ci + k) % corners.size();
        if (distance(corners[j], q) < 1e-7) { ci = j; return true; }
      }
      return false;
    };
    for (size_t i = c.closed ? 0 : 1; i < (c.closed ? n : n - 1); ++i) {
      Vec2 d0 = dir[(i + segs - 1) % segs], d1 = dir[i % segs];
      bool gentle = dot(d0, d1) > 0.966;  // under 15 degrees
      join(p[i], d0, d1, gentle && !isCorner(p[i]));
    }
    if (!c.closed && s.cap == Cap::Round) {
      Vec2 a = dir.front().perp(), b = -dir.back().perp();
      fan(p.front(), std::atan2(a.y, a.x), kPi);
      fan(p.back(), std::atan2(b.y, b.x), kPi);
    }
  };
  if (s.dashes.empty()) for (auto& c : src) one(c);
  else for (auto& c : dashed(src, s.dashes, s.dashOffset)) one(c);
  return out;
}

namespace { constexpr double kCircle = 0.5522847498307936; }

Contour ellipseContour(Vec2 c, Vec2 r, bool reversed) {
  Contour o;
  Vec2 k = r * kCircle;
  o.moveTo({c.x, c.y - r.y});
  o.cubicTo({c.x + k.x, c.y - r.y}, {c.x + r.x, c.y - k.y}, {c.x + r.x, c.y});
  o.cubicTo({c.x + r.x, c.y + k.y}, {c.x + k.x, c.y + r.y}, {c.x, c.y + r.y});
  o.cubicTo({c.x - k.x, c.y + r.y}, {c.x - r.x, c.y + k.y}, {c.x - r.x, c.y});
  o.cubicTo({c.x - r.x, c.y - k.y}, {c.x - k.x, c.y - r.y}, {c.x, c.y - r.y});
  if (reversed) o.reverse();
  return o;
}

Contour rectContour(Vec2 c, Vec2 size, double roundness, bool reversed) {
  double w = size.x / 2, h = size.y / 2, r = std::min({std::max(roundness, 0.0), std::abs(w), std::abs(h)});
  Contour o;
  if (r <= 0) {
    // Starts at the top right corner and runs clockwise.
    o.moveTo({c.x + w, c.y - h});
    o.lineTo({c.x + w, c.y + h});
    o.lineTo({c.x - w, c.y + h});
    o.lineTo({c.x - w, c.y - h});
    o.lineTo({c.x + w, c.y - h});
  } else {
    double k = r * (1 - kCircle);
    double x0 = c.x - w, x1 = c.x + w, y0 = c.y - h, y1 = c.y + h;
    o.moveTo({x1, y0 + r});
    o.lineTo({x1, y1 - r});
    o.cubicTo({x1, y1 - k}, {x1 - k, y1}, {x1 - r, y1});
    o.lineTo({x0 + r, y1});
    o.cubicTo({x0 + k, y1}, {x0, y1 - k}, {x0, y1 - r});
    o.lineTo({x0, y0 + r});
    o.cubicTo({x0, y0 + k}, {x0 + k, y0}, {x0 + r, y0});
    o.lineTo({x1 - r, y0});
    o.cubicTo({x1 - k, y0}, {x1, y0 + k}, {x1, y0 + r});
  }
  if (reversed) o.reverse();
  return o;
}

}  // namespace aa
