// The RIFX container: reading it into a tree of chunks and writing the tree back.
#include <algorithm>
#include <cstring>
#include <stdexcept>

#include "aep/aep.h"
#include "aep/chunk.h"

namespace aa::aep {

namespace {

// Real projects nest about thirty levels, plus one per nested folder (four levels each). Anything deeper stays one
// undivided block, so that a damaged file cannot exhaust the stack.
constexpr int kMaxDepth = 400;

bool printable(const uint8_t* p) {
  for (int i = 0; i < 4; ++i)
    if (p[i] < 0x20 || p[i] > 0x7e) return false;
  return true;
}

void setTag(char (&tag)[5], const uint8_t* p) {
  std::memcpy(tag, p, 4);
  tag[4] = 0;
}

struct Parser {
  const uint8_t* base;
  Damage* damage;

  void note(size_t at) const {
    if (damage && !damage->found) *damage = {true, at};
  }

  // Reads chunks from [at, end) into `parent`; what cannot be a chunk stays in parent.data.
  void children(Chunk& parent, size_t at, size_t end, int depth) const {
    while (at < end) {
      if (end - at < 8 || !printable(base + at)) {
        note(at);
        break;
      }
      size_t length = be32(base + at + 4);
      size_t body = at + 8;
      bool cut = length > end - body;
      if (cut) {
        // Only the innermost chunk that was cut off is suspicious; lists that contain it still hold good children.
        note(at);
        length = end - body;
      }
      parent.kids.push_back(chunk(at, body, length, depth + 1));
      at = std::min(end, body + length + (length & 1));
    }
    if (at < end) parent.data.assign(base + at, base + end);
  }

  ChunkPtr chunk(size_t at, size_t body, size_t length, int depth) const {
    auto c = std::make_shared<Chunk>();
    setTag(c->id, base + at);
    bool list = length >= 4 && std::memcmp(c->id, "LIST", 4) == 0 && printable(base + body);
    if (list) {
      setTag(c->type, base + body);
      body += 4;
      length -= 4;
      // The text engine's data is not divided into chunks, although it is wrapped in a list.
      if (std::strcmp(c->type, "btdk") != 0 && depth < kMaxDepth) {
        children(*c, body, body + length, depth);
        return c;
      }
    }
    c->data.assign(base + body, base + body + length);
    return c;
  }
};

void write(const Chunk& c, std::vector<uint8_t>& out) {
  size_t start = out.size();
  bool fragment = c.id[0] == 0;
  if (!fragment) {
    out.insert(out.end(), c.id, c.id + 4);
    out.insert(out.end(), 4, uint8_t(0));
    if (c.isList()) out.insert(out.end(), c.type, c.type + 4);
  }
  bool root = std::strcmp(c.id, "RIFX") == 0;
  for (auto& k : c.kids) write(*k, out);
  if (!root) out.insert(out.end(), c.data.begin(), c.data.end());
  if (!fragment) {
    size_t length = out.size() - start - 8;
    for (int i = 0; i < 4; ++i) out[start + 4 + size_t(i)] = uint8_t(length >> (24 - 8 * i));
    if (length & 1) out.push_back(0);
  }
  if (root) out.insert(out.end(), c.data.begin(), c.data.end());
}

}  // namespace

ChunkPtr parseRifx(const std::vector<uint8_t>& file, Damage* damage) {
  if (file.size() < 12 || std::memcmp(file.data(), "RIFX", 4) != 0) throw std::runtime_error("This is not an After Effects file");
  auto root = std::make_shared<Chunk>();
  setTag(root->id, file.data());
  if (!printable(file.data() + 8)) throw std::runtime_error("This is not an After Effects file");
  setTag(root->type, file.data() + 8);
  Parser p{file.data(), damage};
  size_t length = be32(file.data() + 4);
  if (length > file.size() - 8) {
    p.note(file.size());
    length = file.size() - 8;
  }
  if (length < 4) throw std::runtime_error("This After Effects file is damaged");
  p.children(*root, 12, 8 + length, 0);
  if (!root->data.empty()) {
    // The root's data is what follows it in the file, so bytes inside it that are no chunk become a nameless one.
    auto junk = std::make_shared<Chunk>();
    junk->data = std::move(root->data);
    root->data.clear();
    root->kids.push_back(std::move(junk));
  }
  size_t rest = 8 + length;
  root->data.assign(file.begin() + std::ptrdiff_t(rest), file.end());
  return root;
}

ChunkPtr parse(const std::vector<uint8_t>& file) { return looksLikeXml(file) ? parseXml(file) : parseRifx(file, nullptr); }

std::vector<uint8_t> serialize(const Chunk& root) {
  std::vector<uint8_t> out;
  write(root, out);
  return out;
}

namespace {
void copyTag(char (&tag)[5], const char* s) {
  for (int i = 0; i < 4 && s[i]; ++i) tag[i] = s[i];
}
}  // namespace

ChunkPtr makeLeaf(const char* id, std::vector<uint8_t> data) {
  auto c = std::make_shared<Chunk>();
  copyTag(c->id, id);
  c->data = std::move(data);
  return c;
}

ChunkPtr makeList(const char* type, std::vector<ChunkPtr> kids) {
  auto c = std::make_shared<Chunk>();
  copyTag(c->id, "LIST");
  copyTag(c->type, type);
  c->kids = std::move(kids);
  return c;
}

ChunkPtr makeFragment(std::vector<ChunkPtr> kids) {
  auto c = std::make_shared<Chunk>();
  copyTag(c->type, "run");
  c->kids = std::move(kids);
  return c;
}

}  // namespace aa::aep
