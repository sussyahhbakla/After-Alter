// Reference values were read from After Effects 2026 (via py-aep's test data).
#include "core/file.h"
#include "core/json.h"
#include "doctest.h"
#include "fx/effect.h"
#include "model/project.h"
#include "model/schema.h"

using namespace aa;
using doctest::Approx;

namespace {
Keyframe key(double t, Value v, Interp in = Interp::Linear, Interp out = Interp::Linear) {
  Keyframe k;
  k.time = t;
  k.value = std::move(v);
  k.in = in;
  k.out = out;
  return k;
}
}  // namespace

TEST_CASE("keyframes: linear motion path, After Effects' own numbers") {
  Property p("ADBE Position", PropType::TwoDSpatial, Vec2{});
  p.keys = {key(0, Vec2{0, 0}), key(5, Vec2{100, 0})};
  CHECK(p.valueAt(4.0 / 3).vec2().x == Approx(26.6774826).epsilon(1e-6));
  CHECK(p.valueAt(-1).vec2().x == 0);
  CHECK(p.valueAt(9).vec2().x == 100);
}

TEST_CASE("keyframes: curved path passes through the point After Effects reports") {
  Property p("ADBE Position", PropType::TwoDSpatial, Vec2{});
  p.keys = {key(0, Vec2{50, 50}), key(2, Vec2{350, 50})};
  p.keys[0].tanOut = {100, 200, 0};
  p.keys[1].tanIn = {-100, 200, 0};
  Vec2 m = p.valueAt(1).vec2();
  CHECK(m.x == Approx(200).epsilon(1e-4));
  CHECK(m.y == Approx(200).epsilon(1e-4));
}

TEST_CASE("keyframes: easing") {
  Property p("ADBE Opacity", PropType::OneD, 0.0);
  p.keys = {key(0, 0.0), key(2, 100.0, Interp::Bezier)};
  p.keys[1].easeIn[0] = {0, 90};
  CHECK(p.valueAt(1).num() == Approx(87.52).epsilon(1e-4));
}

TEST_CASE("keyframes: orientation takes the short way round") {
  Property p("ADBE Orientation", PropType::ThreeDSpatial, Vec3{});
  p.keys = {key(0, Vec3{0, 0, 0}), key(1, Vec3{45, 90, 30})};
  Vec3 v = p.valueAt(0.5).vec3();
  CHECK(v.x == Approx(22.0832).epsilon(1e-4));
  CHECK(v.y == Approx(42.8194).epsilon(1e-4));
  CHECK(v.z == Approx(22.0832).epsilon(1e-4));
}

TEST_CASE("keyframes: hold jumps at the next key") {
  Property p("ADBE Opacity", PropType::OneD, 0.0);
  p.keys = {key(0, 10.0, Interp::Hold, Interp::Hold), key(1, 90.0)};
  CHECK(p.valueAt(0.999).num() == 10);
  CHECK(p.valueAt(1).num() == 90);
}

TEST_CASE("keyframes: adding a key inside a curve leaves the curve alone") {
  Property p("ADBE Opacity", PropType::OneD, 0.0);
  p.keys = {key(0, 0.0, Interp::Bezier, Interp::Bezier), key(2, 100.0, Interp::Bezier, Interp::Bezier)};
  p.keys[0].easeOut[0] = {10, 60};
  p.keys[1].easeIn[0] = {5, 70};
  std::vector<double> before;
  for (int i = 0; i <= 40; ++i) before.push_back(p.valueAt(i / 20.0).num());
  p.setKey(0.8, p.valueAt(0.8));
  REQUIRE(p.keys.size() == 3);
  for (int i = 0; i <= 40; ++i) CHECK(p.valueAt(i / 20.0).num() == Approx(before[size_t(i)]).epsilon(1e-4));
}

TEST_CASE("schema: layers have After Effects' groups with sensible defaults") {
  Comp c;
  c.width = 400;
  c.height = 300;
  auto l = schema::newLayer(LayerKind::Shape, c, "S");
  REQUIRE(l->transform());
  CHECK(l->transform()->size() == 12);
  CHECK(l->transform()->prop("ADBE Position")->value.vec2() == Vec2{200, 150});
  CHECK(l->transform()->prop("ADBE Scale")->value.vec3() == Vec3{100, 100, 100});
  CHECK(l->shapes() != nullptr);
  CHECK(l->text() == nullptr);
  REQUIRE(l->styles());
  CHECK_FALSE(l->styles()->find("dropShadow/enabled")->enabled);
  CHECK(l->styles()->group("dropShadow/enabled")->prop("dropShadow/opacity")->value.num() == 75);
  auto cam = schema::newLayer(LayerKind::Camera, c);
  CHECK(cam->cameraOptions() != nullptr);
  CHECK(cam->effects() == nullptr);
  auto rect = schema::newShapeItem("ADBE Vector Shape - Rect");
  CHECK(rect->prop("ADBE Vector Rect Size")->value.vec2() == Vec2{100, 100});
  auto stroke = schema::newShapeItem("ADBE Vector Graphic - Stroke");
  CHECK(stroke->group("ADBE Vector Stroke Dashes")->empty());
  auto anim = schema::newTextAnimator("ADBE Text Position 3D", 1);
  CHECK(anim->group("ADBE Text Animator Properties")->size() == 1);
  CHECK(anim->group("ADBE Text Selectors")->size() == 1);
  auto mask = schema::newMask(std::make_shared<PathData>(), 1);
  CHECK(mask->prop(schema::kMaskMode)->value.num() == 1);
}

