// Property values as the viewer sees them: keyframes first, then the expression.
#pragma once
#include <functional>
#include <memory>
#include <string>
#include <vector>

#include "core/image.h"
#include "model/project.h"

namespace aa {

struct ExpressionError {
  ItemId comp = 0;
  LayerId layer = 0;
  uint64_t property = 0;   // uid
  std::string message;
  int line = 0;
};

/// One per project snapshot. Safe to use from many threads at once; expression results are remembered per time.
class Evaluator {
 public:
  explicit Evaluator(ProjectPtr p);
  ~Evaluator();
  Evaluator(const Evaluator&) = delete;
  Evaluator& operator=(const Evaluator&) = delete;

  const Project& project() const { return *project_; }
  const ProjectPtr& projectPtr() const { return project_; }

  /// The value at a comp time, expression included. A failing expression gives the keyframed value and is recorded
  /// in errors(). `p` must belong to `l`, and `l` to `c`.
  Value value(const Comp& c, const Layer& l, const Property& p, double compTime);
  /// The same without the expression, as expressions themselves see it in `value`.
  static Value preExpression(const Layer& l, const Property& p, double compTime) { return p.valueAt(l.toLayerTime(compTime)); }
  /// False when the property is the same at every time.
  static bool varies(const Property& p) { return p.animated() || p.hasExpression(); }

  // Shortcuts by match name inside a group; `fallback` when the property is absent.
  double num(const Comp& c, const Layer& l, const PropertyGroup* g, std::string_view match, double compTime, double fallback = 0);
  Value get(const Comp& c, const Layer& l, const PropertyGroup* g, std::string_view match, double compTime, Value fallback = {});

  std::vector<ExpressionError> errors() const;

  /// Lets expressions look at pixels (sampleImage). Set once by the renderer before anything is evaluated; empty when
  /// values are read without one. Gives a layer at full resolution in its own space, with or without its effects.
  using ImageSource = std::function<ImagePtr(const Comp&, const Layer&, double compTime, bool withEffects)>;
  void setImageSource(ImageSource f) { images_ = std::move(f); }
  const ImageSource& imageSource() const { return images_; }

 private:
  ProjectPtr project_;
  ImageSource images_;
  struct Impl;
  std::unique_ptr<Impl> impl_;
};

/// sourceRectAtTime: a layer's content in layer space. Text and shapes measure their ink, with `includeExtents`
/// strokes and paragraph boxes count too; everything else is its source's size.
RectD contentRect(Evaluator& ev, const Comp& c, const Layer& l, double compTime, bool includeExtents = false);

}  // namespace aa
