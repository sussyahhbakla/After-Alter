// The values a property can hold. Heavy payloads (paths, text, gradients...) are shared and immutable, so copying a
// Value is cheap and snapshots of a project share them.
#pragma once
#include <array>
#include <functional>
#include <memory>
#include <string>
#include <utility>
#include <variant>
#include <vector>

#include "core/math.h"

namespace aa {

/// Mirrors After Effects' PropertyValueType, plus Gradient, which AE reports as a custom value.
///
/// LayerIndex values are (layer id, stage). The id is a LayerId, 0 for None, or -1 for "the layer this effect is on".
/// The stage is what the file stores in `tdps`: 0 the bare source, anything else the layer with masks and effects.
/// MaskIndex values are the 1-based position among the layer's masks, 0 for None.
enum class PropType : uint8_t {
  None, OneD, TwoD, TwoDSpatial, ThreeD, ThreeDSpatial, Color, Marker, LayerIndex, MaskIndex, Path, Text, Gradient, Custom
};
/// Numeric components a type carries (0 for payload types).
int propTypeDims(PropType t);
inline bool isSpatial(PropType t) { return t == PropType::TwoDSpatial || t == PropType::ThreeDSpatial; }

/// A bezier path. Tangents are relative to their vertex, as in After Effects.
struct PathData {
  bool closed = true;
  std::vector<Vec2> v, in, out;
  /// Variable-width mask feather points.
  struct Feather {
    int segment = 0;          // index of the vertex the segment starts at
    double position = 0;      // 0..1 along that segment
    double radius = 0;        // negative = inward
    double tension = 0;       // 0..1
    bool hold = false;
    double cornerAngle = 0;   // degrees, only meaningful on corners
  };
  std::vector<Feather> feather;
  bool rotoBezier = false;

  size_t size() const { return v.size(); }
  void add(Vec2 p, Vec2 i = {}, Vec2 o = {}) { v.push_back(p); in.push_back(i); out.push_back(o); }
  size_t segments() const { return v.size() < 2 ? 0 : (closed ? v.size() : v.size() - 1); }
  bool operator==(const PathData&) const;
};

struct GradientData {
  struct ColorStop { double pos = 0, mid = 0.5; Color color; };
  struct AlphaStop { double pos = 0, mid = 0.5, alpha = 1; };
  std::vector<ColorStop> colors;
  std::vector<AlphaStop> alphas;
  Color at(double t) const;  // straight colour with alpha
  static GradientData blackToWhite();
};

struct MarkerData {
  std::string comment, chapter, url, frameTarget, cuePoint;
  bool eventCuePoint = true;
  double duration = 0;  // seconds
  std::vector<std::pair<std::string, std::string>> params;
  int label = 0;
  bool protectedRegion = false;
};

enum class Justify : uint8_t { Left, Right, Center, FullLastLeft, FullLastRight, FullLastCenter, FullLastFull };

struct CharStyle {
  std::string font = "ArialMT";  // PostScript name, exactly as the project stores it
  std::string family, style;     // filled in when known; used to find a substitute
  double size = 36;
  bool autoLeading = true;
  double leading = 43.2;
  double tracking = 0;       // thousandths of an em
  int kerningType = 1;       // 0 manual, 1 metrics, 2 optical
  double kerning = 0;        // thousandths of an em, manual kerning after this character
  double baselineShift = 0;  // pixels, up is positive
  double scaleX = 1, scaleY = 1;
  double tsume = 0;          // 0..1
  bool fauxBold = false, fauxItalic = false;
  enum class Caps : uint8_t { Normal, Small, All, AllSmall } caps = Caps::Normal;
  enum class Script : uint8_t { Normal, Super, Sub } script = Script::Normal;
  bool applyFill = true, applyStroke = false;
  Color fill{1, 1, 1, 1}, stroke{0, 0, 0, 1};
  double strokeWidth = 0;
  bool strokeOverFill = true;
  int lineJoin = 0;  // 0 miter, 1 round, 2 bevel
  bool underline = false, strikethrough = false, ligatures = true, noBreak = false;
  /// Variable font axes by tag, e.g. {"wght", 650}.
  std::vector<std::pair<std::string, double>> axes;
  bool operator==(const CharStyle&) const = default;
};

struct ParaStyle {
  Justify justify = Justify::Left;
  double firstLineIndent = 0, startIndent = 0, endIndent = 0, spaceBefore = 0, spaceAfter = 0;
  double autoLeading = 1.2;
  bool everyLineComposer = false, hangingRoman = false, rightToLeft = false;
  bool operator==(const ParaStyle&) const = default;
};

struct TextDocument {
  /// '\r' separates paragraphs and U+0003 is a soft line break, as in After Effects. Runs count code points.
  std::u32string text;
  template <class S> struct Run { int length = 0; S style; bool operator==(const Run&) const = default; };
  std::vector<Run<CharStyle>> chars;  // cover text (plus AE's trailing '\r', which is optional here)
  std::vector<Run<ParaStyle>> paras;
  bool box = false;
  Vec2 boxSize{0, 0};
  Vec2 boxPos{0, 0};  // top-left of the text box relative to the text origin
  bool vertical = false;
  double kerningBefore = 0;  // manual kerning in front of the first character, thousandths of an em
  // Box options of version 24.6 and later, numbered as stored.
  double boxInset = 0;
  int boxAlign = 0;          // 0 top, 1 centre, 2 bottom, 3 justify
  int boxFirstBaseline = 1;  // 1 ascent, 2 cap height, 3 leading, 4 x height, 5 em box, 6 legacy, 8 typographic ascent
  double boxFirstBaselineMin = 0;  // not 0: overrides boxFirstBaseline
  int boxAutoFit = 0;        // not 0: the box grows downwards with its text
  bool operator==(const TextDocument&) const = default;

