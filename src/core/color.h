// Colour space conversions shared by effects, layer styles and the interface. All channels are 0..1.
#pragma once
#include "core/image.h"

namespace aa {

inline float srgbToLinear(float v) {
  if (v <= 0) return v / 12.92f;
  return v <= 0.04045f ? v / 12.92f : std::pow((v + 0.055f) / 1.055f, 2.4f);
}
inline float linearToSrgb(float v) {
  if (v <= 0) return v * 12.92f;
  return v <= 0.0031308f ? v * 12.92f : 1.055f * std::pow(v, 1.f / 2.4f) - 0.055f;
}

/// Hue 0..1 (red = 0), saturation and lightness 0..1.
struct Hsl { float h, s, l; };
struct Hsv { float h, s, v; };
Hsl rgbToHsl(float r, float g, float b);
Px hslToRgb(Hsl c, float a = 1);
Hsv rgbToHsv(float r, float g, float b);
Px hsvToRgb(Hsv c, float a = 1);

/// Rec. 601 Y'CbCr with Cb and Cr centred on 0 (-0.5..0.5).
struct Ycc { float y, cb, cr; };
inline Ycc rgbToYcc(float r, float g, float b) {
  float y = luma(r, g, b);
  return {y, (b - y) / 1.772f, (r - y) / 1.402f};
}
inline Px yccToRgb(Ycc c, float a = 1) {
  float r = c.y + 1.402f * c.cr, b = c.y + 1.772f * c.cb;
  return {r, (c.y - 0.299f * r - 0.114f * b) / 0.587f, b, a};
}

/// CIE L*a*b* (D65) from non-linear sRGB; L is 0..100.
struct Lab { float l, a, b; };
Lab rgbToLab(float r, float g, float b);
Px labToRgb(Lab c, float a = 1);

// The non-separable blend helpers of the PDF specification: Hue, Saturation, Color, Luminosity.
Px setLum(Px c, float l);
Px setSat(Px c, float s);
inline float sat(Px c) { return std::max({c.r, c.g, c.b}) - std::min({c.r, c.g, c.b}); }
inline float lum(Px c) { return 0.3f * c.r + 0.59f * c.g + 0.11f * c.b; }

}  // namespace aa
