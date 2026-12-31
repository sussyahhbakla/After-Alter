#include "fx/effect.h"

#include <map>
#include <mutex>
#include <stdexcept>

#include "core/json.h"
#include "core/resources.h"

namespace aa::fx {
namespace {

struct Pending {
  RenderFn render;
  AudioFn audio;
  Status status = Status::Stub;
  std::string note;
  uint32_t traits = 0;
  std::vector<std::pair<std::string, std::function<BlobPtr(const Blob&, const Blob&, double)>>> blends;
  std::function<void(PropertyGroup&, int, double)> changed;
};
std::map<std::string, Pending, std::less<>>& pending() {
  static std::map<std::string, Pending, std::less<>> m;
  return m;
}

Unit unitFor(const std::string& s) {
  if (s == "pixels") return Unit::Pixels;
  if (s == "percent") return Unit::Percent;
  if (s == "degrees") return Unit::Degrees;
  if (s == "seconds") return Unit::Seconds;
  if (s == "Hz" || s == "hertz") return Unit::Hertz;
  if (s == "dB" || s == "decibels") return Unit::Decibels;
  if (s == "dpi") return Unit::Dpi;
  return Unit::None;
}

ParamDef parseParam(const Json& j, int index) {
  ParamDef p;
  p.index = index;
  p.matchName = j["match"].str();
  p.name = j["name"].str();
  p.label = j["label"].str();
  // Many checkboxes have a blank name and only a label; After Effects then shows the label everywhere.
  if (p.name.find_first_not_of(' ') == std::string::npos) p.name = p.label;
  p.type = ParamType(j["type"].integer(9));
  p.min = j["min"].num(-1e300);
  p.max = j["max"].num(1e300);
  p.sliderMin = j["smin"].num(std::max(p.min, 0.0));
  p.sliderMax = j["smax"].num(std::min(p.max, 100.0));
  p.precision = j["prec"].integer(p.type == ParamType::Slider ? 0 : 2);
  p.percent = j["percent"].boolean();
  p.unit = unitFor(j["unit"].str());
  if (p.type == ParamType::Angle) p.unit = Unit::Degrees;
  p.flags = uint32_t(j["flags"].num());
  p.uiFlags = uint32_t(j["ui"].num());
  for (auto& c : j["choices"].items()) p.choices.push_back(c.str());
  auto& d = j["def"];
  switch (p.type) {
    case ParamType::Color: p.def = Color{d[0].num(), d[1].num(), d[2].num(), d[3].num(1)}; break;
    case ParamType::Point: p.def = Vec2{d[0].num(0.5), d[1].num(0.5)}; break;
    case ParamType::Point3D: p.def = Vec3{d[0].num(0.5), d[1].num(0.5), d[2].num()}; break;
    case ParamType::Arbitrary: case ParamType::Custom: {
      auto& hex = j["blob"].str();
      auto b = std::make_shared<Blob>();
      auto nib = [](char c) { return c <= '9' ? c - '0' : (c | 32) - 'a' + 10; };
      for (size_t i = 0; i + 1 < hex.size(); i += 2) b->push_back(uint8_t(nib(hex[i]) << 4 | nib(hex[i + 1])));
      p.def = BlobPtr(b);
      break;
    }
    case ParamType::Layer: p.def = Vec2{d.isArray() ? d[0].num() : 0.0, 0}; break;
    default: p.def = d.isArray() ? d[0].num() : 0.0;
  }
  return p;
}

class Registry {
 public:
  Registry() {
    for (auto name : resourceNames("effects/")) {
      if (name.size() < 5 || name.substr(name.size() - 5) != ".json") continue;
      std::string err;
      Json j = Json::parse(resource(name), &err);
      if (!err.empty()) throw std::logic_error("data/" + std::string(name) + ": " + err);
      for (auto& e : j["effects"].items()) {
        auto d = std::make_unique<EffectDef>();
        d->matchName = e["match"].str();
        d->name = e["name"].str();
        d->category = e["category"].str();
        int i = 0;
        for (auto& p : e["params"].items()) d->params.push_back(parseParam(p, ++i));
        if (d->category.empty()) {
          d->status = Status::Full;  // a rig of controls: there is nothing to render
          d->traits = kStatic;
        }
        map_[d->matchName] = std::move(d);
      }
    }
    for (auto& [match, p] : pending()) {
      auto it = map_.find(match);
      if (it == map_.end()) {
        auto d = std::make_unique<EffectDef>();
        d->matchName = d->name = match;
        it = map_.emplace(match, std::move(d)).first;
      }
      EffectDef& d = *it->second;
      if (p.render) d.render = p.render;
      if (p.audio) d.audio = p.audio;
      if (p.render || p.audio) {
        d.status = p.status;
        d.note = p.note;
        d.traits = p.traits | (p.audio && !p.render ? uint32_t(kAudioOnly) : 0u);
      }
      if (p.changed) d.changed = p.changed;
      for (auto& [param, fn] : p.blends)
        for (auto& q : d.params)
          if (q.matchName == param) q.blend = fn;
    }
  }
  const EffectDef* find(std::string_view m) {
    std::lock_guard lock(mu_);
    auto it = map_.find(m);
    return it == map_.end() ? nullptr : it->second.get();
  }
  std::vector<const EffectDef*> all() {
    std::vector<const EffectDef*> r;
    {
      std::lock_guard lock(mu_);
      for (auto& [k, v] : map_) r.push_back(v.get());
    }
    std::sort(r.begin(), r.end(), [](auto* a, auto* b) {
      return std::tie(a->category, a->name, a->matchName) < std::tie(b->category, b->name, b->matchName);
    });
    return r;
  }
  const EffectDef* add(EffectDef def, bool replace) {
    std::lock_guard lock(mu_);
    for (size_t i = 0; i < def.params.size(); ++i) def.params[i].index = int(i) + 1;
    auto it = map_.find(def.matchName);
    if (it == map_.end()) {
      std::string key = def.matchName;
      return map_.emplace(key, std::make_unique<EffectDef>(std::move(def))).first->second.get();
    }
    EffectDef& d = *it->second;
    if (replace || (d.missing && !def.missing)) {
      // Properties point at the parameter definitions, so keep the old ones alive.
      retired_.push_back(std::make_unique<EffectDef>(d));
      retired_.back()->params.swap(d.params);
      d = std::move(def);
    }
    return &d;
  }

