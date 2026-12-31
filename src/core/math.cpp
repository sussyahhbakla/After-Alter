#include "core/math.h"

namespace aa {

Mat3 Mat3::rotate(double degrees) {
  double a = deg2rad(degrees), c = std::cos(a), s = std::sin(a);
  return {{c, -s, 0, s, c, 0, 0, 0, 1}};
}

Mat3 Mat3::skew(double degrees, double axisDegrees) {
  // Shear along x, inside a frame turned to the skew axis.
  Mat3 shear{{1, std::tan(-deg2rad(degrees)), 0, 0, 1, 0, 0, 0, 1}};
  return rotate(axisDegrees) * shear * rotate(-axisDegrees);
}

Mat3 Mat3::unitSquareToQuad(Vec2 p0, Vec2 p1, Vec2 p2, Vec2 p3) {
  double dx3 = p0.x - p1.x + p2.x - p3.x, dy3 = p0.y - p1.y + p2.y - p3.y;
  if (std::abs(dx3) < 1e-12 && std::abs(dy3) < 1e-12)
    return {{p1.x - p0.x, p2.x - p1.x, p0.x, p1.y - p0.y, p2.y - p1.y, p0.y, 0, 0, 1}};
  double dx1 = p1.x - p2.x, dx2 = p3.x - p2.x, dy1 = p1.y - p2.y, dy2 = p3.y - p2.y;
  double d = dx1 * dy2 - dx2 * dy1;
  if (std::abs(d) < 1e-14) return {};
  double g = (dx3 * dy2 - dx2 * dy3) / d, h = (dx1 * dy3 - dx3 * dy1) / d;
  return {{p1.x - p0.x + g * p1.x, p3.x - p0.x + h * p3.x, p0.x, p1.y - p0.y + g * p1.y,
           p3.y - p0.y + h * p3.y, p0.y, g, h, 1}};
}

Mat3 Mat3::operator*(const Mat3& o) const {
  Mat3 r;
  for (int i = 0; i < 3; ++i)
    for (int j = 0; j < 3; ++j)
      r(i, j) = (*this)(i, 0) * o(0, j) + (*this)(i, 1) * o(1, j) + (*this)(i, 2) * o(2, j);
  return r;
}

double Mat3::det() const {
  return m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6]) +
         m[2] * (m[3] * m[7] - m[4] * m[6]);
}

Mat3 Mat3::inverse() const {
  double d = det();
  if (std::abs(d) <= 1e-300) return {};
  double k = 1.0 / d;
  return {{(m[4] * m[8] - m[5] * m[7]) * k, (m[2] * m[7] - m[1] * m[8]) * k, (m[1] * m[5] - m[2] * m[4]) * k,
           (m[5] * m[6] - m[3] * m[8]) * k, (m[0] * m[8] - m[2] * m[6]) * k, (m[2] * m[3] - m[0] * m[5]) * k,
           (m[3] * m[7] - m[4] * m[6]) * k, (m[1] * m[6] - m[0] * m[7]) * k, (m[0] * m[4] - m[1] * m[3]) * k}};
}

RectD Mat3::mapRect(const RectD& r) const {
  RectD out = RectD::none();
  for (Vec2 p : {Vec2{r.x0, r.y0}, Vec2{r.x1, r.y0}, Vec2{r.x1, r.y1}, Vec2{r.x0, r.y1}}) out.add(apply(p));
  return out;
}

Mat4 Mat4::translate(Vec3 p) {
  Mat4 r;
  r(0, 3) = p.x; r(1, 3) = p.y; r(2, 3) = p.z;
  return r;
}

Mat4 Mat4::scale(Vec3 s) {
  Mat4 r;
  r(0, 0) = s.x; r(1, 1) = s.y; r(2, 2) = s.z;
  return r;
}

Mat4 Mat4::rotateX(double degrees) {
  double a = deg2rad(degrees), c = std::cos(a), s = std::sin(a);
  Mat4 r;
  r(1, 1) = c; r(1, 2) = -s; r(2, 1) = s; r(2, 2) = c;
  return r;
}

Mat4 Mat4::rotateY(double degrees) {
  double a = deg2rad(degrees), c = std::cos(a), s = std::sin(a);
  Mat4 r;
  r(0, 0) = c; r(0, 2) = s; r(2, 0) = -s; r(2, 2) = c;
  return r;
}

Mat4 Mat4::rotateZ(double degrees) {
  double a = deg2rad(degrees), c = std::cos(a), s = std::sin(a);
  Mat4 r;
  r(0, 0) = c; r(0, 1) = -s; r(1, 0) = s; r(1, 1) = c;
  return r;
}

Mat4 Mat4::fromMat3(const Mat3& a) {
  Mat4 r;
  r(0, 0) = a(0, 0); r(0, 1) = a(0, 1); r(0, 3) = a(0, 2);
  r(1, 0) = a(1, 0); r(1, 1) = a(1, 1); r(1, 3) = a(1, 2);
  r(3, 0) = a(2, 0); r(3, 1) = a(2, 1); r(3, 3) = a(2, 2);
  return r;
}

