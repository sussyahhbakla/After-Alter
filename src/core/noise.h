// Deterministic randomness. Everything random in a render must come from here with an explicit seed, so that a
// frame looks the same every time it is rendered, on any thread and any machine.
#pragma once
#include <cstdint>

#include "core/math.h"

namespace aa {

inline uint32_t hash32(uint32_t x) {
  x ^= x >> 16; x *= 0x7feb352dU; x ^= x >> 15; x *= 0x846ca68bU; x ^= x >> 16;
  return x;
}
inline uint32_t hash32(uint32_t a, uint32_t b, uint32_t c = 0, uint32_t d = 0) {
  return hash32(a + 0x9e3779b9U * hash32(b + 0x9e3779b9U * hash32(c + 0x9e3779b9U * hash32(d + 0x51ed270bU))));
}
/// 0 <= r < 1.
inline double rand01(uint32_t a, uint32_t b = 0, uint32_t c = 0, uint32_t d = 0) { return hash32(a, b, c, d) * (1.0 / 4294967296.0); }

/// A sequence of random numbers, for particle systems and the like.
class Rng {
 public:
  explicit Rng(uint64_t seed) : s_(seed * 0x9E3779B97F4A7C15ull + 0xD1B54A32D192ED03ull) {}
  uint32_t bits() {
    uint64_t z = (s_ += 0x9E3779B97F4A7C15ull);
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ull;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBull;
    return uint32_t(z >> 32);
  }
  double next() { return bits() * (1.0 / 4294967296.0); }
  double range(double lo, double hi) { return lo + (hi - lo) * next(); }
  double gaussian() {
    double u = std::max(next(), 1e-12);
    return std::sqrt(-2 * std::log(u)) * std::cos(2 * kPi * next());
  }

 private:
  uint64_t s_;
};

/// Gradient (Perlin) noise, roughly -1..1, continuous with continuous derivative. Integer lattice, period none.
double perlin(double x, double y, uint32_t seed = 0);
double perlin(double x, double y, double z, uint32_t seed = 0);
/// Smoothly interpolated random values on the lattice, 0..1.
double valueNoise(double x, uint32_t seed = 0);
double valueNoise(double x, double y, uint32_t seed = 0);
double valueNoise(double x, double y, double z, uint32_t seed = 0);

}  // namespace aa
