#include "render/transform.h"

namespace aa {

Camera::Projected Camera::project(Vec3 w, const Comp& c) const {
  Vec3 p = view.apply(w);
  if (p.z <= 1e-6) return {{}, p.z, true};
  double k = zoom / p.z;
  return {{c.width / 2.0 + p.x * k, c.height / 2.0 + p.y * k}, p.z, false};
}

Mat4 localMatrix(Evaluator& ev, const Comp& c, const Layer& l, double t) {
  auto* g = l.transform();
  Vec3 a = ev.get(c, l, g, "ADBE Anchor Point", t).vec3(), p = ev.get(c, l, g, "ADBE Position", t).vec3();
  Vec3 s = ev.get(c, l, g, "ADBE Scale", t, Vec3{100, 100, 100}).vec3() / 100;
  double r = ev.num(c, l, g, "ADBE Rotate Z", t);
  if (!l.threeD) { a.z = p.z = 0; s.z = 1; }
  return Mat4::translate(p) * Mat4::rotateZ(r) * Mat4::scale(s) * Mat4::translate(-a);
}
Mat4 worldMatrix(Evaluator& ev, const Comp& c, const Layer& l, double t) {
  Mat4 m = localMatrix(ev, c, l, t);
  const Layer* p = c.layer(l.parent);
  for (int guard = 0; p && guard < 1000; p = c.layer(p->parent), ++guard) m = localMatrix(ev, c, *p, t) * m;
  return m;
}
Camera cameraFrom(Evaluator&, const Comp& c, const Layer& l, double) {
  Camera cam;
  cam.layer = l.id;
  cam.zoom = c.width * 50.0 / 36.0;
  cam.position = {c.width / 2.0, c.height / 2.0, -cam.zoom};
  cam.view = Mat4::translate(-cam.position);
  return cam;
}
Camera activeCamera(Evaluator&, const Comp& c, double) {
  Camera cam;
  cam.zoom = c.width * 50.0 / 36.0;
  cam.position = {c.width / 2.0, c.height / 2.0, -cam.zoom};
  cam.view = Mat4::translate(-cam.position);
  return cam;
}
bool layerToComp(Evaluator& ev, const Comp& c, const Layer& l, double t, const Camera&, Mat3& out) {
  Mat4 m = worldMatrix(ev, c, l, t);
  out = Mat3{{m(0, 0), m(0, 1), m(0, 3), m(1, 0), m(1, 1), m(1, 3), 0, 0, 1}};
  return out.invertible();
}
double layerOpacity(Evaluator& ev, const Comp& c, const Layer& l, double t) {
  return clamp01(ev.num(c, l, l.transform(), "ADBE Opacity", t, 100) / 100);
}
bool layerShown(const Comp& c, const Layer& l, double t) {
  if (!l.visible || !l.activeAt(t)) return false;
  for (auto& o : c.layers)
    if (o->solo && o->hasPicture()) return l.solo;
  return true;
}

}  // namespace aa
