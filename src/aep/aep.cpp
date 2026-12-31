#include "aep/aep.h"

#include <stdexcept>

namespace aa::aep {

ChunkPtr parse(const std::vector<uint8_t>&) { throw std::runtime_error("Opening projects is not implemented"); }
std::vector<uint8_t> serialize(const Chunk&) { return {}; }
ProjectPtr loadProject(const std::string&) { throw std::runtime_error("Opening projects is not implemented"); }
ProjectPtr loadProject(const std::vector<uint8_t>&, const std::string&) { throw std::runtime_error("Opening projects is not implemented"); }
void saveProject(const Project&, const std::string&) { throw std::runtime_error("Saving is not implemented"); }
std::vector<uint8_t> saveProject(const Project&) { throw std::runtime_error("Saving is not implemented"); }
Preset loadPreset(const std::string&) { throw std::runtime_error("Presets are not implemented"); }
std::vector<uint64_t> applyPreset(ProjectEditor&, ItemId, const std::vector<LayerId>&, const Preset&, double) { return {}; }
void savePreset(const Project&, const Comp&, const Layer&, const std::vector<uint64_t>&, const std::string&) {
  throw std::runtime_error("Presets are not implemented");
}
std::string locateFootage(const std::string&, const std::string&) { return {}; }

}  // namespace aa::aep
