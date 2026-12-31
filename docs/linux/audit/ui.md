# Audit "ui": what a Linux user gets in the interface

Tree: `/home/user/wt/aa`, branch `cachyos`. Read between b2beb67 and 5f0a03c; the program that was run is the
debug build of c29e8dd. Line numbers are of 13e3598 and may have moved by a few lines.
`REG` = `~/.cargo/registry/src/index.crates.io-*/`.

Every gap says how it is known:
- **SEEN**: watched happening in the running program (X11 = Xvfb + openbox; KWIN = KWin 5.27 as Wayland compositor).
- **CODE**: read in the code (BAE and the crates), not seen.

This file is outside the git repository, so it is not saved anywhere but here.

## 0. How to run it on a real Wayland compositor without a screen

X11 is easy: `tools/linux/window.sh`. Most faults below show only on Wayland, which is what Plasma uses by default.
What worked here (Ubuntu 24.04, no graphics card):

```sh
apt-get install --no-install-recommends kwin-wayland kwin-wayland-backend-x11 xwayland   # about 150 packages
# In a container kwin_wayland does not start ("Operation not permitted"): its file has the capability
# cap_sys_resource. A copy has none:  cp kwin_wayland k; mv k kwin_wayland   (only on a test machine)
Xvfb -displayfd 5 -screen 0 1700x1100x24 5>num &            # its number is written to ./num
export XDG_RUNTIME_DIR=$(mktemp -d); chmod 700 $XDG_RUNTIME_DIR
KWIN_COMPOSE=Q DISPLAY=:N dbus-run-session -- kwin_wayland --x11-display :N \
    --width 1600 --height 1000 --no-lockscreen --no-global-shortcuts --socket bae-kwin [--xwayland] &
env -u DISPLAY WAYLAND_DISPLAY=bae-kwin BAE_HOME=$PWD/home VK_LOADER_DRIVERS_SELECT='*lvp*' target/debug/bae &
DISPLAY=:N xdotool mousemove X Y click 1 ; DISPLAY=:N import -window root shot.png
```

- `KWIN_COMPOSE=Q` (software painter) is needed, the OpenGL one failed on Xvfb.
- xdotool on the outer X screen is real pointer and keyboard input for KWin. Wait about 0.4 s between moves of a drag.
- The windows have no title bar there only because the Breeze decoration is not installed.
- `WAYLAND_DEBUG=client` in front of `bae` lists every request; good for ui-5 and ui-10.
- With `--xwayland`, run a second BAE with `DISPLAY=:<number KWin printed>` and no `WAYLAND_DISPLAY`.
- Not possible there: touchpad, pen, portal dialogs, dropping files from another program (no tool for it at hand).
- KWin 5.27 is older than the 6.x of CachyOS. What is said of 6.6 below was read in its source.

## 1. A decision to take first: native Wayland or XWayland

winit 0.30.13 lacks on Wayland: dropped files, window places, gestures, tablets. BAE's dock needs window places.
Three of the major gaps (ui-1, ui-2, ui-5) come from that.

Quick way out: start through XWayland by default (`EventLoopBuilderExtX11::with_x11()` where the event loop is made,
unless an environment variable or a preference asks for Wayland).
SEEN on KWin with `--xwayland`: docking by drag with its zones works, floating panels open where they are let go.
ui-8 must be fixed then. Expected but not tested: files from Dolphin (KWin hands them on as XDND), sharpness with
fractional scaling, HDR (lost), input methods through XIM instead of text-input-v3.
Native Wayland is the better end state. Whoever decides should try both on a real Plasma session.

## 2. Major

### ui-1 Wayland: dragging a panel always tears it off, and it never docks again
SEEN on KWIN. No zones appear during the drag; on release the panel becomes a window. Dragging its tab afterwards
neither moves nor docks it. The same drag on X11 docks. With `BAE_NATIVE_FLOATING=0` it docks on KWIN too.

- `crates/bae-ui/src/dock.rs:1635`: with floating OS windows on (the default) every drag, also inside the main
  window, goes through `native_drag`.
