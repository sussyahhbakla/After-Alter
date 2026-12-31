// After Effects' two families of procedural noise, shared by every effect built on them: Fractal Noise, Turbulent
// Noise, Turbulent Displace, Roughen Edges, particles, lightning...
//
// Fractal Noise is VALUE noise: one random number per lattice point, interpolated. Each point changes with Evolution
// on its own: it follows a B-spline through a new random number every 90 degrees, out of step with its neighbours, so
// the picture never pulses. Turbulent Noise is Perlin's GRADIENT noise on a lattice in space with Evolution as the
// third axis.
//
// The maths follows measurements of After Effects 26.2 made by the BetterAfterEffects project (see THIRD_PARTY.md):
// amplitude, histogram, detail and speed of change match; the random numbers themselves are ours, so a given seed
// shows a different piece of the same kind of noise.
#pragma once
#include <cstdint>
#include <memory>
#include <vector>

#include "core/math.h"

namespace aa::fx {

/// Numbered as in the "Noise Type" menu.
enum class NoiseType : uint8_t { Block = 1, Linear = 2, SoftLinear = 3, Spline = 4 };

/// Where value noise is in its evolution.
struct NoiseClock {
  uint32_t seed = 0;
  double phase = 0;  // one unit = one new random value = 90 degrees
  int period = 0;    // units after which it repeats; 0 = never
  NoiseClock() = default;
  /// `cycle`: revolutions after which the noise repeats exactly (Cycle Evolution), or 0.
  NoiseClock(double evolutionDegrees, int seed, int cycle = 0);
};

/// The value at a lattice point: mean 0.5, standard deviation 0.228, now and then slightly outside 0..1.
float latticeNoise(int32_t x, int32_t y, const NoiseClock& clock);
/// One octave of Fractal Noise. Lattice points are one unit apart, at the centres of the Block cells. Mean 0.5.
float valueNoise(double x, double y, NoiseType type, const NoiseClock& clock);
/// One octave of Turbulent Noise; `z` is Evolution in revolutions. Mean 0.5, mostly within 0.2..0.8.
float gradientNoise(double x, double y, double z, NoiseType type, uint32_t seed);

/// Everything the two effects can be set to; sizes in full-resolution layer pixels.
struct FractalNoiseSettings {
  bool turbulent = false;                  // Turbulent Noise instead of Fractal Noise
  int fractalType = 1;                     // as in the menu, separators included
  NoiseType noiseType = NoiseType::SoftLinear;
  bool invert = false;
  double contrast = 100, brightness = 0;
  int overflow = 4;                        // 1 Clip, 2 Soft Clamp, 3 Wrap Back, 4 Allow HDR Results
  double rotation = 0;                     // degrees, clockwise
  Vec2 scale{100, 100};                    // percent
  Vec2 offset;
  bool perspective = false;
  double complexity = 6;
  double subInfluence = 70, subScaling = 56, subRotation = 0;
  Vec2 subOffset;
  bool centerSubscale = false;
  double evolution = 0;                    // degrees
  int cycle = 0;                           // revolutions, 0 = no cycle
  double turbulenceFactor = 1.5;
  int seed = 0;
};

/// The finished grey picture, after Contrast, Brightness and Overflow. Prepare once per frame, then ask for rows from
/// any thread.
class FractalNoise {
 public:
  /// Pixel (x, y) of the caller has its centre at `toLayer * (x + 0.5, y + 0.5)` in layer pixels. Only affine maps.
  /// `area` is the range of pixels that will be asked for (faster if small).
  FractalNoise(const FractalNoiseSettings& s, const Mat3& toLayer, RectI area);
  ~FractalNoise();
  FractalNoise(FractalNoise&&) noexcept;

  /// Values for x in area.x0 .. area.x1 of one row inside `area`.
  void row(int y, float* out) const;

  struct Octave;
  struct Impl;

 private:
  std::unique_ptr<Impl> d_;
};

}  // namespace aa::fx
