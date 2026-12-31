// Text layers: fonts, layout, paragraph styles, animators and text on a path.
#pragma once
#include "render/drawing.h"
#include "render/evaluator.h"

namespace aa::text {

// --- Fonts ---

struct FontInfo {
  std::string postscript, family, style;
  std::string file;
  int face = 0;            // index in the file, with FreeType's named-instance bits
  bool variable = false;
  int weight = 400;
  bool italic = false;
};
/// Every installed font, sorted by family then weight. Scanned once; refreshFonts() looks again.
const std::vector<FontInfo>& fonts();
void refreshFonts();
/// The installed font for a style, or the closest substitute (`exact` tells which).
const FontInfo& resolveFont(const CharStyle& s, bool* exact = nullptr);

// --- Text layers ---

/// The layer's text at a time, animators included, in layer space.
Drawing build(Evaluator& ev, const Comp& c, const Layer& l, double compTime);

/// With "Enable Per-character 3D" each character is a plane of its own: `matrix` maps the drawing to layer space.
struct Piece { Drawing drawing; Mat4 matrix; };
std::vector<Piece> build3D(Evaluator& ev, const Comp& c, const Layer& l, double compTime);

/// sourceRectAtTime for text.
RectD sourceRect(Evaluator& ev, const Comp& c, const Layer& l, double compTime, bool includeExtents);

// --- Layout, for the text editor and for text effects (Path Text, Numbers, Timecode) ---

struct Glyph {
  int index = 0;           // position in the document's text (code points)
  int length = 1;          // code points covered (ligatures)
  int line = 0;
  Vec2 pos;                // pen position on the baseline, layer space
  double advance = 0;
  double ascent = 0, descent = 0;  // of this character's font at its size, both positive
  Outline outline;         // relative to pos, baseline-aligned, scaled
  const CharStyle* style = nullptr;
  bool space = false;
};
struct Layout {
  std::shared_ptr<const TextDocument> doc;  // keeps the styles alive
  std::vector<Glyph> glyphs;
  struct Line { double baseline = 0, left = 0, right = 0, ascent = 0, descent = 0; int first = 0, last = 0; };  // glyph range [first, last)
  std::vector<Line> lines;
  RectD bounds;            // ink
};
Layout layout(TextPtr doc);
/// A one-style shortcut for effects.
Layout layout(const std::string& utf8, const CharStyle& style, Justify justify = Justify::Left);
/// Caret geometry for editing: the insertion point before character `index`.
struct Caret { Vec2 top, bottom; int line = 0; };
Caret caretAt(const Layout& l, int index);
int indexAt(const Layout& l, Vec2 layerPoint);

/// Glyphs as filled and stroked items according to their styles.
Drawing toDrawing(const Layout& l);

}  // namespace aa::text
