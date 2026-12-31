// Expressions: JavaScript with After Effects' object model.
#pragma once
#include <string>

#include "model/project.h"

namespace aa {
class Evaluator;
namespace expr {

struct Result {
  Value value;
  std::string error;  // empty = fine
  int line = 0;       // 1-based line of the error, 0 when unknown
};

/// For expression selectors of text animators, which run once per character, word or line.
struct TextSelector {
  int index = 1, total = 1;  // textIndex, textTotal
  Value selectorValue;       // what the selectors above this one arrived at, in percent, one entry per dimension
};

/// Runs p's expression at a comp time. `pre` is the keyframed value (what `value` means in the expression). The
/// result has the property's own type. Thread-safe; other properties are read through `ev`.
Result evaluate(Evaluator& ev, const Comp& c, const Layer& l, const Property& p, double compTime, const Value& pre,
                const TextSelector* text = nullptr);

/// Checks the syntax only.
Result check(const std::string& source);

/// Text for the language menu of the expression editor: (submenu, snippet) pairs.
const std::vector<std::pair<std::string, std::string>>& languageMenu();

/// The expression path of a property as the pick whip writes it, relative to the layer `from` in the same comp:
/// `thisComp.layer("Null 1").transform.position`.
std::string pathTo(const Project& p, const Comp& c, const Layer& target, const Property& prop, const Layer& from);

}  // namespace expr
}  // namespace aa
