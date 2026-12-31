// Turns a comp and a time into pixels, and a comp and a time range into sound.
#pragma once
#include <functional>
#include <memory>
#include <optional>

#include "core/image.h"
#include "media/audio.h"
#include "render/evaluator.h"

namespace aa {

struct RenderOptions {
  int downsample = 1;            // 1 full, 2 half, 3 third, 4 quarter...
  int bpc = 0;                   // 8, 16, 32; 0 = the project's setting
  bool effects = true;
  bool motionBlur = true;        // honour the comp's and layers' motion blur switches
  bool frameBlending = true;     // likewise
  bool guideLayers = false;      // shown in the comp panel, left out of exports
  bool draft = false;            // every layer at draft quality, no lights, shadows or depth of field
  LayerId onlyLayer = 0;         // render just this layer, as if soloed
  std::optional<RectI> roi;      // full-resolution comp pixels worth rendering
  std::function<bool()> cancelled;
};

/// Thrown when RenderOptions::cancelled returned true.
struct RenderCancelled {};

struct CacheStats { size_t bytes = 0, limit = 0; int hits = 0, misses = 0; };

/// Keeps layers and effect results between frames. Everything cached is keyed by content, so one Renderer can serve
/// every version of a project the user goes through while editing. Safe to use from several threads at once.
class Renderer {
 public:
  explicit Renderer(size_t cacheBytes = size_t(2) << 30);
  ~Renderer();
  Renderer(const Renderer&) = delete;
  Renderer& operator=(const Renderer&) = delete;

  void setProject(ProjectPtr p);
  ProjectPtr project() const;
  /// Values of the current project; valid until the next setProject().
  std::shared_ptr<Evaluator> evaluator() const;

  /// One frame: premultiplied, comp-sized (divided by downsample, rounded up), transparent where nothing is drawn;
  /// the comp's background colour is not painted in. Throws RenderCancelled.
  ImagePtr renderComp(ItemId comp, double compTime, const RenderOptions& o = {});

  /// A layer by itself in its own space, for the Layer panel and as an effect's layer input.
  enum class Stage { Source, Masks, Effects };
  ImagePtr renderLayer(ItemId comp, LayerId layer, double compTime, Stage stage, const RenderOptions& o = {});

  /// The comp's sound, mixed to stereo.
  AudioBuffer renderAudio(ItemId comp, double start, double duration, int rate = 48000);

  /// Identifies the picture renderComp would return: equal keys mean equal frames. Lets the interface keep finished
  /// frames across edits that do not affect them.
  uint64_t frameKey(ItemId comp, double compTime, const RenderOptions& o = {});

  /// Bounds of a layer's content in layer space (sourceRectAtTime, selection outlines).
  RectD contentRect(ItemId comp, LayerId layer, double compTime, bool includeExtents = false);

  void clearCache();
  void setCacheLimit(size_t bytes);
  CacheStats cacheStats() const;

 private:
  struct Impl;
  std::unique_ptr<Impl> impl_;
};

}  // namespace aa
