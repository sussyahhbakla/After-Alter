#include "text/text.h"

namespace aa::text {

const std::vector<FontInfo>& fonts() {
  static const std::vector<FontInfo> f;
  return f;
}
void refreshFonts() {}
const FontInfo& resolveFont(const CharStyle&, bool* exact) {
  static const FontInfo f;
  if (exact) *exact = false;
  return f;
}
Drawing build(Evaluator&, const Comp&, const Layer&, double) { return {}; }
std::vector<Piece> build3D(Evaluator&, const Comp&, const Layer&, double) { return {}; }
RectD sourceRect(Evaluator&, const Comp&, const Layer&, double, bool) { return {}; }
Layout layout(TextPtr doc) { return {std::move(doc), {}, {}, {}}; }
Layout layout(const std::string&, const CharStyle&, Justify) { return {}; }
Caret caretAt(const Layout&, int) { return {}; }
int indexAt(const Layout&, Vec2) { return 0; }
Drawing toDrawing(const Layout&) { return {}; }

}  // namespace aa::text
