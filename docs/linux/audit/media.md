# Media on Linux: audit notes

Area: `crates/bae-media`, the export side of `crates/bae-render`, `render_queue.rs` and the output
dialog in `crates/bae-ui-motion`, sound output.

Tree read: `/home/user/wt/aa`, HEAD `13e3598`. Paths are relative to it. Line numbers were looked up
again at that commit.

How each statement is backed:

- **[code]** read in the file and line given.
- **[run]** seen with the built program (`target/debug/bae`, 31 Dec, 08:35) on lavapipe, in this container.
- **[headers]** compared by a C program against the public headers of FFmpeg n8.1.2 and n9.0.
- **[memory]** general knowledge, not looked up. Check before relying on it.

Nothing here was tried on a real graphics card, on PipeWire, or on CachyOS.

---

## 1. The FFmpeg question

### Is it safe with FFmpeg 8.1.2? Yes, as far as headers can show it

`component/ffi.rs` describes FFmpeg's structures by hand and loads the libraries with `dlopen`.

- [headers] 88 offsets and constants compared with 8.1.2: no difference.
- [headers] All 37 functions it loads are declared the same in 8.1.2 and in 9.0.
- [headers] Library majors of 8.1.2 are the ones pinned: avutil 60, swresample 6, avcodec 62, avformat 62.
- [code] The loader asks each library for its version and refuses another major (`ffi.rs:220-227`,
  `249-254`). A mismatch is a clean "no decoder", never a wrong read of memory.
- [memory] Within a major, FFmpeg only appends fields. All 8.x releases should therefore stay compatible.
- **Not done:** no FFmpeg 8 or 9 library was loaded or run. The container has 6.1.1 only.

The compile-time assertions at `ffi.rs:187-201` compare BAE's structures with BAE's own numbers. They do
not notice a change in FFmpeg.

### What happens when the distribution moves on?

There is no 8.2 to wait for: the tags go from 8.1.x to **9.0, dated 2026-08-03; 9.0.2 is out**. So the
next step CachyOS takes is most likely 9.

| | 8.1.2 | 9.0 |
| --- | --- | --- |
| avutil / swresample / avcodec / avformat | 60 / 6 / 62 / 62 | 61 / 7 / 63 / 63 |
| Offsets BAE uses | match | match |
| Functions BAE uses | match | same declarations |

On that day:

1. Reading: `libavutil.so.60` is gone, the loader finds nothing, and every movie that needs FFmpeg stops
   opening. The dialog offers a 49 MB download, which works. Its other advice, `pacman -S ffmpeg`
   (`crates/bae-ui-motion/src/import/decoder.rs:231`), then does nothing, because it installs version 9.
2. Writing goes on. It only uses the program's command line. [headers] Every option used in
   `linux_ffmpeg.rs:380-530` still exists in 9.0's sources.

### The robust way

Do all three, in this order:

1. **Ship the pinned LGPL libraries inside our package** and load them first, by absolute path.
   Order: package folder, then BAE's data folder, then the system.
2. **Accept both checked sets of majors**, `{60,6,62,62}` and `{61,7,63,63}`, always as a whole set.
3. **Check the layout when the package is built**: compile one C file of
   `_Static_assert(offsetof(AVFrame, field) == N, "...")` against the headers of the libraries we ship.
   A moved field then fails the build instead of the program.

Why not the others: a compiled shim links to one soname and breaks at each change until it is rebuilt.
Probing offsets at run time cannot reach every field, and a wrong guess is a wrong read of memory.

---

## 2. Gaps

### media-1 Movies stop opening when the system goes to FFmpeg 9 (major, M)

Places: `component/ffi.rs:220-227` (file names), `249-254` (version check), `266`, `281`, `287`, `303`
(majors as literals in the `api!` block), `314-334` (order of search); `component.rs:60-64` (one folder);
`component/install.rs:103-121` (names inside the archive); `import/decoder.rs:231` (advice);
`tools/media/FFmpeg.txt` (says the libraries are not included).

