#include "core/png.h"

#include <zlib.h>

#include <stdexcept>

#include "core/file.h"

namespace aa {
namespace {
uint32_t be32(const uint8_t* p) { return uint32_t(p[0]) << 24 | uint32_t(p[1]) << 16 | uint32_t(p[2]) << 8 | p[3]; }
void put32(std::vector<uint8_t>& v, uint32_t x) { for (int s = 24; s >= 0; s -= 8) v.push_back(uint8_t(x >> s)); }
constexpr uint8_t kMagic[8] = {137, 80, 78, 71, 13, 10, 26, 10};

int paeth(int a, int b, int c) {
  int p = a + b - c, pa = std::abs(p - a), pb = std::abs(p - b), pc = std::abs(p - c);
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
}
}  // namespace

Image decodePng(const uint8_t* d, size_t n) {
  auto bad = [](const char* why) { return std::runtime_error(std::string("Bad PNG: ") + why); };
  if (n < 33 || std::memcmp(d, kMagic, 8) != 0) throw bad("not a PNG file");
  int w = 0, h = 0, depth = 0, color = 0, interlace = 0;
  std::vector<uint8_t> z, palette, trns;
  for (size_t p = 8; p + 12 <= n;) {
    size_t len = be32(d + p);
    if (len > n - p - 12) throw bad("truncated");
    const uint8_t* body = d + p + 8;
    if (!std::memcmp(d + p + 4, "IHDR", 4) && len >= 13) {
      w = int(be32(body)); h = int(be32(body + 4)); depth = body[8]; color = body[9]; interlace = body[12];
    } else if (!std::memcmp(d + p + 4, "PLTE", 4)) palette.assign(body, body + len);
    else if (!std::memcmp(d + p + 4, "tRNS", 4)) trns.assign(body, body + len);
    else if (!std::memcmp(d + p + 4, "IDAT", 4)) z.insert(z.end(), body, body + len);
    else if (!std::memcmp(d + p + 4, "IEND", 4)) break;
    p += len + 12;
  }
  if (w <= 0 || h <= 0 || w > 65536 || h > 65536) throw bad("size");
  int ch = color == 0 ? 1 : color == 2 ? 3 : color == 3 ? 1 : color == 4 ? 2 : color == 6 ? 4 : 0;
  if (!ch || (depth != 1 && depth != 2 && depth != 4 && depth != 8 && depth != 16)) throw bad("colour type");
  const int bpp = std::max(1, ch * depth / 8);
  auto rowBytes = [&](int pw) { return (size_t(pw) * size_t(ch * depth) + 7) / 8; };
  struct Pass { int x0, y0, dx, dy; };
  static constexpr Pass adam7[7] = {{0, 0, 8, 8}, {4, 0, 8, 8}, {0, 4, 4, 8}, {2, 0, 4, 4}, {0, 2, 2, 4}, {1, 0, 2, 2}, {0, 1, 1, 2}};
  std::vector<Pass> passes;
  if (interlace) passes.assign(adam7, adam7 + 7);
  else passes.push_back({0, 0, 1, 1});
  size_t total = 0;
  for (auto& q : passes) {
    int pw = (w - q.x0 + q.dx - 1) / q.dx, ph = (h - q.y0 + q.dy - 1) / q.dy;
    if (pw > 0 && ph > 0) total += (rowBytes(pw) + 1) * size_t(ph);
  }
  std::vector<uint8_t> raw(total);
  uLongf got = uLongf(total);
  int zr = uncompress(raw.data(), &got, z.data(), uLong(z.size()));
  if (zr != Z_OK && got == 0) throw bad("compressed data");
  Image im(w, h);
  const float norm = 1.f / float((1u << depth) - 1);
  size_t at = 0;
  for (auto& q : passes) {
    int pw = (w - q.x0 + q.dx - 1) / q.dx, ph = (h - q.y0 + q.dy - 1) / q.dy;
    if (pw <= 0 || ph <= 0) continue;
    size_t rb = rowBytes(pw);
    std::vector<uint8_t> prev(rb), cur(rb);
    for (int y = 0; y < ph; ++y) {
      int filter = raw[at++];
      for (size_t i = 0; i < rb; ++i) {
        int a = i >= size_t(bpp) ? cur[i - size_t(bpp)] : 0, b = prev[i], c = i >= size_t(bpp) ? prev[i - size_t(bpp)] : 0;
        int pred = filter == 1 ? a : filter == 2 ? b : filter == 3 ? (a + b) / 2 : filter == 4 ? paeth(a, b, c) : 0;
        cur[i] = uint8_t(raw[at + i] + pred);
      }
      at += rb;
      Px* out = im.row(q.y0 + y * q.dy);
      auto sample = [&](int i) -> unsigned {
        if (depth == 8) return cur[size_t(i)];
        if (depth == 16) return unsigned(cur[size_t(i) * 2] << 8 | cur[size_t(i) * 2 + 1]);
        int bit = i * depth;
        return unsigned(cur[size_t(bit / 8)] >> (8 - depth - bit % 8)) & ((1u << depth) - 1);
      };
      for (int x = 0; x < pw; ++x) {
        Px& o = out[q.x0 + x * q.dx];
        unsigned s0 = sample(x * ch);
        if (color == 3) {
          size_t k = s0 * 3;
          if (k + 2 < palette.size()) o = {palette[k] / 255.f, palette[k + 1] / 255.f, palette[k + 2] / 255.f, 1};
          if (s0 < trns.size()) o.a = trns[s0] / 255.f;
        } else if (ch <= 2) {
          float g = float(s0) * norm;
          o = {g, g, g, ch == 2 ? float(sample(x * ch + 1)) * norm : 1.f};
          if (color == 0 && trns.size() >= 2 && s0 == unsigned(trns[0] << 8 | trns[1])) o.a = 0;
        } else {
          unsigned s1 = sample(x * ch + 1), s2 = sample(x * ch + 2);
          o = {float(s0) * norm, float(s1) * norm, float(s2) * norm, ch == 4 ? float(sample(x * ch + 3)) * norm : 1.f};
          if (color == 2 && trns.size() >= 6 && s0 == unsigned(trns[0] << 8 | trns[1]) &&
              s1 == unsigned(trns[2] << 8 | trns[3]) && s2 == unsigned(trns[4] << 8 | trns[5]))
            o.a = 0;
        }
      }
      std::swap(prev, cur);
    }
  }
  return im;
}

Image readPng(const std::string& path) {
  auto d = readFile(path);
  try {
    return decodePng(d.data(), d.size());
  } catch (const std::exception& e) {
    throw std::runtime_error(path + ": " + e.what());
  }
}

std::vector<uint8_t> encodePng(const Image& src, int bits) {
  Image tmp;
  const Image* im = &src;
  if (src.premul) { tmp = src.clone(); tmp.toStraight(); im = &tmp; }
  const int w = im->width(), h = im->height(), bytes = bits == 16 ? 8 : 4;
  std::vector<uint8_t> raw;
  raw.reserve((size_t(w) * size_t(bytes) + 1) * size_t(h));
  for (int y = 0; y < h; ++y) {
    raw.push_back(0);
    const Px* r = im->row(y);
    for (int x = 0; x < w; ++x)
      for (float c : {r[x].r, r[x].g, r[x].b, r[x].a}) {
        float v = c > 0 ? std::min(c, 1.f) : 0.f;  // also turns NaN into 0
        if (bits == 16) { auto q = unsigned(v * 65535.f + 0.5f); raw.push_back(uint8_t(q >> 8)); raw.push_back(uint8_t(q)); }
        else raw.push_back(uint8_t(v * 255.f + 0.5f));
      }
  }
  uLongf zn = compressBound(uLong(raw.size()));
  std::vector<uint8_t> z(zn);
  compress2(z.data(), &zn, raw.data(), uLong(raw.size()), 4);
  z.resize(zn);
  std::vector<uint8_t> out(kMagic, kMagic + 8);
  auto chunk = [&](const char* type, const std::vector<uint8_t>& body) {
    put32(out, uint32_t(body.size()));
    size_t start = out.size();
    out.insert(out.end(), type, type + 4);
    out.insert(out.end(), body.begin(), body.end());
    put32(out, uint32_t(crc32(0, out.data() + start, uInt(out.size() - start))));
  };
  std::vector<uint8_t> head;
  put32(head, uint32_t(w)); put32(head, uint32_t(h));
  for (int b : {bits, 6, 0, 0, 0}) head.push_back(uint8_t(b));
  chunk("IHDR", head);
  chunk("IDAT", z);
  chunk("IEND", {});
  return out;
}

void writePng(const std::string& path, const Image& im, int bits) { writeFile(path, encodePng(im, bits)); }

}  // namespace aa
