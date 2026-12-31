// Pixel buffers.
//
// Everything is 32-bit float RGBA. By default colour is STRAIGHT (not multiplied by alpha), because that is what
// After Effects hands to effects and plugins. Anything that mixes neighbouring pixels (blurs, warps, resampling,
// compositing) must work premultiplied: call toPremul() first. Returning a premultiplied image is fine, the
// `premul` flag tells the next step.
#pragma once
#include <cstring>
#include <memory>

#include "core/math.h"

namespace aa {

struct Px {
  float r = 0, g = 0, b = 0, a = 0;
};
static_assert(sizeof(Px) == 16);

inline Px operator+(Px p, Px q) { return {p.r + q.r, p.g + q.g, p.b + q.b, p.a + q.a}; }
inline Px operator-(Px p, Px q) { return {p.r - q.r, p.g - q.g, p.b - q.b, p.a - q.a}; }
inline Px operator*(Px p, float k) { return {p.r * k, p.g * k, p.b * k, p.a * k}; }
inline Px& operator+=(Px& p, Px q) { p.r += q.r; p.g += q.g; p.b += q.b; p.a += q.a; return p; }
inline Px lerp(Px p, Px q, float t) { return p + (q - p) * t; }
inline Px toPx(const Color& c) { return {float(c.r), float(c.g), float(c.b), float(c.a)}; }
inline Color toColor(Px p) { return {p.r, p.g, p.b, p.a}; }
inline Px premultiplied(Px p) { return {p.r * p.a, p.g * p.a, p.b * p.a, p.a}; }
inline Px unpremultiplied(Px p) {
  if (p.a <= 0.f) return {0, 0, 0, 0};
  float k = 1.f / p.a;
  return {p.r * k, p.g * k, p.b * k, p.a};
}

namespace detail {
struct FreeDeleter {
  void operator()(void* p) const { std::free(p); }
};
template <class T> std::unique_ptr<T[], FreeDeleter> alignedArray(size_t n, bool clear) {
  size_t bytes = (n * sizeof(T) + 63) & ~size_t(63);
  if (bytes == 0) bytes = 64;
  void* p = std::aligned_alloc(64, bytes);
  if (!p) throw std::bad_alloc();
  if (clear) std::memset(p, 0, bytes);
  return std::unique_ptr<T[], FreeDeleter>(static_cast<T*>(p));
}
}  // namespace detail

/// A move-only RGBA float image. Share finished images as ImagePtr; copy on purpose with clone().
///
/// (ox, oy) is where pixel (0,0) sits in the space the image belongs to, in render-resolution pixels. A 100x100
/// layer blurred outward by 20 px becomes a 140x140 image with ox = oy = -20.
class Image {
 public:
  Image() = default;
  Image(int w, int h, bool clear = true) : w_(std::max(w, 0)), h_(std::max(h, 0)) {
    px_ = detail::alignedArray<Px>(size_t(w_) * size_t(h_), clear);
  }
  explicit Image(const RectI& r, bool clear = true) : Image(r.w(), r.h(), clear) { ox = r.x0; oy = r.y0; }
  Image(Image&& o) noexcept { *this = std::move(o); }
  Image& operator=(Image&& o) noexcept {
    ox = o.ox; oy = o.oy; premul = o.premul;
    w_ = o.w_; h_ = o.h_; px_ = std::move(o.px_);
    o.w_ = o.h_ = 0;
    return *this;
  }
  Image(const Image&) = delete;
  Image& operator=(const Image&) = delete;

  int ox = 0, oy = 0;
  bool premul = false;

  int width() const { return w_; }
  int height() const { return h_; }
  bool empty() const { return w_ == 0 || h_ == 0; }
  size_t pixelCount() const { return size_t(w_) * size_t(h_); }
  size_t bytes() const { return pixelCount() * sizeof(Px); }
  RectI rect() const { return {ox, oy, ox + w_, oy + h_}; }

  Px* row(int y) { return px_.get() + size_t(y) * size_t(w_); }
  const Px* row(int y) const { return px_.get() + size_t(y) * size_t(w_); }
  Px* data() { return px_.get(); }
  const Px* data() const { return px_.get(); }
  Px& at(int x, int y) { return row(y)[x]; }
  const Px& at(int x, int y) const { return row(y)[x]; }
  /// Transparent outside the image. Coordinates are image-local, not origin-relative.
  Px get(int x, int y) const { return x < 0 || y < 0 || x >= w_ || y >= h_ ? Px{} : row(y)[x]; }
  /// Nearest edge pixel outside the image.
  Px clamped(int x, int y) const { return row(clamp(y, 0, h_ - 1))[clamp(x, 0, w_ - 1)]; }

