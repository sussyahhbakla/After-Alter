// Layer placement: parenting, 3D, auto-orientation and cameras.
//
// Spaces. "Layer" space is a layer's own pixels (square for text and shapes), origin at its top left corner.
// "World" space is the comp: x right, y down, z into the screen, comp pixels at z = 0. "Camera" space has the camera
// at the origin looking down +z. "Comp" space is 2D pixels of the finished frame at full resolution.
#pragma once
#include "render/evaluator.h"

namespace aa {

struct Camera {
  LayerId layer = 0;             // 0: no camera layer, After Effects' default view
  Mat4 view;                     // world -> camera space
  double zoom = 1;               // distance at which one world unit covers one comp pixel
  Vec3 position;
  bool depthOfField = false;
  double focusDistance = 0, aperture = 0, blurLevel = 1;
  int irisShape = 1;             // menu number
  double irisRotation = 0, irisRoundness = 0, irisAspect = 1, diffraction = 0;
  double highlightGain = 0, highlightThreshold = 1, highlightSaturation = 0;
  /// World point to comp pixel. Points at or behind the camera have `behind` set.
  struct Projected { Vec2 p; double depth; bool behind; };
  Projected project(Vec3 world, const Comp& c) const;
};

/// Layer space -> the space of its parent (or the world): position, auto-orientation, rotation, skew-free scale and
/// anchor point. For a 2D layer this is a matrix in the z = 0 plane.
Mat4 localMatrix(Evaluator& ev, const Comp& c, const Layer& l, double compTime);
/// Layer space -> world, through all parents.
Mat4 worldMatrix(Evaluator& ev, const Comp& c, const Layer& l, double compTime);

/// The topmost active camera layer, or the default view.
Camera activeCamera(Evaluator& ev, const Comp& c, double compTime);
Camera cameraFrom(Evaluator& ev, const Comp& c, const Layer& cameraLayer, double compTime);

/// Layer space (z = 0) -> comp pixels, including the camera for 3D layers. False when the layer is edge-on or
/// entirely behind the camera.
bool layerToComp(Evaluator& ev, const Comp& c, const Layer& l, double compTime, const Camera& cam, Mat3& out);

/// 0..1.
double layerOpacity(Evaluator& ev, const Comp& c, const Layer& l, double compTime);

/// Whether a layer takes part in the picture at this time, considering its switches, solo and in/out points.
bool layerShown(const Comp& c, const Layer& l, double compTime);

}  // namespace aa