  const CharStyle& charStyle(int index) const;  // falls back to the last run, or a default style
  const ParaStyle& paraStyle(int index) const;
  /// Make every character share one style, starting from the first character's.
  void editAll(const std::function<void(CharStyle&)>& fn);
  void setText(const std::u32string& t);  // keeps the first character and paragraph style
};

std::u32string utf8ToUtf32(const std::string& s);
std::string utf32ToUtf8(const std::u32string& s);

using Blob = std::vector<uint8_t>;
using PathPtr = std::shared_ptr<const PathData>;
using TextPtr = std::shared_ptr<const TextDocument>;
using MarkerPtr = std::shared_ptr<const MarkerData>;
using GradientPtr = std::shared_ptr<const GradientData>;
using BlobPtr = std::shared_ptr<const Blob>;

struct Value {
  std::array<double, 4> v{};  // Color is r, g, b, a in 0..1
  int n = 0;
  std::variant<std::monostate, PathPtr, TextPtr, MarkerPtr, GradientPtr, BlobPtr> obj;

  Value() = default;
  Value(double a) : v{a, 0, 0, 0}, n(1) {}
  Value(Vec2 p) : v{p.x, p.y, 0, 0}, n(2) {}
  Value(Vec3 p) : v{p.x, p.y, p.z, 0}, n(3) {}
  Value(const Color& c) : v{c.r, c.g, c.b, c.a}, n(4) {}
  Value(PathPtr p) : obj(std::move(p)) {}
  Value(TextPtr p) : obj(std::move(p)) {}
  Value(MarkerPtr p) : obj(std::move(p)) {}
  Value(GradientPtr p) : obj(std::move(p)) {}
  Value(BlobPtr p) : obj(std::move(p)) {}
  static Value ofDims(int n, double fill = 0) {
    Value r;
    r.n = n;
    for (int i = 0; i < n; ++i) r.v[size_t(i)] = fill;
    return r;
  }

  double num() const { return v[0]; }
  Vec2 vec2() const { return {v[0], v[1]}; }
  Vec3 vec3() const { return {v[0], v[1], v[2]}; }
  Color color() const { return {v[0], v[1], v[2], n >= 4 ? v[3] : 1.0}; }
  PathPtr path() const { auto p = std::get_if<PathPtr>(&obj); return p ? *p : nullptr; }
  TextPtr text() const { auto p = std::get_if<TextPtr>(&obj); return p ? *p : nullptr; }
  MarkerPtr marker() const { auto p = std::get_if<MarkerPtr>(&obj); return p ? *p : nullptr; }
  GradientPtr gradient() const { auto p = std::get_if<GradientPtr>(&obj); return p ? *p : nullptr; }
  BlobPtr blob() const { auto p = std::get_if<BlobPtr>(&obj); return p ? *p : nullptr; }
  bool numeric() const { return n > 0; }
  /// Compares payloads by content, not by pointer.
  bool operator==(const Value& o) const;
};

}  // namespace aa