  Image clone() const {
    Image r(w_, h_, false);
    r.ox = ox; r.oy = oy; r.premul = premul;
    if (!empty()) std::memcpy(r.data(), data(), bytes());
    return r;
  }
  /// Same size, origin and alpha mode, contents undefined unless `clear`.
  Image like(bool clear = false) const {
    Image r(w_, h_, clear);
    r.ox = ox; r.oy = oy; r.premul = premul;
    return r;
  }
  void fill(Px c);
  Image& toPremul();    // no-op when already premultiplied
  Image& toStraight();  // no-op when already straight
  /// Copy into a new canvas covering `r` (same space as rect()); areas outside this image are transparent.
  Image recanvas(const RectI& r) const;
  /// Smallest rectangle holding every pixel with alpha > 0, in the image's own space. Empty if none.
  RectI contentBounds() const;

 private:
  int w_ = 0, h_ = 0;
  std::unique_ptr<Px[], detail::FreeDeleter> px_;
};

using ImagePtr = std::shared_ptr<const Image>;
inline ImagePtr share(Image&& im) { return std::make_shared<const Image>(std::move(im)); }

/// One float channel: mask coverage, mattes, height maps, depth.
class Plane {
 public:
  Plane() = default;
  Plane(int w, int h, float v = 0) : w_(std::max(w, 0)), h_(std::max(h, 0)) {
    d_ = detail::alignedArray<float>(size_t(w_) * size_t(h_), v == 0);
    if (v != 0) std::fill_n(d_.get(), size_t(w_) * size_t(h_), v);
  }
  explicit Plane(const RectI& r, float v = 0) : Plane(r.w(), r.h(), v) { ox = r.x0; oy = r.y0; }
  Plane(Plane&& o) noexcept { *this = std::move(o); }
  Plane& operator=(Plane&& o) noexcept {
    ox = o.ox; oy = o.oy; w_ = o.w_; h_ = o.h_; d_ = std::move(o.d_);
    o.w_ = o.h_ = 0;
    return *this;
  }
  int ox = 0, oy = 0;
  int width() const { return w_; }
  int height() const { return h_; }
  bool empty() const { return w_ == 0 || h_ == 0; }
  RectI rect() const { return {ox, oy, ox + w_, oy + h_}; }
  float* row(int y) { return d_.get() + size_t(y) * size_t(w_); }
  const float* row(int y) const { return d_.get() + size_t(y) * size_t(w_); }
  float& at(int x, int y) { return row(y)[x]; }
  float at(int x, int y) const { return row(y)[x]; }
  float get(int x, int y) const { return x < 0 || y < 0 || x >= w_ || y >= h_ ? 0.f : row(y)[x]; }
  float clamped(int x, int y) const { return row(clamp(y, 0, h_ - 1))[clamp(x, 0, w_ - 1)]; }
  Plane clone() const {
    Plane r(w_, h_);
    r.ox = ox; r.oy = oy;
    if (!empty()) std::memcpy(r.row(0), row(0), size_t(w_) * size_t(h_) * sizeof(float));
    return r;
  }

 private:
  int w_ = 0, h_ = 0;
  std::unique_ptr<float[], detail::FreeDeleter> d_;
};

/// Rec. 601 luma, the weighting After Effects uses for luminance keys, mattes and most luma controls.
inline float luma(float r, float g, float b) { return 0.299f * r + 0.587f * g + 0.114f * b; }
inline float luma(Px p) { return luma(p.r, p.g, p.b); }

// --- Sampling. Coordinates are image-local with pixel centres at +0.5. The image must be premultiplied. ---

enum class Edge { Transparent, Clamp, Wrap, Mirror };

/// Maps an out-of-range index into [0, n), or returns -1 for "transparent".
inline int edgeIndex(int i, int n, Edge e) {
  if (i >= 0 && i < n) return i;
  switch (e) {
    case Edge::Transparent: return -1;
    case Edge::Clamp: return i < 0 ? 0 : n - 1;
    case Edge::Wrap: { int r = i % n; return r < 0 ? r + n : r; }
    case Edge::Mirror: { int p = 2 * n, r = i % p; if (r < 0) r += p; return r < n ? r : p - 1 - r; }
  }
  return -1;
}

Px sampleBilinear(const Image& im, double x, double y, Edge e = Edge::Transparent);
/// Catmull-Rom style bicubic, After Effects' "Bicubic" layer sampling.
Px sampleBicubic(const Image& im, double x, double y, Edge e = Edge::Transparent);
inline Px sampleNearest(const Image& im, double x, double y, Edge e = Edge::Transparent) {
  int i = edgeIndex(int(std::floor(x)), im.width(), e), j = edgeIndex(int(std::floor(y)), im.height(), e);
  return i < 0 || j < 0 ? Px{} : im.at(i, j);
}
float samplePlane(const Plane& p, double x, double y, Edge e = Edge::Transparent);

/// Draws `src` (premultiplied, or converted) into a new premultiplied image covering `dst`, through `m`, which maps
/// source space to destination space (both including origins). Minification is area-filtered through mipmaps, so
/// scaling far down does not alias.
enum class Filter { Nearest, Bilinear, Bicubic };
Image warp(const Image& src, const Mat3& m, const RectI& dst, Filter f = Filter::Bilinear, Edge e = Edge::Transparent);
/// High quality resize by averaging (down) or interpolating (up). Keeps alpha mode.
Image resize(const Image& src, int w, int h);

}  // namespace aa
