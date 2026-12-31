// The property tree: everything animatable or settable on a layer lives in one, addressed by After Effects match
// names ("ADBE Transform Group" / "ADBE Position"). A layer owns its tree; cloning a layer clones the tree.
#pragma once
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "model/interpolate.h"
#include "model/value.h"

namespace aa {

namespace aep { struct Chunk; }
namespace fx { struct EffectDef; struct ParamDef; }

/// Keyframe interpolation, numbered as After Effects stores it.
enum class Interp : uint8_t { Linear = 1, Bezier = 2, Hold = 3 };

struct Ease {
  double speed = 0;            // units per second (per second of the 0..1 progress for paths, text, markers)
  double influence = 100.0 / 6;  // percent, 0.1 .. 100
  bool operator==(const Ease&) const = default;
};

struct Keyframe {
  double time = 0;  // seconds in layer time: 0 is the layer's start time, before stretch
  Value value;
  Interp in = Interp::Linear, out = Interp::Linear;
  /// One entry per dimension for TwoD/ThreeD, a single entry (index 0) for everything else.
  std::array<Ease, 3> easeIn{}, easeOut{};
  /// Motion path tangents relative to the value; spatial properties only.
  Vec3 tanIn, tanOut;
  bool temporalContinuous = false, temporalAuto = false;
  bool spatialContinuous = false, spatialAuto = false;
  bool roving = false;
  int label = 0;
  bool operator==(const Keyframe&) const = default;
};

enum class Unit : uint8_t { None, Pixels, Percent, Degrees, Seconds, Hertz, Decibels, Dpi, Frames };

class PropertyGroup;
class Property;

class PropertyBase {
 public:
  explicit PropertyBase(std::string match, std::string displayName = {});
  virtual ~PropertyBase() = default;
  PropertyBase& operator=(const PropertyBase&) = delete;

  virtual bool isGroup() const = 0;
  virtual std::unique_ptr<PropertyBase> clone() const = 0;

  /// Identity that survives cloning (undo steps, snapshots). Duplicating an object must call renewIds().
  uint64_t uid;
  std::string matchName;
  std::string name;         // what the user sees; for defaults see displayName()
  bool renamed = false;     // the user typed this name
  bool enabled = true;      // the eyeball / fx switch
  bool elided = false;      // present in the tree but not shown as its own row
  bool hidden = false;      // never shown
  PropertyGroup* parent = nullptr;
  /// The file data this came from, for writing back whatever we do not understand.
  std::shared_ptr<const aep::Chunk> raw;

  Property* asProperty();
  const Property* asProperty() const;
  PropertyGroup* asGroup();
  const PropertyGroup* asGroup() const;
  int indexInParent() const;  // 0-based, -1 when detached
  virtual void renewIds();

 protected:
  PropertyBase(const PropertyBase& o);
};

class Property final : public PropertyBase {
 public:
  Property(std::string match, PropType type, Value initial = {}, std::string displayName = {});
  bool isGroup() const override { return false; }
  std::unique_ptr<PropertyBase> clone() const override;

  PropType type;
  Value value;              // used when there are no keyframes
  Value defaultValue;
  std::vector<Keyframe> keys;  // sorted by time
  std::string expression;
  bool expressionEnabled = false;

  bool canVary = true;           // may have keyframes
  bool canSetExpression = true;
  std::optional<double> minValue, maxValue;
  Unit unit = Unit::None;
  std::vector<std::string> choices;  // non-empty for menus; the value is the 1-based index
  bool toggle = false;               // shown as a checkbox / switch
  bool integer = false;
  bool separated = false;            // "ADBE Position" split into X/Y/Z; the followers carry the animation
  /// For effect parameters: the 1-based parameter index and its definition.
  int paramIndex = 0;
  const fx::ParamDef* param = nullptr;
  /// How the motion path is measured; spatial properties only. The loader fills it in.
  interp::ArcMetric arc;

  int dims() const { return propTypeDims(type); }
  bool animated() const { return !keys.empty(); }
  bool hasExpression() const { return expressionEnabled && !expression.empty(); }
  bool modified() const;  // differs from its default, or animated

