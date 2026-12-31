#include "model/dump.h"

namespace aa {
namespace {
Json vec(Vec2 p) { return Json::Array{p.x, p.y}; }
const char* typeName(PropType t) {
  static const char* n[] = {"none", "1d", "2d", "2d spatial", "3d", "3d spatial", "color", "marker", "layer", "mask", "path", "text", "gradient", "custom"};
  return n[int(t)];
}
}  // namespace

Json dumpValue(const Value& v) {
  if (v.n == 1) return v.v[0];
  if (v.n > 1) {
    Json a{Json::Array{}};
    for (int i = 0; i < v.n; ++i) a.push(v.v[size_t(i)]);
    return a;
  }
  if (auto p = v.path()) {
    Json j, vs{Json::Array{}}, is{Json::Array{}}, os{Json::Array{}};
    j.set("closed", p->closed);
    for (size_t i = 0; i < p->size(); ++i) { vs.push(vec(p->v[i])); is.push(vec(p->in[i])); os.push(vec(p->out[i])); }
    j.set("vertices", vs); j.set("inTangents", is); j.set("outTangents", os);
    if (!p->feather.empty()) j.set("featherPoints", p->feather.size());
    return j;
  }
  if (auto t = v.text()) {
    Json j, runs{Json::Array{}};
    j.set("text", utf32ToUtf8(t->text));
    for (auto& r : t->chars) {
      Json s;
      s.set("length", r.length); s.set("font", r.style.font); s.set("size", r.style.size); s.set("tracking", r.style.tracking);
      if (r.style.applyFill) s.set("fill", dumpValue(r.style.fill));
      if (r.style.applyStroke) { s.set("stroke", dumpValue(r.style.stroke)); s.set("strokeWidth", r.style.strokeWidth); }
      runs.push(s);
    }
    j.set("runs", runs);
    if (!t->paras.empty()) j.set("justify", int(t->paras[0].style.justify));
    if (t->box) j.set("box", Json::Array{t->boxPos.x, t->boxPos.y, t->boxSize.x, t->boxSize.y});
    return j;
  }
  if (auto m = v.marker()) {
    Json j;
    j.set("comment", m->comment); j.set("duration", m->duration);
    return j;
  }
  if (auto g = v.gradient()) {
    Json j, c{Json::Array{}}, a{Json::Array{}};
    for (auto& s : g->colors) c.push(Json::Array{s.pos, s.mid, s.color.r, s.color.g, s.color.b});
    for (auto& s : g->alphas) a.push(Json::Array{s.pos, s.mid, s.alpha});
    j.set("colors", c); j.set("alphas", a);
    return j;
  }
  if (auto b = v.blob()) return "blob of " + std::to_string(b->size()) + " bytes";
  return {};
}

Json dumpProperty(const PropertyBase& p, std::optional<double> t) {
  Json j;
  j.set("match", p.matchName);
  j.set("name", displayName(p));
  if (!p.enabled) j.set("enabled", false);
  if (auto* g = p.asGroup()) {
    Json kids{Json::Array{}};
    for (auto& k : *g) kids.push(dumpProperty(*k, t));
    j.set("properties", kids);
    return j;
  }
  auto& q = *p.asProperty();
  j.set("type", typeName(q.type));
  if (q.animated()) {
    Json keys{Json::Array{}};
    for (auto& k : q.keys) {
      Json e;
      e.set("time", k.time); e.set("value", dumpValue(k.value)); e.set("in", int(k.in)); e.set("out", int(k.out));
      if (k.in == Interp::Bezier) e.set("easeIn", Json::Array{k.easeIn[0].speed, k.easeIn[0].influence});
      if (k.out == Interp::Bezier) e.set("easeOut", Json::Array{k.easeOut[0].speed, k.easeOut[0].influence});
      if (k.roving) e.set("roving", true);
      keys.push(e);
    }
    j.set("keys", keys);
    if (t) j.set("value", dumpValue(q.valueAt(*t)));
  } else {
    j.set("value", dumpValue(q.value));
  }
  if (!q.expression.empty()) { j.set("expression", q.expression); j.set("expressionEnabled", q.expressionEnabled); }
  return j;
}

Json dumpProject(const Project& p, const std::string& only, std::optional<double> values) {
  static const char* kinds[] = {"footage", "text", "shape", "camera", "light", "model"};
  Json j, items{Json::Array{}};
  j.set("version", p.aeVersion);
  j.set("bitsPerChannel", p.bitsPerChannel);
  for (ItemId id : p.order) {
    auto it = p.item(id);
    if (!it || (!only.empty() && !(it->kind() == ItemKind::Comp && it->name == only))) continue;
    Json e;
    e.set("id", id); e.set("name", it->name); e.set("folder", it->parent);
    if (auto f = p.footage(id)) {
      e.set("kind", f->type == Footage::Type::Solid ? "solid" : f->type == Footage::Type::File ? "file" : "placeholder");
      e.set("width", f->width); e.set("height", f->height); e.set("par", f->par);
      e.set("duration", f->duration); e.set("fps", f->fps);
      if (f->type == Footage::Type::Solid) e.set("color", dumpValue(f->color));
      if (!f->storedPath.empty()) { e.set("path", f->storedPath); e.set("missing", f->missing); }
    } else if (auto c = p.comp(id)) {
      e.set("kind", "comp");
      e.set("width", c->width); e.set("height", c->height); e.set("par", c->par); e.set("fps", c->fps);
      e.set("duration", c->duration); e.set("background", dumpValue(c->background)); e.set("renderer", c->renderer);
      Json layers{Json::Array{}};
      int index = 0;
      for (auto& l : c->layers) {
        Json q;
        q.set("index", ++index); q.set("id", l->id); q.set("name", p.layerName(*l)); q.set("kind", kinds[int(l->kind)]);
        q.set("source", l->source); q.set("start", l->startTime); q.set("in", l->inPoint); q.set("out", l->outPoint); q.set("stretch", l->stretch);
        Json sw{Json::Array{}};
        auto flag = [&](bool on, const char* n) { if (on) sw.push(n); };
        flag(l->visible, "visible"); flag(l->audible, "audible"); flag(l->solo, "solo"); flag(l->locked, "locked"); flag(l->shy, "shy");
        flag(l->collapse, "collapse"); flag(l->effectsOn, "effects"); flag(l->motionBlur, "motionBlur"); flag(l->adjustment, "adjustment");
        flag(l->threeD, "3d"); flag(l->guide, "guide"); flag(l->isNull, "null"); flag(l->preserveTransparency, "preserveTransparency");
        flag(l->timeRemap, "timeRemap"); flag(l->threeDPerChar, "3dPerChar");
        q.set("switches", sw);
        q.set("blend", blendModeName(l->blend));
        if (l->parent) q.set("parent", l->parent);
        if (l->matte != MatteType::None) { q.set("matte", int(l->matte)); q.set("matteLayer", l->matteLayer); }
        if (l->autoOrient != AutoOrient::Off) q.set("autoOrient", int(l->autoOrient));
        q.set("properties", dumpProperty(*l->props, values ? std::optional<double>(l->toLayerTime(*values)) : std::nullopt)["properties"]);
        layers.push(q);
      }
      e.set("layers", layers);
    } else {
      e.set("kind", "folder");
    }
    items.push(e);
  }
  j.set("items", items);
  if (!p.warnings.empty()) {
    Json w{Json::Array{}};
    for (auto& s : p.warnings) w.push(s);
    j.set("warnings", w);
  }
  return j;
}

}  // namespace aa