Other systems: macOS and Windows use the downloaded component only, never the system's. They cannot be hit.

How:

- Make the four majors a parameter of `Api::load`. Try the sets one after the other. Never mix libraries of
  two sets: an avcodec 62 beside an avutil 61 is a crash.
- `component::directory()` returns one folder. Add a second, read-only one for the package, found from the
  program's own path, e.g. `<prefix>/lib/bae/ffmpeg`. `library()` expects `<folder>/lib/lib<name>.so.<major>`.
- Keep the load order avutil, swresample, avcodec, avformat. The later ones find the earlier ones already
  loaded by soname, so no `RPATH` is needed. [memory]
- **Do not set `LD_LIBRARY_PATH`**: the `ffmpeg` child process would inherit it and load our libraries.
- Licence: put `LICENSE.txt` of the archive and `tools/media/FFmpeg.txt` into the package, and change the
  sentence there that says the libraries are not included. They stay separate, replaceable files.
- Change the dialog's text to the versions that really work.

Edge cases: a system FFmpeg without H.264/HEVC is already skipped (`ffi.rs:325-331`), but nothing checks for
`libdav1d`, without which AV1 fails (`reader.rs:186-206`).

Test: build FFmpeg n9.0 shared into a scratch prefix, then run the movie tests (section 5) with an empty
`BAE_HOME` and `LD_LIBRARY_PATH=<prefix>/lib` for the test process only. Repeat with n8.1.2. Add a unit test
that a folder with a mixed set is refused.

### media-2 No hardware decoding (major, M for step one, L for zero copy)

Places: `component.rs:172-175` (`try_hw` is true on macOS only, on Windows by preference),
`component.rs:17-18` and `component/cuda.rs` (Windows only), `reader.rs:207-213` (NVDEC only if
`cfg!(windows)`, and only H.264 4:2:0), `reader.rs:233-242`, `reader.rs:465-489` (read-back knows CUDA and
VideoToolbox only), `admission.rs:228-231`, `crates/bae-host/src/prefs.rs:47-53` (preference applied on
Windows only).

Other systems: Windows decodes H.264/HEVC through Media Foundation on the card, plus NVDEC with zero copy
into D3D12. macOS uses VideoToolbox. Linux decodes on at most 8 processor threads (`reader.rs:244-245`).

What makes it low-risk: a hardware reader that fails is replaced by a software one on the same frame
(`queue.rs:170-176`, `183`), and `admission.rs:39-58` already measures both and prefers the faster.

Step one, decode on the card and copy back:

- Values, equal in 8.1.2 and 9.0 [headers]: pixel formats VAAPI 44, CUDA 117, DRM_PRIME 178, VULKAN 190;
  device types CUDA 2, VAAPI 3, DRM 8, VULKAN 11.
- NVIDIA: `av_hwdevice_ctx_create` type 2. FFmpeg loads `libcuda.so.1` itself. AMD and Intel: type 3, with
  the render node of the card BAE draws on, not simply `renderD128`.
- Add VAAPI to `Image::download()`. The result is NV12 or P010, which the existing fast upload takes
  (`pixels.rs:168-201`).
- Copy back **as soon as the frame is received**, on the decoder's thread. The queue keeps several pictures,
  a card's pool of surfaces is small, and it would run dry.
- AV1 is pinned to `libdav1d` (`reader.rs:186-203`). The card needs the decoder named `av1`.
- Apply the preference on Linux and add an environment variable to switch it off. A driver that crashes takes
  the program with it.

Step two, zero copy:

- `crates/bae-gpu/src/native.rs:32-33`, `83-92` say Vulkan handles are not exposed yet. That comes first.
- NVIDIA: `cuda.rs` is the template; use an opaque file descriptor instead of the D3D12 handle.
- AMD and Intel: map to DRM_PRIME and import. The vendored `vendor/wgpu-hal/src/vulkan/device.rs:510-525` has
  `texture_from_dmabuf_fd`, but its own comment limits it to **single-plane** buffers. NV12 has two planes, so
  import each plane as its own texture (R8 and RG8).