- `crates/bae-ui/src/dock/native_drag.rs:181-200` `window_at` compares the pointer on the screen with `outer_rect` of
  the windows. `REG/winit-0.30.13/src/platform_impl/linux/wayland/window/mod.rs:263-270` returns an error for both
  positions, so egui has no rects, no window is found, and `:266-269` lands on `Landing::Float`.
- The preference is "Floating Panels Are Separate Windows That Can Go to Another Screen (After Restart)"
  (`crates/bae-prefs/src/lib.rs:507`, `apps/bae/src/shell/floating.rs:86-93`).

macOS and Windows: the system gives window places and pointer (`floating.rs:623`, `:653`).

Do:
1. At once: on Wayland (`ActiveEventLoopExtWayland::is_wayland()`), take the floating panels inside the main window
   as default. One line in `floating::enabled`; keep `BAE_NATIVE_FLOATING=1`.
2. Then make in-window drags independent of places: when ROOT has no `outer_rect`, `window_at` returns the tree of
   `drag.source` while the pointer's local position is inside that window's content rect, and `native_drop_here` uses
   the local position. Outside: `None`, i.e. float as today.
3. A floating window cannot learn where it is over another one. Add "Dock Panel" to the panel menu
   (`dock.rs:2258-2300`, beside "Undock Panel") which puts the panel back where it came from; with the Chinese text in
   `crates/bae-ui/src/i18n.rs:102`. Moving the window: `window.drag_window()` when the only tab or the grip is dragged.
4. Full parity later: protocol `xdg_toplevel_drag_v1` (generated in `REG/wayland-protocols-0.32.13`), driven by a
   `wl_data_device.start_drag`. Whether CachyOS' KWin offers it: not checked.

Edge cases: Ctrl during the drag (float now), Escape (cancel), two floating windows, saved workspaces with floating
windows and positions, a second screen with another scale.
Test: unit test of `window_at` without rects, in `dock.rs` tests (they already run with `set_embed_viewports(false)`,
`dock.rs:5519`); then the drag from section 0: Effects & Presets onto the viewer.

### ui-2 Wayland: files cannot be dropped into the program
CODE. No `DroppedFile` or `HoveredFile` and no `data_device` under
`REG/winit-0.30.13/src/platform_impl/linux/wayland`. X11 has them: `.../linux/x11/event_processor.rs:475-572`.
SEEN in the protocol trace: `wl_data_device_manager` is bound twice, by smithay-clipboard, which
knows only the selection.

Everything that takes files waits for these events: `crates/bae-ui-motion/src/import.rs` (`drop_presets` 49,
`drop_on_panel` ~72, `untaken_project_drop` ~144), `project.rs:2472-2520`, `apps/bae/src/shell/mod.rs:5476-5519`.

Do: a small module beside `apps/bae/src/shell/font_changes.rs`, Linux only, with its own event queue on winit's
connection (`Backend::from_foreign_display` with the display pointer; smithay-clipboard does the same) and its own
`wl_seat` and `wl_data_device`:
- `enter`: find the window by its `wl_surface` pointer, accept `text/uri-list`, set action copy, read the list from a pipe
  on a thread (never block: the source may be BAE itself), decode `file://` with percent escapes.
- `enter`/`motion`: send position (surface points) as `egui::Event::PointerMoved` and fill `hovered_files`.
- `drop`: `dropped_files`, `finish`. `leave`: clear.
Send them to the shell through the existing `UserEvent` proxy.
Edge cases: several files, spaces and umlauts in names, folders, `.aep`, `.ffx` on a layer, `.aex`; drop on a floating
window; programs in Flatpak offer `application/vnd.portal.filetransfer` (then a `portal` call gives the paths).
Alternative: XWayland (section 1), with ui-13.
Test: a 60-line Wayland client (sctk) that offers a uri-list and starts a drag on button press, inside nested KWin.

