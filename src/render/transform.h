// Layer placement: parenting, 3D, auto-orientation and cameras.
//
// Spaces. "Layer" space is a layer's own pixels (square for text and shapes), origin at its top left corner.
// "World" space is the comp: x right, y down, z into the screen, comp pixels at z = 0. "Camera" space has the camera
// at the origin looking down +z, measured in square pixels. "Comp" space is 2D pixels of the finished frame at full
// resolution. A comp's pixels may be non-square; the matrices take care of that.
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
  double highlightGain = 0, highlightThreshold = 1, highlightSaturation = 0;  // gain, saturation: 1 = 100 %
  double nearBlur = 1, farBlur = 1;  // extra blur levels in front of and behind the focus plane (version 26)
  double focusAreaWidth = 0;         // depth around the focus distance that stays sharp (version 26)
  /// World point to comp pixel. Points at or behind the camera have `behind` set.
  struct Projected { Vec2 p; double depth; bool behind; };
  Projected project(Vec3 world, const Comp& c) const;
};

/// Layer space -> the space of its parent (or the world): position, auto-orientation, rotation, skew-free scale and
/// anchor point. For a 2D layer this is a matrix in the z = 0 plane. Cameras and lights have no scale or anchor
/// point; their space starts at the camera and looks down +z.
Mat4 localMatrix(Evaluator& ev, const Comp& c, const Layer& l, double compTime);
/// Layer space -> world, through all parents.
Mat4 worldMatrix(Evaluator& ev, const Comp& c, const Layer& l, double compTime);

/// The topmost active camera layer, or the default view.
Camera activeCamera(Evaluator& ev, const Comp& c, double compTime);
Camera cameraFrom(Evaluator& ev, const Comp& c, const Layer& cameraLayer, double compTime);

/// Layer space (z = 0) -> comp pixels, including the camera for 3D layers. False when the layer is edge-on or
/// entirely behind the camera. A layer that is only partly behind the camera gives a matrix whose third row is <= 0
/// for the points behind it (and > 0 for all others): leave those out instead of dividing by it.
bool layerToComp(Evaluator& ev, const Comp& c, const Layer& l, double compTime, const Camera& cam, Mat3& out);

/// The same for any world matrix, e.g. one that includes a collapsed precomp's. Does not check for "behind".
bool planeToComp(const Mat4& world, const Camera& cam, const Comp& c, Mat3& out);

/// 0..1.
double layerOpacity(Evaluator& ev, const Comp& c, const Layer& l, double compTime);

/// Whether a layer takes part in the picture at this time, considering its switches, solo and in/out points. Solo
/// isolates a layer among its own kind: soloing a picture leaves cameras and lights alone.
bool layerShown(const Comp& c, const Layer& l, double compTime);

}  // namespace aa
