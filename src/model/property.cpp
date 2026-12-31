#include "model/property.h"

#include <atomic>

#include "fx/effect.h"

namespace aa {
namespace {

std::atomic<uint64_t> gNextUid{1};

using interp::Side;
Side outSide(const Keyframe& k, int dim = 0) {
  auto& e = k.easeOut[size_t(dim)];
  return {k.out != Interp::Bezier, e.speed, e.influence / 100.0};
}
Side inSide(const Keyframe& k, int dim = 0) {
  auto& e = k.easeIn[size_t(dim)];
  return {k.in != Interp::Bezier, e.speed, e.influence / 100.0};
}
Side scaled(Side s, double k) { s.speed *= k; return s; }

/// The segment from key i to i + 1 as a curve, in the property's own units.
interp::Curve3 segmentCurve(const std::vector<Keyframe>& keys, size_t i) {
  Vec3 a = keys[i].value.vec3(), b = keys[i + 1].value.vec3();
  return {a, a + keys[i].tanOut, b + keys[i + 1].tanIn, b};
}
interp::Curve3 measured(interp::Curve3 c, const interp::ArcMetric& m) {
  for (auto& p : c) p = {p.x * m.scale[0], p.y * m.scale[1], p.z * m.scale[2]};
  return c;
}
/// The anchors around segment `left`: a run of roving keys is one eased span.
void runBounds(const std::vector<Keyframe>& keys, size_t left, size_t& start, size_t& end) {
  start = left;
  end = left + 1;
  while (start > 0 && keys[start].roving) --start;
  while (end + 1 < keys.size() && keys[end].roving) ++end;
}

}  // namespace

// --- PropertyBase ---

PropertyBase::PropertyBase(std::string match, std::string displayName)
    : uid(gNextUid++), matchName(std::move(match)), name(std::move(displayName)) {}

PropertyBase::PropertyBase(const PropertyBase& o)
    : uid(o.uid), matchName(o.matchName), name(o.name), renamed(o.renamed), enabled(o.enabled), elided(o.elided),
      hidden(o.hidden), parent(nullptr), raw(o.raw) {}

Property* PropertyBase::asProperty() { return isGroup() ? nullptr : static_cast<Property*>(this); }
const Property* PropertyBase::asProperty() const { return isGroup() ? nullptr : static_cast<const Property*>(this); }
PropertyGroup* PropertyBase::asGroup() { return isGroup() ? static_cast<PropertyGroup*>(this) : nullptr; }
const PropertyGroup* PropertyBase::asGroup() const { return isGroup() ? static_cast<const PropertyGroup*>(this) : nullptr; }

int PropertyBase::indexInParent() const {
  if (!parent) return -1;
  for (int i = 0; i < parent->size(); ++i)
    if (parent->at(i) == this) return i;
  return -1;
}

void PropertyBase::renewIds() { uid = gNextUid++; }

// --- Property ---

Property::Property(std::string match, PropType t, Value initial, std::string displayName)
    : PropertyBase(std::move(match), std::move(displayName)), type(t), value(std::move(initial)) {
  if (value.n == 0 && propTypeDims(t) > 0) value = Value::ofDims(propTypeDims(t));
  defaultValue = value;
}

std::unique_ptr<PropertyBase> Property::clone() const { return std::unique_ptr<PropertyBase>(new Property(*this)); }

bool Property::modified() const { return animated() || hasExpression() || !(value == defaultValue); }

bool Property::pathPosition(double t, size_t left, size_t& segment, double& u) const {
  size_t start, end;
  runBounds(keys, left, start, end);
  const Keyframe &a = keys[start], &b = keys[end];
  double total = 0;
  for (size_t i = start; i < end; ++i) total += interp::arcSpline(measured(segmentCurve(keys, i), arc), arc.accuracy).length;
  double distance = 0;
  if (a.out != Interp::Hold && b.in != Interp::Hold)
    distance = interp::distanceAt(scaled(outSide(a), 1 / arc.speedDivisor), scaled(inSide(b), 1 / arc.speedDivisor),
                                  b.time - a.time, total, t - a.time);
  for (segment = start; segment + 1 < end; ++segment) {
    double len = interp::arcSpline(measured(segmentCurve(keys, segment), arc), arc.accuracy).length;
    if (distance <= len) break;
    distance -= len;
  }
  u = interp::arcSpline(measured(segmentCurve(keys, segment), arc), arc.accuracy).parameterAt(distance);
  return true;
}

Value Property::valueAt(double t) const {
  if (keys.empty()) return value;
  if (keys.size() == 1 || t <= keys.front().time) return keys.front().value;
  if (t >= keys.back().time) return keys.back().value;
  auto it = std::lower_bound(keys.begin(), keys.end(), t, [](const Keyframe& k, double v) { return k.time < v; });
  auto right = size_t(it - keys.begin());
  const Keyframe &b = keys[right], &a = keys[right - 1];
  if (std::abs(t - a.time) < 1e-12) return a.value;
  if (std::abs(t - b.time) < 1e-12) return b.value;
  const double dt = b.time - a.time, x = t - a.time;

  if (isSpatial(type) && !isOrientation()) {
    size_t seg;
    double u;
    pathPosition(t, right - 1, seg, u);
    Vec3 p = interp::pointOn(segmentCurve(keys, seg), u);
    return type == PropType::TwoDSpatial ? Value(p.xy()) : Value(p);
  }
  if (a.out == Interp::Hold) return a.value;
  if (b.in == Interp::Hold) return type == PropType::Color || !a.value.numeric() || isOrientation() ? a.value : b.value;

  switch (type) {
    case PropType::OneD: case PropType::TwoD: case PropType::ThreeD: {
      Value r = a.value;
      int eases = easeDims();
      for (int d = 0; d < r.n; ++d) {
        int e = d < eases ? d : 0;
        r.v[size_t(d)] = interp::easedValue(a.value.v[size_t(d)], b.value.v[size_t(d)], outSide(a, e), inSide(b, e), dt, x);
      }
      return r;
    }
    case PropType::ThreeDSpatial:  // Orientation
      return interp::slerpOrientation(a.value.vec3(), b.value.vec3(),
                                      interp::orientationProgress(outSide(a), inSide(b), dt, x));
    case PropType::Color: {
      double p = interp::colorProgress(outSide(a), inSide(b), dt, interp::colorDistance(a.value, b.value), x);
      Value r = a.value;
      for (size_t d = 0; d < 4; ++d) r.v[d] = a.value.v[d] + (b.value.v[d] - a.value.v[d]) * p;
      return r;
    }
    case PropType::Path: {
      auto pa = a.value.path(), pb = b.value.path();
      if (!pa || !pb) return a.value;
      return std::make_shared<const PathData>(interp::blendPaths(*pa, *pb, interp::progress(outSide(a), inSide(b), x / dt)));
    }
    case PropType::Gradient: {
      auto ga = a.value.gradient(), gb = b.value.gradient();
      if (!ga || !gb) return a.value;
      return std::make_shared<const GradientData>(
          interp::blendGradients(*ga, *gb, interp::progress(outSide(a), inSide(b), x / dt)));
    }
    case PropType::Custom: {
      auto ba = a.value.blob(), bb = b.value.blob();
      if (ba && bb && param && param->blend) {
        if (auto r = param->blend(*ba, *bb, interp::progress(outSide(a), inSide(b), x / dt))) return r;
      }
      return a.value;
    }
    default: return a.value;  // text, markers, layer and mask references hold
  }
}

std::vector<double> Property::speedAt(double t) const {
  size_t dims = size_t(easeDims());
  std::vector<double> r(dims, 0.0);
  if (keys.size() < 2 || t < keys.front().time || t > keys.back().time) return r;
  constexpr double h = 1e-4;
  double t0 = std::max(t - h, keys.front().time), t1 = std::min(t + h, keys.back().time);
  // Stay inside the segment that starts at t, so that a speed change at a key reports its outgoing side.
  for (auto& k : keys) {
    if (k.time > t0 && k.time <= t + 1e-9 && k.time < keys.back().time) t0 = k.time;
    else if (k.time > t + 1e-9 && k.time < t1) t1 = k.time;
  }
  if (t1 <= t0) return r;
  Value a = valueAt(t0), b = valueAt(t1);
  if (type == PropType::Color) r[0] = interp::colorDistance(a, b) / (t1 - t0);
  else if (isSpatial(type)) {
    Vec3 d = b.vec3() - a.vec3();
    r[0] = d.length() / (t1 - t0);
  } else if (a.numeric()) {
    for (size_t d = 0; d < dims; ++d) r[d] = (b.v[d] - a.v[d]) / (t1 - t0);
  } else {
    auto it = std::upper_bound(keys.begin(), keys.end(), t0 + 1e-12, [](double v, const Keyframe& k) { return v < k.time; });
    if (it == keys.begin() || it == keys.end()) return r;
    const Keyframe &q = *it, &p = *(it - 1);
    double dt = q.time - p.time;
    r[0] = (interp::progress(outSide(p), inSide(q), (t1 - p.time) / dt) -
            interp::progress(outSide(p), inSide(q), (t0 - p.time) / dt)) / (t1 - t0);
  }
  return r;
}

bool Property::pathDirectionAt(double t, Vec3& direction) const {
  if (keys.size() < 2 || !isSpatial(type)) return false;
  size_t seg = keys.size() - 2;
  double u = 1;
  if (t < keys.back().time) {
    seg = 0;
    while (seg + 2 < keys.size() && keys[seg + 1].time <= t) ++seg;
    if (t <= keys[seg].time) u = 0;
    else pathPosition(t, seg, seg, u);
    if (keys[seg].out == Interp::Hold) return false;
  }
  auto c = segmentCurve(keys, seg);
  direction = interp::derivativeOn(c, u);
  auto tiny = [](Vec3 v) { return std::abs(v.x) <= 1e-9 && std::abs(v.y) <= 1e-9 && std::abs(v.z) <= 1e-9; };
  // A handle of zero length stalls the curve at its end; the path then heads for the next control point along.
  if (tiny(direction)) direction = u < 0.5 ? c[2] - c[0] : c[3] - c[1];
  if (tiny(direction)) direction = c[3] - c[0];
  return !tiny(direction);
}

int Property::keyIndexAt(double t, double tolerance) const {
  int i = nearestKey(t);
  return i >= 0 && std::abs(keys[size_t(i)].time - t) <= tolerance ? i : -1;
}

int Property::nearestKey(double t) const {
  int best = -1;
  for (int i = 0; i < int(keys.size()); ++i)
    if (best < 0 || std::abs(keys[size_t(i)].time - t) < std::abs(keys[size_t(best)].time - t)) best = i;
  return best;
}

int Property::setKey(double t, const Value& v) {
  if (int i = keyIndexAt(t); i >= 0) {
    keys[size_t(i)].value = v;
    updateAutoTangents();
    return i;
  }
  Keyframe k;
  k.time = t;
  k.value = v;
  bool discrete = type == PropType::Text || type == PropType::Marker || type == PropType::LayerIndex ||
                  type == PropType::MaskIndex || toggle || !choices.empty();
  if (discrete) k.in = k.out = Interp::Hold;
  if (isSpatial(type) && !isOrientation()) k.spatialAuto = k.spatialContinuous = true;

  auto it = std::lower_bound(keys.begin(), keys.end(), t, [](const Keyframe& a, double x) { return a.time < x; });
  auto index = size_t(it - keys.begin());
  if (index > 0 && index < keys.size() && !discrete) {
    Keyframe &a = keys[index - 1], &b = keys[index];
    double dt = b.time - a.time, x = t - a.time;
    if (a.out == Interp::Hold) {
      k.out = Interp::Hold;
    } else if (a.out == Interp::Bezier || b.in == Interp::Bezier) {
      // Split the curve so that inserting a key changes nothing by itself.
      auto apply = [&](int d, const std::array<Side, 4>& s, double unit) {
        auto dd = size_t(d);
        auto ease = [unit](Side q) { return Ease{q.speed * unit, clamp(q.influence * 100, 0.1, 100.0)}; };
        if (a.out == Interp::Bezier) a.easeOut[dd] = ease(s[0]);
        k.easeIn[dd] = ease(s[1]);
        k.easeOut[dd] = ease(s[2]);
        if (b.in == Interp::Bezier) b.easeIn[dd] = ease(s[3]);
      };
      if (isSpatial(type) && !isOrientation()) {
        size_t seg;
        double u;
        pathPosition(t, index - 1, seg, u);
        auto c = segmentCurve(keys, index - 1);
        double total = interp::arcSpline(measured(c, arc), arc.accuracy).length;
        Side so = scaled(outSide(a), 1 / arc.speedDivisor), si = scaled(inSide(b), 1 / arc.speedDivisor);
        apply(0, interp::splitSegment(0, total, so, si, dt, x), arc.speedDivisor);
        if (!a.spatialAuto || !b.spatialAuto) {
          auto s = interp::splitPath(c, u);
          a.tanOut = s.leftOut; k.tanIn = s.newIn; k.tanOut = s.newOut; b.tanIn = s.rightIn;
          k.spatialAuto = false;
        }
      } else if (type == PropType::Color) {
        apply(0, interp::splitSegment(0, interp::colorDistance(a.value, b.value), outSide(a), inSide(b), dt, x), 1);
      } else if (a.value.numeric() && !isOrientation()) {
        for (int d = 0; d < easeDims(); ++d)
          apply(d, interp::splitSegment(a.value.v[size_t(d)], b.value.v[size_t(d)], outSide(a, d), inSide(b, d), dt, x), 1);
      } else {
        for (auto* e : {&k.easeIn[0], &k.easeOut[0]}) *e = Ease{0, interp::kDefaultInfluence};
      }
      k.in = k.out = Interp::Bezier;
      k.temporalContinuous = true;
    }
  }
  keys.insert(keys.begin() + std::ptrdiff_t(index), k);
  updateAutoTangents();
  return int(index);
}

void Property::setValueAt(double t, const Value& v) {
  if (animated()) setKey(t, v);
  else value = v;
}

void Property::removeKey(int index) {
  if (index < 0 || index >= int(keys.size())) return;
  if (keys.size() == 1) value = keys[0].value;
  keys.erase(keys.begin() + index);
  updateAutoTangents();
}

void Property::sortKeys() {
  std::stable_sort(keys.begin(), keys.end(), [](const Keyframe& a, const Keyframe& b) { return a.time < b.time; });
}

void Property::updateAutoTangents() {
  const size_t n = keys.size();
  if (n == 0) return;
  const bool path = isSpatial(type) && !isOrientation();
  if (path) {
    for (size_t i = 0; i < n; ++i) {
      if (!keys[i].spatialAuto) continue;
      Vec3 lo = keys[i > 0 ? i - 1 : i].value.vec3(), hi = keys[i + 1 < n ? i + 1 : i].value.vec3();
      keys[i].tanOut = n < 2 ? Vec3{} : (hi - lo) * (1.0 / 6.0);
      keys[i].tanIn = -keys[i].tanOut;
    }
    // Roving keys sit where the eased run around them has travelled that far.
    for (size_t start = 0; start + 1 < n;) {
      size_t end = start + 1;
      while (end + 1 < n && keys[end].roving) ++end;
      if (end - start >= 2) {
        std::vector<double> len;
        double total = 0;
        for (size_t i = start; i < end; ++i) {
          len.push_back(interp::arcSpline(measured(segmentCurve(keys, i), arc), arc.accuracy).length);
          total += len.back();
        }
        const Keyframe &a = keys[start], &b = keys[end];
        if (total > 0 && a.out != Interp::Hold && b.in != Interp::Hold) {
          double travelled = 0;
          for (size_t i = start + 1; i < end; ++i) {
            travelled += len[i - start - 1];
            keys[i].time = a.time + interp::timeAtDistance(scaled(outSide(a), 1 / arc.speedDivisor),
                                                           scaled(inSide(b), 1 / arc.speedDivisor), b.time - a.time, total,
                                                           travelled);
          }
        }
      }
      start = end;
    }
  }
  for (size_t i = 0; i < n; ++i) {
    Keyframe& k = keys[i];
    if (!k.temporalAuto || n < 2) continue;
    size_t lo = i > 0 ? i - 1 : i, hi = i + 1 < n ? i + 1 : i;
    double span = keys[hi].time - keys[lo].time;
    int dims = easeDims();
    for (int d = 0; d < dims; ++d) {
      auto dd = size_t(d);
      double speed = 0;
      if (span > 0) {
        if (path) {
          double len = 0;
          for (size_t s = lo; s < hi; ++s) len += interp::arcSpline(measured(segmentCurve(keys, s), arc), arc.accuracy).length;
          speed = len / span * arc.speedDivisor;
        } else if (type == PropType::Color) {
          for (size_t s = lo; s < hi; ++s) speed += interp::colorDistance(keys[s].value, keys[s + 1].value);
          speed /= span;
        } else if (k.value.numeric() && !isOrientation()) {
          speed = (keys[hi].value.v[dd] - keys[lo].value.v[dd]) / span;
        }
      }
      k.easeIn[dd] = k.easeOut[dd] = {speed, interp::kDefaultInfluence};
      if (i == 0) k.easeIn[dd].speed = 0;
      if (i + 1 == n) k.easeOut[dd].speed = 0;
    }
  }
}

// --- PropertyGroup ---

PropertyGroup::PropertyGroup(std::string match, std::string displayName, GroupKind k)
    : PropertyBase(std::move(match), std::move(displayName)), kind(k) {}

PropertyGroup::PropertyGroup(const PropertyGroup& o) : PropertyBase(o), kind(o.kind), effect(o.effect) {
  kids_.reserve(o.kids_.size());
  for (auto& k : o.kids_) {
    kids_.push_back(k->clone());
    kids_.back()->parent = this;
  }
}

std::unique_ptr<PropertyBase> PropertyGroup::clone() const { return std::unique_ptr<PropertyBase>(new PropertyGroup(*this)); }
std::unique_ptr<PropertyGroup> PropertyGroup::cloneGroup() const {
  return std::unique_ptr<PropertyGroup>(new PropertyGroup(*this));
}

PropertyBase* PropertyGroup::add(std::unique_ptr<PropertyBase> p, int index) {
  p->parent = this;
  PropertyBase* raw = p.get();
  if (index < 0 || index >= size()) kids_.push_back(std::move(p));
  else kids_.insert(kids_.begin() + index, std::move(p));
  return raw;
}

std::unique_ptr<PropertyBase> PropertyGroup::take(int index) {
  auto p = std::move(kids_[size_t(index)]);
  kids_.erase(kids_.begin() + index);
  p->parent = nullptr;
  return p;
}

void PropertyGroup::move(int from, int to) {
  if (from == to || from < 0 || from >= size()) return;
  auto p = std::move(kids_[size_t(from)]);
  kids_.erase(kids_.begin() + from);
  to = clamp(to, 0, size());
  kids_.insert(kids_.begin() + to, std::move(p));
}

Property& PropertyGroup::addProp(std::string match, PropType t, Value v, std::string displayName) {
  return *add(std::make_unique<Property>(std::move(match), t, std::move(v), std::move(displayName)))->asProperty();
}
PropertyGroup& PropertyGroup::addGroup(std::string match, std::string displayName, GroupKind k) {
  return *add(std::make_unique<PropertyGroup>(std::move(match), std::move(displayName), k))->asGroup();
}

const PropertyBase* PropertyGroup::find(std::string_view match) const {
  for (auto& k : kids_)
    if (k->matchName == match) return k.get();
  return nullptr;
}
PropertyBase* PropertyGroup::find(std::string_view match) {
  return const_cast<PropertyBase*>(std::as_const(*this).find(match));
}
const PropertyGroup* PropertyGroup::group(std::string_view match) const {
  auto* p = find(match);
  return p ? p->asGroup() : nullptr;
}
PropertyGroup* PropertyGroup::group(std::string_view match) {
  auto* p = find(match);
  return p ? p->asGroup() : nullptr;
}
const Property* PropertyGroup::prop(std::string_view match) const {
  auto* p = find(match);
  return p ? p->asProperty() : nullptr;
}
Property* PropertyGroup::prop(std::string_view match) {
  auto* p = find(match);
  return p ? p->asProperty() : nullptr;
}

const PropertyBase* PropertyGroup::findByName(std::string_view n) const {
  for (auto& k : kids_)
    if (displayName(*k) == n) return k.get();
  return find(n);
}

const PropertyBase* PropertyGroup::findUid(uint64_t id) const {
  if (uid == id) return this;
  for (auto& k : kids_) {
    if (k->uid == id) return k.get();
    if (auto* g = std::as_const(*k).asGroup())
      if (auto* r = g->findUid(id)) return r;
  }
  return nullptr;
}
PropertyBase* PropertyGroup::findUid(uint64_t id) { return const_cast<PropertyBase*>(std::as_const(*this).findUid(id)); }

void PropertyGroup::renewIds() {
  PropertyBase::renewIds();
  for (auto& k : kids_) k->renewIds();
}

// --- Names ---

std::string displayNameFor(std::string_view match) {
  struct Row { std::string_view match, name; };
  static constexpr Row table[] = {
#include "model/names_table.inc"
  };
  auto it = std::lower_bound(std::begin(table), std::end(table), match, [](const Row& r, std::string_view m) { return r.match < m; });
  return it != std::end(table) && it->match == match ? std::string(it->name) : std::string();
}

std::string displayName(const PropertyBase& p) {
  if (!p.name.empty()) return p.name;
  std::string s = displayNameFor(p.matchName);
  return s.empty() ? p.matchName : s;
}

}  // namespace aa
