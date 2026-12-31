#include <atomic>
#include <cstdio>

#include "core/blur.h"
#include "core/color.h"
#include "core/file.h"
#include "core/json.h"
#include "core/noise.h"
#include "core/parallel.h"
#include "core/path.h"
#include "core/png.h"
#include "core/raster.h"
#include "doctest.h"
#include "model/value.h"

using namespace aa;
using doctest::Approx;

TEST_CASE("matrices: rotation is clockwise on screen, inverse undoes, quads map corners") {
  Vec2 p = Mat3::rotate(90).apply({1, 0});
  CHECK(p.x == Approx(0).epsilon(1e-9));
  CHECK(p.y == Approx(1));
  Mat3 m = Mat3::translate(10, 20) * Mat3::rotate(33) * Mat3::scale(2, 3);
  Vec2 q = m.inverse().apply(m.apply({5, 7}));
  CHECK(q.x == Approx(5));
  CHECK(q.y == Approx(7));
  Mat3 h = Mat3::unitSquareToQuad({1, 2}, {9, 1}, {8, 10}, {0, 7});
  CHECK(h.apply({0, 0}).x == Approx(1));
  CHECK(h.apply({1, 0}).y == Approx(1));
  CHECK(h.apply({1, 1}).x == Approx(8));
  CHECK(h.apply({0, 1}).y == Approx(7));
  Mat4 r = Mat4::translate({1, 2, 3}) * Mat4::rotateX(20) * Mat4::rotateY(-50) * Mat4::rotateZ(70);
  Vec3 v = r.inverse().apply(r.apply({4, 5, 6}));
  CHECK(v.x == Approx(4));
  CHECK(v.y == Approx(5));
  CHECK(v.z == Approx(6));
}

TEST_CASE("parallel loops visit everything once, nest, and pass exceptions on") {
  std::atomic<int> sum{0};
  parallelFor(100, [&](int i) { parallelFor(10, [&](int j) { sum += i * 10 + j; }); });
  CHECK(sum == 999 * 1000 / 2);
  CHECK_THROWS_AS(parallelFor(50, [](int i) { if (i == 17) throw std::runtime_error("x"); }), std::runtime_error);
  std::atomic<int> rows{0};
  parallelRows(1001, [&](int a, int b) { rows += b - a; });
  CHECK(rows == 1001);
}

TEST_CASE("json round trip and error reporting") {
  std::string err;
  Json j = Json::parse(R"({"a":[1,2.5,-3e2],"b":{"c":"x\u00e9\n"},"d":true,"e":null})", &err);
  CHECK(err.empty());
  CHECK(j["a"][2].num() == -300);
  CHECK(j["b"]["c"].str() == "x\xc3\xa9\n");
  CHECK(j["missing"]["deeper"].isNull());
  CHECK(Json::parse(j.dump()).dump() == j.dump());
  Json::parse("{\n\"a\": }", &err);
  CHECK(err.find("2") != std::string::npos);
}

TEST_CASE("png keeps 8 and 16 bit values") {
  Image im(5, 3);
  for (int y = 0; y < 3; ++y)
    for (int x = 0; x < 5; ++x) im.at(x, y) = {x / 4.f, y / 2.f, 0.25f, 0.5f + x / 8.f};
  for (int bits : {8, 16}) {
    auto data = encodePng(im, bits);
    Image q = decodePng(data.data(), data.size());
    REQUIRE(q.width() == 5);
    float tol = bits == 8 ? 0.0021f : 1e-5f;
    for (int y = 0; y < 3; ++y)
      for (int x = 0; x < 5; ++x) {
        CHECK(std::abs(q.at(x, y).r - im.at(x, y).r) <= tol);
        CHECK(std::abs(q.at(x, y).a - im.at(x, y).a) <= tol);
      }
  }
}

TEST_CASE("rasteriser: exact area coverage, both fill rules") {
  // A rectangle covering half a pixel on each side.
  Plane p = rasterize({{{1.5, 1}, {4.5, 1}, {4.5, 3}, {1.5, 3}}}, {0, 0, 6, 4});
  CHECK(p.at(1, 1) == Approx(0.5));
  CHECK(p.at(2, 1) == Approx(1));
  CHECK(p.at(4, 2) == Approx(0.5));
  CHECK(p.at(5, 1) == Approx(0));
  // A circle has the area of a circle.
  Plane c = fillOutline({ellipseContour({50, 50}, {30, 30})}, {}, {0, 0, 100, 100});
  double area = 0;
  for (int y = 0; y < 100; ++y)
    for (int x = 0; x < 100; ++x) area += c.at(x, y);
  CHECK(area == Approx(kPi * 900).epsilon(0.001));
  // Two nested squares turning the same way: solid with non-zero, a hole with even-odd.
  std::vector<Polyline> nested = {{{0, 0}, {10, 0}, {10, 10}, {0, 10}}, {{3, 3}, {7, 3}, {7, 7}, {3, 7}}};
  CHECK(rasterize(nested, {0, 0, 10, 10}, FillRule::NonZero).at(5, 5) == Approx(1));
  CHECK(rasterize(nested, {0, 0, 10, 10}, FillRule::EvenOdd).at(5, 5) == Approx(0));
}

