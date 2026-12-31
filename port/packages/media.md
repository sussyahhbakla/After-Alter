# Package `media`: movies, pictures, sound

Entries: `media-1`, `media-4`, `media-5`, `media-6`, `media-7`, `media-10`, `media-11`, `media-12`, `media-13`, `media-14`, and of `media-8` only the wording
(the dialog must not claim hardware encoding that is not there) in `docs/linux/audit/media.md`; `ui-15` in `ui.md`; the media tests that are switched off
(`tests.md`: tests-4, tests-6).

What the owner must get: every movie, picture and sound that opens on Windows opens here, today and after Arch moves to FFmpeg 9; sound goes through
PipeWire/PulseAudio, follows the system's default device when it changes, and never blocks the interface; everything that can be exported on Windows can be exported.

Decisions:
- Our CachyOS package ships its own FFmpeg 8.1 libraries (LGPL build, shared, the one `crates/bae-media/src/component/install.rs` names) in
  `/usr/lib/bae/ffmpeg/lib/`, found from the program's own path (`<folder of the program>/ffmpeg/lib`). Order of search: `BAE_FFMPEG`, the user's own component folder,
  the package's folder, the system's. The first complete set of a supported major wins; sets are never mixed. Support the majors of FFmpeg 7.1, 8.x and 9 only as far
  as the structures used really are the same: check against FFmpeg's public headers of the tags, field by field, and say what you checked.
- What needs the `ffmpeg` program (writing movies) uses the same folder's `ffmpeg` if it is there, else the system's. Do not set `LD_LIBRARY_PATH` for ourselves.
- Sound: cpal's PipeWire or PulseAudio host if it can be loaded at run time without a new hard dependency, else the `pulseaudio` feature as the report describes, ALSA as the last resort.
- Exports go through what is there already (FFmpeg program or libraries), no new encoders in Rust.

Later, not yours: hardware decoding and encoding (`media-2`, `media-8`). Leave the places where they will go in good shape.

Files you own: `crates/bae-media`, `crates/bae-audio` (or whatever holds the sound output), the import/decoder and export dialogs' media parts, Preferences > Audio.

## Seen on a real Plasma 6 (added 13:55 UTC)

Arch has FFmpeg 9.1 today (`libavcodec.so.63`). The program from before this package opened no movie there and said "This computer has no decoder for these files. Install FFmpeg 8 with your package manager (… sudo pacman -S ffmpeg), then click Retry", which can never help.
Read every text that names a version of FFmpeg again: what it advises must work on a CachyOS of today and of next year. The details are in `/home/user/port/audit/plasma6.md` (media-1, picture 10).
