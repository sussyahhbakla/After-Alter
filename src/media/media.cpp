#include "media/media.h"

#include "core/png.h"

namespace aa::media {

Info probe(const std::string&) { return {"Not implemented"}; }
std::shared_ptr<Footage> import(const std::string&, bool) { return nullptr; }
bool findSequence(const std::string&, std::string&, int&, int&) { return false; }
ImagePtr frame(const Footage&, double) { return nullptr; }
AudioBuffer audio(const Footage&, double, double duration, int rate) { return AudioBuffer::silence(size_t(duration * rate), rate); }
std::vector<std::string> channelNames(const Footage&, double) { return {}; }
Plane channel(const Footage&, double, const std::string&) { return {}; }
std::vector<std::pair<std::string, std::string>> metadata(const Footage&, double) { return {}; }
void setFrameCacheLimit(size_t) {}
void forgetFiles() {}

}  // namespace aa::media