TEST_CASE("strokes: width, caps, dashes") {
  Contour line;
  line.moveTo({10, 10});
  line.lineTo({30, 10});
  line.closed = false;
  StrokeStyle s;
  s.width = 4;
  auto area = [&](const StrokeStyle& st) {
    Plane p = strokeOutline({line}, st, {}, {0, 0, 40, 20});
    double a = 0;
    for (int y = 0; y < 20; ++y)
      for (int x = 0; x < 40; ++x) a += p.at(x, y);
    return a;
  };
  CHECK(area(s) == Approx(80).epsilon(0.001));
  s.cap = Cap::Square;
  CHECK(area(s) == Approx(96).epsilon(0.001));
  s.cap = Cap::Round;
  CHECK(area(s) == Approx(80 + kPi * 4).epsilon(0.01));
  s.cap = Cap::Butt;
  s.dashes = {5, 5};
  CHECK(area(s) == Approx(40).epsilon(0.001));
}

TEST_CASE("path measuring: length, points, trimming") {
  Contour c = ellipseContour({0, 0}, {10, 10});
  PathMeasure m(c);
  CHECK(m.length() == Approx(2 * kPi * 10).epsilon(1e-3));
  Contour half = m.slice(0, m.length() / 2);
  CHECK(PathMeasure(half).length() == Approx(kPi * 10).epsilon(1e-3));
  RectD b = bounds({c});
  CHECK(b.x0 == Approx(-10).epsilon(1e-3));
  CHECK(b.y1 == Approx(10).epsilon(1e-3));
}

TEST_CASE("gaussian blur keeps the total and has the right width") {
  for (double sigma : {0.3, 0.7, 3.0, 9.0, 25.0}) {
    Image im(301, 301);
    im.at(150, 150) = {1, 1, 1, 1};
    im.premul = true;
    Image b = gaussianBlur(im, sigma, sigma);
    double sum = 0, var = 0;
    for (int y = 0; y < b.height(); ++y)
      for (int x = 0; x < b.width(); ++x) {
        double a = b.at(x, y).a, dx = x + b.ox - 150;
        sum += a;
        var += a * dx * dx;
      }
    CAPTURE(sigma);
    CHECK(sum == Approx(1).epsilon(0.002));
    CHECK(std::sqrt(var / sum) == Approx(sigma).epsilon(0.03));
  }
}

TEST_CASE("results do not depend on the number of threads") {
  Image im(97, 61);
  for (int y = 0; y < 61; ++y)
    for (int x = 0; x < 97; ++x) im.at(x, y) = {float(rand01(uint32_t(x), uint32_t(y))), 0.3f, 0.6f, 1};
  im.premul = true;
  auto run = [&](int n) { setWorkerCount(n); return gaussianBlur(im, 4, 2); };
  Image a = run(1), b = run(0);
  setWorkerCount(0);
  REQUIRE(a.bytes() == b.bytes());
  CHECK(std::memcmp(a.data(), b.data(), a.bytes()) == 0);
}

TEST_CASE("warp: identity is exact, half size averages") {
  Image im(8, 8);
  im.premul = true;
  for (int y = 0; y < 8; ++y)
    for (int x = 0; x < 8; ++x) im.at(x, y) = Px{float((x + y) & 1), 0, 0, 1};
  Image same = warp(im, {}, im.rect());
  CHECK(std::memcmp(same.data(), im.data(), im.bytes()) == 0);
  Image half = warp(im, Mat3::scale(0.5, 0.5), {0, 0, 4, 4});
  CHECK(half.at(1, 1).r == Approx(0.5).epsilon(0.05));
}

TEST_CASE("colour conversions round trip") {
  for (float r : {0.f, 0.2f, 1.f})
    for (float g : {0.1f, 0.7f})
      for (float b : {0.f, 0.9f}) {
        Px h = hslToRgb(rgbToHsl(r, g, b)), v = hsvToRgb(rgbToHsv(r, g, b)), l = labToRgb(rgbToLab(r, g, b)), y = yccToRgb(rgbToYcc(r, g, b));
        for (Px p : {h, v, l, y}) {
          CHECK(p.r == Approx(r).epsilon(0.001));
          CHECK(p.g == Approx(g).epsilon(0.001));
          CHECK(p.b == Approx(b).epsilon(0.001));
        }
      }
  CHECK(linearToSrgb(srgbToLinear(0.42f)) == Approx(0.42));
}
