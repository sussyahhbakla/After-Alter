# Package `frames`: surfaces, stalls and smoothness

Entries: `gpu-2`, `gpu-7`, `gpu-8`, `gpu-9`, `gpu-10`, `gpu-11` (= `media-9`), `gpu-15`, `gpu-16`, `gpu-18` in `docs/linux/audit/gpu.md` and `media.md`.

What the owner must get: the same colours in the viewer as on Windows, an interface that never stands still for a second because the card is
busy, a preview that keeps its pace, and no stutter the first time an effect is used after the first start.

Decisions:
- The window goes through XWayland (X11) by default on KDE (package `window` does that), native Wayland stays possible. `gpu-2` and `gpu-8` show only on native Wayland:
  fix them all the same, after the rest.
- Background threads (`gpu-11`, `media-9`): `nice` through `setpriority` for the thread, no dependency on RealtimeKit unless it is
  three lines; rendering, export and thumbnails lower than the interface and the sound.
- Pipeline cache: in the cache folder of `bae_platform` (never in `/usr`), written safely (new file, then rename), ignored when the driver, the
  card or BAE's version differ, and a broken file must not end the program.

Files you own: `crates/bae-gpu/src/surface.rs` and what is around it, frame waiting in `apps/bae/src/shell/*`, pipeline
creation and warm-up in `crates/bae-render`, `bae-effects`, thread start-up helpers. The package `gpu` (memory, lost devices) may have been
merged before you: build on it.

**A trap found while `media` was checked:** `open_audio` (`crates/bae-ui-motion/src/session.rs:1203`) first lowers the priority of its own thread and then opens
the sound. On Linux a new thread inherits the priority of the one that starts it, and the sound server's connection, `bae-audio-clock` and `bae-audio-mix`
are all started from there. As soon as `lower_this_thread` does something on Linux (this package), the sound would run at low priority and get gaps on a busy
computer. So: do not lower that thread on Linux, or start these three from a thread with normal priority. Look at every other place that calls `lower_this_thread`
with the same question: which threads and child programs are started from it afterwards, and should those be slow as well?