### ui-3 Ctrl+V does nothing while the clipboard has no text
SEEN on X11 and KWIN: Ctrl+C, Ctrl+V of a layer with an empty clipboard: nothing. With any text there: it pastes.
The log says `smithay paste error: selection is empty`. Typical case: a screenshot was copied before.
Copied layers and keyframes live inside BAE and put nothing on the system's clipboard.

- `REG/egui-winit-0.36.2/src/lib.rs:1027-1034` drops the press without text.
- The repair exists: `win_keys::restore_paste` (`apps/bae/src/shell/win_keys.rs:181`, test in the same file), but its
  call in `feed_event` is `#[cfg(windows)]` (`apps/bae/src/shell/mod.rs:5600-5614`), like the parameter `typing` and
  what it needs before.
- macOS gets the key through its menu.

Do: make these `cfg` lines `not(target_os = "macos")`; the same for floating windows' events.
Edge cases: in a text field nothing may happen; a held key pastes once; Shift+Insert; layouts whose V is elsewhere.
Test: the existing unit test, and `window.sh`: Ctrl+N, Return, Ctrl+Y, Return, Ctrl+C, Ctrl+V gives two layers.
Check the clipboard first with `xclip -o -t TARGETS` (must say it is not available).

### ui-4 Long drop-down lists do not open in floating panels
SEEN on KWIN: Effect Controls as a floating window of the usual 360x420: "Blending Mode" of VR Fractal Noise does not
open, "Fractal Type" (4 lines) does.

- `crates/bae-ui/src/native_menu.rs:300-316` `instead_of_popup`: a list higher than its OS window is asked for as a system
  menu and hidden. Callers: `crates/bae-ui/src/widgets.rs:1055`, `:1347`,
  `crates/bae-ui-motion/src/effects/controls.rs:844`, `:2697`.
- `apps/bae/src/shell/native_menus.rs:13-18`: on Linux `show` returns "nothing chosen", because "No other system has its
  floating panels in windows of their own". That is not so any more. `mod.rs:5306-5339` then closes the popup.

Do: `instead_of_popup` returns `Outcome::Draw` where the shell shows no system menus: use the flag of `shown_everywhere`
(`native_menu.rs:386`, set only on Windows and macOS in `mod.rs:1489`). The callers draw inside `scroll_within_window`,
which limits the height. Correct the comment in `native_menus.rs`.
Nicer later: real popup windows (`xdg_popup`), which may leave the small window.
Test: unit test beside those of `native_menu.rs`; by hand as above.

### ui-5 Floating panels vanish behind the main window
SEEN on X11 and KWIN: one click into the main window covers the floating panel. Trace: no `set_parent` is ever sent; X11:
no `WM_TRANSIENT_FOR`, type NORMAL.

- `apps/bae/src/shell/floating.rs:556-571`: only Windows makes the main window the owner (`let _ = new.owner;` elsewhere).
- `:409-422`: only macOS keeps them on top.

Do after `create_window`:
- Wayland: `WindowExtWayland::xdg_toplevel()` (`REG/winit-0.30.13/src/platform/wayland.rs:82`) gives the pointer of
  both windows; send `xdg_toplevel.set_parent` through the raw connection, then commit. KWin keeps a child above.
- X11: `WM_TRANSIENT_FOR` = main window and `_NET_WM_WINDOW_TYPE_UTILITY`, before the window is mapped
  (`WindowAttributesExtX11::with_x11_window_type`; the transient hint with x11rb 0.13, which is in the lock file).
Also wanted: no own entry in the task bar (X11: `_NET_WM_STATE_SKIP_TASKBAR`; what Plasma does with children on Wayland:
not checked).
Edge cases: main window minimised, full-screen preview, the panel on another screen, dialogs of BAE above both.
Test: `xprop WM_TRANSIENT_FOR`; `WAYLAND_DEBUG=client` shows `set_parent`; click the main window and take a picture.

