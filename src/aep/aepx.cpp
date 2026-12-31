// .aepx is the same project written as XML: each chunk is an element, fixed-layout data is hexadecimal in a "bdata"
// attribute, and text appears as text. It is turned back into the chunks a .aep would hold, so that everything after
// this file only knows one format.
#include <algorithm>
#include <stdexcept>
#include <string_view>

#include "aep/chunk.h"
#include "core/json.h"

namespace aa::aep {

namespace {

constexpr size_t kMaxOpen = 400;

/// Lists in XML whose binary form is a plain chunk with one string chunk inside.
bool isWrapper(std::string_view name) {
  return name == "tdsn" || name == "pdnm" || name == "fnam" || name == "vfdn" || name == "RCom";
}

void appendUtf8(std::string& out, uint32_t c) {
  if (c > 0x10FFFF || (c >= 0xD800 && c < 0xE000)) c = 0xFFFD;
  if (c < 0x80) {
    out += char(c);
  } else if (c < 0x800) {
    out += char(0xC0 | c >> 6);
    out += char(0x80 | (c & 63));
  } else if (c < 0x10000) {
    out += char(0xE0 | c >> 12);
    out += char(0x80 | (c >> 6 & 63));
    out += char(0x80 | (c & 63));
  } else {
    out += char(0xF0 | c >> 18);
    out += char(0x80 | (c >> 12 & 63));
    out += char(0x80 | (c >> 6 & 63));
    out += char(0x80 | (c & 63));
  }
}

std::string unescape(std::string_view s) {
  std::string out;
  out.reserve(s.size());
  for (size_t i = 0; i < s.size();) {
    size_t end = s[i] == '&' ? s.find(';', i) : std::string_view::npos;
    if (end == std::string_view::npos || end - i > 12) {
      out += s[i++];
      continue;
    }
    std::string_view e = s.substr(i + 1, end - i - 1);
    if (e == "lt") out += '<';
    else if (e == "gt") out += '>';
    else if (e == "amp") out += '&';
    else if (e == "quot") out += '"';
    else if (e == "apos") out += '\'';
    else if (e.size() > 1 && e[0] == '#') {
      bool hex = e[1] == 'x' || e[1] == 'X';
      uint32_t c = 0;
      for (char d : e.substr(hex ? 2 : 1)) {
        int v = d >= '0' && d <= '9' ? d - '0' : hex && (d | 32) >= 'a' && (d | 32) <= 'f' ? (d | 32) - 'a' + 10 : 0;
        c = c * (hex ? 16u : 10u) + uint32_t(v);
      }
      appendUtf8(out, c);
    } else {
      out += s[i++];
      continue;
    }
    i = end + 1;
  }
  return out;
}

std::vector<uint8_t> bytesOf(std::string_view s) { return {s.begin(), s.end()}; }

std::vector<uint8_t> fromHex(std::string_view s) {
  auto digit = [](char c) { return c >= '0' && c <= '9' ? c - '0' : (c | 32) >= 'a' && (c | 32) <= 'f' ? (c | 32) - 'a' + 10 : -1; };
  std::vector<uint8_t> out;
  out.reserve(s.size() / 2);
  int high = -1;
  for (char c : s) {
    int v = digit(c);
    if (v < 0) continue;
    if (high < 0) high = v;
    else {
      out.push_back(uint8_t(high << 4 | v));
      high = -1;
    }
  }
  return out;
}

struct Element {
  std::string name;
  std::vector<std::pair<std::string_view, std::string_view>> attributes;
  std::string text;
  std::vector<ChunkPtr> kids;

