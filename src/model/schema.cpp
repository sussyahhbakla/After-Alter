#include "model/schema.h"

#include <map>
#include <set>
#include <stdexcept>

#include "core/json.h"
#include "core/resources.h"
#include "fx/effect.h"

namespace aa::schema {
namespace {

PropType typeFrom(const std::string& s) {
  static const std::map<std::string, PropType> m = {
      {"none", PropType::None}, {"1d", PropType::OneD}, {"2d", PropType::TwoD}, {"2ds", PropType::TwoDSpatial},
      {"3d", PropType::ThreeD}, {"3ds", PropType::ThreeDSpatial}, {"color", PropType::Color},
      {"custom", PropType::Custom}, {"marker", PropType::Marker}, {"layer", PropType::LayerIndex},
      {"mask", PropType::MaskIndex}, {"path", PropType::Path}, {"text", PropType::Text},
      {"gradient", PropType::Gradient}};
  auto it = m.find(s);
  return it == m.end() ? PropType::OneD : it->second;
}
Unit unitFrom(const std::string& s) {
  if (s == "pixels") return Unit::Pixels;
  if (s == "percent") return Unit::Percent;
  if (s == "degrees") return Unit::Degrees;
  if (s == "seconds") return Unit::Seconds;
  if (s == "dB") return Unit::Decibels;
  return Unit::None;
}
Value valueFrom(const Json& j, PropType t) {
  int n = propTypeDims(t);
  Value v = Value::ofDims(n);
  if (j.isArray())
    for (int i = 0; i < n; ++i) v.v[size_t(i)] = j[i].num();
  else if (n > 0) v.v[0] = j.num();
  return v;
}

PropSpec parse(const Json& j) {
  PropSpec s;
  s.match = j["match"].str();
  s.name = j["name"].str();
  s.group = j["group"].boolean();
  s.since = j["since"].integer();
  if (s.group) {
    s.enabledByDefault = j["flags"].integer(1) & 1;
    return s;
  }
  s.type = typeFrom(j["type"].str());
  s.value = valueFrom(j["value"], s.type);
  if (s.type == PropType::Color && !j["value"]) s.value = Color{1, 1, 1, 1};
  if (s.type == PropType::Gradient) s.value = std::make_shared<const GradientData>(GradientData::blackToWhite());
  if (s.type == PropType::Path) s.value = std::make_shared<const PathData>();
  s.defaultValue = j["default"] ? valueFrom(j["default"], s.type) : s.value;
  if (j["min"]) s.min = j["min"].num();
  if (j["max"]) s.max = j["max"].num();
  s.sliderMin = s.min.value_or(0);
  s.sliderMax = s.max.value_or(100);
  if (j["slider"]) {
    s.hasSlider = true;
    s.sliderMin = j["slider"][0].num();
    s.sliderMax = j["slider"][1].num();
  }
  s.unit = unitFrom(j["unit"].str());
  for (auto& c : j["choices"].items()) s.choices.push_back(c.str());
  s.toggle = j["toggle"].boolean();
  s.integer = j["integer"].boolean();
  s.canVary = !j["fixed"].boolean();
  s.holdOnly = j["hold"].boolean();
  return s;
}

struct Tables {
  std::map<std::string, std::vector<PropSpec>, std::less<>> groups, layers;
  std::map<std::string, const PropSpec*, std::less<>> byMatch;
  Tables() {
    std::string err;
    Json j = Json::parse(resource("schema.json"), &err);
    if (!err.empty()) throw std::logic_error("data/schema.json: " + err);
    auto read = [](const Json& src, auto& dst) {
      for (auto& [k, v] : src.members()) {
        auto& list = dst[k];
        for (auto& e : v.items()) list.push_back(parse(e));
      }
    };
    read(j["groups"], groups);
    read(j["layers"], layers);
    for (auto& [k, v] : groups) for (auto& s : v) byMatch.emplace(s.match, &s);
    for (auto& [k, v] : layers) for (auto& s : v) byMatch.emplace(s.match, &s);
  }
};
const Tables& tables() {
  static const Tables t;
  return t;
}

bool indexedGroup(std::string_view m) {
  static const std::set<std::string_view> s = {
      "ADBE Mask Parade", "ADBE Effect Parade", "ADBE Text Animators", "ADBE Text Selectors", "ADBE Root Vectors Group",
      "ADBE Vectors Group", "ADBE Effect Mask Parade", "ADBE MTrackers", "ADBE Paint Group", "ADBE Vector Stroke Dashes"};
  return s.count(m) > 0;
}

/// Properties that exist only on request: dashes and text animator properties are added one by one.
bool optionalChild(std::string_view group) {
  return group == "ADBE Vector Stroke Dashes" || group == "ADBE Text Animator Properties";
}

void addMaskSettings(PropertyGroup& g) {
  auto add = [&](const char* match, PropType t, Value v) {
    if (g.prop(match)) return;
    auto& p = g.addProp(match, t, v);
    p.hidden = true;
    p.canVary = p.canSetExpression = false;
  };
  add(kMaskMode, PropType::OneD, 1.0);
  add(kMaskInverted, PropType::OneD, 0.0);
  add(kMaskLocked, PropType::OneD, 0.0);
  add(kMaskColor, PropType::Color, Color{1, 1, 0, 1});
  add(kMaskMotionBlur, PropType::OneD, 0.0);
  add(kMaskFeatherFalloff, PropType::OneD, 0.0);
}

const char* layerTable(LayerKind k) {
  switch (k) {
    case LayerKind::Text: return "text";
    case LayerKind::Shape: return "shape";
    case LayerKind::Camera: return "camera";
    case LayerKind::Light: return "light";
    default: return "av";
  }
}

void setBase(Property& p, const Value& v) {
  if (!p.modified()) p.value = v;
  p.defaultValue = v;
}

/// Defaults that depend on the layer and comp size.
void sizeDefaults(Layer& l, const Comp& c, double w, double h) {
  auto* t = l.transform();
  if (!t) return;
  double cx = c.width / 2.0, cy = c.height / 2.0;
  bool centred = l.kind == LayerKind::Footage || l.kind == LayerKind::Model3D;
  Vec3 anchor = centred ? Vec3{w / 2, h / 2, 0} : Vec3{};
  Vec3 pos{cx, cy, 0};
  if (l.kind == LayerKind::Camera) {
    double zoom = c.width * 50.0 / 36.0;  // the 50 mm preset
    anchor = {cx, cy, 0};
    pos = {cx, cy, -zoom};
  } else if (l.kind == LayerKind::Light) {
    anchor = {cx, cy, 0};
  }
  if (auto* p = t->prop("ADBE Anchor Point")) setBase(*p, anchor);
  if (auto* p = t->prop("ADBE Position")) setBase(*p, pos);
  if (auto* p = t->prop("ADBE Position_0")) setBase(*p, pos.x);
  if (auto* p = t->prop("ADBE Position_1")) setBase(*p, pos.y);
  if (auto* p = t->prop("ADBE Position_2")) setBase(*p, pos.z);
  if (auto* p = t->prop("ADBE Position")) p->arc.scale = {c.par, 1, 1};
}

}  // namespace

const std::vector<PropSpec>& children(std::string_view g) {
  static const std::vector<PropSpec> none;
  auto it = tables().groups.find(g);
  return it == tables().groups.end() ? none : it->second;
}
const std::vector<PropSpec>& layerGroups(LayerKind k) { return tables().layers.find(layerTable(k))->second; }
const PropSpec* find(std::string_view match) {
  auto it = tables().byMatch.find(match);
  return it == tables().byMatch.end() ? nullptr : it->second;
}

void describe(Property& p, const PropSpec& s) {
  p.defaultValue = s.defaultValue;
  p.minValue = s.min;
  p.maxValue = s.max;
  p.unit = s.unit;
  p.choices = s.choices;
  p.toggle = s.toggle;
  p.integer = s.integer;
  p.canVary = s.canVary;
  if (!s.canVary || propTypeDims(p.type) == 0) p.canSetExpression = p.type == PropType::Path || p.type == PropType::Text;
}

std::unique_ptr<PropertyBase> make(const PropSpec& s) {
  if (!s.group) {
    auto p = std::make_unique<Property>(s.match, s.type, s.value, s.name);
    describe(*p, s);
    return p;
  }
  auto g = std::make_unique<PropertyGroup>(s.match, s.name, indexedGroup(s.match) ? GroupKind::Indexed : GroupKind::Named);
  g->enabled = s.enabledByDefault;
  complete(*g);
  return g;
}
std::unique_ptr<PropertyBase> make(std::string_view match) {
  auto* s = find(match);
  if (s) return make(*s);
  if (!children(match).empty() || indexedGroup(match)) {
    PropSpec g;
    g.match = match;
    g.name = displayNameFor(match);
    g.group = true;
    return make(g);
  }
  throw std::out_of_range("no such property: " + std::string(match));
}

void complete(PropertyGroup& g) {
  if (g.effect) return;  // effects are completed from their own definition
  if (indexedGroup(g.matchName)) g.kind = GroupKind::Indexed;
  auto& specs = children(g.matchName);
  if (!specs.empty() && !optionalChild(g.matchName)) {
    int at = 0;
    for (auto& s : specs) {
      int have = -1;
      for (int i = at; i < g.size(); ++i)
        if (g.at(i)->matchName == s.match) { have = i; break; }
      if (have < 0) g.add(make(s), at);
      else g.move(have, at);
      auto* p = g.at(at);
      if (p->name.empty()) p->name = s.name;
      if (auto* q = p->asProperty()) describe(*q, s);
      ++at;
    }
  } else {
    for (auto& k : g)
      if (auto* q = k->asProperty())
        for (auto& s : specs)
          if (s.match == q->matchName) describe(*q, s);
  }
  if (g.matchName == "ADBE Mask Atom") addMaskSettings(g);
  for (auto& k : g)
    if (auto* sub = k->asGroup()) complete(*sub);
}

void complete(Layer& l, const Project& p, const Comp& c) {
  int at = 0;
  for (auto& s : layerGroups(l.kind)) {
    int have = -1;
    for (int i = at; i < l.props->size(); ++i)
      if (l.props->at(i)->matchName == s.match) { have = i; break; }
    if (have < 0) l.props->add(make(s), at);
    else l.props->move(have, at);
    auto* q = l.props->at(at++);
    if (q->name.empty()) q->name = s.name;
    if (auto* g = q->asGroup()) complete(*g);
    else describe(*q->asProperty(), s);
  }
  auto size = p.sourceInfo(c, l);
  sizeDefaults(l, c, size.width, size.height);
}

std::unique_ptr<Layer> newLayer(LayerKind kind, const Comp& c, std::string name) {
  auto l = std::make_unique<Layer>();
  l->kind = kind;
  l->name = std::move(name);
  l->outPoint = c.duration;
  if (kind == LayerKind::Camera) { l->threeD = true; l->autoOrient = AutoOrient::TowardsPointOfInterest; l->label = 4; }
  if (kind == LayerKind::Light) { l->threeD = true; l->autoOrient = AutoOrient::TowardsPointOfInterest; l->label = 6; }
  if (kind == LayerKind::Shape) l->label = 8;
  if (kind == LayerKind::Text) l->label = 2;
  for (auto& s : layerGroups(kind)) l->props->add(make(s));
  sizeDefaults(*l, c, c.width, c.height);
  if (kind == LayerKind::Camera)
    if (auto* z = l->cameraOptions()->prop("ADBE Camera Zoom")) z->value = c.width * 50.0 / 36.0;
  return l;
}

std::unique_ptr<Layer> newFootageLayer(const Project& p, const Comp& c, ItemId item) {
  auto l = newLayer(LayerKind::Footage, c);
  l->source = item;
  auto s = p.sourceInfo(c, *l);
  if (s.duration > 0) l->outPoint = s.duration;
  sizeDefaults(*l, c, s.width, s.height);
  if (auto it = p.item(item)) l->label = it->label ? it->label : 1;
  return l;
}

std::unique_ptr<Layer> newTextLayer(const Comp& c, TextPtr text) {
  auto l = newLayer(LayerKind::Text, c);
  if (auto* p = l->text()->prop("ADBE Text Document")) p->value = p->defaultValue = std::move(text);
  return l;
}

std::unique_ptr<PropertyGroup> newMask(PathPtr path, int number) {
  auto base = make("ADBE Mask Atom");
  auto g = std::unique_ptr<PropertyGroup>(base.release()->asGroup());
  g->name = "Mask " + std::to_string(number);
  if (auto* p = g->prop("ADBE Mask Shape")) p->value = std::move(path);
  return g;
}

const std::vector<std::pair<std::string, std::string>>& shapeItemMenu() {
  static const std::vector<std::pair<std::string, std::string>> m = {
      {"ADBE Vector Group", "Group (empty)"}, {"", ""},
      {"ADBE Vector Shape - Rect", "Rectangle"}, {"ADBE Vector Shape - Ellipse", "Ellipse"},
      {"ADBE Vector Shape - Star", "Polystar"}, {"ADBE Vector Shape - Group", "Path"}, {"", ""},
      {"ADBE Vector Graphic - Fill", "Fill"}, {"ADBE Vector Graphic - Stroke", "Stroke"},
      {"ADBE Vector Graphic - G-Fill", "Gradient Fill"}, {"ADBE Vector Graphic - G-Stroke", "Gradient Stroke"}, {"", ""},
      {"ADBE Vector Filter - Merge", "Merge Paths"}, {"ADBE Vector Filter - Offset", "Offset Paths"},
      {"ADBE Vector Filter - PB", "Pucker & Bloat"}, {"ADBE Vector Filter - Repeater", "Repeater"},
      {"ADBE Vector Filter - RC", "Round Corners"}, {"ADBE Vector Filter - Trim", "Trim Paths"},
      {"ADBE Vector Filter - Twist", "Twist"}, {"ADBE Vector Filter - Roughen", "Wiggle Paths"},
      {"ADBE Vector Filter - Wiggler", "Wiggle Transform"}, {"ADBE Vector Filter - Zigzag", "Zig Zag"}};
  return m;
}

std::unique_ptr<PropertyGroup> newShapeItem(std::string_view match, std::string name) {
  auto base = make(match);
  if (!base->isGroup()) throw std::out_of_range("not a shape item: " + std::string(match));
  auto g = std::unique_ptr<PropertyGroup>(base.release()->asGroup());
  g->name = std::move(name);
  if (g->name.empty()) {
    for (auto& [m, label] : shapeItemMenu())
      if (m == match) g->name = label;
    if (match == "ADBE Vector Group") g->name = "Group";
  }
  return g;
}

std::unique_ptr<PropertyGroup> newTextAnimator(std::string_view propertyMatch, int number) {
  auto base = make("ADBE Text Animator");
  auto g = std::unique_ptr<PropertyGroup>(base.release()->asGroup());
  g->name = "Animator " + std::to_string(number);
  auto sel = make("ADBE Text Selector");
  sel->name = "Range Selector 1";
  g->group("ADBE Text Selectors")->add(std::move(sel));
  if (!propertyMatch.empty())
    for (auto& s : children("ADBE Text Animator Properties"))
      if (s.match == propertyMatch) g->group("ADBE Text Animator Properties")->add(make(s));
  return g;
}

}  // namespace aa::schema
