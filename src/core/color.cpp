#include "core/color.h"

namespace aa {
namespace {
float hueOf(float r, float g, float b, float mx, float d) {
  if (d <= 0) return 0;
  float h = mx == r ? (g - b) / d : mx == g ? 2 + (b - r) / d : 4 + (r - g) / d;
  h /= 6;
  return h < 0 ? h + 1 : h;
}
}  // namespace

Hsl rgbToHsl(float r, float g, float b) {
  float mx = std::max({r, g, b}), mn = std::min({r, g, b}), d = mx - mn, l = (mx + mn) / 2;
  float q = 1 - std::abs(2 * l - 1);
  return {hueOf(r, g, b, mx, d), d <= 0 || q <= 1e-7f ? 0.f : d / q, l};
}
Px hslToRgb(Hsl c, float a) {
  float h = c.h - std::floor(c.h), k = (1 - std::abs(2 * c.l - 1)) * c.s;
  auto f = [&](float n) {
    float t = std::fmod(n + h * 12, 12.f);
    return c.l - k * 0.5f * std::max(-1.f, std::min({t - 3, 9 - t, 1.f}));
  };
  return {f(0), f(8), f(4), a};
}
Hsv rgbToHsv(float r, float g, float b) {
  float mx = std::max({r, g, b}), mn = std::min({r, g, b}), d = mx - mn;
  return {hueOf(r, g, b, mx, d), mx <= 0 ? 0.f : d / mx, mx};
}
Px hsvToRgb(Hsv c, float a) {
  float h = c.h - std::floor(c.h);
  auto f = [&](float n) {
    float k = std::fmod(n + h * 6, 6.f);
    return c.v - c.v * c.s * std::max(0.f, std::min({k, 4 - k, 1.f}));
  };
  return {f(5), f(3), f(1), a};
}

Lab rgbToLab(float r, float g, float b) {
  float R = srgbToLinear(r), G = srgbToLinear(g), B = srgbToLinear(b);
  float x = (0.4124564f * R + 0.3575761f * G + 0.1804375f * B) / 0.95047f;
  float y = 0.2126729f * R + 0.7151522f * G + 0.0721750f * B;
  float z = (0.0193339f * R + 0.1191920f * G + 0.9503041f * B) / 1.08883f;
  auto f = [](float t) { return t > 0.008856f ? std::cbrt(t) : 7.787f * t + 16.f / 116; };
  float fx = f(x), fy = f(y), fz = f(z);
  return {116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)};
}
Px labToRgb(Lab c, float a) {
  float fy = (c.l + 16) / 116, fx = fy + c.a / 500, fz = fy - c.b / 200;
  auto f = [](float t) { return t > 0.206893f ? t * t * t : (t - 16.f / 116) / 7.787f; };
  float x = f(fx) * 0.95047f, y = f(fy), z = f(fz) * 1.08883f;
  return {linearToSrgb(3.2404542f * x - 1.5371385f * y - 0.4985314f * z),
          linearToSrgb(-0.9692660f * x + 1.8760108f * y + 0.0415560f * z),
          linearToSrgb(0.0556434f * x - 0.2040259f * y + 1.0572252f * z), a};
}

Px setLum(Px c, float l) {
  float d = l - lum(c);
  c.r += d; c.g += d; c.b += d;
  float L = lum(c), n = std::min({c.r, c.g, c.b}), x = std::max({c.r, c.g, c.b});
  if (n < 0) {
    float k = L / (L - n);
    c.r = L + (c.r - L) * k; c.g = L + (c.g - L) * k; c.b = L + (c.b - L) * k;
  }
  if (x > 1) {
    float k = (1 - L) / (x - L);
    c.r = L + (c.r - L) * k; c.g = L + (c.g - L) * k; c.b = L + (c.b - L) * k;
  }
  return c;
}
Px setSat(Px c, float s) {
  float mn = std::min({c.r, c.g, c.b}), mx = std::max({c.r, c.g, c.b});
  if (mx <= mn) return {0, 0, 0, c.a};
  float k = s / (mx - mn);
  return {(c.r - mn) * k, (c.g - mn) * k, (c.b - mn) * k, c.a};
}

}  // namespace aa
