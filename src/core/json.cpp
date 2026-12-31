#include "core/json.h"

#include <cstdint>

#include <charconv>
#include <cmath>
#include <cstdio>
#include <cstring>

namespace aa {
namespace {

struct Parser {
  std::string_view s;
  size_t i = 0;
  std::string error;

  bool fail(const std::string& why) {
    if (error.empty()) {
      int line = 1;
      for (size_t k = 0; k < i && k < s.size(); ++k) line += s[k] == '\n';
      error = "line " + std::to_string(line) + ": " + why;
    }
    return false;
  }
  void space() {
    while (i < s.size() && (s[i] == ' ' || s[i] == '\n' || s[i] == '\t' || s[i] == '\r')) ++i;
  }
  bool hex4(unsigned& out) {
    if (i + 4 > s.size()) return fail("bad \\u escape");
    auto r = std::from_chars(s.data() + i, s.data() + i + 4, out, 16);
    if (r.ptr != s.data() + i + 4) return fail("bad \\u escape");
    i += 4;
    return true;
  }
  static void utf8(std::string& out, unsigned c) {
    if (c < 0x80) out += char(c);
    else if (c < 0x800) { out += char(0xC0 | (c >> 6)); out += char(0x80 | (c & 63)); }
    else if (c < 0x10000) { out += char(0xE0 | (c >> 12)); out += char(0x80 | ((c >> 6) & 63)); out += char(0x80 | (c & 63)); }
    else { out += char(0xF0 | (c >> 18)); out += char(0x80 | ((c >> 12) & 63)); out += char(0x80 | ((c >> 6) & 63)); out += char(0x80 | (c & 63)); }
  }
  bool string(std::string& out) {
    ++i;
    while (i < s.size() && s[i] != '"') {
      if (s[i] != '\\') { out += s[i++]; continue; }
      if (++i >= s.size()) break;
      char c = s[i++];
      switch (c) {
        case 'n': out += '\n'; break;
        case 't': out += '\t'; break;
        case 'r': out += '\r'; break;
        case 'b': out += '\b'; break;
        case 'f': out += '\f'; break;
        case 'u': {
          unsigned a;
          if (!hex4(a)) return false;
          if (a >= 0xD800 && a < 0xDC00 && i + 1 < s.size() && s[i] == '\\' && s[i + 1] == 'u') {
            i += 2;
            unsigned b;
            if (!hex4(b)) return false;
            a = 0x10000 + ((a - 0xD800) << 10) + (b - 0xDC00);
          }
          utf8(out, a);
          break;
        }
        default: out += c;
      }
    }
    if (i >= s.size()) return fail("unterminated string");
    ++i;
    return true;
  }
  bool value(Json& out, int depth) {
    if (depth > 200) return fail("nested too deeply");
    space();
    if (i >= s.size()) return fail("unexpected end");
    char c = s[i];
    if (c == '{') {
      ++i;
      Json::Object o;
      space();
      if (i < s.size() && s[i] == '}') { ++i; out = Json(std::move(o)); return true; }
      while (true) {
        space();
        if (i >= s.size() || s[i] != '"') return fail("expected a key");
        std::string k;
        if (!string(k)) return false;
        space();
        if (i >= s.size() || s[i] != ':') return fail("expected ':'");
        ++i;
        Json v;
        if (!value(v, depth + 1)) return false;
        o.emplace_back(std::move(k), std::move(v));
        space();
        if (i < s.size() && s[i] == ',') { ++i; continue; }
        if (i < s.size() && s[i] == '}') { ++i; break; }
        return fail("expected ',' or '}'");
      }
      out = Json(std::move(o));
      return true;
    }
    if (c == '[') {
      ++i;
      Json::Array a;
      space();
      if (i < s.size() && s[i] == ']') { ++i; out = Json(std::move(a)); return true; }
      while (true) {
        Json v;
        if (!value(v, depth + 1)) return false;
        a.push_back(std::move(v));
        space();
        if (i < s.size() && s[i] == ',') { ++i; continue; }
        if (i < s.size() && s[i] == ']') { ++i; break; }
        return fail("expected ',' or ']'");
      }
      out = Json(std::move(a));
      return true;
    }
    if (c == '"') {
      std::string v;
      if (!string(v)) return false;
      out = Json(std::move(v));
      return true;
    }
    auto word = [&](const char* w) {
      size_t n = std::strlen(w);
      if (s.substr(i, n) != w) return false;
      i += n;
      return true;
    };
    if (word("true")) { out = Json(true); return true; }
    if (word("false")) { out = Json(false); return true; }
    if (word("null")) { out = Json(); return true; }
    double d;
    auto r = std::from_chars(s.data() + i, s.data() + s.size(), d);
    if (r.ec != std::errc() || r.ptr == s.data() + i) return fail("unexpected character");
    i = size_t(r.ptr - s.data());
    out = Json(d);
    return true;
  }
};

void quote(std::string& out, const std::string& s) {
  out += '"';
  for (char ch : s) {
    auto c = uint8_t(ch);
    if (c == '"') out += "\\\"";
    else if (c == '\\') out += "\\\\";
    else if (c == '\n') out += "\\n";
    else if (c < 0x20) { char b[8]; std::snprintf(b, sizeof b, "\\u%04x", c); out += b; }
    else out += ch;
  }
  out += '"';
}

void write(std::string& out, const Json& j, int indent, int level) {
  auto newline = [&](int l) {
    if (indent < 0) return;
    out += '\n';
    out.append(size_t(l * indent), ' ');
  };
  switch (j.kind()) {
    case Json::Kind::Null: out += "null"; break;
    case Json::Kind::Bool: out += j.boolean() ? "true" : "false"; break;
    case Json::Kind::Number: {
      double d = j.num();
      if (!std::isfinite(d)) { out += "null"; break; }
      char b[40];
      auto r = std::to_chars(b, b + sizeof b, d);
      out.append(b, r.ptr);
      break;
    }
    case Json::Kind::String: quote(out, j.str()); break;
    case Json::Kind::Array: {
      out += '[';
      bool first = true, flat = true;
      for (auto& v : j.items()) flat &= !v.isArray() && !v.isObject();
      for (auto& v : j.items()) {
        if (!first) out += flat && indent >= 0 ? ", " : ",";
        first = false;
        if (!flat) newline(level + 1);
        write(out, v, indent, level + 1);
      }
      if (!first && !flat) newline(level);
      out += ']';
      break;
    }
    case Json::Kind::Object: {
      out += '{';
      bool first = true;
      for (auto& [k, v] : j.members()) {
        if (!first) out += ',';
        first = false;
        newline(level + 1);
        quote(out, k);
        out += indent < 0 ? ":" : ": ";
        write(out, v, indent, level + 1);
      }
      if (!first) newline(level);
      out += '}';
      break;
    }
  }
}

const Json kNull;

}  // namespace

Json Json::parse(std::string_view text, std::string* error) {
  Parser p{text, 0, {}};
  Json out;
  bool ok = p.value(out, 0);
  if (ok) {
    p.space();
    if (p.i != text.size()) ok = p.fail("extra text after the value");
  }
  if (error) *error = p.error;
  return ok ? out : Json();
}

std::string Json::dump(int indent) const {
  std::string out;
  write(out, *this, indent, 0);
  return out;
}

const Json& Json::operator[](std::string_view key) const {
  for (auto& [k, v] : obj_)
    if (k == key) return v;
  return kNull;
}
const Json& Json::operator[](size_t i) const { return i < arr_.size() ? arr_[i] : kNull; }

void Json::set(std::string key, Json v) {
  if (kind_ == Kind::Null) kind_ = Kind::Object;
  for (auto& [k, old] : obj_)
    if (k == key) { old = std::move(v); return; }
  obj_.emplace_back(std::move(key), std::move(v));
}
void Json::push(Json v) {
  if (kind_ == Kind::Null) kind_ = Kind::Array;
  arr_.push_back(std::move(v));
}

}  // namespace aa
