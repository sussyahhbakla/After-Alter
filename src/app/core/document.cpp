#include "core/document.h"

#include <QFileInfo>
#include <algorithm>

#include "aep/aep.h"

namespace aa::app {

bool Change::touches(ItemId item) const {
  if (newProject || std::find(changedItems.begin(), changedItems.end(), item) != changedItems.end()) return true;
  return after && before && (after->item(item) == nullptr) != (before->item(item) == nullptr);
}
bool Change::touchesLayer(ItemId comp, LayerId layer) const {
  return newProject || std::find(layers.begin(), layers.end(), std::pair{comp, layer}) != layers.end();
}

Change Change::between(ProjectPtr before, ProjectPtr after) {
  Change c;
  c.before = before;
  c.after = after;
  if (!before || !after) {
    c.newProject = c.settings = c.items = true;
    return c;
  }
  const Project &a = *before, &b = *after;
  c.settings = a.bitsPerChannel != b.bitsPerChannel || a.linearBlending != b.linearBlending ||
               a.linearizeWorkingSpace != b.linearizeWorkingSpace || a.workingSpace != b.workingSpace ||
               a.legacyExpressions != b.legacyExpressions || a.audioSampleRate != b.audioSampleRate ||
               a.timeDisplay != b.timeDisplay || a.renderQueue.size() != b.renderQueue.size() || a.path != b.path;
  c.items = a.order != b.order || a.items.size() != b.items.size();
  for (auto& [id, item] : b.items) {
    auto it = a.items.find(id);
    if (it == a.items.end()) { c.items = true; continue; }
    if (it->second == item) continue;
    c.changedItems.push_back(id);
    const Item &x = *it->second, &y = *item;
    auto *p = dynamic_cast<const Comp*>(&x), *q = dynamic_cast<const Comp*>(&y);
    if (!p || !q) { c.items = true; continue; }
    if (x.name != y.name || x.parent != y.parent || x.label != y.label || x.comment != y.comment || p->width != q->width ||
        p->height != q->height || p->duration != q->duration || p->fps != q->fps)
      c.items = true;
    bool same = p->layers.size() == q->layers.size();
    for (size_t i = 0; same && i < p->layers.size(); ++i) same = p->layers[i]->id == q->layers[i]->id;
    std::vector<std::pair<ItemId, LayerId>> touched;
    for (auto& l : q->layers)
      if (auto* old = p->layer(l->id); old && old != l.get()) touched.push_back({id, l->id});
    // With an unchanged list, anything that is not a layer change is a change of the comp's own settings.
    if (!same || touched.empty()) c.comps.push_back(id);
    else {
      auto settings = [](const Comp& k) {
        return std::tuple(k.width, k.height, k.par, k.fps, k.duration, k.displayStart, k.background.r, k.background.g, k.background.b,
                          k.workStart, k.workEnd, k.shutterAngle, k.shutterPhase, k.motionBlur, k.frameBlending, k.hideShy, k.draft3d,
                          k.resolution, k.markers.size(), k.guides.size());
      };
      if (settings(*p) != settings(*q)) c.comps.push_back(id);
    }
    c.layers.insert(c.layers.end(), touched.begin(), touched.end());
  }
  return c;
}

Document::Document(QObject* parent) : QObject(parent) {
  now_ = saved_ = std::make_shared<Project>();
  steps_ = {{QString(), now_}};
}

void Document::set(ProjectPtr p, bool isNew) {
  bool wasDirty = dirty();
  Change c = Change::between(now_, p);
  c.newProject = isNew;
  now_ = std::move(p);
  Q_EMIT changed(c);
  Q_EMIT historyChanged();
  if (isNew || wasDirty != dirty()) Q_EMIT fileChanged();
}

void Document::push(const QString& label, ProjectPtr p) {
  steps_.resize(pos_ + 1);
  steps_.push_back({label, p});
  if (steps_.size() > limit_ + 1) steps_.erase(steps_.begin(), steps_.end() - std::ptrdiff_t(limit_ + 1));
  pos_ = steps_.size() - 1;
  set(std::move(p));
}

bool Document::edit(const QString& label, const Edit& fn, const QString& mergeKey) {
  ProjectEditor e(now_);
  fn(e);
  ProjectPtr p = e.finish();
  Change c = Change::between(now_, p);
  if (!c.settings && !c.items && c.changedItems.empty()) return false;
  if (!mergeKey.isEmpty() && mergeKey == mergeKey_ && pos_ > 0) {
    steps_.resize(pos_ + 1);
    steps_[pos_].project = p;
    set(std::move(p));
  } else {
    push(label, std::move(p));
  }
  mergeKey_ = mergeKey;
  return true;
}

void Document::amend(const Edit& fn) {
  bool clean = !dirty();
  ProjectEditor e(now_);
  fn(e);
  ProjectPtr p = e.finish();
  steps_[pos_].project = p;
  if (clean) saved_ = p;
  set(std::move(p));
}

QString Document::undoLabel() const { return canUndo() ? steps_[pos_].label : QString(); }
QString Document::redoLabel() const { return canRedo() ? steps_[pos_ + 1].label : QString(); }
QStringList Document::history() const {
  QStringList r;
  for (auto& s : steps_) r << (s.label.isEmpty() ? tr("Open") : s.label);
  return r;
}
void Document::jumpTo(int index) {
  if (index < 0 || size_t(index) >= steps_.size() || size_t(index) == pos_) return;
  mergeKey_.clear();
  pos_ = size_t(index);
  set(steps_[pos_].project);
}

void Document::adopt(ProjectPtr p, const QString& path) {
  path_ = path;
  steps_ = {{QString(), p}};
  pos_ = 0;
  mergeKey_.clear();
  saved_ = nullptr;
  set(std::move(p), true);
}
void Document::newProject() {
  adopt(std::make_shared<Project>());
  saved_ = now_;
  Q_EMIT fileChanged();
}
void Document::open(const QString& path) {
  ProjectPtr p = aep::loadProject(path.toStdString());  // throws before anything is changed
  adopt(std::move(p), path);
  saved_ = now_;
  Q_EMIT fileChanged();
}
void Document::save(const QString& path) {
  amend([&](ProjectEditor& e) {
    Q_EMIT aboutToSave(e);
    e.project().path = path.toStdString();
  });
  aep::saveProject(*now_, path.toStdString());
  path_ = path;
  saved_ = now_;
  Q_EMIT fileChanged();
}
void Document::saveCopy(const QString& path) {
  ProjectEditor e(now_);
  Q_EMIT aboutToSave(e);
  aep::saveProject(*e.finish(), path.toStdString());
}
QString Document::displayName() const { return path_.isEmpty() ? tr("Untitled Project") : QFileInfo(path_).fileName(); }

Gesture::Gesture(Document& d, QString label) : d_(&d), label_(std::move(label)), base_(d.project()) { d.endMerge(); }
Gesture::~Gesture() { commit(); }
void Gesture::update(const Document::Edit& fn) {
  if (!open_) return;
  ProjectEditor e(base_);
  fn(e);
  d_->set(e.finish());
}
void Gesture::commit() {
  if (!open_) return;
  open_ = false;
  ProjectPtr now = d_->project();
  if (now == base_) return;
  Change c = Change::between(base_, now);
  if (!c.settings && !c.items && c.changedItems.empty()) return;
  d_->push(label_, std::move(now));
}
void Gesture::cancel() {
  if (!open_) return;
  open_ = false;
  if (d_->project() != base_) d_->set(base_);
}

}  // namespace aa::app
