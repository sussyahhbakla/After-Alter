// What the user is looking at and working on: open comps, current time, selection and tool. None of it is undoable,
// and none of it lives in the project until the project is saved.
#pragma once
#include <QObject>
#include <map>
#include <vector>

#include "core/document.h"

namespace aa::app {

enum class Tool : uint8_t {
  Selection, Hand, Zoom, OrbitCamera, PanCamera, DollyCamera, Rotation, PanBehind,
  Rectangle, RoundedRectangle, Ellipse, Polygon, Star,
  Pen, AddVertex, DeleteVertex, ConvertVertex, MaskFeather,
  HorizontalType, VerticalType, Brush, CloneStamp, Eraser, RotoBrush, RefineEdge,
  PuppetPosition, PuppetStarch, PuppetBend, PuppetAdvanced, PuppetOverlap
};

/// Points at a property or group. Survives edits; resolve it again each time.
struct PropRef {
  ItemId comp = 0;
  LayerId layer = 0;
  uint64_t uid = 0;
  bool operator==(const PropRef&) const = default;
  auto operator<=>(const PropRef&) const = default;
};
/// A keyframe, identified by its property and its layer time (keys closer than half a millisecond are the same key).
struct KeyRef {
  LayerId layer = 0;
  uint64_t property = 0;
  double time = 0;
  bool operator==(const KeyRef& o) const { return layer == o.layer && property == o.property && std::abs(time - o.time) < 5e-4; }
};

/// In the active comp. Selecting a property or key also selects its layer.
struct Selection {
  std::vector<LayerId> layers;   // in the order they were picked; the last one is the "primary" layer
  std::vector<uint64_t> props;   // uids of properties and groups: effects, masks, shape groups, animators, properties
  std::vector<KeyRef> keys;
  bool operator==(const Selection&) const = default;
  bool empty() const { return layers.empty(); }
  bool hasLayer(LayerId id) const;
  bool hasProp(uint64_t uid) const;
  bool hasKey(const KeyRef& k) const;
};
enum class Pick : uint8_t { Replace, Add, Toggle };

class Session final : public QObject {
  Q_OBJECT
 public:
  explicit Session(Document& d, QObject* parent = nullptr);
  Document& document() { return doc_; }

  // --- Compositions. The timeline shows one tab per open comp. ---
  const std::vector<ItemId>& openComps() const { return open_; }
  ItemId activeComp() const { return active_; }  // 0 = none
  CompPtr comp() const { return doc_.project()->comp(active_); }
  void openComp(ItemId id);    // opens if necessary, then activates
  void closeComp(ItemId id);

  // --- Current time of a comp, in seconds, always on a frame. ---
  double time() const { return timeOf(active_); }
  double timeOf(ItemId comp) const;
  /// `playing` is set by the player, so that listeners can tell playback from the user moving the indicator.
  void setTime(double t, bool playing = false);
  void stepFrames(int n);

  // --- Selection in the active comp. ---
  const Selection& selection() const { return sel_; }
  void select(Selection s);
  void clearSelection() { select({}); }
  void pickLayer(LayerId id, Pick how = Pick::Replace);
  void pickProp(LayerId layer, uint64_t uid, Pick how = Pick::Replace);
  void pickKey(const KeyRef& k, Pick how = Pick::Replace);
  /// Selected layers as they are now, top to bottom.
  std::vector<const Layer*> layers() const;
  LayerId primaryLayer() const { return sel_.layers.empty() ? 0 : sel_.layers.back(); }

  /// Items selected in the project panel.
  const std::vector<ItemId>& items() const { return items_; }
  void selectItems(std::vector<ItemId> ids);

  // --- Looking things up in the current project. Null when gone. Do not keep the pointers. ---
  const Layer* layer(LayerId id) const;
  const Layer* layer(const PropRef& r) const;
  const PropertyBase* find(const PropRef& r) const;
  const Property* property(const PropRef& r) const;
  const PropertyGroup* group(const PropRef& r) const;
  PropRef ref(const Layer& l, const PropertyBase& p) const { return {active_, l.id, p.uid}; }

  Tool tool() const { return tool_; }
  void setTool(Tool t);

 Q_SIGNALS:
  void activeCompChanged(aa::ItemId id);
  void openCompsChanged();
  void timeChanged(double t, bool playing);
  void selectionChanged();
  void itemSelectionChanged();
  void toolChanged(aa::app::Tool t);

 private:
  void onChanged(const Change& c);
  void validateSelection();

  Document& doc_;
  std::vector<ItemId> open_, items_;
  ItemId active_ = 0;
  std::map<ItemId, double> times_;
  std::map<ItemId, Selection> remembered_;  // selection of comps that are not active
  Selection sel_;
  Tool tool_ = Tool::Selection;
};

}  // namespace aa::app
