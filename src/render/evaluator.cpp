#include "render/evaluator.h"

#include <mutex>
#include <unordered_map>

#include "expr/expr.h"
#include "shape/shape.h"
#include "text/text.h"

namespace aa {

struct Evaluator::Impl {
  struct Key {
    const Property* p;
    double t;
    bool operator==(const Key&) const = default;
  };
  struct Hash {
    size_t operator()(const Key& k) const { return std::hash<const void*>()(k.p) * 31 ^ std::hash<double>()(k.t); }
  };
  static constexpr int kShards = 32;
  struct Shard {
    std::mutex m;
    std::unordered_map<Key, Value, Hash> values;
  } shards[kShards];
  Shard& shard(const Key& k) { return shards[Hash()(k) % kShards]; }

  mutable std::mutex em;
  std::vector<ExpressionError> errors;
};

Evaluator::Evaluator(ProjectPtr p) : project_(std::move(p)), impl_(std::make_unique<Impl>()) {}
Evaluator::~Evaluator() = default;

Value Evaluator::value(const Comp& c, const Layer& l, const Property& p, double compTime) {
  Value pre = preExpression(l, p, compTime);
  if (!p.hasExpression()) return pre;
  Impl::Key key{&p, compTime};
  auto& s = impl_->shard(key);
  {
    std::lock_guard lock(s.m);
    if (auto it = s.values.find(key); it != s.values.end()) return it->second;
  }
  expr::Result r = expr::evaluate(*this, c, l, p, compTime, pre);
  if (!r.error.empty()) {
    r.value = pre;
    std::lock_guard lock(impl_->em);
    bool known = false;
    for (auto& e : impl_->errors) known |= e.property == p.uid && e.message == r.error;
    if (!known && impl_->errors.size() < 1000) impl_->errors.push_back({c.id, l.id, p.uid, r.error, r.line});
  }
  std::lock_guard lock(s.m);
  if (s.values.size() > 20000) s.values.clear();
  s.values.emplace(key, r.value);
  return r.value;
}

Value Evaluator::get(const Comp& c, const Layer& l, const PropertyGroup* g, std::string_view match, double t, Value fallback) {
  const Property* p = g ? g->prop(match) : nullptr;
  return p ? value(c, l, *p, t) : std::move(fallback);
}
double Evaluator::num(const Comp& c, const Layer& l, const PropertyGroup* g, std::string_view match, double t, double fallback) {
  const Property* p = g ? g->prop(match) : nullptr;
  return p ? value(c, l, *p, t).num() : fallback;
}

RectD contentRect(Evaluator& ev, const Comp& c, const Layer& l, double t, bool includeExtents) {
  if (l.kind == LayerKind::Text) return text::sourceRect(ev, c, l, t, includeExtents);
  if (l.kind == LayerKind::Shape) {
    RectD r = drawingBounds(shape::build(ev, c, l, t), includeExtents);
    return r.empty() ? RectD{} : r;
  }
  auto s = ev.project().sourceInfo(c, l);
  return {0, 0, double(s.width), double(s.height)};
}

std::vector<ExpressionError> Evaluator::errors() const {
  std::lock_guard lock(impl_->em);
  return impl_->errors;
}

}  // namespace aa