Mat4 Mat4::operator*(const Mat4& o) const {
  Mat4 r;
  for (int i = 0; i < 4; ++i)
    for (int j = 0; j < 4; ++j) {
      double s = 0;
      for (int k = 0; k < 4; ++k) s += (*this)(i, k) * o(k, j);
      r(i, j) = s;
    }
  return r;
}

Vec4 Mat4::applyFull(Vec4 p) const {
  auto row = [&](int i) { return m[size_t(i)] * p.x + m[size_t(i + 1)] * p.y + m[size_t(i + 2)] * p.z + m[size_t(i + 3)] * p.w; };
  return {row(0), row(4), row(8), row(12)};
}

namespace {
bool invert4(const std::array<double, 16>& in, std::array<double, 16>& out) {
  // Gauss-Jordan with partial pivoting: slower than cofactors, steadier for near-singular layer transforms.
  double a[4][8];
  for (int r = 0; r < 4; ++r)
    for (int c = 0; c < 4; ++c) {
      a[r][c] = in[size_t(r * 4 + c)];
      a[r][c + 4] = r == c ? 1.0 : 0.0;
    }
  for (int c = 0; c < 4; ++c) {
    int p = c;
    for (int r = c + 1; r < 4; ++r)
      if (std::abs(a[r][c]) > std::abs(a[p][c])) p = r;
    if (std::abs(a[p][c]) < 1e-14) return false;
    if (p != c) std::swap_ranges(a[p], a[p] + 8, a[c]);
    double k = 1.0 / a[c][c];
    for (double& v : a[c]) v *= k;
    for (int r = 0; r < 4; ++r) {
      if (r == c || a[r][c] == 0) continue;
      double f = a[r][c];
      for (int j = 0; j < 8; ++j) a[r][j] -= f * a[c][j];
    }
  }
  for (int r = 0; r < 4; ++r)
    for (int c = 0; c < 4; ++c) out[size_t(r * 4 + c)] = a[r][c + 4];
  return true;
}
}  // namespace

bool Mat4::invertible() const {
  std::array<double, 16> tmp;
  return invert4(m, tmp);
}

Mat4 Mat4::inverse() const {
  Mat4 r;
  if (!invert4(m, r.m)) return {};
  return r;
}

Quat Quat::fromMatrix(const Mat4& r) {
  double t = r(0, 0) + r(1, 1) + r(2, 2);
  Quat q;
  if (t > 0) {
    double s = std::sqrt(t + 1.0) * 2;
    q = {0.25 * s, (r(2, 1) - r(1, 2)) / s, (r(0, 2) - r(2, 0)) / s, (r(1, 0) - r(0, 1)) / s};
  } else if (r(0, 0) > r(1, 1) && r(0, 0) > r(2, 2)) {
    double s = std::sqrt(1.0 + r(0, 0) - r(1, 1) - r(2, 2)) * 2;
    q = {(r(2, 1) - r(1, 2)) / s, 0.25 * s, (r(0, 1) + r(1, 0)) / s, (r(0, 2) + r(2, 0)) / s};
  } else if (r(1, 1) > r(2, 2)) {
    double s = std::sqrt(1.0 + r(1, 1) - r(0, 0) - r(2, 2)) * 2;
    q = {(r(0, 2) - r(2, 0)) / s, (r(0, 1) + r(1, 0)) / s, 0.25 * s, (r(1, 2) + r(2, 1)) / s};
  } else {
    double s = std::sqrt(1.0 + r(2, 2) - r(0, 0) - r(1, 1)) * 2;
    q = {(r(1, 0) - r(0, 1)) / s, (r(0, 2) + r(2, 0)) / s, (r(1, 2) + r(2, 1)) / s, 0.25 * s};
  }
  return q;
}

Mat4 Quat::toMatrix() const {
  Mat4 r;
  r(0, 0) = 1 - 2 * (y * y + z * z); r(0, 1) = 2 * (x * y - w * z); r(0, 2) = 2 * (x * z + w * y);
  r(1, 0) = 2 * (x * y + w * z); r(1, 1) = 1 - 2 * (x * x + z * z); r(1, 2) = 2 * (y * z - w * x);
  r(2, 0) = 2 * (x * z - w * y); r(2, 1) = 2 * (y * z + w * x); r(2, 2) = 1 - 2 * (x * x + y * y);
  return r;
}

Quat slerp(Quat a, Quat b, double t) {
  double d = a.w * b.w + a.x * b.x + a.y * b.y + a.z * b.z;
  if (d < 0) { b = {-b.w, -b.x, -b.y, -b.z}; d = -d; }
  double ka = 1 - t, kb = t;
  if (d < 0.9999999) {
    double th = std::acos(clamp(d, -1.0, 1.0)), s = std::sin(th);
    ka = std::sin((1 - t) * th) / s;
    kb = std::sin(t * th) / s;
  }
  Quat q{ka * a.w + kb * b.w, ka * a.x + kb * b.x, ka * a.y + kb * b.y, ka * a.z + kb * b.z};
  double n = std::sqrt(q.w * q.w + q.x * q.x + q.y * q.y + q.z * q.z);
  if (n > 0) { q.w /= n; q.x /= n; q.y /= n; q.z /= n; }
  return q;
}

}  // namespace aa