 private:
  std::mutex mu_;
  std::map<std::string, std::unique_ptr<EffectDef>, std::less<>> map_;
  std::vector<std::unique_ptr<EffectDef>> retired_;
};
Registry& registry() {
  static Registry r;
  return r;
}

/// Ctx for apply(): one image, constant parameters.
class StillCtx final : public Ctx {
 public:
  StillCtx(const EffectDef& d, const Image& in, const ApplyOptions& o) : o_(o) {
    def = &d;
    time = compTime = o.time;
    fps = o.fps;
    frame = int(std::lround(o.time * o.fps));
    scale = o.scale;
    par = o.par;
    bpc = o.bpc;
    origin = {double(in.ox), double(in.oy)};
    layerRect = {-origin.x, -origin.y, in.width() - origin.x, in.height() - origin.y};
    Vec2 full{in.width() / scale, in.height() / scale};
    compSize = o.compSize.x > 0 ? o.compSize : full;
    for (auto& p : d.params) {
      Value v = makeParam(p, full)->value;
      values_.push_back(std::move(v));
    }
    for (auto& [i, v] : o.params) {
      if (i < 1 || size_t(i) >= values_.size()) throw std::runtime_error(d.name + " has no parameter " + std::to_string(i));
      values_[size_t(i)] = v;
    }
    instance = 1;
    if (!o.inputAt) still_ = share(in.clone());
  }
  Value valueAt(int i, double) override { return value(i); }
  ImagePtr layerAt(int i, double) override {
    for (auto& [k, im] : o_.layers)
      if (k == i) return im;
    return nullptr;
  }
  ImagePtr inputAt(double t) override { return o_.inputAt ? o_.inputAt(t) : still_; }
  std::vector<MaskInfo> masks(double) override {
    std::vector<MaskInfo> r;
    for (auto& p : o_.masks) {
      MaskInfo m;
      m.index = int(r.size()) + 1;
      m.name = "Mask " + std::to_string(m.index);
      m.path = p;
      r.push_back(m);
    }
    return r;
  }
  std::shared_ptr<const Footage> footage(double& t) override { t = time; return o_.footage; }
  AudioBuffer layerAudio(int, double s, double d, int rate) override {
    return o_.audio ? o_.audio(s, d, rate) : AudioBuffer::silence(size_t(std::max(0.0, d) * rate), rate);
  }
  AudioBuffer audioInputAt(double s, double d, int rate) override { return layerAudio(0, s, d, rate); }
  CameraInfo camera(double) override {
    CameraInfo c;
    c.zoom = compSize.x * 50.0 / 36.0;  // After Effects' default 50 mm view
    c.position = {compSize.x / 2, compSize.y / 2, -c.zoom};
    c.view = Mat4::translate(-c.position);
    return c;
  }
  std::vector<LightInfo> lights(double) override { return {}; }
  Mat4 layerToWorld(double) override { return {}; }
  const PropertyGroup* group() const override { return nullptr; }
  Value eval(const Property& p, double t) override { return p.valueAt(t); }

