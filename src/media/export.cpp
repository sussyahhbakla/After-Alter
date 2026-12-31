#include "media/export.h"

#include <stdexcept>

namespace aa::media {

const std::vector<Format>& formats() {
  static const std::vector<Format> f;
  return f;
}
const Format* findFormat(const std::string& name) {
  for (auto& f : formats())
    if (f.name == name) return &f;
  return nullptr;
}
struct Writer::Impl {};
Writer::Writer(const OutputModule&, int, int, double, double, bool) { throw std::runtime_error("Export is not implemented"); }
Writer::~Writer() = default;
void Writer::addFrame(const Image&) {}
void Writer::addAudio(const AudioBuffer&) {}
void Writer::finish() {}
RenderItem::Status exportItem(Renderer&, const RenderItem&, const std::function<bool(int, int)>&, std::string* error) {
  if (error) *error = "Export is not implemented";
  return RenderItem::Status::Failed;
}

}  // namespace aa::media
