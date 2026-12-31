# Package `input`: keyboard, clipboard, touchpad, small things of the interface

Entries: `ui-3`, `ui-7`, `ui-9`, `ui-14`, `ui-17`, `ui-19`, `ui-20`, `ui-23` and those after it in `docs/linux/audit/ui.md` (up to `ui-27`) that no other package names.

What the owner must get: Ctrl+C, Ctrl+X, Ctrl+V always work, in After Effects' sense (layers, keys, effects, text) and with other programs (text, pictures, vector art from Inkscape and Illustrator files);
two fingers on a touchpad move, with Ctrl they zoom, pinching zooms; every shortcut of the Windows version does something here or is gone from the lists; the eyedropper can take a colour from
anywhere on the screen; a pen has pressure in Paint, Roto and Puppet where the system gives it.

Decisions:
- The window goes through XWayland by default (package `window`, already merged or about to be); do X11 first, native Wayland where the report gives a short way.
- Colour from the whole screen: the desktop portal's `PickColor` (KDE has it), with the present way as the fallback.
- Pen: X11's `AxisMotion` for pressure is enough for now if a real tablet library would be a new hard dependency.
- Prefer one place that translates over edits at every widget.

Files you own: `crates/bae-ui/src/keymap.rs`, clipboard code, `win_keys`-like files, pointer and scroll handling, `crates/bae-catalog/src/keys.rs`, the eyedropper.
