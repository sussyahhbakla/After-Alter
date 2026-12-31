// Files from data/ compiled into the binary. Names are paths below data/, e.g. "effects/adobe.json".
#pragma once
#include <string>
#include <string_view>
#include <vector>

namespace aa {

/// Empty when there is no such file.
std::string_view resource(std::string_view name);
std::vector<std::string_view> resourceNames(std::string_view prefix = {});

}  // namespace aa
