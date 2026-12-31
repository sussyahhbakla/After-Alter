// A project as JSON, for debugging, tests and comparison with other AEP readers.
#pragma once
#include <optional>
#include <string>

#include "core/json.h"
#include "model/project.h"

namespace aa {

/// Everything, or one comp by name. With `values`, animated properties also show their keyframed value at that comp time.
Json dumpProject(const Project& p, const std::string& comp = {}, std::optional<double> values = {});
Json dumpProperty(const PropertyBase& p, std::optional<double> layerTime = {});
Json dumpValue(const Value& v);

}  // namespace aa