Not checked: which codecs CachyOS's Mesa builds in, and whether the pinned archive has VAAPI compiled in.

Test without a card: with hardware on, every frame must equal the software one, because opening the device fails
and falls back. Real decoding needs the owner's machine; log the decoder name (`component.rs:215-222`).

### media-3 The size and use of the graphics memory are unknown (major, M)

Places: `crates/bae-gpu/src/memory.rs:71` and `83-86` (every separate card counts as one of 8 GB);
`crates/bae-media/src/memory.rs:500-517` (`gpu_memory()` is `None`), `519-526`, `253-254`, `628-647`,
`826-840`; `crates/bae-render/src/exec/steps.rs:910-912` (assumes 4 GiB); `crates/bae-render/src/effect.rs:1887-1896`
(effects get 1 GiB of pictures); `component/admission.rs:166-168`; `crates/bae-aex/src/effect.rs:603-606`.

What follows:

- `crates/bae-gpu/src/level.rs:24` and `68-79` picks the performance level by card size. A 4 GB card gets the level of an 8 GB one,
  and so does a 24 GB card.
- The cache of rendered frames stays at the level's minimum and never grows with free memory.
- Nothing is given back before the card is full. The watcher reacts only after an allocation has failed
  (`crates/bae-media/src/memory.rs:977-986`).

Other systems: Windows asks DXGI and its counters, macOS the kernel.

How:

- Size: in `own_memory(adapter)`, through `adapter.as_hal::<Vulkan>()`, take the largest DEVICE_LOCAL heap.
  Do not add heaps up: without resizable BAR there is a second one of 256 MB. [memory]
- Use: `VK_EXT_memory_budget`. The vendored layer already switches it on when the driver has it
  (`vendor/wgpu-hal/src/vulkan/adapter.rs:1359-1363`), and `raw_physical_device()`, `shared_instance()` and
  `raw_instance()` are public. Fill `GpuMemory { used, budget, total, beside: None }`.
- Hook: `MediaGpu::new` (`gpu.rs:553-559`), where the other systems do the same.
- Integrated graphics are sorted out before that (`crates/bae-gpu/src/memory.rs:68`) and need no change at first.
- `small_card()` and `lend()` belong to D3D12. Leave them Windows-only.

Test: unit test for choosing the heap. On lavapipe, `BAE_GPU_MEMORY=2048` (`bae-gpu/src/memory.rs:11-26`)
pretends a small card once `gpu_memory()` answers; `BAE_LOG=info,bae::gpu_memory=debug` prints the numbers.
Whether lavapipe offers the extension was not checked.

### media-4 Sound goes through ALSA only (major, M)

Places: `Cargo.toml:206` (cpal without features, so ALSA is the only host); `playback.rs:183-208` (device
list), `270-291` (`by_name` is set on Windows only), `543-551`; `session.rs:1392-1417`.

What the user gets: the list in Preferences shows ALSA's names, among them raw `hw:` entries and several per
card (cpal `host/alsa/enumerate.rs:27-75`). Choosing a raw one goes around PipeWire. The default device needs
the `pipewire-alsa` package to reach PipeWire at all.

Other systems: WASAPI and CoreAudio list real devices by their real names and follow the default.

How: switch on cpal's `pulseaudio` feature for Linux. PipeWire answers it through `pipewire-pulse`.

- It is pure Rust and needs no system headers. It lists real outputs with readable names and stable ids.
- `default_host()` tries PipeWire, then PulseAudio, then ALSA, so ALSA stays as the fallback.
- Its streams are tied to one output and do not follow a changed default. Set `by_name` on Linux as well:
  `session.rs:1415-1417` then looks each time and opens the stream anew.
- Not cpal's `pipewire` feature for now: it needs libpipewire to build, lists other programs' streams as
  outputs, and reports a changed default as an error, which `playback.rs:543-551` takes for a lost device.

Saved device ids change with the host. An unknown id already falls back to the default (`playback.rs:261-272`).