### ui-6 With a floating panel open, Return in the quick search does nothing
SEEN on X11: Ctrl+Space, "fractal noise", Return: nothing, also with the numpad's Enter. Arrow keys and Escape work, a click
on the line works. After closing the floating panel, Return applies the effect.
By the code it is the same on macOS and Windows (not run there).

- `crates/bae-ui/src/keymap.rs:365-389`: `note_presses` keeps the new presses under one id for all windows.
- `apps/bae/src/shell/floating.rs:223` calls it again for each floating window, inside the main window's pass, and so
  empties the list before the quick search looks (`crates/bae-ui-motion/src/quick_apply/window.rs:67-68`, `:107`).

Do: keep the list by viewport: `note_presses(ctx, viewport_id, events)` with `input.viewport_id`, `presses` reads
`ctx.viewport_id()`. Callers: `floating.rs:223`, `mod.rs:4777`, `workbench.rs:1989`, `save_roundtrip.rs:436`, `:606`,
`quick_apply/tests.rs:1211`, `:1218`.
Test: unit test in `keymap.rs`: note Enter for ROOT, note nothing for another viewport, `presses` in ROOT still has Enter.

## 3. Minor

### ui-7 A touchpad zooms where the preference says pan; no pinch
CODE. `crates/bae-ui-motion/src/viewer/mod.rs:356-363`: smooth scrolling pans only on macOS; elsewhere it zooms, so
"Trackpad Scroll" has no effect. Windows behaves like that, too. winit sends no pinch on Linux.
On Wayland smooth scrolling arrives as `PixelDelta` (`REG/winit-0.30.13/.../wayland/seat/pointer/mod.rs:200-206`), a wheel
as `LineDelta`. On X11 a touchpad gives fractions of lines and cannot be told from a wheel.
Do: `cfg!(any(target_os = "macos", target_os = "linux"))` at 356; likewise
`crates/bae-ui-motion/src/graph.rs:1893`. Wheels with fine
steps may send parts without a notch: they would pan a little. To be exact winit must pass on the axis source.
Pinch: `zwp_pointer_gestures_v1` in the same module as ui-2, given to egui as `Event::Zoom`.
Test: unit test of `wheel()` with Point events; the rest needs a real touchpad.

### ui-8 X11: a panel torn off with Ctrl keeps sticking to the pointer
SEEN on X11 and on XWayland under KWin: drag a tab, press Ctrl, release the button: the window goes on following the
pointer; the next click drops it wherever that is.
`floating.rs:671-673` `os_pointer` is `None` on Linux; the main window does not hear the release (why, was not traced).
Do: on X11 `XQueryPointer` on the root window (x11rb): place and button 1, in the units of `floating.rs:653-667`.
On Wayland `None` stays right. Needed at once if XWayland becomes the default.
Test: the drag above with xdotool; then move without a button and compare window places.

### ui-9 "Copy" of a kept frame fails with a wrong reason; pictures on the clipboard are fragile
SEEN on X11: quick search, camera, frames window, Copy: "Another program is using the clipboard."; the clipboard is unchanged.
- `crates/bae-ui-motion/src/frames.rs:187-194` -> `crates/bae-platform/src/clipboard.rs:844-884`: on Linux `replace` is
  always false.
- CODE: Copy Frame to Clipboard (`viewer/mod.rs:121-160`) and the text outlines (`text_outlines.rs:120-125`) use arboard,
  here X11 only (`crates/bae-ui-motion/Cargo.toml:59` lacks `wayland-data-control`). KWin lets X11 clients read a Wayland
  selection only while an X11 window is active (KWin 6.6 `src/xwayland/clipboard.cpp`, `x11ClientsCanAccessSelection`).
  The picture is lost when the `Clipboard` is dropped and no clipboard manager runs (`arboard-3.7.0/src/platform/linux/x11.rs:1105`).
Do: arboard feature `wayland-data-control`; on Linux `copy_picture` hands its PNG to one long-lived arboard clipboard (a
thread that owns it, `set().wait()`), and Copy Frame uses the same.
Test: `xclip -o -t image/png | file -`, `wl-paste -t image/png | file -`, also after the program has ended.

