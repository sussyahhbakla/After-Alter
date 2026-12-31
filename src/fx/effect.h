// The effects API: how an effect is described, what it can ask for while rendering, and how it registers itself.
//
// An effect is a function from an image to an image:
//
//   namespace {
//   Image invert(Ctx& c, Image in) {
//     float mix = float(1 - c.f(2) / 100);                        // 1-based parameter positions
//     forEachPixel(in, [&](Px& p) { p.r += (1 - 2 * p.r) * mix; ... });
//     return in;
//   }
//   }  // namespace
//   AA_EFFECT("ADBE Invert", invert, Full, "", kStatic)
//
// Rules every effect follows:
//  * `in` is STRAIGHT alpha unless in.premul says otherwise. Call toPremul() before mixing neighbouring pixels.
//    Returning a premultiplied image is fine.
//  * Work in buffer pixels. Everything Ctx returns as a point or path is already in them: relative to the top left
//    corner of `in`, at render resolution. Multiply plain pixel distances by c.scale (or use c.len(i)).
//  * The result may be larger than the input: set ox/oy to where its corner lies. `in` always covers at least the
//    layer itself (c.layerRect), and may be bigger if an earlier effect grew it.
//  * Same inputs, same output, on any thread. Randomness comes from core/noise.h with a seed parameter.
//  * Do not clamp to 0..1; the renderer does when the project is 8 or 16 bits per channel.
#pragma once
#include <functional>
#include <memory>
#include <string>
#include <string_view>
#include <vector>

#include "core/image.h"
#include "core/parallel.h"
#include "media/audio.h"
#include "model/property.h"

namespace aa { struct Footage; }
namespace aa::fx {

/// Numbered as in the plug-in SDK and in project files.
enum class ParamType : uint8_t {
  Layer = 0, Slider = 1, FixedSlider = 2, Angle = 3, Checkbox = 4, Color = 5, Point = 6, Popup = 7, Custom = 8,
  NoData = 9, FloatSlider = 10, Arbitrary = 11, Path = 12, GroupStart = 13, GroupEnd = 14, Button = 15, Point3D = 18
};
PropType propTypeFor(ParamType t);

struct ParamDef {
  int index = 0;           // 1-based position: what expressions and Ctx use
  std::string matchName;   // "ADBE Drop Shadow-0002"; that number is an id, not the position
  std::string name;
  std::string label;       // text beside a checkbox
  ParamType type = ParamType::NoData;
  double min = -1e300, max = 1e300;
  double sliderMin = 0, sliderMax = 100;
  Value def;               // points: fraction of the layer size. Popups: 1-based. Colours: 0..1
  std::vector<std::string> choices;  // "(-" is a separator line
  int precision = 2;
  bool percent = false;    // displayed as a percentage of max
  Unit unit = Unit::None;
  uint32_t flags = 0, uiFlags = 0;
  bool canVary() const { return !(flags & 0x2) && type != ParamType::NoData; }
  bool startsCollapsed() const { return flags & 0x20; }
  bool invisible() const { return uiFlags & 0x208; }  // hidden everywhere, or from the effect controls
  bool disabled() const { return uiFlags & 0x20; }
  /// Mixes two custom data values for keyframes; set by the effect that owns the format.
  std::function<BlobPtr(const Blob&, const Blob&, double)> blend;
};

/// How close an effect is to the original. Shown to the user, so be honest.
enum class Status : uint8_t {
  Stub,     // does nothing; the layer passes through
  Partial,  // some options are ignored or the look differs noticeably
  Close,    // every option works; pixels differ slightly from After Effects
  Full      // the maths is known and matches
};
const char* statusName(Status s);

enum Traits : uint32_t {
  kNone = 0,
  kStatic = 1,     // output depends only on the parameters and the input picture, so it can be reused across frames
  kAudioOnly = 2,
};

class Ctx;
using RenderFn = std::function<Image(Ctx&, Image)>;
using AudioFn = std::function<AudioBuffer(Ctx&, AudioBuffer)>;

struct EffectDef {
  std::string matchName, name, category;  // empty category: usable by presets and projects, not listed in menus
  std::vector<ParamDef> params;           // params[i].index == i + 1
  RenderFn render;
  AudioFn audio;
  uint32_t traits = kNone;
  /// Keeps parameters in step that show one another's data: the sliders of Levels show the channel picked in its menu,
  /// whose real values live in a custom parameter. The interface calls it after the user changed parameter `index`,
  /// and with index 0 to refresh what the sliders show at another time or after loading. Usually empty.
  std::function<void(PropertyGroup&, int index, double layerTime)> changed;
  Status status = Status::Stub;
  std::string note;                       // what is missing or different, for the user
  std::string plugin;                     // path of the .aex that provides it, if any
  bool missing = false;                   // known only from a project file; the plug-in is not installed