Either way the package must depend on `pipewire-alsa` or `pipewire-pulse`. Not checked: which of the two CachyOS
installs by itself.

Test: PipeWire, WirePlumber and pipewire-pulse in a private D-Bus session with a null output; play, change the
default, remove the output. Not tried here. Without any sound system [run] ALSA prints several lines to the
terminal at each start, even for `--help`; harmless.

### media-5 HEIC and HEIF photos do not open (minor, M)

Places: `small.rs:705-715` (the system decoder of Linux always answers "nothing"), `still/photo.rs:70-104`.

Other systems: ImageIO on macOS, WIC with Microsoft's extensions on Windows.

AVIF works only through FFmpeg (`photo.rs:78-83`). Without it the message says "convert the image to PNG" and
no decoder is offered, because `MediaError::Photo` is missing in `needs_component()` (`source.rs:136-143`).

How: load `libheif.so.1` at run time and fill `system::decoded(path, room, photo, probe)` in `small.rs`; the
macOS version at `545` shows what is expected. libheif puts the tiles of iPhone pictures together and turns them
upright itself, so do not turn them again. [memory] Hand over the ICC profile. When the library is absent, name
the package in the message. For AVIF without FFmpeg, return `DecoderComponentRequired`.

Test: make samples with `heif-enc` (Ubuntu: `libheif-examples`): opaque, with alpha, turned by 90 degrees, tiled.
Compare with the PNG they came from.

### media-6 H.264 and HEVC cannot carry wide-gamut or HDR colour tags (minor, S)

Places: `crates/bae-render/src/export.rs:1212` lets only Windows and Apple tag these movies, so
`embedded_space()` returns nothing and "Embed color space" is grey (`dialogs/render_output.rs:1778-1800`).

What follows: a Rec.2020, PQ or HLG project exports as BT.709 and looks wrong in a player. ProRes and Animation
are not affected.

The writer is ready: `linux_ffmpeg.rs:380-392` passes on whatever tags it is given, and both the 8-bit and the
10-bit path use the matching matrix (`309`, `554-556`).

How: add Linux to that condition. P3 needs no exception; the one at `1220` is for Windows' encoder.

Test: extend `movie_tags_require_a_supported_space_and_output_format` (`export.rs:3737`) with HEVC. Encode a
10-bit HEVC with codes 9/16/9 and read it back with `ffprobe`: bt2020, smpte2084, bt2020nc.

### media-7 M4A and MP3 cannot be exported (minor, M)

Places: `render_queue.rs:418-423`; `wav.rs:9-15`, `24-25`, `55-80`, `93-103`, `110-120`.
[run] `-f m4a` and `-f mp3` end with "not supported".

Other systems: Windows writes both, macOS M4A only.

How: a Linux `AudioFile` in `linux_ffmpeg.rs` with the same three calls as the other two (`new(path, settings,
bits_per_second)`, `append(buffer)`, `finish(path)`): float samples into the program's standard input, `aac` or
`libmp3lame` out. Add Linux to the conditions in `wav.rs`. Let `format_available()` ask the list of encoders
(`linux_ffmpeg.rs:94-108`), and `cannot_encode()` give the reason when the program is missing.

Edge cases: rates 44100 and 48000 only; bit rates from `bitrates()` (`wav.rs:28-36`); full disk (the messages at
`linux_ffmpeg.rs:154-161` can be reused).

Test: `bae render -f m4a` and `-f mp3`, then `ffprobe` for codec, rate, channels, length; decode again and compare
with the WAV; once with `BAE_FFMPEG=/nonexistent`.

### media-8 No hardware encoding, though the dialog says so (minor, M)

Places: `linux_ffmpeg.rs:103-107` (only `libx264`, `libopenh264`, `libx265`); `dialogs/render_output.rs:2151-2160`
shows a fixed "Hardware Encoding" for H.264.

First, S: show "Software Encoding" on Linux.

Then: offer NVENC and VAAPI as a choice, with x264/x265 as the default (better picture for the same size [memory]).

