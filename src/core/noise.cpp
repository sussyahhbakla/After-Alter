#include "core/noise.h"

namespace aa {
namespace {
double fade(double t) { return t * t * t * (t * (t * 6 - 15) + 10); }
uint32_t lattice(double v) { return uint32_t(int64_t(v)); }
double grad2(uint32_t h, double x, double y) {
  static constexpr double d = 0.70710678118654752;
  static constexpr double g[8][2] = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}, {d, d}, {-d, d}, {d, -d}, {-d, -d}};
  auto& v = g[h & 7];
  return v[0] * x + v[1] * y;
}
double grad3(uint32_t h, double x, double y, double z) {
  h &= 15;
  double u = h < 8 ? x : y, v = h < 4 ? y : (h == 12 || h == 14 ? x : z);
  return ((h & 1) ? -u : u) + ((h & 2) ? -v : v);
}
}  // namespace

double perlin(double x, double y, uint32_t seed) {
  double fx = std::floor(x), fy = std::floor(y), u = x - fx, v = y - fy;
  uint32_t X = lattice(fx), Y = lattice(fy);
  double a = grad2(hash32(X, Y, seed), u, v), b = grad2(hash32(X + 1, Y, seed), u - 1, v);
  double c = grad2(hash32(X, Y + 1, seed), u, v - 1), d = grad2(hash32(X + 1, Y + 1, seed), u - 1, v - 1);
  double s = fade(u), t = fade(v);
  return lerp(lerp(a, b, s), lerp(c, d, s), t) * 1.41421356;
}

double perlin(double x, double y, double z, uint32_t seed) {
  double fx = std::floor(x), fy = std::floor(y), fz = std::floor(z), u = x - fx, v = y - fy, w = z - fz;
  uint32_t X = lattice(fx), Y = lattice(fy), Z = lattice(fz);
  auto g = [&](uint32_t i, uint32_t j, uint32_t k) { return grad3(hash32(X + i, Y + j, Z + k, seed), u - i, v - j, w - k); };
  double s = fade(u), t = fade(v), r = fade(w);
  return lerp(lerp(lerp(g(0, 0, 0), g(1, 0, 0), s), lerp(g(0, 1, 0), g(1, 1, 0), s), t),
              lerp(lerp(g(0, 0, 1), g(1, 0, 1), s), lerp(g(0, 1, 1), g(1, 1, 1), s), t), r);
}

double valueNoise(double x, uint32_t seed) {
  double f = std::floor(x);
  uint32_t X = lattice(f);
  return lerp(rand01(X, seed), rand01(X + 1, seed), fade(x - f));
}
double valueNoise(double x, double y, uint32_t seed) {
  double fx = std::floor(x), fy = std::floor(y), s = fade(x - fx), t = fade(y - fy);
  uint32_t X = lattice(fx), Y = lattice(fy);
  return lerp(lerp(rand01(X, Y, seed), rand01(X + 1, Y, seed), s), lerp(rand01(X, Y + 1, seed), rand01(X + 1, Y + 1, seed), s), t);
}
double valueNoise(double x, double y, double z, uint32_t seed) {
  double fx = std::floor(x), fy = std::floor(y), fz = std::floor(z);
  double s = fade(x - fx), t = fade(y - fy), r = fade(z - fz);
  uint32_t X = lattice(fx), Y = lattice(fy), Z = lattice(fz);
  auto g = [&](uint32_t i, uint32_t j, uint32_t k) { return rand01(X + i, Y + j, Z + k, seed); };
  return lerp(lerp(lerp(g(0, 0, 0), g(1, 0, 0), s), lerp(g(0, 1, 0), g(1, 1, 0), s), t),
              lerp(lerp(g(0, 0, 1), g(1, 0, 1), s), lerp(g(0, 1, 1), g(1, 1, 1), s), t), r);
}

}  // namespace aa
