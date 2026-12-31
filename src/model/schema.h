// What After Effects knows about every layer property: type, default, range, unit, menu and place in the tree.
// Generated data lives in data/schema.json. Project files store only what was changed, so loaders use this to fill in
// the rest, and the interface uses it to create new layers, masks, shape items and text animators.
#pragma once
#include <memory>
#include <string_view>
#include <vector>

#include "model/project.h"

namespace aa::schema {

struct PropSpec {
  std::string match, name;
  bool group = false;
  PropType type = PropType::None;
  Value value, defaultValue;             // what a new one holds; what counts as unmodified
  std::optional<double> min, max;
  double sliderMin = 0, sliderMax = 100;
  bool hasSlider = false;                // sliderMin/Max differ from min/max
  Unit unit = Unit::None;
  std::vector<std::string> choices;      // "(-" is a separator that still counts as an entry
  bool toggle = false, integer = false;
  bool canVary = true;                   // false: no keyframes
  bool holdOnly = false;                 // keyframes may only use Hold interpolation
  int since = 0;                         // first major version that lists it, 0 = always
  bool enabledByDefault = true;          // layer styles start switched off
};

/// The canonical children of a group, in After Effects' order. Empty for groups without fixed children.
const std::vector<PropSpec>& children(std::string_view groupMatch);
/// The top-level property groups of a layer of this kind, in After Effects' order.
const std::vector<PropSpec>& layerGroups(LayerKind kind);
/// First spec with this match name anywhere, or null. Prefer children(): a few names differ between groups.
const PropSpec* find(std::string_view match);

/// Creates a property, or a group with all its canonical children.
std::unique_ptr<PropertyBase> make(const PropSpec& s);
std::unique_ptr<PropertyBase> make(std::string_view match);  // throws std::out_of_range when unknown
/// Copies type-independent facts (range, unit, menu, flags, default) onto a property read from a file.
void describe(Property& p, const PropSpec& s);
/// Adds the canonical children a group lacks and puts them in order, recursively; unknown children stay at the end.
/// Existing properties are described but keep their values. Indexed groups (masks, effects, animators...) only have
/// their members completed.
void complete(PropertyGroup& g);
/// complete() for a whole layer, plus the defaults that depend on sizes (anchor point, position).
void complete(Layer& l, const Project& p, const Comp& c);

// --- New objects, set up the way After Effects' menus create them ---

std::unique_ptr<Layer> newLayer(LayerKind kind, const Comp& comp, std::string name = {});
/// A layer showing `item`, centred, from time 0 for its natural duration.
std::unique_ptr<Layer> newFootageLayer(const Project& p, const Comp& comp, ItemId item);
std::unique_ptr<Layer> newTextLayer(const Comp& comp, TextPtr text);
std::unique_ptr<PropertyGroup> newMask(PathPtr path, int number);
/// Any item of a shape layer's Add menu, by match name: "ADBE Vector Group", "ADBE Vector Shape - Rect", ...
std::unique_ptr<PropertyGroup> newShapeItem(std::string_view match, std::string name = {});
/// Match names and labels of the Add menu; empty match = separator.
const std::vector<std::pair<std::string, std::string>>& shapeItemMenu();
/// An animator holding one property ("ADBE Text Position 3D", ...) and a range selector.
std::unique_ptr<PropertyGroup> newTextAnimator(std::string_view propertyMatch, int number);

/// Mask mode numbers as stored: 0 None, 1 Add, 2 Subtract, 3 Intersect, 4 Lighten, 5 Darken, 6 Difference.
/// Masks keep mode, inversion, lock, colour and motion blur in hidden properties so that they undo, copy and save
/// like everything else.
inline constexpr const char* kMaskMode = "AA Mask Mode";
inline constexpr const char* kMaskInverted = "AA Mask Inverted";
inline constexpr const char* kMaskLocked = "AA Mask Locked";
inline constexpr const char* kMaskColor = "AA Mask Color";
inline constexpr const char* kMaskMotionBlur = "AA Mask Motion Blur";      // 0 same as layer, 1 on, 2 off
inline constexpr const char* kMaskFeatherFalloff = "AA Mask Feather Falloff";  // 0 smooth, 1 linear

}  // namespace aa::schema
