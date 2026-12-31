// PNG reading and writing without external libraries beyond zlib. Tests, thumbnails and the command line use this;
// footage goes through media/.
#pragma once
#include <string>
#include <vector>

#include "core/image.h"

namespace aa {

/// Decodes any PNG colour type, 1 to 16 bits, interlaced or not, to a straight float image.
Image readPng(const std::string& path);
Image decodePng(const uint8_t* data, size_t size);
/// Writes straight RGBA with `bits` 8 or 16 per channel.
void writePng(const std::string& path, const Image& im, int bits = 8);
std::vector<uint8_t> encodePng(const Image& im, int bits = 8);

}  // namespace aa
