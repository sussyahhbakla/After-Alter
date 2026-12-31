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

## Seen on a real Plasma 6 (added 13:55 UTC)

`/home/user/port/audit/plasma6.md` is finished: what the program from before this package did on Plasma 6.8.4. It goes before the notes. For this package:

- **plasma-6** (the window sank by its title bar at every start, undocked panels sank by themselves, docking by the tab failed 4 of 4 times): said to be repaired here, only read so far. Whoever checks this package tries exactly that on the bed:
  four starts at the same place; a panel out, the mouse over it for five seconds, same place; docked again by its tab, several times; at 100 and at 150 %. Section 6 of the report has the commands and the places to click.
- Maximised has to come back at the next start (`windowing-7`; the property before mapping, or the message right after it: both worked there).
- **plasma-5**: the title bar is light on KDE's default colours while the program is dark. A property on the window does it (section 3 of the report), small, with the X11 connection of `x11.rs`; again when BAE's own theme changes. It belongs to this package.
- plasma-1 (a change of the scale while BAE runs) is not yours: it needs the patched winit of `drops`.
