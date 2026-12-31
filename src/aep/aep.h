// After Effects files: projects (.aep, .aepx, .aet) and animation presets (.ffx).
#pragma once
#include <cstring>
#include <memory>
#include <string>
#include <vector>

#include "model/project.h"

namespace aa::aep {

/// A node of the RIFX tree. Leaves have data; lists have a type and children. Trailing bytes after a list's children
/// or after the root chunk are kept so that an untouched file is written back byte for byte.
struct Chunk {
  char id[5] = "";              // "LIST", "RIFX", "ldta", ...
  char type[5] = "";            // of a list: "Layr", "tdgp", ...
  std::vector<uint8_t> data;
  std::vector<std::shared_ptr<const Chunk>> kids;
  bool isList() const { return type[0] != 0; }
  bool is(const char* what) const { return std::strcmp(isList() ? type : id, what) == 0; }
  /// First child whose id (or list type) matches, or null.
  const Chunk* find(const char* what) const {
    for (auto& k : kids)
      if (k->is(what)) return k.get();
    return nullptr;
  }
};
using ChunkPtr = std::shared_ptr<const Chunk>;

ChunkPtr parse(const std::vector<uint8_t>& file);           // throws std::runtime_error
std::vector<uint8_t> serialize(const Chunk& root);

/// Opens .aep, .aet or .aepx. Footage paths are resolved relative to the project when the stored ones do not exist.
/// Throws std::runtime_error when the file is not a project; smaller problems end up in Project::warnings.
ProjectPtr loadProject(const std::string& path);
ProjectPtr loadProject(const std::vector<uint8_t>& file, const std::string& path);

/// Writes a project After Effects can open. Whatever was loaded but not understood is written back unchanged.
void saveProject(const Project& p, const std::string& path);
std::vector<uint8_t> saveProject(const Project& p);

// --- Presets ---

struct Preset {
  std::string name;                          // file name without extension
  std::unique_ptr<PropertyGroup> props;      // the saved groups: effects, transform, text animators, shapes...
  double fps = 0;                            // of the comp it was saved from
  std::vector<std::string> warnings;
};
Preset loadPreset(const std::string& path);
/// Applies a preset to layers the way After Effects does: effects are appended, other properties are set, keyframes
/// start at `compTime`. Presets for text or shapes add a layer when the selection has no fitting one.
/// Returns the uids of the groups and properties it added or changed.
std::vector<uint64_t> applyPreset(ProjectEditor& e, ItemId comp, const std::vector<LayerId>& layers, const Preset& preset,
                                  double compTime);
/// Saves groups and properties of one layer, picked by uid, as an .ffx file.
void savePreset(const Project& p, const Comp& c, const Layer& l, const std::vector<uint64_t>& uids, const std::string& path);

// --- Clipboard-style helpers shared by the interface ---

/// "C:\\Footage\\clip.mov" or a mac path to the file on this machine, looking next to the project; empty if not found.
std::string locateFootage(const std::string& storedPath, const std::string& projectPath);

}  // namespace aa::aep