  const std::string_view* attribute(std::string_view key) const {
    for (auto& a : attributes)
      if (a.first == key) return &a.second;
    return nullptr;
  }
};

ChunkPtr fileReference(const Element& e) {
  Json j{Json::Object{}};
  for (auto& [key, value] : e.attributes) {
    std::string k(key), v = unescape(value);
    if (k == "platform") j.set(k, Json(v == "Win" ? 1 : v == "Mac" || v == "MacPOSIX" ? 2 : 0));
    else if (k == "target_is_folder") j.set(k, Json(v == "1" || v == "true"));
    else if (k == "ascendcount_base" || k == "ascendcount_target") j.set(k, Json(double(std::atoi(v.c_str()))));
    else j.set(k, Json(v));
  }
  return makeLeaf("alas", bytesOf(j.dump()));
}

ChunkPtr toChunk(Element& e) {
  if (e.name == "string") return makeLeaf("Utf8", bytesOf(e.text));
  if (e.name == "fileReference") return fileReference(e);
  // Identifiers have four characters in the file; the XML form drops spaces at the end.
  std::string id = e.name;
  id.resize(4, ' ');
  if (auto* hex = e.attribute("bdata")) {
    auto data = fromHex(*hex);
    if (id != "btdk") return makeLeaf(id.c_str(), std::move(data));
    auto c = std::make_shared<Chunk>(*makeList("btdk", {}));
    c->data = std::move(data);
    return c;
  }
  if (id == "numS") {
    uint32_t n = e.kids.empty() ? 0 : uint32_t(std::strtoul(Bytes(e.kids[0].get()).text(0, 16).c_str(), nullptr, 10));
    return makeLeaf("numS", {uint8_t(n >> 24), uint8_t(n >> 16), uint8_t(n >> 8), uint8_t(n)});
  }
  if (isWrapper(id)) return makeLeaf(id.c_str(), serialize(*makeFragment(std::move(e.kids))));
  bool blank = e.text.find_first_not_of(" \t\r\n") == std::string::npos;
  if (e.kids.empty() && !blank) return makeLeaf(id.c_str(), bytesOf(e.text));
  return makeList(id.c_str(), std::move(e.kids));
}

bool isSpace(char c) { return c == ' ' || c == '\t' || c == '\n' || c == '\r'; }

}  // namespace

bool looksLikeXml(const std::vector<uint8_t>& file) {
  std::string_view s(reinterpret_cast<const char*>(file.data()), std::min<size_t>(file.size(), 512));
  if (s.starts_with("\xEF\xBB\xBF")) s.remove_prefix(3);
  size_t first = s.find_first_not_of(" \t\r\n");
  return first != std::string_view::npos && s[first] == '<';
}

ChunkPtr parseXml(const std::vector<uint8_t>& file) {
  std::string_view s(reinterpret_cast<const char*>(file.data()), file.size());
  std::vector<Element> open;
  auto root = std::make_shared<Chunk>();
  bool sawRoot = false;
  std::vector<uint8_t> metadata;
  auto closeTop = [&] {
    Element e = std::move(open.back());
    open.pop_back();
    if (e.name == "AfterEffectsProject") {
      std::memcpy(root->id, "RIFX", 4);
      std::memcpy(root->type, "Egg!", 4);
      root->kids = std::move(e.kids);
      root->data = std::move(metadata);
      sawRoot = true;
    } else if (e.name == "ProjectXMPMetadata") {
      metadata = bytesOf(e.text);
    } else if (!open.empty()) {
      open.back().kids.push_back(toChunk(e));
    }
  };
  size_t at = 0;
  while (at < s.size() && !sawRoot) {
    size_t tag = s.find('<', at);
    if (!open.empty() && tag != at) open.back().text += unescape(s.substr(at, tag == s.npos ? s.npos : tag - at));
    if (tag == s.npos) break;
    auto skipTo = [&](std::string_view mark, size_t from) {
      size_t e = s.find(mark, from);
      return e == s.npos ? s.size() : e + mark.size();
    };
    std::string_view rest = s.substr(tag);
    if (rest.starts_with("<!--")) {
      at = skipTo("-->", tag + 4);
    } else if (rest.starts_with("<![CDATA[")) {
      size_t end = std::min(s.size(), s.find("]]>", tag));
      if (!open.empty()) open.back().text += s.substr(tag + 9, end - tag - 9);
      at = std::min(s.size(), end + 3);
    } else if (rest.starts_with("<?")) {
      at = skipTo("?>", tag + 2);
    } else if (rest.starts_with("<!")) {
      at = skipTo(">", tag + 2);
    } else if (rest.starts_with("</")) {
      size_t end = skipTo(">", tag + 2);
      if (!open.empty()) closeTop();
      at = end;
    } else {
      size_t p = tag + 1;
      auto nameEnd = [&](size_t from) {
        while (from < s.size() && !isSpace(s[from]) && s[from] != '>' && s[from] != '/' && s[from] != '=') ++from;
        return from;
      };
      size_t e = nameEnd(p);
      if (open.size() >= kMaxOpen) throw std::runtime_error("This project file is damaged");
      Element el;
      el.name = std::string(s.substr(p, e - p));
      p = e;
      bool selfClosing = false;
      while (p < s.size() && s[p] != '>') {
        if (isSpace(s[p])) {
          ++p;
          continue;
        }
        if (s[p] == '/') {
          selfClosing = true;
          ++p;
          continue;
        }
        size_t k = nameEnd(p);
        if (k == p) {
          ++p;
          continue;
        }
        std::string_view key = s.substr(p, k - p);
        p = k;
        while (p < s.size() && isSpace(s[p])) ++p;
        if (p >= s.size() || s[p] != '=') continue;
        ++p;
        while (p < s.size() && isSpace(s[p])) ++p;
        if (p >= s.size() || (s[p] != '"' && s[p] != '\'')) continue;
        size_t close = s.find(s[p], p + 1);
        if (close == s.npos) close = s.size();
        el.attributes.emplace_back(key, s.substr(p + 1, close - p - 1));
        p = std::min(s.size(), close + 1);
      }
      at = std::min(s.size(), p + 1);
      open.push_back(std::move(el));
      if (selfClosing) closeTop();
    }
  }
  // A file that was cut off still gives what came before the cut.
  bool project = std::any_of(open.begin(), open.end(), [](const Element& e) { return e.name == "AfterEffectsProject"; });
  while (!sawRoot && project && !open.empty()) closeTop();
  if (!sawRoot) throw std::runtime_error("This XML file is not an After Effects project");
  return root;
}

}  // namespace aa::aep