  const ParamDef* param(int index) const { return index >= 1 && size_t(index) <= params.size() ? &params[size_t(index - 1)] : nullptr; }
  const ParamDef* find(std::string_view paramMatchName) const;
};

struct MaskInfo {
  std::string name;
  int index = 0;       // 1-based
  PathPtr path;        // buffer pixels
  int mode = 1;        // 0 none, 1 add, 2 subtract, 3 intersect, 4 lighten, 5 darken, 6 difference
  bool inverted = false;
  double opacity = 1;  // 0..1
  Vec2 feather;        // buffer pixels
  double expansion = 0;
};

struct CameraInfo {
  bool exists = false;   // false: After Effects' default camera
  Mat4 view;             // comp (world) space to camera space, camera at the origin looking down +z
  double zoom = 0;       // pixels
  Vec3 position;
  bool depthOfField = false;
  double focusDistance = 0, aperture = 0, blurLevel = 1;
};
struct LightInfo {
  int type = 2;          // 0 parallel, 1 spot, 2 point, 3 ambient
  Vec3 position, target;
  Color color{1, 1, 1, 1};
  double intensity = 1;  // 1 = 100 %
  double coneAngle = 90, coneFeather = 0.5;
};

/// Everything an effect may ask about the frame being rendered. Times are LAYER time in seconds.
class Ctx {
 public:
  virtual ~Ctx() = default;

  const EffectDef* def = nullptr;
  double time = 0;            // layer time of this frame
  double fps = 30;            // the comp's
  int frame = 0;              // comp frame number
  double compTime = 0;
  double scale = 1;           // render resolution: 1 full, 0.5 half, ...
  double par = 1;             // pixel aspect ratio of the input
  int bpc = 32;
  bool draft = false;         // layer quality set to Draft
  bool motionBlur = false;    // the layer and comp have motion blur on
  double shutterAngle = 180, shutterPhase = -90;
  RectD layerRect;            // the layer's own bounds, in buffer pixels of the input
  Vec2 origin;                // the input's ox, oy
  Vec2 compSize;              // full resolution
  uint64_t instance = 0;      // identifies this applied effect; stays the same from frame to frame
  uint64_t revision = 0;      // changes whenever any setting of it changes. Key simulation caches with both

  // --- Parameters at the current time, by 1-based position. ---
  const Value& value(int i) const { return size_t(i) < values_.size() ? values_[size_t(i)] : values_[0]; }
  double f(int i) const { return value(i).num(); }
  int i(int i) const { return int(std::lround(value(i).num())); }
  bool b(int i) const { return value(i).num() != 0; }
  double len(int i) const { return f(i) * scale; }                       // a distance in buffer pixels
  Vec2 pt(int i) const { return value(i).vec2() * scale - origin; }      // a position in buffer pixels
  Vec3 pt3(int i) const { Vec3 p = value(i).vec3() * scale; return {p.x - origin.x, p.y - origin.y, p.z}; }
  double angle(int i) const { return f(i); }                             // degrees, clockwise, may exceed 360
  Color color(int i) const { return value(i).color(); }
  Px px(int i) const { return toPx(value(i).color()); }
  BlobPtr blob(int i) const { return value(i).blob(); }                  // custom data, exactly as stored

  /// A parameter at another time (animated values, expressions included).
  virtual Value valueAt(int i, double layerTime) = 0;

  // --- Pictures. ---
  /// The layer chosen in a layer parameter, or null for None. In its own pixels at render scale, origin at its own
  /// top left corner; not resized to match the input.
  ImagePtr layer(int i) { return layerAt(i, time); }
  virtual ImagePtr layerAt(int i, double layerTime) = 0;
  /// This effect's own input at another time. Expensive: it renders everything before this effect again.
  virtual ImagePtr inputAt(double layerTime) = 0;

  // --- Masks. ---
  virtual std::vector<MaskInfo> masks(double layerTime) = 0;
  std::vector<MaskInfo> masks() { return masks(time); }
  /// The mask chosen in a path parameter, or null for None.
  PathPtr path(int i) {
    int want = this->i(i);
    for (auto& m : masks())
      if (m.index == want) return m.path;
    return nullptr;
  }

  // --- The footage behind this layer, for effects that read extra channels (depth, object ids, Cryptomatte). ---
  /// Null for anything but file footage. `sourceTime` receives the time inside the file for this frame.
  virtual std::shared_ptr<const Footage> footage(double& sourceTime) = 0;

  // --- Audio of the layer chosen in a layer parameter; stereo at `rate`. ---
  virtual AudioBuffer layerAudio(int i, double start, double duration, int rate) = 0;
  /// For audio effects: more of this effect's own input, from any time.
  virtual AudioBuffer audioInputAt(double start, double duration, int rate) = 0;

  // --- The 3D scene, for effects with a "Composition Camera" option. ---
  virtual CameraInfo camera(double layerTime) = 0;
  virtual std::vector<LightInfo> lights(double layerTime) = 0;
  virtual Mat4 layerToWorld(double layerTime) = 0;

