// aalter: the engine without the interface. Renders projects, runs single effects on pictures and prints what is
// inside project files.
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <map>
#include <sstream>
#include <stdexcept>

#include "aep/aep.h"
#include "core/file.h"
#include "core/json.h"
#include "core/png.h"
#include "fx/effect.h"
#include "media/export.h"
#include "media/media.h"
#include "model/dump.h"
#include "plughost/plughost.h"
#include "render/renderer.h"

using namespace aa;

namespace {

const char* kUsage = R"(After Alter command line renderer

  aalter render PROJECT --comp NAME --out FILE [--format NAME] [--start S] [--duration S] [--half|--third|--quarter]
  aalter frame PROJECT --comp NAME --time SECONDS --out FILE.png [--background] [--downsample N] [--layer INDEX]
  aalter dump PROJECT [--comp NAME] [--values TIME]     print a project as JSON
  aalter effects [--json]                               list every effect and how complete it is
  aalter params EFFECT                                  list an effect's parameters
  aalter fx EFFECT IN.png OUT.png [--set PARAM=VALUE]... [--layer PARAM=FILE.png]... [--time S] [--scale K] [--bpc N]
                              [--mask "X,Y X,Y ..."]... [--open-mask ...]   straight-edged masks, in pixels
  aalter info FILE                                      describe a media file
  aalter formats                                        list the export formats
  aalter plugins [FOLDER]...                            list After Effects plug-ins and whether they load

EFFECT is a match name ("ADBE Gaussian Blur 2") or a menu name ("Gaussian Blur"). PARAM is a position or a name.
VALUE is a number, "x,y", "x,y,z", or a colour "#rrggbb" / "#rrggbbaa".
)";

struct Args {
  std::vector<std::string> pos;
  std::multimap<std::string, std::string> opt;
  bool has(const std::string& k) const { return opt.count(k) > 0; }
  std::string get(const std::string& k, const std::string& d = {}) const {
    auto it = opt.find(k);
    return it == opt.end() ? d : it->second;
  }
  double num(const std::string& k, double d) const { return has(k) ? std::atof(get(k).c_str()) : d; }
};
Args parseArgs(int argc, char** argv, int from) {
  static const char* flags[] = {"json", "background", "half", "third", "quarter", "no-plugins"};
  Args a;
  for (int i = from; i < argc; ++i) {
    std::string s = argv[i];
    if (s.rfind("--", 0) != 0) { a.pos.push_back(s); continue; }
    s = s.substr(2);
    bool flag = false;
    for (auto* f : flags) flag |= s == f;
    if (flag) a.opt.insert({s, "1"});
    else if (i + 1 < argc) a.opt.insert({s, argv[++i]});
    else throw std::runtime_error("--" + s + " needs a value");
  }
  return a;
}

const fx::EffectDef& effectNamed(const std::string& s) {
  if (auto* d = fx::find(s)) return *d;
  const fx::EffectDef* best = nullptr;
  for (auto* d : fx::all())
    if (d->name == s && (!best || best->category == "Obsolete" || best->category.empty())) best = d;
  if (!best) throw std::runtime_error("No effect called \"" + s + "\"");
  return *best;
}
int paramNamed(const fx::EffectDef& d, const std::string& s) {
  char* end = nullptr;
  long i = std::strtol(s.c_str(), &end, 10);
  if (end && *end == 0) return int(i);
  for (auto& p : d.params)
    if (p.name == s || p.label == s || p.matchName == s) return p.index;
  throw std::runtime_error(d.name + " has no parameter \"" + s + "\"");
}
Value parseValue(const std::string& s) {
  if (!s.empty() && s[0] == '#') {
    unsigned long v = std::strtoul(s.c_str() + 1, nullptr, 16);
    if (s.size() <= 7) v = v << 8 | 0xff;
    return Color{double(v >> 24 & 255) / 255, double(v >> 16 & 255) / 255, double(v >> 8 & 255) / 255, double(v & 255) / 255};
  }
  std::vector<double> n;
  for (const char* p = s.c_str(); *p;) {
    char* end;
    n.push_back(std::strtod(p, &end));
    if (end == p) throw std::runtime_error("Bad value: " + s);
    p = *end == ',' ? end + 1 : end;
  }
  if (n.size() == 2) return Vec2{n[0], n[1]};
  if (n.size() == 3) return Vec3{n[0], n[1], n[2]};
  if (n.size() == 4) return Color{n[0], n[1], n[2], n[3]};
  return n.empty() ? 0.0 : n[0];
}
std::pair<std::string, std::string> split(const std::string& s) {
  auto e = s.find('=');
  if (e == std::string::npos) throw std::runtime_error("Expected NAME=VALUE, got " + s);
  return {s.substr(0, e), s.substr(e + 1)};
}