- `ffmpeg -encoders` is no proof. [run] It lists `h264_nvenc` and `h264_vaapi` in this container, which has no
  card. Encoding one 256x256 picture tells the truth: every hardware encoder tried here ended with an error.
  Do that once per run, off the interface thread.
- VAAPI needs `-vaapi_device <render node>` and `-vf format=nv12,hwupload` (`p010` for 10 bit).
- Use only the current NVENC presets: 9.0 removed the deprecated options, says its changelog.
- If it fails at the first frame, start again with x264.

Test: the probe must answer "no" here. Real use needs the owner's card.

### media-9 Thread priorities do nothing (minor, M)

Places: `crates/bae-platform/src/sound.rs:5-19`, `crates/bae-platform/src/process.rs:342-356`,
`crates/bae-gpu/src/warm_up.rs:152-179`: all three are empty on Linux.

What follows: sound that is mixed for playback competes equally with drawing, and background work with the
interface. Gaps in the sound under full load are likely, not observed.

How: lower background threads with `setpriority` on the thread's own id; no rights are needed. Raising needs
rtkit over D-Bus (`zbus` is in the lock file already). `raise_priority(on)` is switched on and off, and an
ordinary user cannot undo a raised nice value, so do not build it from "lower, then raise".

Test: read `/proc/self/task/<id>/stat` after `lower_this_thread()`. Without rtkit nothing may fail.

### media-10 AVI cannot be exported (minor, S)

[run] `-f avi` ends with "no encoder for Avi". The writer `avi.rs` has no platform code and is compiled for
tests everywhere. Take the Windows condition away at `lib.rs:51` and `165`, `render_queue.rs:57` and `415-417`,
`dialogs/render_output.rs:676`; look at the test at `render_queue.rs:6174`. macOS has no AVI either, as in After
Effects there; the owner may come from Windows.

Test: `avi.rs`'s own tests, then `ffprobe` on a file with sound.

### media-11 MP4 and MOV with a wrong or missing extension do not open (minor, S)

`component.rs:161-163` never looks at the content. Windows (`media_foundation/mod.rs:101-103`) and macOS
(`apple/mod.rs:254-256`) recognise these files by their first bytes; on Linux nobody does for H.264 and HEVC.
ProRes and Animation are recognised (`mov_animation.rs:738-744`).

How: on Linux, answer with the same `sniff_iso_bmff`. Its priority of -1 keeps it behind the others. HEIC and AVIF
use the same container: check that they still go to `photo.rs`.

Test: copy an MP4 to a name without extension and open it.

### media-12 A broken component folder can never be repaired from the dialog (minor, S, all systems)

`install.rs:165-168` removes the old folder only when it is **empty**, then renames onto it. If libraries are there
but cannot be used, the rename fails after the whole download, each time. Matters most once the accepted versions
change (media-1).

How: when `installed()` is false, move the old folder aside, rename, then delete it.

Test: put a text file named like one library into the folder, install, expect success.

### media-13 Movies whose path is not UTF-8 do not open (minor, S)

`reader.rs:98-104` asks for UTF-8 and otherwise reports "invalid path". On Linux names are bytes; old archives with
Japanese or Chinese names produce such files. Use the raw bytes (`OsStrExt::as_bytes`) on Unix. macOS and Windows
practically never see this.

Test: a file name with the byte `0xFF`.

### media-14 Preferences that do nothing (cosmetic, S)

- "Device Class: ASIO / MME" is shown everywhere and read by nobody (`pages.rs:21`, `ae.rs:544`). On Linux show
  the sound system in use or hide the row.
- The button to the system's sound settings exists on Windows and macOS only (`apps/bae/src/ui/workspace.rs:622-623`,
  `apps/bae/src/shell/mod.rs:3096-3104`). On KDE open `kcm_pulseaudio` [memory: check the name].
- "Enable Hardware Accelerated Decoding" has no effect (`bae-host/src/prefs.rs:47-53`), until media-2.

---

## 3. What opens and what is written

Reading:

| | Linux | Needs FFmpeg |
| --- | --- | --- |
| ProRes (all 422 and 4444 kinds), Animation, PNG in .mov | yes, BAE's own | no |
| H.264, HEVC, AV1, VP9 and others in mp4, mov, mkv, webm, avi, wmv, mxf, mts, ts, mpg, vob, flv, dv, ogv | yes | libraries |
| ProRes RAW, Blackmagic RAW | refused with a clear message, on every system | - |
| PNG, JPEG, WebP, TIFF, EXR, HDR, DPX, Cineon, BMP, TGA, PSD, PSB, GIF | yes, BAE's own | no |
| AVIF | yes | libraries |
| HEIC, HEIF | **no** (media-5) | - |
| Camera raw photos | no, on every system | - |
| WAV, AIFF, MP3, AAC, M4A, FLAC | yes, built in | no |
| OGG, Opus, WMA, AC3, DTS, APE, W64, CAF, AMR | yes | libraries |

Writing:

| | Linux | Needs `ffmpeg` |
| --- | --- | --- |
| PNG, TIFF, JPEG, TGA, EXR, DPX, Cineon, PSD sequences, GIF | yes | no |
| ProRes (all six), Animation, with alpha, sound and timecode | yes [run: prores4444, prores, animation] | no |
| H.264, HEVC 8 and 10 bit, in mp4 and mov | yes [run: h264, hevc 10 bit] | program |
| HEVC with alpha | no; macOS only | - |
| WAV, AIFF | yes [run: wav] | no |
| M4A, MP3, AVI | **no** (media-7, media-10) | - |
| IFF, SGI, Radiance sequences | no, on every system (`render_output.rs:683-691`) | - |

AAC sound in movies is fixed at 192 kbit/s, the same as on Windows (`media_foundation/encode.rs:306`).

Movie timecode is not read on any system (`component.rs:148`).

## 4. Without FFmpeg

- **No libraries:** movies that need them bring up the decoder dialog: download (checked by SHA-256, resumes),
  retry, or the package manager. Everything marked "no" above still opens.
- **No program:** [run] H.264 stops before the first frame with a message that names the package for Arch. ProRes,
  Animation and GIF still export. Packages take movies whole instead of cutting them (`linux_ffmpeg.rs:645-648`).

Our package should depend on: `ffmpeg`, `alsa-lib`, `pipewire-alsa` or `pipewire-pulse`, `curl`, `tar`, `xz`
(the last three for the download); optional: `libheif`.

## 5. Testing in a container

```sh
# Formats, no window, no card (used for these notes):
export BAE_HOME=$(mktemp -d)
bae render tests/projects/lottiefiles/shapes/rectangle.aep -c "Comp 1" --frames 0-4 -f h264 -o /tmp/a.mp4
ffprobe -v error -show_streams /tmp/a.mp4
BAE_FFMPEG=/nonexistent bae render ...      # as if the program were not installed

# Reading movies (from docs/BUILDING.md; downloads the component, needs GitHub):
BAE_HOME=<folder> cargo test -p bae-media --lib -- --ignored the_component_is_downloaded
BAE_HOME=<folder> cargo test -p bae-media --features movie-tests
```

`tools/media/generate-decoder-samples.py` makes the samples for `tests/decoder_component.rs`.
Without the download, build FFmpeg n8.1.2 shared into a scratch prefix and point `LD_LIBRARY_PATH` of the **test
process** at it.

## 6. Not checked

- Loading or running a real FFmpeg 8 or 9. Only headers and sources were compared.
- The pinned archive: contents, compiled-in hardware support, how long the address stays valid. The proxy refused
  that repository.
- What CachyOS and Arch build into `ffmpeg` and Mesa, and which sound packages are there by default. Hosts refused.
- Adobe's own list of formats. Host refused; statements about After Effects are from memory.
- Real cards, NVDEC, VAAPI, NVENC, PipeWire, rtkit at run time.
- The source of the `pulseaudio` crate. Only cpal's side of it was read.
- Reading any H.264/HEVC movie in this container: there are no matching libraries here.
