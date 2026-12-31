#include "aep/aep.h"

#include <stdexcept>

namespace aa::aep {

void saveProject(const Project&, const std::string&) { throw std::runtime_error("Saving is not implemented"); }
std::vector<uint8_t> saveProject(const Project&) { throw std::runtime_error("Saving is not implemented"); }
Preset loadPreset(const std::string&) { throw std::runtime_error("Presets are not implemented"); }
std::vector<uint64_t> applyPreset(ProjectEditor&, ItemId, const std::vector<LayerId>&, const Preset&, double) { return {}; }
void savePreset(const Project&, const Comp&, const Layer&, const std::vector<uint64_t>&, const std::string&) {
  throw std::runtime_error("Presets are not implemented");
}

}  // namespace aa::aep
