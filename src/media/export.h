// Writing movies, image sequences and sound.
#pragma once
#include <functional>
#include <memory>
#include <string>
#include <vector>

#include "core/image.h"
#include "media/audio.h"
#include "model/project.h"

namespace aa {
class Renderer;
}

namespace aa::media {

struct Format {
  std::string name;              // what OutputModule::format holds: "H.264", "QuickTime ProRes 4444", "PNG Sequence"
  std::string extension;         // without the dot
  bool video = true, audio = true, alpha = false, sequence = false;
  std::vector<int> depths{8};    // bits per channel on offer
};
/// Formats this machine's FFmpeg can write.
const std::vector<Format>& formats();
const Format* findFormat(const std::string& name);

/// One output file (or sequence). Not thread-safe. Errors are std::runtime_error with a readable reason.
class Writer {
 public:
  Writer(const OutputModule& m, int width, int height, double fps, double par, bool withAudio);
  ~Writer();
  void addFrame(const Image& im);         // any alpha mode; background already painted in when the format has no alpha
  void addAudio(const AudioBuffer& a);
  void finish();                          // must be called; the destructor deletes an unfinished file

 private:
  struct Impl;
  std::unique_ptr<Impl> impl_;
};

/// Renders a queue item to all its outputs. `progress(done, total)` returning false stops it (status Stopped).
/// Frames are rendered on several threads and written in order.
RenderItem::Status exportItem(Renderer& r, const RenderItem& item, const std::function<bool(int, int)>& progress,
                              std::string* error = nullptr);

}  // namespace aa::media
