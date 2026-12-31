// The open project and its history.
//
// The project is an immutable snapshot (see model/project.h). Everything that changes it goes through edit() or a
// Gesture; both make undo steps. Panels listen to changed() and look at Change to see whether it concerns them. Never
// keep Layer* or Property* from one signal to the next: keep ids and uids.
#pragma once
#include <QObject>
#include <QString>
#include <functional>
#include <memory>
#include <utility>
#include <vector>

#include "model/project.h"

namespace aa::app {

/// What differs between two versions of the project, found by comparing pointers (unchanged parts are shared).
struct Change {
  ProjectPtr before, after;
  bool settings = false;                       // project settings or render queue
  bool items = false;                          // the project panel's content: items added, removed, renamed, moved...
  std::vector<ItemId> changedItems;            // existing items that differ in any way, comps included
  std::vector<ItemId> comps;                   // comps with a different layer list, order or settings
  std::vector<std::pair<ItemId, LayerId>> layers;  // existing layers that differ
  bool newProject = false;                     // another file was opened; forget everything

  bool touches(ItemId item) const;             // the item itself, or for comps any of its layers
  bool touchesLayer(ItemId comp, LayerId layer) const;
  static Change between(ProjectPtr before, ProjectPtr after);
};

class Document final : public QObject {
  Q_OBJECT
 public:
  using Edit = std::function<void(ProjectEditor&)>;

  explicit Document(QObject* parent = nullptr);

  const ProjectPtr& project() const { return now_; }

  /// Makes one undo step. When `mergeKey` is not empty and equals that of the previous step, both become one step
  /// (typing in a field, nudging with the arrow keys). An edit that changes nothing leaves no trace. Exceptions from
  /// `fn` leave the project as it was and are passed on.
  bool edit(const QString& label, const Edit& fn, const QString& mergeKey = {});
  /// The next edit() starts a step of its own, whatever its mergeKey.
  void endMerge() { mergeKey_.clear(); }
  /// Changes that are not the user's work (footage found again, view state). Applied to the current project only, no
  /// undo step, does not count as unsaved.
  void amend(const Edit& fn);

  bool canUndo() const { return pos_ > 0; }
  bool canRedo() const { return pos_ + 1 < steps_.size(); }
  QString undoLabel() const;
  QString redoLabel() const;
  void undo() { jumpTo(int(pos_) - 1); }
  void redo() { jumpTo(int(pos_) + 1); }
  /// For the History list: labels from oldest to newest and the index of the current state.
  QStringList history() const;
  int historyIndex() const { return int(pos_); }
  void jumpTo(int index);
  void setHistoryLimit(int steps) { limit_ = size_t(std::max(1, steps)); }

  // Files. All of them throw std::runtime_error with a message for the user.
  void newProject();
  void open(const QString& path);
  /// Writes the project and remembers the path. aboutToSave() lets others put view state into it first.
  void save(const QString& path);
  /// Writes a copy without touching the document's own path or unsaved mark (autosave, "Save a Copy").
  void saveCopy(const QString& path);
  /// Starts from a project that has no file yet (recovered or converted); counts as unsaved.
  void adopt(ProjectPtr p, const QString& path = {});

  QString path() const { return path_; }
  QString displayName() const;  // file name, or "Untitled Project"
  bool dirty() const { return now_ != saved_; }

 Q_SIGNALS:
  void changed(const aa::app::Change& c);
  void historyChanged();                 // undo and redo labels or availability
  void fileChanged();                    // path or unsaved mark
  void aboutToSave(aa::ProjectEditor& e);

 private:
  friend class Gesture;
  struct Step { QString label; ProjectPtr project; };
  void set(ProjectPtr p, bool isNew = false);
  void push(const QString& label, ProjectPtr p);

  ProjectPtr now_, saved_;
  std::vector<Step> steps_;   // steps_[pos_].project == now_; the label says what led to it
  size_t pos_ = 0, limit_ = 200;
  QString mergeKey_, path_;
};

/// A drag, or any other change shown live. Every update() starts again from the project as it was when the gesture
/// began, so handlers work with the total distance moved. Ends as one undo step, or none when nothing changed.
class Gesture {
 public:
  Gesture(Document& d, QString label);
  ~Gesture();  // commits
  Gesture(const Gesture&) = delete;
  Gesture& operator=(const Gesture&) = delete;

  const Project& base() const { return *base_; }  // the project before the gesture
  void update(const Document::Edit& fn);
  void commit();
  void cancel();  // back to the start

 private:
  Document* d_;
  QString label_;
  ProjectPtr base_;
  bool open_ = true;
};

}  // namespace aa::app
