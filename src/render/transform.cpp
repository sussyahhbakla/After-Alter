// The matrices follow py-aep's resolvers/transform.py (MIT, see THIRD_PARTY.md), which was compared with After Effects
// 2026 down to the last bit; the order of the steps is After Effects' own, for its rounding.
#include "render/transform.h"

#include <vector>

namespace aa {
namespace {

using Vec3d = std::array<double, 3>;

// --- Rotations ---------------------------------------------------------------

/// Rotation by `radians` about `axis`, which need not be normalized.
Mat4 axisRotation(Vec3 axis, double radians) {
  double inv = 1.0 / axis.length();
  double x = inv * axis.x, y = inv * axis.y, z = inv * axis.z;
  double c = std::cos(radians), s = std::sin(radians), t = 1.0 - c;
  double xt = x * t, yz = y * t * z;
  return {{xt * x + c, xt * y - z * s, y * s + xt * z, 0, z * s + xt * y, y * t * y + c, yz - x * s, 0,
           xt * z - y * s, x * s + yz, z * t * z + c, 0, 0, 0, 0, 1}};
}

/// `rotation` turned about its own X, Y, then Z axis, each axis where the turns before left it.
Mat4 turned(Mat4 rotation, Vec3 degrees) {
  const Vec3d a{deg2rad(degrees.x), deg2rad(degrees.y), deg2rad(degrees.z)};
  for (int k = 0; k < 3; ++k) {
    Vec3 axis{rotation(0, k), rotation(1, k), rotation(2, k)};
    if (std::abs(axis.x) < 1e-12 && std::abs(axis.y) < 1e-12 && std::abs(axis.z) < 1e-12) continue;
    rotation = axisRotation(axis, a[size_t(k)]) * rotation;
  }
  return rotation;
}

/// Turns the z axis from `eye` towards `target` with the x axis kept level: how two-node cameras aim, and how layers
/// follow a path in 3D or face the camera.
Mat4 lookAt(Vec3 eye, Vec3 target) {
  Vec3 forward = target - eye;
  double length = forward.length();
  if (length >= 1e-12) forward = forward * (1.0 / length);
  Vec3 x{forward.z, 0.0, -forward.x}, y = cross(forward, x);
  double xl = x.length(), yl = y.length();
  if (xl < 1e-12 && yl < 1e-12) {
    if (length < 1e-12) return {};  // nowhere to look
    // Straight up or down, where "level" has no meaning, After Effects makes a quarter turn about x.
    return axisRotation({1, 0, 0}, forward.y < 0 ? kPi / 2 : -kPi / 2);
  }
  if (xl >= 1e-12) x = x * (1.0 / xl);
  if (yl >= 1e-12) y = y * (1.0 / yl);
  return {{x.x, y.x, forward.x, 0, x.y, y.y, forward.y, 0, x.z, y.z, forward.z, 0, 0, 0, 0, 1}};
}

/// The rotation in a matrix, with translation, scale and mirroring divided out.
Mat4 rotationPart(const Mat4& m) {
  Vec3 x = Vec3{m(0, 0), m(1, 0), m(2, 0)}.normalized();
  Vec3 y{m(0, 1), m(1, 1), m(2, 1)}, z{m(0, 2), m(1, 2), m(2, 2)};
  y = (y - x * dot(x, y)).normalized();
  Vec3 n = cross(x, y);
  if (n.length() < 1e-9) return {};
  // After Effects reads a mirrored matrix as a scale that is negative on all three axes.
  if (dot(n, z) < 0) { x = -x; y = -y; }
  z = cross(x, y);
  return {{x.x, y.x, z.x, 0, x.y, y.y, z.y, 0, x.z, y.z, z.z, 0, 0, 0, 0, 1}};
}
Mat4 transposed(const Mat4& m) {
  Mat4 r;
  for (int i = 0; i < 4; ++i)
    for (int j = 0; j < 4; ++j) r(i, j) = m(j, i);
  return r;
}

Mat4 stretchX(double k) { return Mat4::scale({k, 1, 1}); }

// --- One layer -----------------------------------------------------------------

/// Cameras and lights: placed by position and rotation alone, and always in 3D.
bool isRig(const Layer& l) { return l.kind == LayerKind::Camera || l.kind == LayerKind::Light; }

/// Pixel aspect of a layer's own pixels.
double sourceAspect(const Project& p, const Layer& l) {
  double a = 1;
  if (l.kind == LayerKind::Footage && l.source) {
    if (auto f = p.footage(l.source)) a = f->par;
    else if (auto k = p.comp(l.source)) a = k->par;
  }
  return a > 0 ? a : 1;
}
double compAspect(const Comp& c) { return c.par > 0 ? c.par : 1; }
/// Pixel aspect of the space a layer's Position is measured in.
double spaceAspect(const Project& p, const Comp& c, const Layer& l) {
  const Layer* parent = c.layer(l.parent);
  return !parent ? compAspect(c) : isRig(*parent) ? 1 : sourceAspect(p, *parent);
}

/// Reads one layer's transform properties at one moment.
struct Reader {
  Evaluator& ev;
  const Comp& c;
  double t;
  /// Off while placing the camera itself, whose parents cannot turn towards it.
  bool cameraKnown = true;

