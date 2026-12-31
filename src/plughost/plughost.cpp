#include "plughost/plughost.h"

namespace aa::plughost {

bool available(std::string* why) {
  if (why) *why = "Plug-in hosting is not implemented";
  return false;
}
std::vector<std::string> defaultFolders() { return {}; }
std::vector<Plugin> scan(const std::vector<std::string>&) { return {}; }
std::vector<Plugin> registerAll(const std::vector<std::string>&) { return {}; }
void shutdown() {}

}  // namespace aa::plughost