  // --- Effects that keep more than flat parameters (Paint, Puppet) read their property tree directly. ---
  virtual const PropertyGroup* group() const = 0;
  virtual Value eval(const Property& p, double layerTime) = 0;

  virtual bool cancelled() const { return false; }

 protected:
  std::vector<Value> values_{Value(0.0)};  // [0] is what a missing parameter reads as
};

// --- Registration ------------------------------------------------------------------------------------------------

struct Registrar {
  Registrar(const char* match, RenderFn fn, Status s, const char* note = "", uint32_t traits = kNone);
  Registrar(const char* match, AudioFn fn, Status s, const char* note = "");
  /// Interpolation of a custom data parameter between keyframes. `param` is its match name.
  Registrar(const char* match, const char* param, std::function<BlobPtr(const Blob&, const Blob&, double)> blend);
  /// See EffectDef::changed.
  Registrar(const char* match, std::function<void(PropertyGroup&, int, double)> changed);
};
#define AA_FX_CAT2(a, b) a##b
#define AA_FX_CAT(a, b) AA_FX_CAT2(a, b)
/// AA_EFFECT(matchName, function, Full|Close|Partial, "note for the user", traits)
#define AA_EFFECT(match, fn, status, ...) \
  static const ::aa::fx::Registrar AA_FX_CAT(aaFx, __COUNTER__){match, ::aa::fx::RenderFn(fn), ::aa::fx::Status::status, __VA_ARGS__};
#define AA_AUDIO_EFFECT(match, fn, status, ...) \
  static const ::aa::fx::Registrar AA_FX_CAT(aaFx, __COUNTER__){match, ::aa::fx::AudioFn(fn), ::aa::fx::Status::status, __VA_ARGS__};
#define AA_CUSTOM_BLEND(match, param, fn) \
  static const ::aa::fx::Registrar AA_FX_CAT(aaFx, __COUNTER__){match, param, fn};
#define AA_PARAM_CHANGED(match, fn) \
  static const ::aa::fx::Registrar AA_FX_CAT(aaFx, __COUNTER__){ \
      match, std::function<void(::aa::PropertyGroup&, int, double)>(fn)};

// --- Registry ----------------------------------------------------------------------------------------------------

/// Null when unknown. Pointers stay valid for the life of the program.
const EffectDef* find(std::string_view matchName);
/// Every effect, sorted by category and name.
std::vector<const EffectDef*> all();
/// Adds an effect found at run time: a hosted plug-in, or one known only from a project file. When the match name
/// already exists the old definition is kept, unless `replace` is set, which swaps in the new implementation.
const EffectDef* add(EffectDef def, bool replace = false);
/// A new instance with default settings, ready to be put into a layer's "ADBE Effect Parade".
std::unique_ptr<PropertyGroup> instantiate(const EffectDef& def, Vec2 layerSize);
/// One parameter as a property (used by the loaders for parameters missing from a file).
std::unique_ptr<Property> makeParam(const ParamDef& p, Vec2 layerSize);

// --- Running an effect outside a project: tests, the command line, thumbnails --------------------------------------

struct ApplyOptions {
  double time = 0, fps = 30, scale = 1, par = 1;
  int bpc = 32;
  Vec2 compSize;                                    // default: the image size
  std::vector<std::pair<int, Value>> params;        // position, value; everything else is at its default
  std::vector<std::pair<int, ImagePtr>> layers;     // pictures for layer parameters
  std::vector<PathPtr> masks;                       // buffer pixels
  std::function<ImagePtr(double)> inputAt;          // default: the same image at every time
  std::function<AudioBuffer(double, double, int)> audio;  // (start, duration, rate)
  std::shared_ptr<const Footage> footage;
};
/// Throws std::runtime_error for an unknown effect or a stub.
Image apply(std::string_view matchName, Image in, const ApplyOptions& o = {});

// --- Helpers -----------------------------------------------------------------------------------------------------

template <class F> void forEachPixel(Image& im, F&& fn) {  // fn(Px&)
  parallelRows(im.height(), [&](int y0, int y1) {
    for (int y = y0; y < y1; ++y) {
      Px* r = im.row(y);
      for (int x = 0, w = im.width(); x < w; ++x) fn(r[x]);
    }
  });
}
template <class F> void forEachPixelXY(Image& im, F&& fn) {  // fn(Px&, int x, int y)
  parallelRows(im.height(), [&](int y0, int y1) {
    for (int y = y0; y < y1; ++y) {
      Px* r = im.row(y);
      for (int x = 0, w = im.width(); x < w; ++x) fn(r[x], x, y);
    }
  });
}
/// Mixes `original` back over `result` (0 = result only, 1 = original only); handles different sizes and alpha modes.
Image blendWithOriginal(const Image& original, Image result, double amount);

}  // namespace aa::fx
