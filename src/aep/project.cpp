#include <stdexcept>
#include "aep/chunk.h"
namespace aa::aep {
ProjectPtr loadProject(const std::string&) { throw std::runtime_error("Opening projects is not implemented"); }
ProjectPtr loadProject(const std::vector<uint8_t>&, const std::string&) { throw std::runtime_error("Opening projects is not implemented"); }
std::string locateFootage(const std::string&, const std::string&) { return {}; }
}
