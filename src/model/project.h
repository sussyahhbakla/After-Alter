// Projects, items and layers.
//
// A Project is a value: copying one is cheap because items and layers are shared and immutable. Edits go through
// ProjectEditor, which copies only what it touches. That gives three things for free: undo is a list of old
// Projects, a render can keep using its Project while the user edits, and "did this change?" is a pointer compare.
//
// Consequence: never keep a Layer* or Comp* across an edit. Keep ids and look them up again.
#pragma once
#include <map>
#include <memory>
#include <string>
#include <vector>

#include "model/property.h"

namespace aa {

using ItemId = uint32_t;   // 0 = none / root folder
using LayerId = uint32_t;  // unique within a project; 0 = none

/// Blend modes, numbered as After Effects stores them in a layer record.
enum class BlendMode : uint8_t {
  Normal = 2, Dissolve = 3, Add = 4, Multiply = 5, Screen = 6, Overlay = 7, SoftLight = 8, HardLight = 9,
  Darken = 10, Lighten = 11, ClassicDifference = 12, Hue = 13, Saturation = 14, Color = 15, Luminosity = 16,
  StencilAlpha = 17, StencilLuma = 18, SilhouetteAlpha = 19, SilhouetteLuma = 20, LuminescentPremul = 21,
  AlphaAdd = 22, ClassicColorDodge = 23, ClassicColorBurn = 24, Exclusion = 25, Difference = 26, ColorDodge = 27,
  ColorBurn = 28, LinearDodge = 29, LinearBurn = 30, LinearLight = 31, VividLight = 32, PinLight = 33,
  HardMix = 34, LighterColor = 35, DarkerColor = 36, Subtract = 37, Divide = 38, DancingDissolve = 39
};
const char* blendModeName(BlendMode m);              // "Linear Dodge"
const std::vector<BlendMode>& blendModeMenu();       // in After Effects' menu order

enum class MatteType : uint8_t { None = 0, Alpha = 1, AlphaInverted = 2, Luma = 3, LumaInverted = 4 };
enum class LayerKind : uint8_t { Footage, Text, Shape, Camera, Light, Model3D };
enum class Quality : uint8_t { Wireframe = 0, Draft = 1, Best = 2 };
enum class FrameBlend : uint8_t { Off, FrameMix, PixelMotion };
enum class AutoOrient : uint8_t { Off, AlongPath, TowardsCamera, TowardsPointOfInterest };

struct Layer {
  LayerId id = 0;
  std::string name;  // empty: use the source's name
  LayerKind kind = LayerKind::Footage;
  ItemId source = 0;  // Footage layers: the comp, solid or file item. 0 when missing

  double startTime = 0;  // comp seconds at which layer time 0 falls
  double inPoint = 0;    // comp seconds
  double outPoint = 0;   // comp seconds
  double stretch = 100;  // percent; negative plays backwards

  bool visible = true, audible = true, solo = false, locked = false, shy = false;
  bool collapse = false;       // collapse transformations / continuously rasterize
  bool effectsOn = true;       // the layer's fx switch
  bool motionBlur = false, adjustment = false, threeD = false, guide = false, isNull = false;
  bool preserveTransparency = false, timeRemap = false, environment = false, threeDPerChar = false;
  Quality quality = Quality::Best;
  bool bicubic = false;
  FrameBlend frameBlend = FrameBlend::Off;
  AutoOrient autoOrient = AutoOrient::Off;
  BlendMode blend = BlendMode::Normal;
  MatteType matte = MatteType::None;
  LayerId matteLayer = 0;  // the layer used as the matte
  LayerId parent = 0;
  int label = 1;
  std::string comment;
  int lightType = 0;       // 0 parallel, 1 spot, 2 point, 3 ambient, 4 environment
  LayerId lightSource = 0; // environment lights

  /// Root of the property tree: Marker, Time Remap, Masks, Effects, Transform, ... in After Effects' order.
  std::unique_ptr<PropertyGroup> props;
  std::shared_ptr<const aep::Chunk> raw;

  Layer();
  Layer(const Layer& o);  // deep copy, same ids
  Layer(Layer&&) = default;
  Layer& operator=(const Layer&) = delete;

  double toLayerTime(double compTime) const { return (compTime - startTime) * 100.0 / (stretch == 0 ? 100.0 : stretch); }
  double toCompTime(double layerTime) const { return startTime + layerTime * stretch / 100.0; }
  bool activeAt(double compTime) const { return compTime >= inPoint - 1e-9 && compTime < outPoint - 1e-9; }
  bool hasPicture() const { return kind != LayerKind::Camera && kind != LayerKind::Light && !isNull; }

