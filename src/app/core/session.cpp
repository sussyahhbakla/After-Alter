#include "core/session.h"

#include <algorithm>

namespace aa::app {

namespace {
template <class T> bool contains(const std::vector<T>& v, const T& x) { return std::find(v.begin(), v.end(), x) != v.end(); }
template <class T> void pick(std::vector<T>& v, const T& x, Pick how) {
  bool had = contains(v, x);
  if (how == Pick::Replace) v = {x};
  else if (!had) v.push_back(x);
  else if (how == Pick::Toggle) std::erase(v, x);
  else { std::erase(v, x); v.push_back(x); }  // becomes the primary one
}
}  // namespace

bool Selection::hasLayer(LayerId id) const { return contains(layers, id); }
bool Selection::hasProp(uint64_t uid) const { return contains(props, uid); }
bool Selection::hasKey(const KeyRef& k) const { return contains(keys, k); }

Session::Session(Document& d, QObject* parent) : QObject(parent), doc_(d) {
  connect(&d, &Document::changed, this, &Session::onChanged);
  connect(&d, &Document::aboutToSave, this, [this](ProjectEditor& e) {
    e.project().activeComp = active_;
    for (auto& [id, t] : times_)
      if (auto c = e.project().comp(id); c && c->currentTime != t) e.comp(id).currentTime = t;
  });
}

void Session::onChanged(const Change& c) {
  if (c.newProject) {
    open_.clear(); items_.clear(); times_.clear(); remembered_.clear();
    sel_ = {};
    active_ = 0;
    if (auto k = c.after->comp(c.after->activeComp)) {
      open_ = {k->id};
      active_ = k->id;
    }
    Q_EMIT openCompsChanged();
    Q_EMIT activeCompChanged(active_);
    Q_EMIT timeChanged(time(), false);
    Q_EMIT itemSelectionChanged();
    Q_EMIT selectionChanged();
    return;
  }
  if (std::erase_if(items_, [&](ItemId id) { return !c.after->item(id); })) Q_EMIT itemSelectionChanged();
  if (std::erase_if(open_, [&](ItemId id) { return !c.after->comp(id); })) {
    Q_EMIT openCompsChanged();
    if (!contains(open_, active_)) {
      active_ = 0;
      sel_ = {};
      if (!open_.empty()) openComp(open_.back());
      else { Q_EMIT activeCompChanged(0); Q_EMIT selectionChanged(); }
    }
  }
  if (c.touches(active_)) {
    validateSelection();
    if (auto k = comp(); k && time() > k->duration) setTime(k->duration);
  }
}

void Session::validateSelection() {
  Selection s = sel_;
  auto c = comp();
  auto alive = [&](LayerId l) { return c && c->layer(l); };
  std::erase_if(s.layers, [&](LayerId l) { return !alive(l); });
  auto exists = [&](uint64_t uid) {
    for (LayerId l : s.layers)
      if (c->layer(l)->props->findUid(uid)) return true;
    return false;
  };
  std::erase_if(s.props, [&](uint64_t u) { return !exists(u); });
  std::erase_if(s.keys, [&](const KeyRef& k) {
    if (!alive(k.layer)) return true;
    auto* b = c->layer(k.layer)->props->findUid(k.property);
    auto* p = b ? b->asProperty() : nullptr;
    return !p || p->keyIndexAt(k.time) < 0;
  });
  if (s == sel_) return;
  sel_ = std::move(s);
  Q_EMIT selectionChanged();
}

void Session::openComp(ItemId id) {
  if (!doc_.project()->comp(id)) return;
  if (!contains(open_, id)) {
    open_.push_back(id);
    Q_EMIT openCompsChanged();
  }
  if (active_ == id) return;
  if (active_) remembered_[active_] = sel_;
  active_ = id;
  sel_ = remembered_[id];
  validateSelection();
  Q_EMIT activeCompChanged(id);
  Q_EMIT timeChanged(time(), false);
  Q_EMIT selectionChanged();
}
void Session::closeComp(ItemId id) {
  auto it = std::find(open_.begin(), open_.end(), id);
  if (it == open_.end()) return;
  size_t at = size_t(it - open_.begin());
  open_.erase(it);
  remembered_.erase(id);
  Q_EMIT openCompsChanged();
  if (active_ != id) return;
  active_ = 0;
  sel_ = {};
  if (!open_.empty()) openComp(open_[std::min(at, open_.size() - 1)]);
  else { Q_EMIT activeCompChanged(0); Q_EMIT selectionChanged(); }
}

double Session::timeOf(ItemId id) const {
  if (auto it = times_.find(id); it != times_.end()) return it->second;
  auto c = doc_.project()->comp(id);
  return c ? c->snap(c->currentTime) : 0;
}
void Session::setTime(double t, bool playing) {
  auto c = comp();
  if (!c) return;
  t = clamp(c->snap(t), 0.0, std::max(0.0, c->duration - c->frameDuration()));
  t = c->snap(t);
  if (t == time() && !playing) return;
  times_[active_] = t;
  Q_EMIT timeChanged(t, playing);
}
void Session::stepFrames(int n) {
  if (auto c = comp()) setTime(c->timeOf(int(std::lround(time() * c->fps)) + n));
}

void Session::select(Selection s) {
  // Properties and keys bring their layers along.
  if (auto c = comp()) {
    for (auto& k : s.keys)
      if (!s.hasLayer(k.layer) && c->layer(k.layer)) s.layers.insert(s.layers.begin(), k.layer);
  }
  if (s == sel_) return;
  sel_ = std::move(s);
  Q_EMIT selectionChanged();
}
void Session::pickLayer(LayerId id, Pick how) {
  Selection s = sel_;
  if (how == Pick::Replace) s = {};
  pick(s.layers, id, how);
  if (!s.hasLayer(id)) {  // toggled off: its properties go too
    auto* l = layer(id);
    std::erase_if(s.props, [&](uint64_t u) { return !l || l->props->findUid(u); });
    std::erase_if(s.keys, [&](const KeyRef& k) { return k.layer == id; });
  }
  select(std::move(s));
}
void Session::pickProp(LayerId id, uint64_t uid, Pick how) {
  Selection s = sel_;
  if (how == Pick::Replace) s = {};
  pick(s.props, uid, how);
  if (!s.hasLayer(id)) s.layers.push_back(id);
  select(std::move(s));
}
void Session::pickKey(const KeyRef& k, Pick how) {
  Selection s = sel_;
  if (how == Pick::Replace) s = {};
  pick(s.keys, k, how);
  if (!s.hasLayer(k.layer)) s.layers.push_back(k.layer);
  select(std::move(s));
}
std::vector<const Layer*> Session::layers() const {
  std::vector<const Layer*> r;
  if (auto c = comp())
    for (auto& l : c->layers)
      if (sel_.hasLayer(l->id)) r.push_back(l.get());
  return r;
}
void Session::selectItems(std::vector<ItemId> ids) {
  if (ids == items_) return;
  items_ = std::move(ids);
  Q_EMIT itemSelectionChanged();
}

const Layer* Session::layer(LayerId id) const { auto c = comp(); return c ? c->layer(id) : nullptr; }
const Layer* Session::layer(const PropRef& r) const { auto c = doc_.project()->comp(r.comp); return c ? c->layer(r.layer) : nullptr; }
const PropertyBase* Session::find(const PropRef& r) const { auto* l = layer(r); return l ? l->props->findUid(r.uid) : nullptr; }
const Property* Session::property(const PropRef& r) const { auto* b = find(r); return b ? b->asProperty() : nullptr; }
const PropertyGroup* Session::group(const PropRef& r) const { auto* b = find(r); return b ? b->asGroup() : nullptr; }

void Session::setTool(Tool t) {
  if (t == tool_) return;
  tool_ = t;
  Q_EMIT toolChanged(t);
}

}  // namespace aa::app
