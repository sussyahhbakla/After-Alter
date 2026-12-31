// Reading footage: video, stills, numbered sequences, layered files and audio, through FFmpeg and a few own decoders.
#pragma once
#include <string>
#include <vector>

#include "core/image.h"
#include "media/audio.h"
#include "model/project.h"

namespace aa::media {

struct Info {
  std::string error;            // empty = readable
  int width = 0, height = 0;    // upright, after applying the file's rotation
  double par = 1;
  double duration = 0;          // seconds; 0 for stills
  double fps = 0;               // 0 for stills
  bool hasVideo = false, hasAudio = false, hasAlpha = false;
  int bitsPerChannel = 8;
  int audioRate = 0, audioChannels = 0;
  std::string videoCodec, audioCodec, container;
  struct SubLayer { std::string name; int id = -1; RectI bounds; std::string blend; double opacity = 1; bool visible = true, group = false; int parent = -1; };
  std::vector<SubLayer> layers;  // Photoshop files
  bool ok() const { return error.empty() && (hasVideo || hasAudio); }
};
/// Looks at a file without decoding it. Results are remembered until the file changes.
Info probe(const std::string& path);

/// A footage item for a file. For a numbered still, `sequence` picks up the whole numbered run.
std::shared_ptr<Footage> import(const std::string& path, bool sequence = false);
/// First and last number of the run a file belongs to, and a printf pattern; false when the name has no number.
bool findSequence(const std::string& path, std::string& pattern, int& first, int& last);

/// The picture at `time` seconds into the item (its own time, before any layer stretching), honouring conform rate,
/// loops and alpha interpretation. Thread-safe and cached; neighbouring frames are decoded ahead. Null when missing.
/// Straight or premultiplied, as the premul flag says.
ImagePtr frame(const Footage& f, double time);

/// Every channel of a file that has more than a picture (OpenEXR): "depth.Z", "R", "ViewLayer.CryptoObject00.r"...
std::vector<std::string> channelNames(const Footage& f, double time);
/// One of them, unclamped, at the picture's full size with origin 0; empty when there is no such channel.
Plane channel(const Footage& f, double time, const std::string& name);
/// Text attributes of a file's header (OpenEXR: Cryptomatte manifests and the like).
std::vector<std::pair<std::string, std::string>> metadata(const Footage& f, double time);

/// Sound from `start`, resampled to stereo at `rate`. Silence outside the file. May be asked for any range.
AudioBuffer audio(const Footage& f, double start, double duration, int rate);

/// Memory used by decoded frames.
void setFrameCacheLimit(size_t bytes);
void forgetFiles();  // closes every open file

}  // namespace aa::media
