// Working with chunks: reading numbers from them, building new ones. Internal to src/aep.
#pragma once
#include <bit>
#include <cstdint>
#include <cstring>
#include <string>
#include <vector>

#include "aep/aep.h"

namespace aa::aep {

inline uint16_t be16(const uint8_t* p) { return uint16_t(p[0] << 8 | p[1]); }
inline uint32_t be32(const uint8_t* p) { return uint32_t(p[0]) << 24 | uint32_t(p[1]) << 16 | uint32_t(p[2]) << 8 | p[3]; }
inline uint64_t be64(const uint8_t* p) { return uint64_t(be32(p)) << 32 | be32(p + 4); }
inline uint32_t le32(const uint8_t* p) { return uint32_t(p[3]) << 24 | uint32_t(p[2]) << 16 | uint32_t(p[1]) << 8 | p[0]; }
inline uint64_t le64(const uint8_t* p) { return uint64_t(le32(p + 4)) << 32 | le32(p); }

/// Bounds-checked access to fixed-layout data. Reading past the end gives 0, which is what After Effects assumes for
/// fields that older versions did not write.
class Bytes {
 public:
  Bytes() = default;
  Bytes(const uint8_t* p, size_t n) : p_(p), n_(n) {}
  Bytes(const std::vector<uint8_t>& v) : p_(v.data()), n_(v.size()) {}
  Bytes(const Chunk* c) : p_(c ? c->data.data() : nullptr), n_(c ? c->data.size() : 0) {}

  size_t size() const { return n_; }
  const uint8_t* data() const { return p_; }
  bool has(size_t at, size_t count) const { return at <= n_ && count <= n_ - at; }
  Bytes sub(size_t at, size_t count) const { return at >= n_ ? Bytes() : Bytes(p_ + at, count < n_ - at ? count : n_ - at); }

  uint8_t u8(size_t at) const { return has(at, 1) ? p_[at] : uint8_t(0); }
  uint16_t u16(size_t at) const { return has(at, 2) ? be16(p_ + at) : uint16_t(0); }
  int16_t s16(size_t at) const { return int16_t(u16(at)); }
  uint32_t u32(size_t at) const { return has(at, 4) ? be32(p_ + at) : 0; }
  int32_t s32(size_t at) const { return int32_t(u32(at)); }
  uint32_t u32le(size_t at) const { return has(at, 4) ? le32(p_ + at) : 0; }
  double f32(size_t at) const { return finite(double(std::bit_cast<float>(u32(at)))); }
  double f32le(size_t at) const { return finite(double(std::bit_cast<float>(u32le(at)))); }
  double f64(size_t at) const { return has(at, 8) ? finite(std::bit_cast<double>(be64(p_ + at))) : 0; }
  double f64le(size_t at) const { return has(at, 8) ? finite(std::bit_cast<double>(le64(p_ + at))) : 0; }
  /// 16.16 fixed point.
  double fixed(size_t at) const { return s32(at) / 65536.0; }
  /// A time stored as value over scale; `fallback` when the scale is 0.
  double ratio(size_t at, double fallback = 0) const {
    uint32_t scale = u32(at + 4);
    return scale ? s32(at) / double(scale) : fallback;
  }
  /// Text up to the first NUL, at most `count` bytes.
  std::string text(size_t at, size_t count) const {
    Bytes s = sub(at, count);
    size_t n = 0;
    while (n < s.n_ && s.p_[n]) ++n;
    return std::string(reinterpret_cast<const char*>(s.p_), n);
  }

 private:
  // A NaN or infinity can only come from a damaged file, and nothing that uses these numbers expects one.
  static double finite(double v) { return v - v == 0 ? v : 0; }
  const uint8_t* p_ = nullptr;
  size_t n_ = 0;
};

/// Where a file stops making sense.
struct Damage {
  bool found = false;
  size_t offset = 0;
};
/// Reads as much as can be read of a damaged file. Throws std::runtime_error for something else entirely.
ChunkPtr parseRifx(const std::vector<uint8_t>& file, Damage* damage);
/// .aepx, the XML form of a project, becomes the same tree a .aep gives.
bool looksLikeXml(const std::vector<uint8_t>& file);
ChunkPtr parseXml(const std::vector<uint8_t>& file);

ChunkPtr makeLeaf(const char* id, std::vector<uint8_t> data);
ChunkPtr makeList(const char* type, std::vector<ChunkPtr> kids);
/// Chunks that belong together without being in a list of their own, such as a match name and what follows it.
/// serialize() writes only the children, so a fragment can be put into another chunk's kids. is("run") recognises it.
ChunkPtr makeFragment(std::vector<ChunkPtr> kids);
inline bool isFragment(const Chunk& c) { return c.id[0] == 0 && c.type[0] != 0; }

}  // namespace aa::aep