  // Shortcuts into the tree; null when the layer kind has no such group.
  PropertyGroup* transform() const { return props->group("ADBE Transform Group"); }
  PropertyGroup* effects() const { return props->group("ADBE Effect Parade"); }
  PropertyGroup* masks() const { return props->group("ADBE Mask Parade"); }
  PropertyGroup* styles() const { return props->group("ADBE Layer Styles"); }
  PropertyGroup* material() const { return props->group("ADBE Material Options Group"); }
  PropertyGroup* text() const { return props->group("ADBE Text Properties"); }
  PropertyGroup* shapes() const { return props->group("ADBE Root Vectors Group"); }
  PropertyGroup* cameraOptions() const { return props->group("ADBE Camera Options Group"); }
  PropertyGroup* lightOptions() const { return props->group("ADBE Light Options Group"); }
  Property* marker() const { return props->prop("ADBE Marker"); }
  Property* timeRemapProp() const { return props->prop("ADBE Time Remapping"); }
};
using LayerPtr = std::shared_ptr<const Layer>;

enum class ItemKind : uint8_t { Folder, Comp, Footage };

struct Item {
  ItemId id = 0;
  ItemId parent = 0;  // folder; 0 = project root
  std::string name;
  std::string comment;
  int label = 0;
  std::shared_ptr<const aep::Chunk> raw;
  virtual ~Item() = default;
  virtual ItemKind kind() const = 0;
  virtual std::shared_ptr<Item> clone() const = 0;
};
using ItemPtr = std::shared_ptr<const Item>;

struct Folder final : Item {
  ItemKind kind() const override { return ItemKind::Folder; }
  std::shared_ptr<Item> clone() const override { return std::make_shared<Folder>(*this); }
};

struct Comp final : Item {
  int width = 1920, height = 1080;
  double par = 1;
  double fps = 30;
  double duration = 10;
  double displayStart = 0;  // seconds shown at the first frame
  Color background{0, 0, 0, 1};
  double workStart = 0, workEnd = 0;  // workEnd <= workStart means the whole comp
  double shutterAngle = 180, shutterPhase = -90;
  int motionBlurSamples = 16, motionBlurLimit = 128;
  bool motionBlur = true, frameBlending = false, hideShy = false, draft3d = false;
  bool preserveFps = false, preserveResolution = false;
  bool dropFrame = false;
  int resolution = 1;               // preview downsample chosen for this comp: 1, 2, 3, 4...
  std::string renderer = "ADBE Escher";  // "ADBE Escher" = Classic 3D
  double currentTime = 0;
  std::vector<LayerPtr> layers;     // front/top layer first
  std::vector<std::pair<double, MarkerPtr>> markers;
  std::vector<std::pair<bool, double>> guides;  // (horizontal?, position)
  /// Essential Graphics panel name and controllers, kept as imported.
  std::string essentialName;

  ItemKind kind() const override { return ItemKind::Comp; }
  std::shared_ptr<Item> clone() const override { return std::make_shared<Comp>(*this); }

  double frameDuration() const { return 1.0 / fps; }
  int frameCount() const { return std::max(1, int(std::lround(duration * fps))); }
  int frameAt(double t) const { return int(std::floor(t * fps + 1e-6)); }
  double timeOf(int frame) const { return frame / fps; }
  double snap(double t) const { return std::round(t * fps) / fps; }
  const Layer* layer(LayerId id) const;
  int indexOf(LayerId id) const;  // 0-based from the top, -1 if absent
};
using CompPtr = std::shared_ptr<const Comp>;

struct Footage final : Item {
  enum class Type : uint8_t { File, Solid, Placeholder } type = Type::Solid;
  int width = 0, height = 0;
  double par = 1;
  double duration = 0;       // seconds; 0 for stills and solids
  double fps = 0;            // 0 for stills and solids
  bool hasVideo = true, hasAudio = false;

  Color color{1, 1, 1, 1};   // Solid

  std::string path;          // File: as found on this machine
  std::string storedPath;    // File: as written in the project, possibly a Windows path
  bool missing = false;
  bool sequence = false;     // numbered stills
  int seqStart = 0, seqEnd = 0;
  std::string psdLayer;      // when one layer of a layered file is used
  int psdLayerId = -1;

