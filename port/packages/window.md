# Package `window`: the window system and floating panels

Entries: `windowing-1`, `windowing-2`, `windowing-3` (= `ui-4`), `windowing-4` (= `ui-5`), `windowing-7`, `windowing-8` (= `ui-18`) and section 3 in `docs/linux/audit/windowing.md`;
`ui-6`, `ui-8`, `ui-10` in `ui.md`; `4.3` (app id) in `distribution.md`.

What the owner must get: on CachyOS with KDE Plasma 6 the program starts in one window that remembers its place, size and maximised state; panels can be pulled out
into windows of their own and docked again by dragging, exactly as on Windows; floating panels stay in front of the main window, minimise and come back with it; right-click
menus and drop-down lists open everywhere; the task bar shows BAE's icon and groups its windows; Alt+Tab and the keyboard work in floating panels.

Decisions:
- XWayland (X11) by default on every Wayland desktop, with `BAE_DISPLAY=x11|wayland|auto` and a preference, exactly as `windowing-1` describes. Native Wayland stays possible: there,
  panels are docked inside the main window by default (`ui-1`: what `BAE_NATIVE_FLOATING=0` does), so that dragging them works.
- `windowing-3`: do the simple repair, and if it is not too much also the better one (real popup windows on X11), so that a menu can be larger than its panel as on Windows.
- `windowing-8`: a notice once on KDE, never changing the desktop's settings without a yes. Ctrl+Alt+T must have a second way (menu, and a key KDE leaves free).
- One new file `apps/bae/src/shell/x11.rs` for all direct X11 requests, with `x11rb` (already in the lock file). No request may block the interface for long or end the program when the
  X server is gone or answers with an error.

Later, not yours: files dropped from other programs (`windowing-5`, `ui-2`), native Wayland's list in `windowing.md` section 4, pen pressure.

Files you own: `apps/bae/src/shell/*` where it is about windows, `crates/bae-ui/src/dock`, `crates/bae-ui/src/native_menu.rs`, `crates/bae-platform/src/single_instance.rs`.
