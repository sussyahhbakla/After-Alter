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
