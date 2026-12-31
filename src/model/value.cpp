#include "model/value.h"

namespace aa {

int propTypeDims(PropType t) {
  switch (t) {
    case PropType::OneD: case PropType::MaskIndex: return 1;
    case PropType::LayerIndex:  // the layer, and which stage of it to use
    case PropType::TwoD: case PropType::TwoDSpatial: return 2;
    case PropType::ThreeD: case PropType::ThreeDSpatial: return 3;
    case PropType::Color: return 4;
    default: return 0;
  }
}

static bool operator==(const PathData::Feather& a, const PathData::Feather& b) {
  return a.segment == b.segment && a.position == b.position && a.radius == b.radius && a.tension == b.tension &&
         a.hold == b.hold && a.cornerAngle == b.cornerAngle;
}

bool PathData::operator==(const PathData& o) const {
  if (closed != o.closed || rotoBezier != o.rotoBezier || v != o.v || in != o.in || out != o.out ||
      feather.size() != o.feather.size())
    return false;
  for (size_t i = 0; i < feather.size(); ++i)
    if (!(feather[i] == o.feather[i])) return false;
  return true;
}

GradientData GradientData::blackToWhite() {
  GradientData g;
  g.colors = {{0, 0.5, {0, 0, 0, 1}}, {1, 0.5, {1, 1, 1, 1}}};
  g.alphas = {{0, 0.5, 1}, {1, 0.5, 1}};
  return g;
}

namespace {
/// Moves t so that the midpoint handle `mid` between two stops lands on 0.5.
double throughMidpoint(double t, double mid) {
  mid = clamp(mid, 0.0001, 0.9999);
  return t < mid ? 0.5 * t / mid : 0.5 + 0.5 * (t - mid) / (1 - mid);
}
template <class Stops> std::pair<size_t, double> locate(const Stops& s, double t) {
  if (t <= s.front().pos) return {0, 0.0};
  for (size_t i = 0; i + 1 < s.size(); ++i) {
    if (t < s[i + 1].pos) {
      double span = s[i + 1].pos - s[i].pos;
      return {i, span <= 0 ? 1.0 : throughMidpoint((t - s[i].pos) / span, s[i].mid)};
    }
  }
  return {s.size() - 1, 0.0};
}
}  // namespace

Color GradientData::at(double t) const {
  Color c{0, 0, 0, 1};
  if (!colors.empty()) {
    auto [i, u] = locate(colors, t);
    c = i + 1 < colors.size() ? lerp(colors[i].color, colors[i + 1].color, u) : colors[i].color;
  }
  c.a = 1;
  if (!alphas.empty()) {
    auto [i, u] = locate(alphas, t);
    c.a = i + 1 < alphas.size() ? lerp(alphas[i].alpha, alphas[i + 1].alpha, u) : alphas[i].alpha;
  }
  return c;
}

namespace {
template <class S> const S& styleAt(const std::vector<TextDocument::Run<S>>& runs, int index) {
  static const S fallback{};
  int pos = 0;
  for (auto& r : runs) {
    pos += r.length;
    if (index < pos) return r.style;
  }
  return runs.empty() ? fallback : runs.back().style;
}
}  // namespace

const CharStyle& TextDocument::charStyle(int index) const { return styleAt(chars, index); }
const ParaStyle& TextDocument::paraStyle(int index) const { return styleAt(paras, index); }

void TextDocument::editAll(const std::function<void(CharStyle&)>& fn) {
  if (chars.empty()) chars.push_back({int(text.size()) + 1, {}});
  for (auto& r : chars) fn(r.style);
}

void TextDocument::setText(const std::u32string& t) {
  CharStyle c = charStyle(0);
  ParaStyle p = paraStyle(0);
  text = t;
  chars = {{int(t.size()) + 1, c}};
  paras = {{int(t.size()) + 1, p}};
}

std::u32string utf8ToUtf32(const std::string& s) {
  std::u32string out;
  out.reserve(s.size());
  size_t i = 0;
  while (i < s.size()) {
    auto b = uint8_t(s[i]);
    int extra = b < 0x80 ? 0 : (b >> 5) == 6 ? 1 : (b >> 4) == 14 ? 2 : (b >> 3) == 30 ? 3 : -1;
    char32_t c = extra <= 0 ? b : char32_t(b & (0x3F >> extra));
    bool ok = extra >= 0 && i + size_t(extra) < s.size() + (extra == 0 ? 1 : 0);
    for (int k = 1; ok && k <= extra; ++k) {
      auto d = uint8_t(s[i + size_t(k)]);
      if ((d & 0xC0) != 0x80) ok = false;
      else c = (c << 6) | (d & 0x3F);
    }
    if (!ok) { out.push_back(0xFFFD); ++i; continue; }
    out.push_back(c);
    i += size_t(extra) + 1;
  }
  return out;
}

std::string utf32ToUtf8(const std::u32string& s) {
  std::string out;
  out.reserve(s.size());
  for (char32_t c : s) {
    if (c < 0x80) out += char(c);
    else if (c < 0x800) { out += char(0xC0 | (c >> 6)); out += char(0x80 | (c & 0x3F)); }
    else if (c < 0x10000) {
      out += char(0xE0 | (c >> 12)); out += char(0x80 | ((c >> 6) & 0x3F)); out += char(0x80 | (c & 0x3F));
    } else {
      out += char(0xF0 | (c >> 18)); out += char(0x80 | ((c >> 12) & 0x3F));
      out += char(0x80 | ((c >> 6) & 0x3F)); out += char(0x80 | (c & 0x3F));
    }
  }
  return out;
}

static bool sameGradient(const GradientData& a, const GradientData& b) {
  if (a.colors.size() != b.colors.size() || a.alphas.size() != b.alphas.size()) return false;
  for (size_t i = 0; i < a.colors.size(); ++i)
    if (a.colors[i].pos != b.colors[i].pos || a.colors[i].mid != b.colors[i].mid || !(a.colors[i].color == b.colors[i].color))
      return false;
  for (size_t i = 0; i < a.alphas.size(); ++i)
    if (a.alphas[i].pos != b.alphas[i].pos || a.alphas[i].mid != b.alphas[i].mid || a.alphas[i].alpha != b.alphas[i].alpha)
      return false;
  return true;
}

static bool sameMarker(const MarkerData& a, const MarkerData& b) {
  return a.comment == b.comment && a.chapter == b.chapter && a.url == b.url && a.frameTarget == b.frameTarget &&
         a.cuePoint == b.cuePoint && a.eventCuePoint == b.eventCuePoint && a.duration == b.duration &&
         a.params == b.params && a.label == b.label && a.protectedRegion == b.protectedRegion;
}

bool Value::operator==(const Value& o) const {
  if (n != o.n || obj.index() != o.obj.index()) return false;
  for (int i = 0; i < n; ++i)
    if (v[size_t(i)] != o.v[size_t(i)]) return false;
  if (obj == o.obj) return true;  // same pointers
  if (auto a = path(), b = o.path(); a && b) return *a == *b;
  if (auto a = text(), b = o.text(); a && b) return *a == *b;
  if (auto a = marker(), b = o.marker(); a && b) return sameMarker(*a, *b);
  if (auto a = gradient(), b = o.gradient(); a && b) return sameGradient(*a, *b);
  if (auto a = blob(), b = o.blob(); a && b) return *a == *b;
  return false;
}

}  // namespace aa
