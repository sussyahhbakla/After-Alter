// Classic 3D: draws a run of 3D layers together, so that they can intersect, be lit, throw shadows on each other and
// go out of focus. The renderer collects each unbroken run of 3D layers and hands it over as one scene.
#pragma once
#include <vector>

#include "render/blend.h"
#include "render/transform.h"

namespace aa {

/// "Material Options" of a layer, resolved for one moment. Fractions, not percentages.
struct Material {
  enum class Shadows : uint8_t { Off, On, Only } castsShadows = Shadows::Off;
  double lightTransmission = 0;
  enum class Accepts : uint8_t { Off, On, Only } acceptsShadows = Accepts::On;
  bool acceptsLights = true;
  double ambient = 1, diffuse = 0.5, specularIntensity = 0.5, specularShininess = 0.05, metal = 1;
};

/// One flat picture placed in the world.
struct SceneLayer {
  LayerId id = 0;
  ImagePtr image;               // premultiplied; origin included
  double imageScale = 1;        // image pixels per layer pixel
  Mat4 toWorld;                 // layer pixels (z = 0) -> world
  double opacity = 1;
  BlendMode blend = BlendMode::Normal;
  bool preserveTransparency = false;
  std::shared_ptr<const Plane> matte;  // track matte coverage in comp buffer space, or null
  Material material;
  bool bicubic = false;
};

struct SceneLight {
  enum class Type : uint8_t { Parallel, Spot, Point, Ambient, Environment } type = Type::Point;
  Vec3 position, target;
  Color color{1, 1, 1, 1};
  double intensity = 1;                         // 1 = 100 %, may be negative
  double coneAngle = 90, coneFeather = 0.5;     // degrees, fraction
  enum class Falloff : uint8_t { None, Smooth, InverseSquare } falloff = Falloff::None;
  double radius = 0, falloffDistance = 0;
  bool castsShadows = false;
  double shadowDarkness = 1, shadowDiffusion = 0;
};

struct SceneOptions {
  double scale = 1;             // render resolution: comp buffer pixels per comp pixel
  bool lighting = true;         // false in draft: no lights, shadows or depth of field
  bool linear = false, clampColors = false;
  uint32_t seed = 0;
};

/// The settings of a layer or light at a comp time.
Material materialOf(Evaluator& ev, const Comp& c, const Layer& l, double compTime);
SceneLight lightOf(Evaluator& ev, const Comp& c, const Layer& light, double compTime);
/// Every light that is switched on and active at this time.
std::vector<SceneLight> lightsOf(Evaluator& ev, const Comp& c, double compTime);

/// Composites the layers onto `dst` (premultiplied comp buffer). `layers` is in timeline order, top first. Layers are
/// drawn from far to near, split where they cross, with the timeline order deciding ties. Without lights in the
/// comp, layers keep their own colours.
void renderScene(Image& dst, const Comp& c, const std::vector<SceneLayer>& layers, const Camera& camera,
                 const std::vector<SceneLight>& lights, const SceneOptions& o);

}  // namespace aa