CompPtr compNamed(const Project& p, const std::string& name) {
  CompPtr first;
  for (ItemId id : p.order)
    if (auto c = p.comp(id)) {
      if (!name.empty() && c->name == name) return c;
      if (!first) first = c;
    }
  if (!name.empty()) throw std::runtime_error("No composition called \"" + name + "\"");
  if (auto c = p.comp(p.activeComp)) return c;
  if (!first) throw std::runtime_error("The project has no composition");
  return first;
}
int downsample(const Args& a) {
  return a.has("half") ? 2 : a.has("third") ? 3 : a.has("quarter") ? 4 : std::max(1, int(a.num("downsample", 1)));
}

int cmdEffects(const Args& a) {
  static const char* names[] = {"stub", "partial", "close", "full"};
  Json out;
  int count[4] = {};
  std::string cat;
  for (auto* d : fx::all()) {
    if (d->category.empty()) continue;
    ++count[int(d->status)];
    if (a.has("json")) {
      Json j;
      j.set("match", d->matchName); j.set("name", d->name); j.set("category", d->category);
      j.set("status", names[int(d->status)]); j.set("note", d->note); j.set("params", d->params.size());
      out.push(j);
      continue;
    }
    if (d->category != cat) std::printf("\n%s\n", (cat = d->category).c_str());
    std::printf("  %-8s %-34s %s%s%s\n", names[int(d->status)], d->name.c_str(), d->matchName.c_str(),
                d->note.empty() ? "" : "  -- ", d->note.c_str());
  }
  if (a.has("json")) std::printf("%s\n", out.dump(1).c_str());
  else std::printf("\n%d full, %d close, %d partial, %d not implemented\n", count[3], count[2], count[1], count[0]);
  return 0;
}

int cmdParams(const Args& a) {
  auto& d = effectNamed(a.pos.at(0));
  static const std::map<int, const char*> types = {{0, "layer"}, {1, "int"}, {2, "number"}, {3, "angle"}, {4, "checkbox"},
      {5, "color"}, {6, "point"}, {7, "menu"}, {9, "-"}, {10, "number"}, {11, "custom"}, {12, "mask"}, {13, "group {"},
      {14, "}"}, {15, "button"}, {18, "point 3D"}};
  std::printf("%s (%s), %s, %s%s%s\n", d.name.c_str(), d.matchName.c_str(), d.category.c_str(), fx::statusName(d.status),
              d.note.empty() ? "" : ": ", d.note.c_str());
  for (auto& p : d.params) {
    auto t = types.find(int(p.type));
    std::string def;
    for (int i = 0; i < p.def.n; ++i) {
      char b[40];
      std::snprintf(b, sizeof b, "%s%g", i ? "," : "", p.def.v[size_t(i)]);
      def += b;
    }
    std::printf("%4d  %-9s %-36s", p.index, t == types.end() ? "?" : t->second, (p.name.empty() ? p.label : p.name).c_str());
    if (!def.empty() && p.type != fx::ParamType::GroupStart && p.type != fx::ParamType::GroupEnd) std::printf(" = %s", def.c_str());
    if (p.min > -1e299) std::printf("  [%g .. %g]", p.min, p.max);
    if (!p.choices.empty()) {
      std::printf("  ");
      for (size_t i = 0; i < p.choices.size(); ++i) std::printf("%s%zu %s", i ? ", " : "", i + 1, p.choices[i].c_str());
    }
    std::printf("\n");
  }
  return 0;
}

