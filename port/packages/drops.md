# Package `drops`: files dragged in from Dolphin, and native Wayland

Entries: `windowing-5` (replaces `ui-13`), then section 4 (`windowing-6`) with `ui-1`, `ui-2` (= `ae-content` 7) in `docs/linux/audit/windowing.md` and `ui.md`.

What the owner must get: files dragged from Dolphin (or any other program) onto the window go where they are let go: Project panel, Timeline between two layers, viewer; the place lights up while dragging; one address that cannot be used does not spoil the others;
folders, blanks, umlauts and `#`/`%` in names work. For those who choose native Wayland: drops, docking by dragging, floating panels that stay in front, raising the window at a second start.

Decisions:
- `windowing-5` first and well: it is what everybody gets, as the window goes through XWayland by default (package `window`, merged before you). A patched copy of winit 0.30.13 in `vendor/winit` with a line under `[patch.crates-io]`, like the other nine; each change marked; only what is needed.
- Then native Wayland, in this order: dropped files (own `wl_data_device` on a queue of its own), floating windows with a parent, raising with an activation token, pictures on the clipboard. Stop where it would become shaky, and say so. It stays the choice of those who ask for it.
- Tools for testing (`wl_source.c`, `xdnd_source.c` from the report's appendix) go into `tools/linux/tests/`, with a way to build them.

Files you own: `vendor/winit`, `Cargo.toml`'s patch line, the drop parts of `apps/bae/src/shell/*`, `crates/bae-ui-motion/src/project.rs` and `import.rs` where they place dropped files.
