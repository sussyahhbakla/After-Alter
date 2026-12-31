#include "model/interpolate.h"

#include <cstring>

namespace aa::interp {
namespace {

constexpr double kEps = 1e-10;
constexpr int kArcSamples = 128;
// Not 1/3 and 1/6: these are the constants that reproduce After Effects' sampled positions.
constexpr double kFitThird = 0.333333333333333;
constexpr double kLinearHandle = 0.16666666667;
constexpr double kHugeCoordinate = 1e150;

double cubic1(double a, double b, double c, double d, double t) {
  double mt = 1.0 - t, t2 = t * t;
  return ((3.0 * b * t + mt * a) * mt + 3.0 * c * t2) * mt + t2 * t * d;
}

/// The root of a t^3 + b t^2 + c t + d in [0, 1] that After Effects picks. False when there is none.
bool solveCubic(double a, double b, double c, double d, double& out) {
  double root;
  if (std::abs(a) >= kEps) {
    double A = b / a;
    double q = (A * A - 3.0 * (c / a)) / 9.0;
    double r = (2.0 * A * A * A - 9.0 * A * (c / a) + 27.0 * (d / a)) / 54.0;
    double third = A / 3.0, q3 = q * q * q;
    if (q3 < r * r) {
      double sq = std::sqrt(r * r - q3);
      if (r < 0.0) {
        double x = std::pow(sq - r, 1.0 / 3.0);
        out = (q / x + x) - third;
      } else {
        double x = std::pow(sq + r, 1.0 / 3.0);
        out = (-x - q / x) - third;
      }
      return true;
    }
    if (std::abs(q) < kEps) { out = -third; return true; }
    double theta = std::acos(r / std::sqrt(q3)), scale = -2.0 * std::sqrt(q);
    double first = std::cos(theta / 3.0) * scale - third;
    if (0.0 < first && first < 1.0) { out = first; return true; }
    double second = std::cos((theta + 2.0 * kPi) / 3.0) * scale - third;
    if (0.0 <= second && second <= 1.0) { out = second; return true; }
    root = std::cos((theta + 4.0 * kPi) / 3.0) * scale - third;
  } else {
    if (std::abs(b) < kEps) { out = std::abs(c) >= kEps ? -d / c : 0.0; return true; }
    double disc = c * c - 4.0 * b * d;
    if (disc < 0.0) return false;
    if (std::abs(disc) < kEps) { out = -c / (2.0 * b); return true; }
    double sq = std::sqrt(disc);
    double qq = c <= 0.0 ? (sq - c) : -(sq + c);
    double first = (2.0 * d) / qq;
    root = qq / (2.0 * b);
    if (0.0 <= first && first <= 1.0) { out = first; return true; }
  }
  if (0.0 <= root && root <= 1.0) { out = root; return true; }
  return false;
}

using Curve2 = std::array<Vec2, 4>;
double axisOf(Vec2 p, int axis) { return axis == 0 ? p.x : p.y; }

/// The parameter at which the curve's coordinate reaches `value`; clamps outside the ends.
double tOnAxis(const Curve2& c, int axis, double value) {
  double v0 = axisOf(c[0], axis);
  if (v0 > value || std::abs(value - v0) < kEps) return 0.0;
  double v3 = axisOf(c[3], axis);
  if (value > v3 || std::abs(value - v3) < kEps) return 1.0;
  double v1 = axisOf(c[1], axis), v2 = axisOf(c[2], axis), t;
  if (solveCubic(((v1 - v2) * 3.0 - v0) + v3, ((v0 - (v1 + v1)) + v2) * 3.0, (v1 - v0) * 3.0, v0 - value, t)) return t;
  return (value - v0) / (v3 - v0);
}

/// Inner control points of a segment in (seconds, value). An eased handle reaches `influence` of the span at its
/// speed whatever the values are, so two equal keys can still bow.
void valueHandles(Side out, Side in, double v0, double v1, double dt, Vec2& p1, Vec2& p2) {
  if (out.linear) p1 = {dt * kLinearHandle, (v1 - v0) * kLinearHandle + v0};
  else { double reach = dt * out.influence; p1 = {reach, reach * out.speed + v0}; }
  if (in.linear) p2 = {dt - dt * kLinearHandle, v1 - (v1 - v0) * kLinearHandle};
  else { double reach = -in.influence * dt; p2 = {reach + dt, reach * in.speed + v1}; }
}

/// Unit square easing: maps x to y on the cubic (0,0) (cx1,cy1) (cx2,cy2) (1,1).
double unitEase(double cx1, double cy1, double cx2, double cy2, double x) {
  if (cx1 == cy1 && cx2 == cy2) return x;
  auto A = [](double a1, double a2) { return 1.0 - 3.0 * a2 + 3.0 * a1; };
  auto B = [](double a1, double a2) { return 3.0 * a2 - 6.0 * a1; };
  auto C = [](double a1) { return 3.0 * a1; };
  double u;
  if (x < 0.0 || std::abs(x) < kEps) u = 0.0;
  else if (x > 1.0 || std::abs(x - 1.0) < kEps) u = 1.0;
  else if (!solveCubic(A(cx1, cx2), B(cx1, cx2), C(cx1), -x, u)) u = x;
  return ((A(cy1, cy2) * u + B(cy1, cy2)) * u + C(cy1)) * u;
}

/// Pulls overshooting handles back along their own slope so that distance never runs backwards.
Curve2 nonDecreasing(Curve2 c) {
  auto& [p0, p1, p2, p3] = c;
  if (p3.y < p1.y) p1 = {(p3.y - p0.y) / (p1.y - p0.y) * (p1.x - p0.x) + p0.x, p3.y};
  if (p2.y < p0.y) p2 = {(p3.y - p0.y) / (p3.y - p2.y) * (p2.x - p3.x) + p3.x, p0.y};
  return c;
}
bool isNonDecreasing(const Curve2& c) {
  double y0 = c[0].y, y1 = c[1].y, y2 = c[2].y, y3 = c[3].y;
  return !((y1 < y0 && std::abs(y1 - y0) >= kEps) || (y3 < y1 && std::abs(y1 - y3) >= kEps) ||
           (y2 < y0 && std::abs(y2 - y0) >= kEps) || (y3 < y2 && std::abs(y2 - y3) >= kEps));
}

Curve2 distanceCurve(Side out, Side in, double dt, double distance) {
  Vec2 p1, p2;
  valueHandles(out, in, 0.0, distance, dt, p1, p2);
  return nonDecreasing({Vec2{0, 0}, p1, p2, Vec2{dt, distance}});
}

// --- Schneider's curve fitter, specialised to the way After Effects uses it ---

Vec2 unit(double x, double y) {
  double length = std::sqrt(x * x + y * y);
  if (length == 0.0) return {x, y};
  double inverse = 1.0 / length;
  return {inverse * x, inverse * y};
}

Curve2 fitBezier(const std::vector<Vec2>& pts, int first, int last, const std::vector<double>& us, Vec2 t1, Vec2 t2) {
  Vec2 p0 = pts[size_t(first)], p3 = pts[size_t(last)];
  double c00 = 0, c01 = 0, c11 = 0, x0 = 0, x1 = 0;
  for (size_t i = 0; i < us.size(); ++i) {
    double ui = us[i], mu = 1.0 - ui, u3 = ui * 3.0;
    double b1 = mu * mu * u3, b2 = u3 * ui * mu;
    double a0x = t1.x * b1, a0y = b1 * t1.y, a1x = b2 * t2.x, a1y = b2 * t2.y;
    c00 += a0x * a0x + a0y * a0y;
    c01 += a0x * a1x + a0y * a1y;
    c11 += a1x * a1x + a1y * a1y;
    double b0 = mu * mu * mu, b3 = ui * ui * ui;
    Vec2 p = pts[size_t(first) + i];
    double tx = p.x - (b1 * p0.x + b0 * p0.x + b2 * p3.x + b3 * p3.x);
    double ty = p.y - (b1 * p0.y + b0 * p0.y + b2 * p3.y + b3 * p3.y);
    x0 += a0x * tx + a0y * ty;
    x1 += a1x * tx + ty * a1y;
  }
  double det = c11 * c00 - c01 * c01;
  if (det < 1e-4) {
    if (det > -1e-4) det = c11 * c00 * 10.0 * 1e-4;
    if (det < 1e-4 && det > -1e-4) det = 1e-3;
  }
  double al = (x0 * c11 - x1 * c01) / det, ar = (x1 * c00 - x0 * c01) / det;
  if (al < 0.0 || ar < 0.0) {
    double dx = p3.x - p0.x, dy = p3.y - p0.y;
    al = ar = std::sqrt(dx * dx + dy * dy) * kFitThird;
  }
  return {p0, Vec2{al * t1.x + p0.x, al * t1.y + p0.y}, Vec2{ar * t2.x + p3.x, ar * t2.y + p3.y}, p3};
}

void fitCubics(const std::vector<Vec2>& pts, int first, int last, Vec2 t1, Vec2 t2, double error, std::vector<Vec2>& knots) {
  Curve2 curve;
  if (last - first == 1) {
    Vec2 a = pts[size_t(first)], b = pts[size_t(last)];
    double dx = b.x - a.x, dy = b.y - a.y, reach = std::sqrt(dx * dx + dy * dy) * kFitThird;
    curve = {a, Vec2{reach * t1.x + a.x, reach * t1.y + a.y}, Vec2{reach * t2.x + b.x, reach * t2.y + b.y}, b};
  } else {
    std::vector<double> u{0.0};
    u.reserve(size_t(last - first + 1));
    for (int i = first + 1; i <= last; ++i) {
      double dx = pts[size_t(i)].x - pts[size_t(i - 1)].x, dy = pts[size_t(i)].y - pts[size_t(i - 1)].y;
      u.push_back(std::sqrt(dy * dy + dx * dx) + u.back());
    }
    double inverse = u.back() != 0.0 ? 1.0 / u.back() : 0.0;
    for (double& v : u) v = inverse * v;
    curve = fitBezier(pts, first, last, u, t1, t2);
    double worst = 0.0;
    int split = (first + last + 1) / 2;
    for (int i = first + 1; i < last; ++i) {
      double ui = u[size_t(i - first)];
      double dx = cubic1(curve[0].x, curve[1].x, curve[2].x, curve[3].x, ui) - pts[size_t(i)].x;
      double dy = cubic1(curve[0].y, curve[1].y, curve[2].y, curve[3].y, ui) - pts[size_t(i)].y;
      double sq = dy * dy + dx * dx;
      if (sq >= worst) { worst = sq; split = i; }  // a tie goes to the later sample
    }
    if (worst >= error) {
      Vec2 b = pts[size_t(split - 1)], at = pts[size_t(split)], a = pts[size_t(split + 1)];
      Vec2 centre = unit((b.x - at.x + (at.x - a.x)) * 0.5, (b.y - at.y + (at.y - a.y)) * 0.5);
      fitCubics(pts, first, split, t1, centre, error, knots);
      fitCubics(pts, split, last, {-centre.x, -centre.y}, t2, error, knots);
      return;
    }
  }
  if (knots.empty()) knots.push_back(curve[0]);
  knots.insert(knots.end(), curve.begin() + 1, curve.end());
}

}  // namespace

double easedValue(double v0, double v1, Side out, Side in, double dt, double x) {
  if (out.linear && in.linear) return (v1 - v0) * (x / dt) + v0;
  Vec2 p1, p2;
  valueHandles(out, in, v0, v1, dt, p1, p2);
  if (v0 == p1.y && p1.y == p2.y && p2.y == v1) return v0;
  double u = tOnAxis({Vec2{0.0, v0}, p1, p2, Vec2{dt, v1}}, 0, x);
  return cubic1(v0, p1.y, p2.y, v1, u);
}

std::array<Side, 4> splitSegment(double v0, double v1, Side out, Side in, double dt, double x) {
  Vec2 p0{0.0, v0}, p3{dt, v1}, p1, p2;
  valueHandles(out, in, v0, v1, dt, p1, p2);
  double u = tOnAxis({p0, p1, p2, p3}, 0, x);
  auto mix = [u](Vec2 p, Vec2 q) { return Vec2{p.x + (q.x - p.x) * u, p.y + (q.y - p.y) * u}; };
  auto slope = [](Vec2 p, Vec2 q) { return p.x == q.x ? 0.0 : (q.y - p.y) / (q.x - p.x); };
  Vec2 a = mix(p0, p1), b = mix(p1, p2), c = mix(p2, p3), d = mix(a, b), e = mix(b, c), m = mix(d, e);
  auto frac = [](double n, double q) { return q == 0 ? 0.0 : n / q; };
  return {Side{false, slope(p0, a), frac(a.x, m.x)}, Side{false, slope(d, m), frac(m.x - d.x, m.x)},
          Side{false, slope(m, e), frac(e.x - m.x, dt - m.x)}, Side{false, slope(c, p3), frac(dt - c.x, dt - m.x)}};
}

double progress(Side out, Side in, double x) {
  if (out.linear && in.linear) return x;
  // A linear side still has a handle; it sits on the diagonal so progress runs at a constant rate there. Its length
  // is whatever influence the key last had.
  auto reach = [](const Side& s) { return s.linear && s.influence <= 0 ? kDefaultInfluence / 100 : s.influence; };
  double oi = reach(out), ii = reach(in);
  if (oi <= 0 && ii <= 0) return x;
  double cx1 = oi, cy1 = out.linear ? cx1 : out.speed * oi;
  double cx2 = 1.0 - ii, cy2 = in.linear ? cx2 : 1.0 - in.speed * ii;
  if (!out.linear && !in.linear) {
    if (cy1 > 1.0) { cx1 /= cy1; cy1 = 1.0; }
    else if (cy1 < 0.0) cy1 = 0.0;
    if (cy2 < 0.0) { cx2 = 1.0 - (1.0 - cx2) / (1.0 - cy2); cy2 = 0.0; }
    else if (cy2 > 1.0) cy2 = 1.0;
  }
  return unitEase(cx1, cy1, cx2, cy2, x);
}

double orientationProgress(Side out, Side in, double dt, double x) {
  if (out.linear && in.linear) return x / dt;
  double length = dt;
  Vec2 p1, p2;
  valueHandles(out, in, 0.0, length, length, p1, p2);
  if (!out.linear && !in.linear) {
    if (p2.y < 0.0) p2 = {(p2.x - length) * (length / (length - p2.y)) + length, 0.0};
    if (length < p1.y) p1 = {p1.x * (length / p1.y), length};
  }
  double u = tOnAxis({Vec2{0, 0}, p1, p2, Vec2{length, length}}, 0, x);
  return cubic1(0.0, p1.y, p2.y, length, u) / length;
}

double colorDistance(const Value& a, const Value& b) {
  double sq = 0;
  for (size_t i = 0; i < 4; ++i) sq += (b.v[i] - a.v[i]) * (b.v[i] - a.v[i]);
  return std::sqrt(sq) * 255.0;
}

double colorProgress(Side out, Side in, double dt, double distance, double x) {
  double cx1, cy1, cx2, cy2;
  if (out.linear) cx1 = cy1 = kDefaultInfluence / 100.0;
  else { cx1 = out.influence; cy1 = distance != 0 ? out.speed * cx1 * dt / distance : cx1; }
  if (in.linear) cx2 = cy2 = 1.0 - kDefaultInfluence / 100.0;
  else { cx2 = 1.0 - in.influence; cy2 = distance != 0 ? 1.0 - in.speed * in.influence * dt / distance : cx2; }
  return unitEase(cx1, cy1, cx2, cy2, x / dt);
}

Vec3 pointOn(const Curve3& c, double t) {
  return {cubic1(c[0].x, c[1].x, c[2].x, c[3].x, t), cubic1(c[0].y, c[1].y, c[2].y, c[3].y, t),
          cubic1(c[0].z, c[1].z, c[2].z, c[3].z, t)};
}

Vec3 derivativeOn(const Curve3& c, double u) {
  double mt = 1 - u;
  return (c[1] - c[0]) * (3 * mt * mt) + (c[2] - c[1]) * (6 * mt * u) + (c[3] - c[2]) * (3 * u * u);
}

ArcSpline::ArcSpline(const Curve3& curveIn, double accuracy) {
  Curve3 curve = curveIn;
  double reach = 0;
  for (auto& p : curve) reach = std::max({reach, std::abs(p.x), std::abs(p.y), std::abs(p.z)});
  double scale = reach > kHugeCoordinate ? kHugeCoordinate / reach : 1.0;
  if (scale != 1.0) {
    for (auto& p : curve) p = p * scale;
    accuracy = accuracy * scale * scale;
  }
  std::vector<Vec2> samples{{0.0, 0.0}};
  samples.reserve(kArcSamples);
  const double step = 1.0 / (kArcSamples - 1);
  Vec3 prev = curve[0];
  double total = 0.0, t = step;
  for (int i = 1; i < kArcSamples; ++i) {
    Vec3 p = pointOn(curve, t);
    double sq = 0.0, dx = p.x - prev.x, dy = p.y - prev.y, dz = p.z - prev.z;
    sq = sq + dx * dx; sq = sq + dy * dy; sq = sq + dz * dz;
    total = std::sqrt(sq) + total;
    samples.push_back({t, total});
    prev = p;
    t = t + step;  // accumulated, not i * step: the low bits steer the fit
  }
  length = total;
  for (auto& s : samples) s.x = length * s.x;
  size_t last = samples.size() - 1;
  std::vector<Vec2> knots;
  fitCubics(samples, 0, int(last), unit(samples[1].x - samples[0].x, samples[1].y - samples[0].y),
            unit(samples[last - 1].x - samples[last].x, samples[last - 1].y - samples[last].y), accuracy, knots);
  double inverse = length != 0.0 ? 1.0 / length : 0.0;
  knots_.reserve(knots.size());
  for (size_t i = 0; i + 1 < knots.size(); ++i) knots_.push_back({inverse * knots[i].x, knots[i].y / scale});
  knots_.push_back({1.0, knots.back().y / scale});
  length = length / scale;
}

double ArcSpline::parameterAt(double distance) const {
  double total = knots_.back().y;
  if (distance < 0.0 || std::abs(distance) < kEps) return 0.0;
  if (distance > total || std::abs(distance - total) < kEps) return 1.0;
  size_t end = 3;
  while (end < knots_.size()) {
    if (std::abs(distance - knots_[end].y) < kEps) return knots_[end].x;
    if (distance < knots_[end].y) break;
    end += 3;
  }
  if (end >= knots_.size()) return 1.0;
  Curve2 c{knots_[end - 3], knots_[end - 2], knots_[end - 1], knots_[end]};
  if (!isNonDecreasing(c)) c = nonDecreasing(c);
  double t = tOnAxis(c, 1, distance);
  return cubic1(c[0].x, c[1].x, c[2].x, c[3].x, t);
}

const ArcSpline& arcSpline(const Curve3& measured, double accuracy) {
  struct Slot { Curve3 key; double accuracy; std::unique_ptr<ArcSpline> spline; };
  thread_local std::vector<Slot> cache(509);
  uint64_t h = 1469598103934665603ull;
  auto mix = [&h](double d) { uint64_t b; std::memcpy(&b, &d, 8); h = (h ^ b) * 1099511628211ull; h ^= h >> 29; };
  for (auto& p : measured) { mix(p.x); mix(p.y); mix(p.z); }
  mix(accuracy);
  Slot& s = cache[h % cache.size()];
  if (!s.spline || s.accuracy != accuracy || s.key != measured)
    s = {measured, accuracy, std::make_unique<ArcSpline>(measured, accuracy)};
  return *s.spline;
}

double distanceAt(Side out, Side in, double dt, double distance, double x) {
  if (out.linear && in.linear) return x / dt * distance;
  Curve2 c = distanceCurve(out, in, dt, distance);
  if (c[0].y == c[1].y && c[1].y == c[2].y && c[2].y == c[3].y) return c[0].y;
  double t = tOnAxis(c, 0, x);
  return cubic1(c[0].y, c[1].y, c[2].y, c[3].y, t);
}

double timeAtDistance(Side out, Side in, double dt, double distance, double travelled) {
  if (out.linear && in.linear) return distance > 0 ? dt * (travelled / distance) : 0;
  Curve2 c = distanceCurve(out, in, dt, distance);
  double t = tOnAxis(c, 1, travelled);
  return cubic1(c[0].x, c[1].x, c[2].x, c[3].x, t);
}

PathSplit splitPath(const Curve3& p, double u) {
  Vec3 a = lerp(p[0], p[1], u), b = lerp(p[1], p[2], u), c = lerp(p[2], p[3], u);
  Vec3 d = lerp(a, b, u), e = lerp(b, c, u), m = lerp(d, e, u);
  return {a - p[0], d - m, m, e - m, c - p[3]};
}

// --- Orientation ---

namespace {
double wrapped(double degrees) {
  double t = std::fmod(degrees, 360.0);
  return t < 0.0 ? t + 360.0 : t;
}
Mat4 orientationMatrix(Vec3 deg) { return Mat4::rotateX(deg.x) * Mat4::rotateY(deg.y) * Mat4::rotateZ(deg.z); }

/// The X, Y, Z turns of R = Rx * Ry * Rz, in degrees within [0, 360).
Vec3 toEuler(const Mat4& m) {
  double sy = clamp(m(0, 2), -1.0, 1.0);
  double cy = std::sqrt(m(0, 0) * m(0, 0) + m(0, 1) * m(0, 1));
  double x, y = std::atan2(sy, cy), z;
  if (cy > 1e-5) {
    x = std::atan2(-m(1, 2), m(2, 2));
    z = std::atan2(-m(0, 1), m(0, 0));
  } else {  // gimbal lock: the whole turn goes to Z
    x = 0;
    z = std::atan2(m(1, 0), m(1, 1));
  }
  auto out = [](double r) {
    double d = rad2deg(r);
    return wrapped(std::abs(d) < 1e-12 ? 0.0 : d);
  };
  return {out(x), out(y), out(z)};
}
}  // namespace

Vec3 slerpOrientation(Vec3 a, Vec3 b, double t) {
  Quat q = Quat::fromMatrix(orientationMatrix(a)), r = Quat::fromMatrix(orientationMatrix(b));
  return toEuler(slerp(q, r, t).toMatrix());
}

// --- Paths and gradients ---

namespace {
void splitVertex(PathData& p, size_t seg) {
  size_t j = (seg + 1) % p.v.size();
  Vec2 p0 = p.v[seg], p1 = p0 + p.out[seg], p3 = p.v[j], p2 = p3 + p.in[j];
  auto mid = [](Vec2 a, Vec2 b) { return (a + b) * 0.5; };
  auto isNear = [](double a, double b) {
    return std::max(std::max(std::abs(a), std::abs(b)) * 1e-6, 0.0005369186401367188) > std::abs(a - b);
  };
  bool straight = isNear(p0.x, p1.x) && isNear(p0.y, p1.y) && isNear(p3.x, p2.x) && isNear(p3.y, p2.y);
  Vec2 l1 = mid(p0, p1), m = mid(p1, p2), r2 = mid(p2, p3), l2 = mid(l1, m), r1 = mid(m, r2), c = mid(l2, r1);
  p.out[seg] = l1 - p0;
  p.in[j] = r2 - p3;
  auto at = std::ptrdiff_t(seg) + 1;
  p.v.insert(p.v.begin() + at, c);
  p.in.insert(p.in.begin() + at, straight ? Vec2{} : l2 - c);
  p.out.insert(p.out.begin() + at, straight ? Vec2{} : r1 - c);
  for (auto& f : p.feather)
    if (f.segment > int(seg)) ++f.segment;
    else if (f.segment == int(seg)) {
      if (f.position >= 0.5) { ++f.segment; f.position = (f.position - 0.5) * 2; }
      else f.position *= 2;
    }
}

/// Splits segments 0, 2, 4... of the growing path, starting over at its end, until it has `target` vertices.
void padTo(PathData& p, size_t target) {
  size_t next = 0;
  while (p.v.size() < target) {
    size_t segs = p.segments();
    size_t seg = next < segs ? next : 0;
    splitVertex(p, seg);
    next = seg + 2;
  }
}
}  // namespace

PathData blendPaths(const PathData& a0, const PathData& b0, double t) {
  if (a0.v.empty() || b0.v.empty()) return a0;
  PathData a = a0, b = b0;
  if (a.v.size() < 2 || b.v.size() < 2) {
    if (a.v.size() != b.v.size()) return a0;
  } else {
    size_t n = std::max(a.v.size(), b.v.size());
    padTo(a, n);
    padTo(b, n);
  }
  PathData r;
  r.closed = a0.closed || b0.closed;
  r.rotoBezier = a0.rotoBezier;
  for (size_t i = 0; i < a.v.size(); ++i)
    r.add(lerp(a.v[i], b.v[i], t), lerp(a.v[i] + a.in[i], b.v[i] + b.in[i], t) - lerp(a.v[i], b.v[i], t),
          lerp(a.v[i] + a.out[i], b.v[i] + b.out[i], t) - lerp(a.v[i], b.v[i], t));
  if (a.feather.size() == b.feather.size()) {
    for (size_t i = 0; i < a.feather.size(); ++i) {
      auto f = a.feather[i];
      auto& g = b.feather[i];
      double pos = lerp(f.segment + f.position, g.segment + g.position, t);
      f.segment = std::min(int(pos), int(a.v.size()) - 1);
      f.position = pos - f.segment;
      f.radius = lerp(f.radius, g.radius, t);
      f.tension = lerp(f.tension, g.tension, t);
      f.cornerAngle = lerp(f.cornerAngle, g.cornerAngle, t);
      r.feather.push_back(f);
    }
  } else {
    r.feather = t < 0.5 ? a.feather : b.feather;
  }
  return r;
}

GradientData blendGradients(const GradientData& a, const GradientData& b, double t) {
  GradientData r;
  if (a.colors.size() == b.colors.size()) {
    for (size_t i = 0; i < a.colors.size(); ++i)
      r.colors.push_back({lerp(a.colors[i].pos, b.colors[i].pos, t), lerp(a.colors[i].mid, b.colors[i].mid, t),
                          lerp(a.colors[i].color, b.colors[i].color, t)});
  } else {
    std::vector<double> at;
    for (auto& s : a.colors) at.push_back(s.pos);
    for (auto& s : b.colors) at.push_back(s.pos);
    std::sort(at.begin(), at.end());
    at.erase(std::unique(at.begin(), at.end()), at.end());
    for (double p : at) {
      Color c = lerp(a.at(p), b.at(p), t);
      c.a = 1;
      r.colors.push_back({p, 0.5, c});
    }
  }
  if (a.alphas.size() == b.alphas.size()) {
    for (size_t i = 0; i < a.alphas.size(); ++i)
      r.alphas.push_back({lerp(a.alphas[i].pos, b.alphas[i].pos, t), lerp(a.alphas[i].mid, b.alphas[i].mid, t),
                          lerp(a.alphas[i].alpha, b.alphas[i].alpha, t)});
  } else {
    std::vector<double> at;
    for (auto& s : a.alphas) at.push_back(s.pos);
    for (auto& s : b.alphas) at.push_back(s.pos);
    std::sort(at.begin(), at.end());
    at.erase(std::unique(at.begin(), at.end()), at.end());
    for (double p : at) r.alphas.push_back({p, 0.5, lerp(a.at(p).a, b.at(p).a, t)});
  }
  return r;
}

}  // namespace aa::interp