int cmdFx(const Args& a) {
  auto& d = effectNamed(a.pos.at(0));
  Image in = readPng(a.pos.at(1));
  fx::ApplyOptions o;
  o.time = a.num("time", 0);
  o.scale = a.num("scale", 1);
  o.fps = a.num("fps", 30);
  o.bpc = int(a.num("bpc", 32));
  for (auto [i, e] = a.opt.equal_range("set"); i != e; ++i) {
    auto [k, v] = split(i->second);
    o.params.push_back({paramNamed(d, k), parseValue(v)});
  }
  for (auto [i, e] = a.opt.equal_range("layer"); i != e; ++i) {
    auto [k, v] = split(i->second);
    o.layers.push_back({paramNamed(d, k), share(readPng(v))});
    o.params.push_back({o.layers.back().first, 1.0});
  }
  for (const char* kind : {"mask", "open-mask"})
    for (auto [i, e] = a.opt.equal_range(kind); i != e; ++i) {
      auto path = std::make_shared<PathData>();
      path->closed = std::strcmp(kind, "mask") == 0;
      std::istringstream points(i->second);
      for (std::string s; points >> s;) path->add(parseValue(s).vec2());
      o.masks.push_back(path);
    }
  RectI canvas = in.rect();
  Image out = fx::apply(d.matchName, std::move(in), o);
  if (!a.has("full")) out = out.recanvas(canvas);  // what the layer's own area shows
  out.toStraight();
  writePng(a.pos.at(2), out, int(a.num("depth", 8)));
  return 0;
}

ProjectPtr open(const Args& a) {
  if (!a.has("no-plugins")) plughost::registerAll(plughost::defaultFolders());
  auto p = aep::loadProject(a.pos.at(0));
  for (auto& w : p->warnings) std::fprintf(stderr, "warning: %s\n", w.c_str());
  return p;
}
void reportErrors(const Renderer& r) {
  for (auto& e : r.evaluator()->errors()) {
    auto c = r.project()->comp(e.comp);
    auto* l = c ? c->layer(e.layer) : nullptr;
    std::fprintf(stderr, "expression error in %s, layer %s, line %d: %s\n", c ? c->name.c_str() : "?",
                 l ? r.project()->layerName(*l).c_str() : "?", e.line, e.message.c_str());
  }
}

int cmdFrame(const Args& a) {
  auto p = open(a);
  auto c = compNamed(*p, a.get("comp"));
  Renderer r;
  r.setProject(p);
  RenderOptions o;
  o.downsample = downsample(a);
  if (a.has("layer")) {
    int i = int(a.num("layer", 0));
    if (i < 1 || size_t(i) > c->layers.size()) throw std::runtime_error("No such layer");
    o.onlyLayer = c->layers[size_t(i - 1)]->id;
  }
  double t = a.has("frame") ? c->timeOf(int(a.num("frame", 0))) : a.num("time", 0);
  Image im = r.renderComp(c->id, t, o)->clone();
  if (a.has("background")) {
    im.toPremul();
    Px b = toPx(c->background);
    fx::forEachPixel(im, [&](Px& q) { q = q + b * (1 - q.a); q.a = 1; });
  }
  im.toStraight();
  writePng(a.get("out", "frame.png"), im, int(a.num("depth", 8)));
  reportErrors(r);
  return 0;
}

