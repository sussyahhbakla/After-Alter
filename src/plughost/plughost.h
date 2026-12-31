// Real After Effects plug-ins (.aex) on Linux. They are Windows DLLs, so they run in aexhost.exe under Wine; frames
// travel through shared memory. A crashing plug-in takes down its host process, never the application.
#pragma once
#include <string>
#include <vector>

#include "fx/effect.h"

namespace aa::plughost {

struct Plugin {
  std::string path;            // of the .aex on this machine
  std::string matchName, name, category;
  std::string kind;            // "effect", "general" (AEGP), "format"...; only effects can be used
  std::string entryPoint;
  uint32_t outFlags = 0, outFlags2 = 0;
  std::string error;           // why it cannot be used, empty = fine
};

/// True when Wine and aexhost.exe are present; otherwise `why` says what is missing.
bool available(std::string* why = nullptr);

/// Folders searched by default: ~/.local/share/after-alter/plugins and any After Effects installation inside a Wine
/// prefix.
std::vector<std::string> defaultFolders();
/// Reads the PiPL resources of every .aex below the folders. Runs no plug-in code.
std::vector<Plugin> scan(const std::vector<std::string>& folders);
/// Asks each plug-in for its parameters (cached on disk by file date) and adds it to the effect registry. A built-in
/// effect of the same match name keeps its own implementation unless ours is a stub. Returns what was found.
std::vector<Plugin> registerAll(const std::vector<std::string>& folders);

/// Ends all host processes.
void shutdown();

}  // namespace aa::plughost
