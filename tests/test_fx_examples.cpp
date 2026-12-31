#include "doctest.h"
#include "fx/effect.h"

using namespace aa;
using doctest::Approx;

namespace {
Image square() {  // a 20 px red square in the middle of 60 x 60
  Image im(60, 60);
  for (int y = 20; y < 40; ++y)
    for (int x = 20; x < 40; ++x) im.at(x, y) = {1, 0, 0, 1};
  return im;
}
}  // namespace

TEST_CASE("Invert") {
  Image a = fx::apply("ADBE Invert", square());
  CHECK(a.at(30, 30).r == Approx(0));
  CHECK(a.at(30, 30).g == Approx(1));
  CHECK(a.at(30, 30).a == Approx(1));
  Image b = fx::apply("ADBE Invert", square(), {.params = {{1, 16}}});  // alpha
  CHECK(b.at(30, 30).a == Approx(0));
  CHECK(b.at(5, 5).a == Approx(1));
  Image h = fx::apply("ADBE Invert", square(), {.params = {{2, 100}}});  // fully blended with the original
  CHECK(h.at(30, 30).r == Approx(1));
}

TEST_CASE("Gaussian Blur: spreads, keeps the total, and repeats edges when asked") {
  Image a = fx::apply("ADBE Gaussian Blur 2", square(), {.params = {{1, 20}, {3, 0}}});
  double sum = 0;
  for (int y = 0; y < a.height(); ++y)
    for (int x = 0; x < a.width(); ++x) sum += a.at(x, y).a;
  CHECK(sum == Approx(400).epsilon(0.01));
  CHECK(a.ox < 0);  // it grew
  Image full(30, 30);
  full.fill({0, 1, 0, 1});
  Image e = fx::apply("ADBE Gaussian Blur 2", full.clone(), {.params = {{1, 20}, {3, 1}}});
  CHECK(e.at(0, 0).a == Approx(1));
}

TEST_CASE("Drop Shadow falls towards the lower right by default") {
  Image a = fx::apply("ADBE Drop Shadow", square(), {.params = {{4, 14.142}, {2, 255}}});
  a.toStraight();
  CHECK(a.at(45 - a.ox, 45 - a.oy).a == Approx(1).epsilon(0.02));  // shadow only
  CHECK(a.at(45 - a.ox, 45 - a.oy).r == Approx(0).epsilon(0.02));
  CHECK(a.at(30 - a.ox, 30 - a.oy).r == Approx(1));                // the layer is on top
  CHECK(a.at(15 - a.ox, 15 - a.oy).a == Approx(0));
}