int cmdRender(const Args& a) {
  auto p = open(a);
  auto c = compNamed(*p, a.get("comp"));
  Renderer r;
  r.setProject(p);
  RenderItem it;
  it.comp = c->id;
  it.start = a.num("start", c->workEnd > c->workStart ? c->workStart : 0);
  it.duration = a.num("duration", 0);
  it.resolution = downsample(a);
  OutputModule m;
  m.path = a.get("out", "out.mp4");
  m.format = a.get("format");
  if (m.format.empty())
    for (auto& f : media::formats())
      if (m.path.size() > f.extension.size() && m.path.ends_with("." + f.extension)) { m.format = f.name; break; }
  if (m.format.empty()) throw std::runtime_error("Give --format; \"aalter formats\" lists them");
  auto* f = media::findFormat(m.format);
  if (!f) throw std::runtime_error("Unknown format: " + m.format);
  m.alpha = f->alpha && a.has("alpha");
  it.outputs = {m};
  std::string error;
  auto s = media::exportItem(r, it, [](int done, int total) {
    std::fprintf(stderr, "\r%d / %d", done, total);
    return true;
  }, &error);
  std::fprintf(stderr, "\n");
  reportErrors(r);
  if (s != RenderItem::Status::Done) throw std::runtime_error(error.empty() ? "Export failed" : error);
  return 0;
}

int cmdInfo(const Args& a) {
  auto i = media::probe(a.pos.at(0));
  if (!i.ok()) throw std::runtime_error(i.error);
  std::printf("%s\n", i.container.c_str());
  if (i.hasVideo) std::printf("video %s %dx%d par %g %g fps %d bpc%s\n", i.videoCodec.c_str(), i.width, i.height, i.par, i.fps, i.bitsPerChannel, i.hasAlpha ? " alpha" : "");
  if (i.hasAudio) std::printf("audio %s %d Hz %d channels\n", i.audioCodec.c_str(), i.audioRate, i.audioChannels);
  std::printf("duration %g s\n", i.duration);
  for (auto& l : i.layers) std::printf("layer %d \"%s\" %d,%d %dx%d\n", l.id, l.name.c_str(), l.bounds.x0, l.bounds.y0, l.bounds.w(), l.bounds.h());
  return 0;
}

int cmdPlugins(const Args& a) {
  std::string why;
  if (!plughost::available(&why)) std::fprintf(stderr, "Plug-ins cannot run: %s\n", why.c_str());
  auto folders = a.pos.empty() ? plughost::defaultFolders() : a.pos;
  for (auto& p : plughost::registerAll(folders))
    std::printf("%-8s %-36s %-24s %s%s\n", p.error.empty() ? "ok" : "failed", p.name.c_str(), p.category.c_str(), p.path.c_str(),
                p.error.empty() ? "" : ("  -- " + p.error).c_str());
  plughost::shutdown();
  return 0;
}

}  // namespace

int main(int argc, char** argv) {
  if (argc < 2 || !std::strcmp(argv[1], "--help") || !std::strcmp(argv[1], "-h")) {
    std::fputs(kUsage, stdout);
    return argc < 2 ? 2 : 0;
  }
  std::string cmd = argv[1];
  try {
    Args a = parseArgs(argc, argv, 2);
    if (cmd == "--version") { std::printf("After Alter %s\n", AA_VERSION); return 0; }
    if (cmd == "effects") return cmdEffects(a);
    if (cmd == "params") return cmdParams(a);
    if (cmd == "fx") return cmdFx(a);
    if (cmd == "frame") return cmdFrame(a);
    if (cmd == "render") return cmdRender(a);
    if (cmd == "info") return cmdInfo(a);
    if (cmd == "plugins") return cmdPlugins(a);
    if (cmd == "formats") {
      for (auto& f : media::formats()) std::printf("%-28s .%s%s\n", f.name.c_str(), f.extension.c_str(), f.alpha ? "  (alpha)" : "");
      return 0;
    }
    if (cmd == "dump") {
      auto p = open(a);
      std::printf("%s\n", dumpProject(*p, a.get("comp"), a.has("values") ? std::optional<double>(a.num("values", 0)) : std::nullopt).dump(1).c_str());
      return 0;
    }
    std::fprintf(stderr, "Unknown command: %s\n\n%s", cmd.c_str(), kUsage);
    return 2;
  } catch (const std::out_of_range&) {
    std::fprintf(stderr, "Missing argument.\n\n%s", kUsage);
    return 2;
  } catch (const std::exception& e) {
    std::fprintf(stderr, "aalter: %s\n", e.what());
    return 1;
  }
}
