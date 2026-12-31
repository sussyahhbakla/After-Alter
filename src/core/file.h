// Whole-file reading and writing. Errors are exceptions carrying the path and the system's reason.
#pragma once
#include <cstdint>
#include <string>
#include <vector>

namespace aa {

std::vector<uint8_t> readFile(const std::string& path);
std::string readTextFile(const std::string& path);
/// Writes to a temporary file next to `path` and renames it, so a crash never leaves half a project behind.
void writeFile(const std::string& path, const void* data, size_t size);
inline void writeFile(const std::string& path, const std::vector<uint8_t>& d) { writeFile(path, d.data(), d.size()); }
inline void writeFile(const std::string& path, const std::string& d) { writeFile(path, d.data(), d.size()); }

}  // namespace aa