TEST_CASE("schema: completing a layer keeps what is there and is idempotent") {
  Project p;
  Comp c;
  Layer l;
  l.kind = LayerKind::Footage;
  auto& t = l.props->addGroup("ADBE Transform Group");
  t.addProp("ADBE Opacity", PropType::OneD, 40.0);
  schema::complete(l, p, c);
  CHECK(l.transform()->prop("ADBE Opacity")->value.num() == 40);
  CHECK(l.transform()->prop("ADBE Opacity")->defaultValue.num() == 100);
  int n = l.props->size();
  schema::complete(l, p, c);
  CHECK(l.props->size() == n);
  CHECK(l.transform()->size() == 12);
}

TEST_CASE("projects: edits copy only what they touch") {
  Project base;
  ProjectEditor e(base);
  auto comp = std::make_shared<Comp>();
  comp->name = "Main";
  ItemId c = e.addItem(comp);
  Comp dims;
  LayerId a = e.addLayer(c, schema::newLayer(LayerKind::Shape, dims, "A")).id;
  LayerId b = e.addLayer(c, schema::newLayer(LayerKind::Shape, dims, "B")).id;
  e.layer(c, b).parent = a;
  ProjectPtr p1 = e.finish();
  ProjectEditor f(p1);
  f.layer(c, a).transform()->prop("ADBE Opacity")->value = 10.0;
  ProjectPtr p2 = f.finish();
  CHECK(p1->comp(c)->layer(a)->transform()->prop("ADBE Opacity")->value.num() == 100);
  CHECK(p2->comp(c)->layer(a)->transform()->prop("ADBE Opacity")->value.num() == 10);
  CHECK(p1->comp(c)->layer(b) == p2->comp(c)->layer(b));  // untouched layers are shared
  CHECK(p1->comp(c)->layer(a)->transform()->prop("ADBE Opacity")->uid == p2->comp(c)->layer(a)->transform()->prop("ADBE Opacity")->uid);
  ProjectEditor g(p2);
  g.removeLayer(c, a);
  CHECK(g.finish()->comp(c)->layer(b)->parent == 0);
}

TEST_CASE("effects: the catalogue is complete and instances match it") {
  CHECK(fx::all().size() >= 344);
  auto* blur = fx::find("ADBE Gaussian Blur 2");
  REQUIRE(blur);
  CHECK(blur->category == "Blur & Sharpen");
  CHECK(blur->params[2].name == "Repeat Edge Pixels");
  for (auto* d : fx::all()) {
    CAPTURE(d->matchName);
    CHECK_FALSE(d->name.empty());
    int depth = 0;
    for (size_t i = 0; i < d->params.size(); ++i) {
      auto& p = d->params[i];
      CHECK(p.index == int(i) + 1);
      if (p.type == fx::ParamType::GroupStart) ++depth;
      if (p.type == fx::ParamType::GroupEnd) --depth;
      if (p.type == fx::ParamType::Popup) CHECK_FALSE(p.choices.empty());
      CHECK(depth >= 0);
    }
    CHECK(depth == 0);
    auto g = fx::instantiate(*d, {1920, 1080});
    CHECK(g->size() == int(d->params.size()) + 1);
  }
}

TEST_CASE("keyframe maths agrees with the reference implementation") {
  std::string err;
  Json j = Json::parse(readTextFile(AA_SOURCE_DIR "/tests/data/keyframes.json"), &err);
  REQUIRE(err.empty());
  auto side = [](const Json& s) { return s.isNull() ? interp::Side{} : interp::Side{s[2].boolean(), s[0].num(), s[1].num()}; };
  auto vec = [](const Json& v) { return Vec3{v[0].num(), v[1].num(), v[2].num()}; };
  for (auto& e : j["eased"].items())
    CHECK(interp::easedValue(e[0].num(), e[1].num(), side(e[2]), side(e[3]), e[4].num(), e[5].num()) == Approx(e[6].num()).epsilon(1e-9));
  for (auto& e : j["split"].items()) {
    auto s = interp::splitSegment(e[0].num(), e[1].num(), side(e[2]), side(e[3]), e[4].num(), e[5].num());
    for (int i = 0; i < 4; ++i) {
      CHECK(s[size_t(i)].speed == Approx(e[6][i][0].num()).epsilon(1e-7));
      CHECK(s[size_t(i)].influence == Approx(e[6][i][1].num()).epsilon(1e-7));
    }
  }
  for (auto& e : j["arc"].items()) {
    interp::Curve3 c{vec(e[0][0]), vec(e[0][1]), vec(e[0][2]), vec(e[0][3])};
    interp::ArcSpline s(c, e[1].num());
    CHECK(s.length == Approx(e[2].num()).epsilon(1e-10));
    for (auto& q : e[3].items()) CHECK(s.parameterAt(q[0].num() * e[2].num()) == Approx(q[1].num()).epsilon(1e-9));
  }
  for (auto& e : j["slerp"].items()) {
    Vec3 v = interp::slerpOrientation(vec(e[0]), vec(e[1]), e[2].num()), w = vec(e[3]);
    CHECK((v - w).length() < 1e-6);
  }
  for (auto& e : j["progress"].items()) CHECK(interp::progress(side(e[0]), side(e[1]), e[2].num()) == Approx(e[3].num()).epsilon(1e-7));
}