  Vec3 vec(const Layer& l, const char* match, Vec3 fallback = {}) const {
    return ev.get(c, l, l.transform(), match, t, fallback).vec3();
  }
  double num(const Layer& l, const char* match) const { return ev.num(c, l, l.transform(), match, t); }

  Vec3 positionAt(const Layer& l, double time) const {
    auto* g = l.transform();
    auto* p = g ? g->prop("ADBE Position") : nullptr;
    if (p && p->separated)
      return {ev.num(c, l, g, "ADBE Position_0", time), ev.num(c, l, g, "ADBE Position_1", time),
              ev.num(c, l, g, "ADBE Position_2", time)};
    return p ? ev.value(c, l, *p, time).vec3() : Vec3{};
  }

  bool headingAt(const Layer& l, Vec3& direction) const;
  Mat4 towardsCamera(const Layer& l, Vec3 position, const Mat4& parentWorld, double aspect) const;
  Mat4 rig(const Layer& l, double aspect) const;
  Mat4 flatRig(const Layer& l) const;
  Mat4 local(const Layer& l, bool flat, const Mat4& parentWorld) const;
  Mat4 world(const Layer& l) const;
};

/// Where the layer is moving to. False when its position does not change.
bool Reader::headingAt(const Layer& l, Vec3& direction) const {
  auto* g = l.transform();
  auto* p = g ? g->prop("ADBE Position") : nullptr;
  if (!p) return false;
  const Property* parts[4] = {p, nullptr, nullptr, nullptr};
  if (p->separated) {
    parts[0] = g->prop("ADBE Position_0");
    parts[1] = g->prop("ADBE Position_1");
    parts[2] = g->prop("ADBE Position_2");
  } else if (!p->hasExpression()) {
    return p->pathDirectionAt(l.toLayerTime(t), direction);
  }
  // No single path to ask: compare the position just before and after. Outside the keys the last movement counts,
  // as it does for a path.
  bool varies = false, expression = false;
  double first = std::numeric_limits<double>::infinity(), last = -first;
  for (auto* q : parts) {
    if (!q) continue;
    varies |= Evaluator::varies(*q);
    expression |= q->hasExpression();
    if (!q->keys.empty()) {
      first = std::min(first, q->keys.front().time);
      last = std::max(last, q->keys.back().time);
    }
  }
  if (!varies) return false;
  constexpr double h = 1e-3;
  double a = l.toLayerTime(t) - h, b = a + 2 * h;
  if (!expression) {
    if (last - first < 4 * h) return false;
    if (a < first) { a = first; b = first + h; }
    if (b > last) { b = last; a = last - h; }
  }
  direction = positionAt(l, l.toCompTime(b)) - positionAt(l, l.toCompTime(a));
  return direction.length() > 1e-7;
}

/// The rotation, in the parent's space, that makes the layer face the camera.
Mat4 Reader::towardsCamera(const Layer& l, Vec3 position, const Mat4& parentWorld, double aspect) const {
  Vec3 eye = activeCamera(ev, c, t).position;
  const Mat4 square = stretchX(compAspect(c));
  if (!c.layer(l.parent)) return lookAt(square.apply(eye), square.apply(position));
  // The parent carries the layer around, but the layer keeps facing the camera, upright in the world.
  Mat4 facing = lookAt(square.apply(eye), square.apply(parentWorld.apply(position)));
  return transposed(rotationPart(square * parentWorld * stretchX(1 / aspect))) * facing;
}

/// A camera's or light's own matrix: no anchor point and no scale. Two-node rigs look at their point of interest,
/// which is stored as the anchor point; point and ambient lights have one too, but do not turn.
Mat4 Reader::rig(const Layer& l, double aspect) const {
  Vec3 position = positionAt(l, t), heading;
  Mat4 aim;
  if (l.autoOrient == AutoOrient::AlongPath) {
    if (headingAt(l, heading)) aim = lookAt({}, heading);
  } else if (l.autoOrient != AutoOrient::Off && (l.kind == LayerKind::Camera || l.lightType <= 1)) {
    Vec3 target = vec(l, "ADBE Anchor Point");
    aim = lookAt({position.x * aspect, position.y, position.z}, {target.x * aspect, target.y, target.z});
  }
  aim = turned(aim, vec(l, "ADBE Orientation"));
  aim = turned(aim, {num(l, "ADBE Rotate X"), num(l, "ADBE Rotate Y"), num(l, "ADBE Rotate Z")});
  return Mat4::translate(position) * (stretchX(1 / aspect) * aim);
}

/// Above a 2D layer a camera or light acts like a 2D layer anchored on the middle of the comp.
Mat4 Reader::flatRig(const Layer& l) const {
  Vec3 p = positionAt(l, t);
  return Mat4::translate({p.x, p.y, 0}) * Mat4::rotateZ(num(l, "ADBE Rotate Z")) *
         Mat4::translate({-c.width / 2.0, -c.height / 2.0, 0});
}

Mat4 Reader::local(const Layer& l, bool flat, const Mat4& parentWorld) const {
  const double space = spaceAspect(ev.project(), c, l);
  if (isRig(l)) return flat ? flatRig(l) : rig(l, space);

  const double own = sourceAspect(ev.project(), l);
  const Vec3 p = positionAt(l, t), a = vec(l, "ADBE Anchor Point"), s = vec(l, "ADBE Scale", {100, 100, 100});
  double rz = num(l, "ADBE Rotate Z");
  Vec3 heading;
  if (flat) {
    if (l.autoOrient == AutoOrient::AlongPath && headingAt(l, heading)) rz += rad2deg(std::atan2(heading.y, heading.x));
    Mat4 m = Mat4::translate({-a.x, -a.y, 0});
    if (own != 1) m = stretchX(own) * m;
    double sx = s.x * 0.01, sy = s.y * 0.01;
    if (sx != 1 || sy != 1) m = Mat4::scale({sx, sy, 1}) * m;
    rz = std::fmod(rz, 360.0);
    if (rz != 0) m = Mat4::rotateZ(rz) * m;
    if (space != 1) m = stretchX(1 / space) * m;
    return Mat4::translate({p.x, p.y, 0}) * m;
  }

  Mat4 rotation;
  if (l.autoOrient == AutoOrient::AlongPath) {
    if (headingAt(l, heading)) rotation = lookAt({}, heading);
  } else if (l.autoOrient != AutoOrient::Off && cameraKnown) {
    rotation = towardsCamera(l, p, parentWorld, space);
  }
  rotation = turned(rotation, vec(l, "ADBE Orientation"));
  rotation = turned(rotation, {num(l, "ADBE Rotate X"), num(l, "ADBE Rotate Y"), rz});
  Mat4 m = Mat4::translate(-a);
  m = stretchX(own) * m;
  m = Mat4::scale({s.x * 0.01, s.y * 0.01, s.z * 0.01}) * m;
  return Mat4::translate(p) * (stretchX(1 / space) * (rotation * m));
}

Mat4 Reader::world(const Layer& layer) const {
  // A 2D layer flattens everything above it; layers below keep their depth.
  std::vector<std::pair<const Layer*, bool>> chain;
  bool flat = false;
  for (const Layer* l = &layer; l && chain.size() < 1000; l = c.layer(l->parent)) {
    flat |= !isRig(*l) && !l->threeD;
    chain.push_back({l, flat});
  }
  Mat4 m;
  for (size_t i = chain.size(); i-- > 0;) m = m * local(*chain[i].first, chain[i].second, m);
  return m;
}

/// Wipes rounding noise, so that a layer placed on whole pixels is recognised as such.
double tidy(double v, double tolerance) {
  double r = std::round(v);
  return std::abs(v - r) < tolerance ? r : v;
}

/// 0 pictures, 1 cameras, 2 lights: soloing isolates a layer among its own kind.
int soloGroup(const Layer& l) { return l.kind == LayerKind::Camera ? 1 : l.kind == LayerKind::Light ? 2 : 0; }

/// The view of a 50 mm lens on 36 mm film. After Effects stores the angle with 8 decimals, hence the odd digits.
double defaultZoom(const Comp& c) {
  return std::max(1.0, std::round(c.width * compAspect(c) / 0.7200000000187322 * 1e8) / 1e8);
}

}  // namespace

// --- Public ---------------------------------------------------------------------

Camera::Projected Camera::project(Vec3 w, const Comp& c) const {
  Vec3 p = view.apply(w);
  if (p.z <= 1e-6) return {{}, p.z, true};
  double k = zoom / p.z;
  return {{c.width / 2.0 + p.x * k / compAspect(c), c.height / 2.0 + p.y * k}, p.z, false};
}

Mat4 localMatrix(Evaluator& ev, const Comp& c, const Layer& l, double t) {
  Reader r{ev, c, t};
  const Layer* parent = c.layer(l.parent);
  bool facesCamera = l.threeD && !isRig(l) && l.autoOrient != AutoOrient::Off && l.autoOrient != AutoOrient::AlongPath;
  return r.local(l, !isRig(l) && !l.threeD, parent && facesCamera ? r.world(*parent) : Mat4{});
}

Mat4 worldMatrix(Evaluator& ev, const Comp& c, const Layer& l, double t) { return Reader{ev, c, t}.world(l); }

Camera cameraFrom(Evaluator& ev, const Comp& c, const Layer& l, double t) {
  Camera cam;
  cam.layer = l.id;
  Mat4 world = Reader{ev, c, t, false}.world(l);
  cam.position = world.apply({});
  // A scaled parent moves the camera but must not change what a unit of depth is, or focus distances would shift.
  Vec3 forward = world.applyVector({0, 0, 1});
  double unit = Vec3{forward.x * compAspect(c), forward.y, forward.z}.length();
  if (unit > 0 && world.invertible()) {
    cam.view = Mat4::scale({unit, unit, unit}) * world.inverse();
  } else {
    cam.view = transposed(rotationPart(stretchX(compAspect(c)) * world)) * stretchX(compAspect(c)) * Mat4::translate(-cam.position);
  }
  auto* g = l.cameraOptions();
  auto num = [&](const char* match, double fallback) { return ev.num(c, l, g, match, t, fallback); };
  cam.zoom = std::max(num("ADBE Camera Zoom", 0), 0.0);
  if (cam.zoom <= 0) cam.zoom = defaultZoom(c);
  cam.depthOfField = num("ADBE Camera Depth of Field", 0) != 0;
  cam.focusDistance = num("ADBE Camera Focus Distance", cam.zoom);
  cam.aperture = num("ADBE Camera Aperture", 0);
  cam.blurLevel = num("ADBE Camera Blur Level", 100) / 100;
  Vec2 split = ev.get(c, l, g, "ADBE Camera Split Blur Level", t, Vec2{100, 100}).vec2();
  cam.nearBlur = split.x / 100;
  cam.farBlur = split.y / 100;
  cam.focusAreaWidth = num("ADBE Camera Focus Area Width", 0);
  cam.irisShape = clamp(int(std::lround(num("ADBE Iris Shape", 1))), 1, 10);
  cam.irisRotation = num("ADBE Iris Rotation", 0);
  cam.irisRoundness = num("ADBE Iris Roundness", 0) / 100;
  cam.irisAspect = num("ADBE Iris Aspect Ratio", 1);
  cam.diffraction = num("ADBE Iris Diffraction Fringe", 0) / 100;
  cam.highlightGain = num("ADBE Iris Highlight Gain", 0) / 100;
  cam.highlightThreshold = num("ADBE Iris Highlight Threshold", 1);
  cam.highlightSaturation = num("ADBE Iris Hightlight Saturation", 0) / 100;
  return cam;
}

Camera activeCamera(Evaluator& ev, const Comp& c, double t) {
  for (auto& l : c.layers)
    if (l->kind == LayerKind::Camera && layerShown(c, *l, t)) return cameraFrom(ev, c, *l, t);
  Camera cam;
  cam.zoom = defaultZoom(c);
  cam.focusDistance = cam.zoom;
  cam.position = {c.width / 2.0, c.height / 2.0, -cam.zoom};
  cam.view = stretchX(compAspect(c)) * Mat4::translate(-cam.position);
  return cam;
}

bool planeToComp(const Mat4& world, const Camera& cam, const Comp& c, Mat3& out) {
  const Mat4 v = cam.view * world;
  const double kx = cam.zoom / compAspect(c), ky = cam.zoom, cx = c.width / 2.0, cy = c.height / 2.0;
  const double d = v(2, 3);
  // 1e-13 per pixel of layer moves nothing by a visible amount: the layer is parallel to the picture.
  if (std::abs(v(2, 0)) < 1e-13 * std::abs(d) && std::abs(v(2, 1)) < 1e-13 * std::abs(d)) {
    if (d <= 1e-6) return false;
    const double x = kx / d, y = ky / d;
    out = Mat3{{tidy(x * v(0, 0), 1e-13), tidy(x * v(0, 1), 1e-13), tidy(cx + x * v(0, 3), 1e-10),
                tidy(y * v(1, 0), 1e-13), tidy(y * v(1, 1), 1e-13), tidy(cy + y * v(1, 3), 1e-10), 0, 0, 1}};
    return out.invertible();
  }
  for (int i = 0; i < 3; ++i) {
    int from = i == 2 ? 3 : i;
    double w = v(2, from);
    out(0, i) = kx * v(0, from) + cx * w;
    out(1, i) = ky * v(1, from) + cy * w;
    out(2, i) = w;
  }
  if (std::abs(d) > 1e-6)
    for (double& e : out.m) e /= std::abs(d);
  // Edge-on when the eye lies in the layer's plane, whatever the layer's size and distance.
  Vec3 x{v(0, 0), v(1, 0), v(2, 0)}, y{v(0, 1), v(1, 1), v(2, 1)}, o{v(0, 3), v(1, 3), v(2, 3)};
  Vec3 n = cross(x, y);
  double nl = n.length();
  return nl > 1e-12 && std::abs(dot(n / nl, o)) > 1e-7 && std::isfinite(nl) && std::isfinite(d);
}

bool layerToComp(Evaluator& ev, const Comp& c, const Layer& l, double t, const Camera& cam, Mat3& out) {
  Mat4 m = worldMatrix(ev, c, l, t);
  if (!l.threeD) {
    out = Mat3{{m(0, 0), m(0, 1), m(0, 3), m(1, 0), m(1, 1), m(1, 3), 0, 0, 1}};
    return out.invertible();
  }
  if (!planeToComp(m, cam, c, out)) return false;
  auto inFront = [&](const RectD& r) {
    for (Vec2 p : {Vec2{r.x0, r.y0}, Vec2{r.x1, r.y0}, Vec2{r.x1, r.y1}, Vec2{r.x0, r.y1}})
      if (out.m[6] * p.x + out.m[7] * p.y + out.m[8] > 0) return true;
    return false;
  };
  auto s = ev.project().sourceInfo(c, l);
  if (inFront({0, 0, double(s.width), double(s.height)})) return true;
  // Text and shapes may lie outside the nominal size; measuring them is slow, so only ask when it matters.
  return (l.kind == LayerKind::Text || l.kind == LayerKind::Shape) && inFront(contentRect(ev, c, l, t, true));
}

double layerOpacity(Evaluator& ev, const Comp& c, const Layer& l, double t) {
  return clamp01(ev.num(c, l, l.transform(), "ADBE Opacity", t, 100) / 100);
}

bool layerShown(const Comp& c, const Layer& l, double t) {
  if (!l.visible || !l.activeAt(t)) return false;
  if (l.solo) return true;
  for (auto& o : c.layers)
    if (o->solo && soloGroup(*o) == soloGroup(l)) return false;
  return true;
}

}  // namespace aa
