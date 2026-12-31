// Small vector/matrix types shared by the whole engine. Doubles throughout: AEP files store doubles and
// keyframe maths is compared against After Effects' own output to many decimal places.
#pragma once
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <limits>

namespace aa {

inline constexpr double kPi = 3.14159265358979323846;
inline double deg2rad(double d) { return d * (kPi / 180.0); }
inline double rad2deg(double r) { return r * (180.0 / kPi); }

template <class T> constexpr T clamp(T v, T lo, T hi) { return v < lo ? lo : (v > hi ? hi : v); }
template <class T> constexpr T clamp01(T v) { return clamp(v, T(0), T(1)); }
template <class T> constexpr T lerp(T a, T b, T t) { return a + (b - a) * t; }
template <class T> T smoothstep(T e0, T e1, T x) {
  if (e0 == e1) return x < e0 ? T(0) : T(1);
  T t = clamp01((x - e0) / (e1 - e0));
  return t * t * (T(3) - T(2) * t);
}
/// Remainder that is always in [0, m), unlike fmod.
inline double wrap(double v, double m) {
  double r = std::fmod(v, m);
  return r < 0 ? r + m : r;
}

struct Vec2 {
  double x = 0, y = 0;
  Vec2 operator+(Vec2 o) const { return {x + o.x, y + o.y}; }
  Vec2 operator-(Vec2 o) const { return {x - o.x, y - o.y}; }
  Vec2 operator-() const { return {-x, -y}; }
  Vec2 operator*(double s) const { return {x * s, y * s}; }
  Vec2 operator/(double s) const { return {x / s, y / s}; }
  Vec2& operator+=(Vec2 o) { x += o.x; y += o.y; return *this; }
  Vec2& operator-=(Vec2 o) { x -= o.x; y -= o.y; return *this; }
  Vec2& operator*=(double s) { x *= s; y *= s; return *this; }
  bool operator==(const Vec2&) const = default;
  double length() const { return std::hypot(x, y); }
  Vec2 normalized() const { double l = length(); return l > 0 ? Vec2{x / l, y / l} : Vec2{}; }
  /// Rotated 90 degrees clockwise on screen (y down).
  Vec2 perp() const { return {-y, x}; }
};
inline Vec2 mul(Vec2 a, Vec2 b) { return {a.x * b.x, a.y * b.y}; }
inline double dot(Vec2 a, Vec2 b) { return a.x * b.x + a.y * b.y; }
inline double cross(Vec2 a, Vec2 b) { return a.x * b.y - a.y * b.x; }
inline Vec2 lerp(Vec2 a, Vec2 b, double t) { return {lerp(a.x, b.x, t), lerp(a.y, b.y, t)}; }
inline double distance(Vec2 a, Vec2 b) { return (a - b).length(); }

struct Vec3 {
  double x = 0, y = 0, z = 0;
  Vec3 operator+(Vec3 o) const { return {x + o.x, y + o.y, z + o.z}; }
  Vec3 operator-(Vec3 o) const { return {x - o.x, y - o.y, z - o.z}; }
  Vec3 operator-() const { return {-x, -y, -z}; }
  Vec3 operator*(double s) const { return {x * s, y * s, z * s}; }
  Vec3 operator/(double s) const { return {x / s, y / s, z / s}; }
  Vec3& operator+=(Vec3 o) { x += o.x; y += o.y; z += o.z; return *this; }
  bool operator==(const Vec3&) const = default;
  Vec2 xy() const { return {x, y}; }
  double length() const { return std::sqrt(x * x + y * y + z * z); }
  Vec3 normalized() const { double l = length(); return l > 0 ? Vec3{x / l, y / l, z / l} : Vec3{}; }
};
inline double dot(Vec3 a, Vec3 b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
inline Vec3 cross(Vec3 a, Vec3 b) { return {a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x}; }
inline Vec3 lerp(Vec3 a, Vec3 b, double t) { return {lerp(a.x, b.x, t), lerp(a.y, b.y, t), lerp(a.z, b.z, t)}; }

struct Vec4 { double x = 0, y = 0, z = 0, w = 0; };

/// Straight (not premultiplied) RGBA. 1.0 is full scale; values above 1 are legal in 32-bpc projects.
struct Color {
  double r = 0, g = 0, b = 0, a = 1;
  bool operator==(const Color&) const = default;
  Color operator*(double s) const { return {r * s, g * s, b * s, a}; }
};
inline Color lerp(const Color& p, const Color& q, double t) {
  return {lerp(p.r, q.r, t), lerp(p.g, q.g, t), lerp(p.b, q.b, t), lerp(p.a, q.a, t)};
}

/// Half-open pixel rectangle: x0 <= x < x1.
struct RectI {
  int x0 = 0, y0 = 0, x1 = 0, y1 = 0;
  int w() const { return x1 - x0; }
  int h() const { return y1 - y0; }
  bool empty() const { return x1 <= x0 || y1 <= y0; }
  bool contains(int x, int y) const { return x >= x0 && x < x1 && y >= y0 && y < y1; }
  bool operator==(const RectI&) const = default;
  RectI intersect(const RectI& o) const {
    RectI r{std::max(x0, o.x0), std::max(y0, o.y0), std::min(x1, o.x1), std::min(y1, o.y1)};
    return r.empty() ? RectI{} : r;
  }
  RectI unite(const RectI& o) const {
    if (empty()) return o;
    if (o.empty()) return *this;
    return {std::min(x0, o.x0), std::min(y0, o.y0), std::max(x1, o.x1), std::max(y1, o.y1)};
  }
  RectI expanded(int dx, int dy) const { return {x0 - dx, y0 - dy, x1 + dx, y1 + dy}; }
  RectI translated(int dx, int dy) const { return {x0 + dx, y0 + dy, x1 + dx, y1 + dy}; }
};

struct RectD {
  double x0 = 0, y0 = 0, x1 = 0, y1 = 0;
  double w() const { return x1 - x0; }
  double h() const { return y1 - y0; }
  bool empty() const { return !(x1 > x0 && y1 > y0); }
  Vec2 center() const { return {(x0 + x1) / 2, (y0 + y1) / 2}; }
  void add(Vec2 p) {
    x0 = std::min(x0, p.x); y0 = std::min(y0, p.y);
    x1 = std::max(x1, p.x); y1 = std::max(y1, p.y);
  }
  /// An inside-out rectangle that any add() turns into that point.
  static RectD none() {
    constexpr double inf = std::numeric_limits<double>::infinity();
    return {inf, inf, -inf, -inf};
  }
  RectD unite(const RectD& o) const {
    return {std::min(x0, o.x0), std::min(y0, o.y0), std::max(x1, o.x1), std::max(y1, o.y1)};
  }
  /// Smallest pixel rectangle covering this one.
  RectI roundOut() const {
    if (empty()) return {};
    auto f = [](double v) { return int(clamp(v, -1e9, 1e9)); };
    return {f(std::floor(x0)), f(std::floor(y0)), f(std::ceil(x1)), f(std::ceil(y1))};
  }
};

/// 3x3 matrix, row-major, acting on column vectors: p' = M * p. Covers 2D affine and perspective maps.
struct Mat3 {
  std::array<double, 9> m{1, 0, 0, 0, 1, 0, 0, 0, 1};
  double operator()(int r, int c) const { return m[size_t(r * 3 + c)]; }
  double& operator()(int r, int c) { return m[size_t(r * 3 + c)]; }
  bool operator==(const Mat3&) const = default;
  static Mat3 translate(double x, double y) { return {{1, 0, x, 0, 1, y, 0, 0, 1}}; }
  static Mat3 translate(Vec2 p) { return translate(p.x, p.y); }
  static Mat3 scale(double x, double y) { return {{x, 0, 0, 0, y, 0, 0, 0, 1}}; }
  /// Positive angles turn clockwise on screen, as in After Effects (y points down).
  static Mat3 rotate(double degrees);
  /// After Effects' skew: `degrees` of shear along an axis turned by `axisDegrees`.
  static Mat3 skew(double degrees, double axisDegrees);
  /// The perspective map taking the unit square's corners (0,0) (1,0) (1,1) (0,1) to the given quad.
  static Mat3 unitSquareToQuad(Vec2 ul, Vec2 ur, Vec2 lr, Vec2 ll);
  Mat3 operator*(const Mat3& o) const;
  Vec2 apply(Vec2 p) const {
    double w = m[6] * p.x + m[7] * p.y + m[8];
    double x = m[0] * p.x + m[1] * p.y + m[2], y = m[3] * p.x + m[4] * p.y + m[5];
    return w == 1.0 || w == 0.0 ? Vec2{x, y} : Vec2{x / w, y / w};
  }
  /// Transforms a direction: ignores translation.
  Vec2 applyVector(Vec2 v) const { return {m[0] * v.x + m[1] * v.y, m[3] * v.x + m[4] * v.y}; }
  double det() const;
  bool invertible() const { return std::abs(det()) > 1e-14; }
  /// Returns the identity when the matrix cannot be inverted; check invertible() first.
  Mat3 inverse() const;
  bool isAffine() const { return m[6] == 0 && m[7] == 0 && m[8] == 1; }
  RectD mapRect(const RectD& r) const;
};

/// 4x4 matrix, row-major, acting on column vectors. After Effects' space: x right, y down, z into the screen.
struct Mat4 {
  std::array<double, 16> m{1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1};
  double operator()(int r, int c) const { return m[size_t(r * 4 + c)]; }
  double& operator()(int r, int c) { return m[size_t(r * 4 + c)]; }
  bool operator==(const Mat4&) const = default;
  static Mat4 translate(Vec3 p);
  static Mat4 scale(Vec3 s);
  static Mat4 rotateX(double degrees);
  static Mat4 rotateY(double degrees);
  static Mat4 rotateZ(double degrees);
  static Mat4 fromMat3(const Mat3& a);  // a 2D transform acting in the z = 0 plane
  Mat4 operator*(const Mat4& o) const;
  Vec3 apply(Vec3 p) const {
    return {m[0] * p.x + m[1] * p.y + m[2] * p.z + m[3], m[4] * p.x + m[5] * p.y + m[6] * p.z + m[7],
            m[8] * p.x + m[9] * p.y + m[10] * p.z + m[11]};
  }
  Vec3 applyVector(Vec3 v) const {
    return {m[0] * v.x + m[1] * v.y + m[2] * v.z, m[4] * v.x + m[5] * v.y + m[6] * v.z,
            m[8] * v.x + m[9] * v.y + m[10] * v.z};
  }
  Vec4 applyFull(Vec4 p) const;
  bool invertible() const;
  Mat4 inverse() const;  // identity when singular
};

struct Quat {
  double w = 1, x = 0, y = 0, z = 0;
  static Quat fromMatrix(const Mat4& r);
  Mat4 toMatrix() const;
};
Quat slerp(Quat a, Quat b, double t);

}  // namespace aa
