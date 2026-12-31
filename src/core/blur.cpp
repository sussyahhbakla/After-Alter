#include "core/blur.h"

#include <vector>

#include "core/parallel.h"

namespace aa {
namespace {

// Both Px and float buffers go through the same row filters; vertical passes work on a transposed copy, which is
// much kinder to the cache than striding down columns.
inline void addScaled(Px& d, const Px& s, float k) { d.r += s.r * k; d.g += s.g * k; d.b += s.b * k; d.a += s.a * k; }
inline void addScaled(float& d, float s, float k) { d += s * k; }
inline Px zero(const Px*) { return {}; }
inline float zero(const float*) { return 0; }

template <class T> struct Buf {
  int w = 0, h = 0;
  std::unique_ptr<T[], detail::FreeDeleter> d;
  Buf(int w_, int h_) : w(w_), h(h_), d(detail::alignedArray<T>(size_t(w_) * size_t(h_), false)) {}
  T* row(int y) { return d.get() + size_t(y) * size_t(w); }
  const T* row(int y) const { return d.get() + size_t(y) * size_t(w); }
};

template <class T> void transpose(const T* s, int w, int h, T* d) {
  constexpr int B = 32;
  parallelFor((w + B - 1) / B, [&](int bx) {
    int x1 = std::min(w, (bx + 1) * B);
    for (int by = 0; by < h; by += B) {
      int y1 = std::min(h, by + B);
      for (int x = bx * B; x < x1; ++x)
        for (int y = by; y < y1; ++y) d[size_t(x) * size_t(h) + size_t(y)] = s[size_t(y) * size_t(w) + size_t(x)];
    }
  });
}

/// One row with `pad` extra samples on each side, filled according to the edge mode.
template <class T> void padRow(const T* s, int n, int pad, Edge e, T* out) {
  std::memcpy(static_cast<void*>(out + pad), s, size_t(n) * sizeof(T));
  for (int i = 1; i <= pad; ++i) {
    int a = edgeIndex(-i, n, e), b = edgeIndex(n - 1 + i, n, e);
    out[pad - i] = a < 0 ? zero(s) : s[a];
    out[pad + n - 1 + i] = b < 0 ? zero(s) : s[b];
  }
}

template <class T> void firRow(const T* padded, int n, int r, const float* k, T* out) {
  // padded[i + r] is sample i. The kernel is symmetric, k[0] is its centre.
  for (int i = 0; i < n; ++i) {
    T acc = zero(padded);
    const T* c = padded + i + r;
    addScaled(acc, c[0], k[0]);
    for (int j = 1; j <= r; ++j) { addScaled(acc, c[-j], k[j]); addScaled(acc, c[j], k[j]); }
    out[i] = acc;
  }
}

/// Box of fractional radius: full weight inside, `frac` on the two outermost samples. Double precision running sum,
/// otherwise long rows drift.
template <class T, int N> void boxRow(const T* padded, int n, int r, double frac, double inv, T* out) {
  auto* p = reinterpret_cast<const float*>(padded);
  auto* o = reinterpret_cast<float*>(out);
  double sum[N] = {};
  int pad = r + 1;
  for (int j = -r; j <= r; ++j)
    for (int c = 0; c < N; ++c) sum[c] += double(p[(pad + j) * N + c]);
  for (int i = 0; i < n; ++i) {
    const float *lo = p + (pad + i - r - 1) * N, *hi = p + (pad + i + r + 1) * N;
    for (int c = 0; c < N; ++c) {
      o[i * N + c] = float((sum[c] + frac * (double(lo[c]) + double(hi[c]))) * inv);
      sum[c] += double(hi[c]) - double(lo[c + N]);
    }
  }
}

template <class T> void rowsPass(T* data, int w, int h, double sigmaOrRadius, bool gaussian, int iterations, Edge e) {
  constexpr int N = int(sizeof(T) / sizeof(float));
  if (gaussian && sigmaOrRadius <= 12.0) {
    double s = sigmaOrRadius;
    int r = s < 0.6 ? 1 : int(std::ceil(s * 3.5));
    std::vector<float> k(size_t(r) + 1);
    std::vector<double> kd(size_t(r) + 1);
    double total = 1;
    if (s < 0.6) {
      kd = {1 - s * s, s * s / 2};  // a sampled bell this narrow would come out too narrow; match its variance
    } else {
      total = 0;
      for (int i = 0; i <= r; ++i) {
        kd[size_t(i)] = std::exp(-0.5 * i * i / (s * s));
        total += (i ? 2 : 1) * kd[size_t(i)];
      }
    }
    for (int i = 0; i <= r; ++i) k[size_t(i)] = float(kd[size_t(i)] / total);
    parallelRows(h, [&](int y0, int y1) {
      auto tmp = detail::alignedArray<T>(size_t(w + 2 * r), false);
      for (int y = y0; y < y1; ++y) {
        T* row = data + size_t(y) * size_t(w);
        padRow(row, w, r, e, tmp.get());
        firRow(tmp.get(), w, r, k.data(), row);
      }
    }, 4);
    return;
  }
  double radius = sigmaOrRadius;
  if (gaussian) {
    // Four boxes whose variances add up to sigma^2: a box of width L has variance (L^2 - 1) / 12.
    iterations = 4;
    radius = (std::sqrt(12.0 * sigmaOrRadius * sigmaOrRadius / iterations + 1.0) - 1.0) / 2.0;
  }
  int r = int(std::floor(radius));
  double frac = radius - r;
  if (gaussian) {
    // For a fractional box the variance is not exactly that of the interpolated width; solve for the weight.
    double want = sigmaOrRadius * sigmaOrRadius / iterations;
    double base = 0;
    for (int j = 1; j <= r; ++j) base += 2.0 * j * j;
    double q = 2.0 * (r + 1) * (r + 1);
    frac = clamp((want * (2 * r + 1) - base) / (q - 2 * want), 0.0, 1.0);
  }
  double inv = 1.0 / (2 * r + 1 + 2 * frac);
  parallelRows(h, [&](int y0, int y1) {
    int pad = r + 1;
    auto tmp = detail::alignedArray<T>(size_t(w + 2 * pad), false);
    for (int y = y0; y < y1; ++y) {
      T* row = data + size_t(y) * size_t(w);
      for (int it = 0; it < iterations; ++it) {
        padRow(row, w, pad, e, tmp.get());
        boxRow<T, N>(tmp.get(), w, r, frac, inv, row);
      }
    }
  }, 4);
}

template <class T> void separable(T* data, int w, int h, double x, double y, bool gaussian, int iterations, Edge e) {
  if (w <= 0 || h <= 0) return;
  if (x > 1e-3) rowsPass(data, w, h, x, gaussian, iterations, e);
  if (y > 1e-3) {
    Buf<T> t(h, w);
    transpose(data, w, h, t.d.get());
    rowsPass(t.d.get(), h, w, y, gaussian, iterations, e);
    transpose(t.d.get(), h, w, data);
  }
}

Image prepared(const Image& in, int gx, int gy) {
  Image out = gx || gy ? in.recanvas(in.rect().expanded(gx, gy)) : in.clone();
  out.toPremul();
  return out;
}
Plane prepared(const Plane& in, int gx, int gy) {
  if (!gx && !gy) return in.clone();
  Plane out(in.rect().expanded(gx, gy));
  for (int y = 0; y < in.height(); ++y) std::memcpy(out.row(y + gy) + gx, in.row(y), size_t(in.width()) * sizeof(float));
  return out;
}

}  // namespace

Image gaussianBlur(const Image& in, double sx, double sy, Edge e, bool grow) {
  bool g = grow && e == Edge::Transparent;
  Image out = prepared(in, g ? gaussianReach(sx) : 0, g ? gaussianReach(sy) : 0);
  separable(out.data(), out.width(), out.height(), sx, sy, true, 1, e);
  return out;
}
Plane gaussianBlur(const Plane& in, double sx, double sy, Edge e, bool grow) {
  bool g = grow && e == Edge::Transparent;
  Plane out = prepared(in, g ? gaussianReach(sx) : 0, g ? gaussianReach(sy) : 0);
  separable(out.row(0), out.width(), out.height(), sx, sy, true, 1, e);
  return out;
}
Image boxBlur(const Image& in, double rx, double ry, int n, Edge e, bool grow) {
  bool g = grow && e == Edge::Transparent;
  Image out = prepared(in, g ? int(std::ceil(rx)) * n : 0, g ? int(std::ceil(ry)) * n : 0);
  separable(out.data(), out.width(), out.height(), rx, ry, false, std::max(1, n), e);
  return out;
}
Plane boxBlur(const Plane& in, double rx, double ry, int n, Edge e, bool grow) {
  bool g = grow && e == Edge::Transparent;
  Plane out = prepared(in, g ? int(std::ceil(rx)) * n : 0, g ? int(std::ceil(ry)) * n : 0);
  separable(out.row(0), out.width(), out.height(), rx, ry, false, std::max(1, n), e);
  return out;
}

}  // namespace aa