  /// Keyframed value at a layer time, before any expression.
  Value valueAt(double layerTime) const;
  /// Speed at a layer time: units per second, one entry per ease dimension.
  std::vector<double> speedAt(double layerTime) const;
  /// Direction a motion path is heading at a layer time (what auto-orient follows). False when there is no path to
  /// follow, or the layer is held.
  bool pathDirectionAt(double layerTime, Vec3& direction) const;
  bool isOrientation() const { return matchName == "ADBE Orientation"; }

  // Editing. Times are layer time; keys closer than half a millisecond are the same key.
  int keyIndexAt(double layerTime, double tolerance = 5e-4) const;  // -1 if none
  int nearestKey(double layerTime) const;                           // -1 if no keys
  /// Adds a key (or changes the one already there) and returns its index. New keys inside a segment keep the
  /// existing curve, as After Effects does.
  int setKey(double layerTime, const Value& v);
  /// Sets the static value, or the key at `layerTime` when animated.
  void setValueAt(double layerTime, const Value& v);
  void removeKey(int index);
  void sortKeys();
  /// Recomputes tangents and speeds for keys flagged as automatic, plus roving key times. valueAt() trusts what is
  /// stored, so call this after changing `keys` directly (the editing functions above do it themselves).
  void updateAutoTangents();
  int easeDims() const { return type == PropType::TwoD ? 2 : type == PropType::ThreeD ? 3 : 1; }

 private:
  Property(const Property&) = default;
  bool pathPosition(double t, size_t left, size_t& segment, double& u) const;
};

/// What a group is, which decides how children may be added, removed and reordered.
enum class GroupKind : uint8_t { Named, Indexed };

class PropertyGroup final : public PropertyBase {
 public:
  explicit PropertyGroup(std::string match, std::string displayName = {}, GroupKind kind = GroupKind::Named);
  bool isGroup() const override { return true; }
  std::unique_ptr<PropertyBase> clone() const override;
  std::unique_ptr<PropertyGroup> cloneGroup() const;

  GroupKind kind;
  /// For effects: the definition from the registry, or null when the effect is unknown here.
  const fx::EffectDef* effect = nullptr;

  int size() const { return int(kids_.size()); }
  bool empty() const { return kids_.empty(); }
  PropertyBase* at(int i) { return kids_[size_t(i)].get(); }
  const PropertyBase* at(int i) const { return kids_[size_t(i)].get(); }

  PropertyBase* add(std::unique_ptr<PropertyBase> p, int index = -1);  // -1 appends
  std::unique_ptr<PropertyBase> take(int index);
  void move(int from, int to);
  void clear() { kids_.clear(); }
  Property& addProp(std::string match, PropType t, Value v = {}, std::string displayName = {});
  PropertyGroup& addGroup(std::string match, std::string displayName = {}, GroupKind k = GroupKind::Named);

  /// First child with this match name, or null.
  PropertyBase* find(std::string_view match);
  const PropertyBase* find(std::string_view match) const;
  PropertyGroup* group(std::string_view match);
  const PropertyGroup* group(std::string_view match) const;
  Property* prop(std::string_view match);
  const Property* prop(std::string_view match) const;
  /// Lookup by display name, then by match name, the way expressions and scripts do it.
  const PropertyBase* findByName(std::string_view nameOrMatch) const;

  PropertyBase* findUid(uint64_t uid);  // searches the whole subtree, including this group
  const PropertyBase* findUid(uint64_t uid) const;
  void renewIds() override;

  auto begin() { return kids_.begin(); }
  auto end() { return kids_.end(); }
  auto begin() const { return kids_.begin(); }
  auto end() const { return kids_.end(); }

  /// Calls fn on every property below this group, depth first.
  template <class F> void forEachProperty(F&& fn) {
    for (auto& k : kids_) {
      if (auto* g = k->asGroup()) g->forEachProperty(fn);
      else fn(*k->asProperty());
    }
  }
  template <class F> void forEachProperty(F&& fn) const {
    for (auto& k : kids_) {
      if (const auto* g = std::as_const(*k).asGroup()) g->forEachProperty(fn);
      else fn(*std::as_const(*k).asProperty());
    }
  }

 private:
  PropertyGroup(const PropertyGroup& o);
  std::vector<std::unique_ptr<PropertyBase>> kids_;
};

/// The English name After Effects shows for a match name ("ADBE Position" -> "Position"); empty when unknown.
std::string displayNameFor(std::string_view matchName);
/// p.name if set, else the default display name, else the match name.
std::string displayName(const PropertyBase& p);

}  // namespace aa