### ui-10 Wayland: no app id, so a general icon and no grouping with the launcher
SEEN in the trace on KWIN: `set_title` but never `set_app_id`, for both windows. X11 is fine (WM_CLASS "bae", icon set).
`apps/bae/src/shell/mod.rs:1324-1349`, `floating.rs:553-575`; the entry is `assets/linux/io.github.felixdad.bae.desktop`
with `StartupWMClass=bae`.
Do: `WindowAttributesExtWayland::with_name("io.github.felixdad.bae", "bae")` on both windows. egui's `with_app_id` does
nothing here: egui-winit's feature `wayland` is off (`REG/egui-winit-0.36.2/src/lib.rs:2152-2156`). The same field is the
WM_CLASS on X11, so change `StartupWMClass` to `io.github.felixdad.bae` as well.
Test: `WAYLAND_DEBUG=client bae 2>&1 | grep set_app_id`; `xprop WM_CLASS`.

### ui-11 Some signs show as "?"
CODE and font tables. `crates/bae-ui/src/theme.rs:786` knows only "Apple Symbols" and "Segoe UI Symbol"; SEEN in the log with
the CachyOS fonts: `no system font for ui-symbols`. Missing with Cantarell, Noto CJK and Source Han:
▸ ◂ ↳ ⌃ ⌥ ◻. Visible: ▸ in the report after opening an `.aep` (`crates/bae-interop-ae/src/report.rs:83`), in the bar for
expression errors (`viewer/errors.rs:99`), in many notes; ◂ in the comp navigator (`viewer/navigator.rs:51`).
Do: add "DejaVu Sans", "Noto Sans Symbols 2", "Noto Sans Symbols2", "Noto Sans Symbols", "Noto Sans Math", "Symbola".
With DejaVu Sans all are there; Noto Sans Symbols 2 alone lacks ↳ ⌃. Package: depend on `ttf-dejavu`.
Surest: ship one small font with these signs in the program (DejaVu's licence allows it).
Test: `cargo test -p bae ui_text_glyphs` (in `apps/bae/src/ui_text.rs`; needs the fonts of the package installed).

### ui-12 The interface's fonts are left to chance
CODE, tried with fontconfig. `theme.rs:732-748`: the first family for "system-ui", and `zh-Hans` for Chinese.
CachyOS' usual set gives Cantarell and Source Han Sans CN: good. Only Liberation installed: Liberation Mono as interface font.
Without Source Han, `zh-Hans` gives the Japanese shapes of Noto CJK; `zh-CN` gives the right ones. No fonts: no text at all, no
crash.
Do on Linux: `[General] font=` of `~/.config/kdeglobals`, then "Noto Sans", "Inter", "Cantarell", "Adwaita Sans", "DejaVu
Sans", then system-ui; Chinese: "Noto Sans CJK SC", "Source Han Sans CN", then `zh-CN`. Package: depend on `noto-fonts`,
suggest `noto-fonts-cjk`.
Test: `FONTCONFIG_FILE` with one folder of fonts each, look at the log line `UI fonts:`.

### ui-13 X11: dropped files go to where the pointer was last
CODE. `mod.rs:5492-5519` `pointer_over` is `None` on Linux; winit's X11 code reports files without a place. The panel is chosen by
egui's last pointer place (`project.rs:2472-2520`), which does not move during a foreign drag.
Do: `XQueryPointer` on the window; and `HoveredFile` in `pointer_unsaid` (5484) for Linux as for Windows.
Test: an XDND source (the small program `dragon`, or one of one's own with x11rb) moved by xdotool onto Project, Timeline and a layer.

### ui-14 Drawings from other programs cannot be pasted
CODE. `clipboard.rs:844-884`: `has_artwork` false, `read` `None`. Illustrator does not exist on Linux, but Inkscape does:
it offers `image/svg+xml`, `application/pdf`.
Do: read these types (arboard cannot; use the data-control protocol or, on X11, x11rb) and give PDF to the reader behind
`Kind::Pdf`, SVG through the import of SVG files if there is one (not checked).
Test: `wl-copy -t application/pdf < a.pdf`, Ctrl+V with a layer selected gives masks.

### ui-15 Preferences, Audio: Windows' device classes and a dead button
CODE. `crates/bae-prefs/src/pages.rs:21`: ASIO, MME; nothing reads the choice. "Settings..." is grey on Linux
(`apps/bae/src/ui/workspace.rs:418-419`, `:622`; `crates/bae-ui/src/settings.rs:1191`; `mod.rs:3096-3104`).
Do: on Linux show one class ("PipeWire / ALSA") or hide the line; the button opens `systemsettings kcm_pulseaudio` (name
from memory, try it), else `pavucontrol`, else stays grey.
Test: open the page; the button with a fake program in PATH.

### ui-16 Media Browser: no Videos folder, no other drives
CODE. `crates/bae-ui-motion/src/media_browser.rs:260-271` looks for "Movies" and English names; `:429-441` for `/Volumes`.
Do: `bae_platform::dirs` / `xdg-user-dirs` for all six folders (they have translated names on many systems); drives from
`/proc/self/mountinfo`: mounts under `/run/media/$USER`, `/media`, `/mnt`, with `\040` unescaped.
Test: pure function over a sample `mountinfo`.

### ui-17 Shortcuts that do nothing
CODE, every entry marked Todo, Later or Partial was followed to its handler. Same on all systems.
Without a handler: the 16 nudge keys of the Tracker (`crates/bae-catalog/src/keys.rs:698-713`), Alt+[ and Alt+] in the Tracker
(714-715), Ctrl+F12 Console (273), Ctrl+Shift+1 (278). Menu: Content-Aware Fill Layer and Align Video to Data
(`menu.rs:543`, `:691`).
Marked Todo but working: gizmos 4 5 6, cameras 1 2 3 also with Shift, Ctrl+T, Return to rename. So of about 645 entries
only 20 keys are dead. The tables could say so (Done).
Do: the nudges are the useful part: an arrow moves feature region, search region and attach point by 1 pixel at the
current magnification, Shift by 10, Alt ("HoldPos") leaves the attach point where it is (After Effects' list of shortcuts, from
memory: compare before building it); Alt+[ and Alt+] set the start and the end of the tracking.
Test: `apps/bae/src/acceptance/shortcut_sweep.rs` with `BAE_SHORTCUT_REPORT=<file>` presses all of them (not run here).

### ui-18 Ctrl+Alt+T opens Konsole instead of Enable Time Remapping
CODE of both: `keys.rs:439`; Konsole's `org.kde.konsole.desktop` line 11 `X-KDE-Shortcuts=Ctrl+Alt+T`. KWin takes global keys
before programs. The only clash found: KWin 6.6 also uses Ctrl+F1..F4, F7, F9, F10 and Alt+F3, F4 (its
`virtualdesktops.cpp:914-917`, `windowvieweffect.cpp:49-67`, `useractions.cpp:827-829`), of which BAE needs none.
CachyOS' own changes to KDE's keys: not checked.
Do: say it in the install notes (System Settings, Shortcuts, Konsole). `zwp_keyboard_shortcuts_inhibit_v1` would take
Alt+Tab away as well: do not use it always.

### ui-19 The eyedropper takes colours only from BAE's own windows
CODE, the same on every system: `crates/bae-ui/src/color_picker.rs:19-24`, `:917-1026`. In After Effects it reads any place on
the screen.
Do on Linux: a button in the colour dialog that calls the portal `org.freedesktop.portal.Screenshot.PickColor` (zbus is in the
lock file); answer: three doubles 0 to 1 in sRGB. On a thread; the user can cancel.
Test: a fake portal on a private D-Bus session.

### ui-20 No pen pressure
CODE: nothing in BAE reads it on any system, and winit has no tablet code on Linux. The pen works as a mouse.
Do last: `zwp_tablet_manager_v2` in the module of ui-2 and XI2 valuators on X11, then Brush Dynamics of the Paint panel.

### ui-21 Scripts: old encodings and special folders
CODE, may overlap with the scripts audit. `crates/bae-ui-motion/src/script_services.rs:113-149`: `Folder.appData`, `commonFiles`,
`system`, `trash` are null on Linux; scripts that add to them stop with an error.
`script_services/text.rs:28-46`, `sockets.rs:87-103`: Shift-JIS, GBK and others need `bae_platform::code_page`, which exists only for
Windows and macOS (`crates/bae-platform/src/lib.rs:25`): such files read as rubbish.
Do: `/usr/share`, `/usr/share`, `/usr`, `$XDG_DATA_HOME/Trash/files`; a third `code_page` on `encoding_rs`.
Test: scripts with `File.encoding = "SHIFT-JIS"` and `Folder.appData.fsName`.

### ui-22 Newly installed fonts appear only after a restart
CODE. `mod.rs:33-34` `font_changes` is for macOS and Windows. Do: `notify` or inotify on fontconfig's folders and
`~/.local/share/fonts`, two seconds of quiet, then the same call as `font_changes`.

### ui-23 Save As asks twice before replacing a file
CODE. `apps/bae/src/shell/dialogs.rs:146-153` says no on Linux, but KDE's dialog asks by itself (xdg-desktop-portal-kde
`filechooser.cpp:594` `setConfirmOverwrite(true)`). BAE asks again in `save_picked_as` (`apps/bae/src/files.rs:1019-1041`).
Do: true on Linux, but only when `with_project_extension` left the path alone (else the dialog asked about another name).

## 4. Cosmetic

- **ui-24** "Show in Folder" opens the folder without marking the file: `crates/bae-platform/src/lib.rs:185-189`. Do:
  D-Bus `org.freedesktop.FileManager1.ShowItems(["file://..."], "")`, else `xdg-open` as now.
- **ui-25** Labels: "Reveal in Explorer" (`frames/window.rs:482-485`), "Mercury GPU Acceleration (DirectX)"
  (`dialogs/project_settings.rs:214-218`, `:693`). Do: "Show in Folder", "(Vulkan)", with Chinese texts. The shortcut editor
  calls the Meta key "Win".
- **ui-26** "Use System Color Picker" does nothing on Linux: `apps/bae/src/shell/system_color.rs:19-20`. Do: hide it, or ui-19.
- **ui-27** Double-click time is always 0.5 s: `mod.rs:5800`. Do: `[KDE] DoubleClickInterval` of
  kdeglobals, in milliseconds.

## 5. Works

SEEN: starts natively on KWin and on X11; server-side title bar asked for and granted; drawn menu bar; context menus; New
Composition, Solid; quick search with effects; Effect Controls; Preferences; Keyboard Shortcuts editor (the whole keyboard,
Windows names of keys); docking and floating on X11 and XWayland; keeping a frame as PNG; window icon and class on X11.
CODE: Ctrl for Cmd in all texts, numpad keys, Caps Lock, input methods (text-input-v3), wheel zoom, middle button, "Show in
Folder" labels in most menus, portal dialogs, disk cache and graphics card preferences, XDG folders, Japanese and Korean text,
the desktop's own hand and
magnifier pointers (`crates/bae-ui-motion/src/tools/cursor.rs:38`).

## 6. Not checked

- Real hardware: touchpad, pen, two screens, fractional scaling, HDR, NVIDIA.
- KWin 6.x running (5.27 was used), fcitx5/ibus typing, portal dialogs, files dropped from Dolphin.
- `shortcut_sweep` was not run. Brush options in `paint_panels.rs`, the Updates page on Linux, `import/decoder.rs`'s Linux part.
- The mirrors of Arch and CachyOS and github.com pages were blocked (HTTP 403) from here; the list of fonts on CachyOS is from
  sources on raw.githubusercontent.com and package files of Ubuntu.
