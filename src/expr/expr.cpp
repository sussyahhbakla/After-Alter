#include "expr/expr.h"

namespace aa::expr {

Result evaluate(Evaluator&, const Comp&, const Layer&, const Property&, double, const Value& pre, const TextSelector*) {
  return {pre, "Expressions are not available in this build", 0};
}
Result check(const std::string&) { return {}; }
const std::vector<std::pair<std::string, std::string>>& languageMenu() {
  static const std::vector<std::pair<std::string, std::string>> m;
  return m;
}
std::string pathTo(const Project&, const Comp&, const Layer&, const Property&, const Layer&) { return {}; }

}  // namespace aa::expr