 private:
  const ApplyOptions& o_;
  ImagePtr still_;
};

}  // namespace

const char* statusName(Status s) {
  switch (s) {
    case Status::Stub: return "stub";
    case Status::Partial: return "partial";
    case Status::Close: return "close";
    case Status::Full: return "full";
  }
  return "";
}

PropType propTypeFor(ParamType t) {
  switch (t) {
    case ParamType::Layer: return PropType::LayerIndex;
    case ParamType::Path: return PropType::MaskIndex;
    case ParamType::Color: return PropType::Color;
    case ParamType::Point: return PropType::TwoDSpatial;
    case ParamType::Point3D: return PropType::ThreeDSpatial;
    case ParamType::Arbitrary: case ParamType::Custom: return PropType::Custom;
    case ParamType::NoData: case ParamType::GroupStart: case ParamType::GroupEnd: case ParamType::Button: return PropType::None;
    default: return PropType::OneD;
  }
}

const ParamDef* EffectDef::find(std::string_view m) const {
  for (auto& p : params)
    if (p.matchName == m) return &p;
  return nullptr;
}

Registrar::Registrar(const char* match, RenderFn fn, Status s, const char* note, uint32_t traits) {
  auto& p = pending()[match];
  p.render = std::move(fn);
  p.status = s;
  p.note = note;
  p.traits = traits;
}
Registrar::Registrar(const char* match, AudioFn fn, Status s, const char* note) {
  auto& p = pending()[match];
  p.audio = std::move(fn);
  p.status = s;
  p.note = note;
}
Registrar::Registrar(const char* match, const char* param, std::function<BlobPtr(const Blob&, const Blob&, double)> blend) {
  pending()[match].blends.emplace_back(param, std::move(blend));
}
Registrar::Registrar(const char* match, std::function<void(PropertyGroup&, int, double)> changed) {
  pending()[match].changed = std::move(changed);
}

const EffectDef* find(std::string_view m) { return registry().find(m); }
std::vector<const EffectDef*> all() { return registry().all(); }
const EffectDef* add(EffectDef def, bool replace) { return registry().add(std::move(def), replace); }

std::unique_ptr<Property> makeParam(const ParamDef& p, Vec2 size) {
  Value v = p.def;
  if (p.type == ParamType::Point) v = mul(p.def.vec2(), size);
  if (p.type == ParamType::Point3D) { Vec3 d = p.def.vec3(); v = Vec3{d.x * size.x, d.y * size.y, d.z * size.y}; }
  auto q = std::make_unique<Property>(p.matchName, propTypeFor(p.type), v, p.name.empty() ? p.label : p.name);
  q->param = &p;
  q->paramIndex = p.index;
  q->choices = p.choices;
  q->toggle = p.type == ParamType::Checkbox;
  q->integer = p.type == ParamType::Slider;
  q->canVary = p.canVary();
  q->canSetExpression = !(p.uiFlags & 0x200) && propTypeDims(q->type) > 0;
  q->hidden = p.invisible();
  q->unit = p.unit;
  if (p.min > -1e299) q->minValue = p.min;
  if (p.max < 1e299) q->maxValue = p.max;
  if (p.type == ParamType::Point && size.y > 0) {
    // Effect points are stored as fractions of the layer and measured in layer heights.
    q->arc = {0x1.b7cdfd9d7bdbcp-38, {1 / size.y, 1 / size.y, 1 / size.y}, size.y};
  }
  return q;
}

std::unique_ptr<PropertyGroup> instantiate(const EffectDef& def, Vec2 size) {
  auto g = std::make_unique<PropertyGroup>(def.matchName, def.name);
  g->effect = &def;
  for (auto& p : def.params) g->add(makeParam(p, size));
  auto& built = g->addGroup("ADBE Effect Built In Params");
  built.addGroup("ADBE Effect Mask Parade", {}, GroupKind::Indexed);
  auto& op = built.addProp("ADBE Effect Mask Opacity", PropType::OneD, 100.0);
  op.minValue = 0;
  op.maxValue = 100;
  op.unit = Unit::Percent;
  return g;
}

Image apply(std::string_view match, Image in, const ApplyOptions& o) {
  const EffectDef* d = find(match);
  if (!d) throw std::runtime_error("Unknown effect: " + std::string(match));
  if (!d->render) {
    if (d->status == Status::Full) return in;
    throw std::runtime_error(d->name + " is not implemented");
  }
  StillCtx c(*d, in, o);
  return d->render(c, std::move(in));
}

Image blendWithOriginal(const Image& original, Image result, double amount) {
  auto k = float(clamp01(amount));
  if (k <= 0) return result;
  RectI r = original.rect().unite(result.rect());
  Image a = original.recanvas(r), b = result.rect() == r ? std::move(result) : result.recanvas(r);
  a.toPremul();
  b.toPremul();
  parallelRows(b.height(), [&](int y0, int y1) {
    for (int y = y0; y < y1; ++y)
      for (int x = 0; x < b.width(); ++x) b.at(x, y) = lerp(b.at(x, y), a.at(x, y), k);
  });
  return b;
}

}  // namespace aa::fx