  enum class Alpha : uint8_t { Straight, Premultiplied, Ignore, Guess } alpha = Alpha::Guess;
  bool invertAlpha = false;
  Color matteColor{0, 0, 0, 1};
  double conformFps = 0;     // 0 = use the file's own rate
  int loop = 1;
  enum class Fields : uint8_t { Off, Upper, Lower } fields = Fields::Off;

  ItemKind kind() const override { return ItemKind::Footage; }
  std::shared_ptr<Item> clone() const override { return std::make_shared<Footage>(*this); }
  double effectiveFps() const { return conformFps > 0 ? conformFps : fps; }
  bool still() const { return type == Type::File && duration <= 0; }
};
using FootagePtr = std::shared_ptr<const Footage>;

struct OutputModule {
  std::string format = "H.264";  // see media/export.h for the list
  std::string path;
  bool video = true, audio = true, alpha = false, straightAlpha = false;
  int depth = 8;
  Vec2 resizeTo{0, 0};           // 0 = no resize
  double videoBitrateMbps = 0;   // 0 = quality based
  int quality = 80;
  double audioRate = 48000;
};
struct RenderItem {
  ItemId comp = 0;
  double start = 0, duration = 0;  // duration 0 = work area
  int resolution = 1;
  double fps = 0;                  // 0 = comp's
  enum class Status : uint8_t { Queued, Unqueued, Rendering, Done, Failed, Stopped } status = Status::Queued;
  std::string message;
  std::vector<OutputModule> outputs;
};

struct Project {
  std::string path;       // empty for an unsaved project
  std::string aeVersion;  // version string of the application that wrote it
  int bitsPerChannel = 8;                 // 8, 16 or 32
  bool linearBlending = false;            // blend colours using 1.0 gamma
  bool linearizeWorkingSpace = false;
  std::string workingSpace;               // "" = none
  bool legacyExpressions = false;         // ExtendScript engine instead of JavaScript
  double audioSampleRate = 48000;
  int timeDisplay = 0;                    // 0 timecode, 1 frames, 2 feet + frames
  std::map<ItemId, ItemPtr> items;        // every item by id
  std::vector<ItemId> order;              // project panel order; parents may come after children
  std::vector<RenderItem> renderQueue;
  ItemId activeComp = 0;
  uint32_t nextId = 1;                    // ids for new items and layers
  std::shared_ptr<const aep::Chunk> raw;  // the file it was loaded from
  std::vector<std::string> warnings;      // things the loader could not represent

  ItemPtr item(ItemId id) const;
  CompPtr comp(ItemId id) const;
  FootagePtr footage(ItemId id) const;
  std::vector<ItemId> childrenOf(ItemId folder) const;  // in panel order
  std::string layerName(const Layer& l) const;          // own name or source name
  /// Pixel size and aspect of a layer's own content before any transform (comp size for text and shapes).
  struct SourceInfo { int width = 0, height = 0; double par = 1, duration = 0, fps = 0; };
  SourceInfo sourceInfo(const Comp& c, const Layer& l) const;
};
using ProjectPtr = std::shared_ptr<const Project>;

/// Copy-on-write access to a project. Get objects through it, change them, then take the result with finish().
class ProjectEditor {
 public:
  explicit ProjectEditor(const Project& base);
  explicit ProjectEditor(ProjectPtr base) : ProjectEditor(*base) {}
  Project& project() { return p_; }
  Item& item(ItemId id);
  Comp& comp(ItemId id);
  Footage& footage(ItemId id);
  /// The returned layer belongs to this edit; its id and position in the comp do not change.
  Layer& layer(ItemId comp, LayerId id);

  uint32_t newId() { return p_.nextId++; }
  ItemId addItem(std::shared_ptr<Item> it, ItemId parent = 0);
  /// Removes an item, its folder contents, and every layer that used it.
  void removeItem(ItemId id);
  Layer& addLayer(ItemId comp, std::unique_ptr<Layer> l, int index = 0);  // assigns an id when it has none
  /// Clears parent and matte references to the removed layer.
  void removeLayer(ItemId comp, LayerId id);
  void moveLayer(ItemId comp, LayerId id, int toIndex);
  LayerId duplicateLayer(ItemId comp, LayerId id);  // new layer goes directly above
  ProjectPtr finish();

 private:
  Project p_;
  std::map<ItemId, std::shared_ptr<Item>> own_;                         // items already copied for this edit
  std::map<std::pair<ItemId, LayerId>, std::shared_ptr<Layer>> layers_;  // likewise layers
};

}  // namespace aa
