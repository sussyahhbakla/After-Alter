// Interleaved stereo float audio, -1..1.
#pragma once
#include <cstddef>
#include <vector>

namespace aa {

struct AudioBuffer {
  int rate = 48000;
  std::vector<float> s;  // left, right, left, right...
  size_t frames() const { return s.size() / 2; }
  bool empty() const { return s.empty(); }
  double duration() const { return double(frames()) / rate; }
  static AudioBuffer silence(size_t frames, int rate) {
    AudioBuffer b;
    b.rate = rate;
    b.s.assign(frames * 2, 0.f);
    return b;
  }
};

}  // namespace aa
