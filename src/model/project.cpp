#include "model/project.h"

#include <set>

namespace aa {

const char* blendModeName(BlendMode m) {
  switch (m) {
    case BlendMode::Normal: return "Normal";
    case BlendMode::Dissolve: return "Dissolve";
    case BlendMode::DancingDissolve: return "Dancing Dissolve";
    case BlendMode::Darken: return "Darken";
    case BlendMode::Multiply: return "Multiply";
    case BlendMode::ColorBurn: return "Color Burn";
    case BlendMode::ClassicColorBurn: return "Classic Color Burn";
    case BlendMode::LinearBurn: return "Linear Burn";
    case BlendMode::DarkerColor: return "Darker Color";
    case BlendMode::Add: return "Add";
    case BlendMode::Lighten: return "Lighten";
    case BlendMode::Screen: return "Screen";
    case BlendMode::ColorDodge: return "Color Dodge";
    case BlendMode::ClassicColorDodge: return "Classic Color Dodge";
    case BlendMode::LinearDodge: return "Linear Dodge";
    case BlendMode::LighterColor: return "Lighter Color";
    case BlendMode::Overlay: return "Overlay";
    case BlendMode::SoftLight: return "Soft Light";
    case BlendMode::HardLight: return "Hard Light";
    case BlendMode::LinearLight: return "Linear Light";
    case BlendMode::VividLight: return "Vivid Light";
    case BlendMode::PinLight: return "Pin Light";
    case BlendMode::HardMix: return "Hard Mix";
    case BlendMode::Difference: return "Difference";
    case BlendMode::ClassicDifference: return "Classic Difference";
    case BlendMode::Exclusion: return "Exclusion";
    case BlendMode::Subtract: return "Subtract";
    case BlendMode::Divide: return "Divide";
    case BlendMode::Hue: return "Hue";
    case BlendMode::Saturation: return "Saturation";
    case BlendMode::Color: return "Color";
    case BlendMode::Luminosity: return "Luminosity";
    case BlendMode::StencilAlpha: return "Stencil Alpha";
    case BlendMode::StencilLuma: return "Stencil Luma";
    case BlendMode::SilhouetteAlpha: return "Silhouette Alpha";
    case BlendMode::SilhouetteLuma: return "Silhouette Luma";
    case BlendMode::AlphaAdd: return "Alpha Add";
    case BlendMode::LuminescentPremul: return "Luminescent Premul";
  }
  return "Normal";
}

const std::vector<BlendMode>& blendModeMenu() {
  using B = BlendMode;
  static const std::vector<B> menu = {
      B::Normal, B::Dissolve, B::DancingDissolve,
      B::Darken, B::Multiply, B::ColorBurn, B::ClassicColorBurn, B::LinearBurn, B::DarkerColor,
      B::Add, B::Lighten, B::Screen, B::ColorDodge, B::ClassicColorDodge, B::LinearDodge, B::LighterColor,
      B::Overlay, B::SoftLight, B::HardLight, B::LinearLight, B::VividLight, B::PinLight, B::HardMix,
      B::Difference, B::ClassicDifference, B::Exclusion, B::Subtract, B::Divide,
      B::Hue, B::Saturation, B::Color, B::Luminosity,
      B::StencilAlpha, B::StencilLuma, B::SilhouetteAlpha, B::SilhouetteLuma, B::AlphaAdd, B::LuminescentPremul};
  return menu;
}

Layer::Layer() : props(std::make_unique<PropertyGroup>("ADBE AV Layer")) {}

Layer::Layer(const Layer& o)
    : id(o.id), name(o.name), kind(o.kind), source(o.source), startTime(o.startTime), inPoint(o.inPoint),
      outPoint(o.outPoint), stretch(o.stretch), visible(o.visible), audible(o.audible), solo(o.solo), locked(o.locked),
      shy(o.shy), collapse(o.collapse), effectsOn(o.effectsOn), motionBlur(o.motionBlur), adjustment(o.adjustment),
      threeD(o.threeD), guide(o.guide), isNull(o.isNull), preserveTransparency(o.preserveTransparency),
      timeRemap(o.timeRemap), environment(o.environment), threeDPerChar(o.threeDPerChar), quality(o.quality),
      bicubic(o.bicubic), frameBlend(o.frameBlend), autoOrient(o.autoOrient), blend(o.blend), matte(o.matte),
      matteLayer(o.matteLayer), parent(o.parent), label(o.label), comment(o.comment), lightType(o.lightType),
      lightSource(o.lightSource), props(o.props ? o.props->cloneGroup() : nullptr), raw(o.raw) {}

const Layer* Comp::layer(LayerId id) const {
  int i = indexOf(id);
  return i < 0 ? nullptr : layers[size_t(i)].get();
}
int Comp::indexOf(LayerId id) const {
  for (size_t i = 0; i < layers.size(); ++i)
    if (layers[i]->id == id) return int(i);
  return -1;
}

ItemPtr Project::item(ItemId id) const {
  auto it = items.find(id);
  return it == items.end() ? nullptr : it->second;
}
CompPtr Project::comp(ItemId id) const { return std::dynamic_pointer_cast<const Comp>(item(id)); }
FootagePtr Project::footage(ItemId id) const { return std::dynamic_pointer_cast<const Footage>(item(id)); }

std::vector<ItemId> Project::childrenOf(ItemId folder) const {
  std::vector<ItemId> r;
  for (ItemId id : order)
    if (auto it = item(id); it && it->parent == folder) r.push_back(id);
  return r;
}

std::string Project::layerName(const Layer& l) const {
  if (!l.name.empty()) return l.name;
  if (auto it = item(l.source)) return it->name;
  if (l.kind == LayerKind::Text) {
    if (auto* g = l.text())
      if (auto* p = g->prop("ADBE Text Document"))
        if (auto t = (p->keys.empty() ? p->value : p->keys[0].value).text(); t && !t->text.empty()) {
          std::string s = utf32ToUtf8(t->text.substr(0, 60));
          for (char& c : s)
            if (c == '\r' || c == '\n' || c == '\x03') c = ' ';
          return s;
        }
    return "Text";
  }
  switch (l.kind) {
    case LayerKind::Shape: return "Shape Layer";
    case LayerKind::Camera: return "Camera";
    case LayerKind::Light: return "Light";
    default: return "Missing";
  }
}

Project::SourceInfo Project::sourceInfo(const Comp& c, const Layer& l) const {
  if (l.kind == LayerKind::Footage && l.source) {
    if (auto f = footage(l.source)) return {f->width, f->height, f->par, f->duration, f->effectiveFps()};
    if (auto k = comp(l.source)) return {k->width, k->height, k->par, k->duration, k->fps};
  }
  return {c.width, c.height, c.par, 0, 0};
}

// --- ProjectEditor ---

ProjectEditor::ProjectEditor(const Project& base) : p_(base) {}

Item& ProjectEditor::item(ItemId id) {
  auto& slot = own_[id];
  if (!slot) {
    auto it = p_.items.find(id);
    if (it == p_.items.end()) throw std::out_of_range("no such project item");
    slot = it->second->clone();
    it->second = slot;
  }
  return *slot;
}
Comp& ProjectEditor::comp(ItemId id) { return dynamic_cast<Comp&>(item(id)); }
Footage& ProjectEditor::footage(ItemId id) { return dynamic_cast<Footage&>(item(id)); }

Layer& ProjectEditor::layer(ItemId compId, LayerId id) {
  auto& slot = layers_[{compId, id}];
  if (!slot) {
    Comp& c = comp(compId);
    int i = c.indexOf(id);
    if (i < 0) throw std::out_of_range("no such layer");
    slot = std::make_shared<Layer>(*c.layers[size_t(i)]);
    c.layers[size_t(i)] = slot;
  }
  return *slot;
}

ItemId ProjectEditor::addItem(std::shared_ptr<Item> it, ItemId parent) {
  if (it->id == 0 || p_.items.count(it->id)) it->id = newId();
  p_.nextId = std::max(p_.nextId, it->id + 1);
  it->parent = parent;
  ItemId id = it->id;
  own_[id] = it;
  p_.items[id] = std::move(it);
  p_.order.push_back(id);
  return id;
}

void ProjectEditor::removeItem(ItemId id) {
  std::set<ItemId> gone{id};
  for (bool grew = true; grew;) {
    grew = false;
    for (auto& [k, v] : p_.items)
      if (gone.count(v->parent) && gone.insert(k).second) grew = true;
  }
  std::vector<std::pair<ItemId, LayerId>> users;
  for (auto& [k, v] : p_.items) {
    if (gone.count(k)) continue;
    if (auto c = std::dynamic_pointer_cast<const Comp>(v))
      for (auto& l : c->layers)
        if (l->source && gone.count(l->source)) users.push_back({k, l->id});
  }
  for (auto& [c, l] : users) removeLayer(c, l);
  for (ItemId g : gone) {
    p_.items.erase(g);
    own_.erase(g);
  }
  std::erase_if(p_.order, [&](ItemId i) { return gone.count(i) > 0; });
  std::erase_if(p_.renderQueue, [&](const RenderItem& r) { return gone.count(r.comp) > 0; });
  if (gone.count(p_.activeComp)) p_.activeComp = 0;
}

Layer& ProjectEditor::addLayer(ItemId compId, std::unique_ptr<Layer> l, int index) {
  Comp& c = comp(compId);
  if (l->id == 0) l->id = newId();
  p_.nextId = std::max(p_.nextId, l->id + 1);
  std::shared_ptr<Layer> s = std::move(l);
  layers_[{compId, s->id}] = s;
  c.layers.insert(c.layers.begin() + clamp(index, 0, int(c.layers.size())), s);
  return *s;
}

void ProjectEditor::removeLayer(ItemId compId, LayerId id) {
  Comp& c = comp(compId);
  int i = c.indexOf(id);
  if (i < 0) return;
  c.layers.erase(c.layers.begin() + i);
  layers_.erase({compId, id});
  std::vector<LayerId> refs;
  for (auto& l : c.layers)
    if (l->parent == id || l->matteLayer == id || l->lightSource == id) refs.push_back(l->id);
  for (LayerId r : refs) {
    Layer& l = layer(compId, r);
    if (l.parent == id) l.parent = 0;
    if (l.lightSource == id) l.lightSource = 0;
    if (l.matteLayer == id) { l.matteLayer = 0; l.matte = MatteType::None; }
  }
}

void ProjectEditor::moveLayer(ItemId compId, LayerId id, int to) {
  Comp& c = comp(compId);
  int i = c.indexOf(id);
  if (i < 0) return;
  LayerPtr l = c.layers[size_t(i)];
  c.layers.erase(c.layers.begin() + i);
  c.layers.insert(c.layers.begin() + clamp(to, 0, int(c.layers.size())), l);
}

LayerId ProjectEditor::duplicateLayer(ItemId compId, LayerId id) {
  Comp& c = comp(compId);
  int i = c.indexOf(id);
  if (i < 0) return 0;
  auto copy = std::make_unique<Layer>(*c.layers[size_t(i)]);
  copy->id = 0;
  copy->raw = nullptr;  // the raw record names the original layer
  copy->props->renewIds();
  return addLayer(compId, std::move(copy), i).id;
}

ProjectPtr ProjectEditor::finish() {
  own_.clear();
  layers_.clear();
  return std::make_shared<const Project>(std::move(p_));
}

}  // namespace aa
