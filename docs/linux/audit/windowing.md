# Windowing: X11 or Wayland, and what winit leaves out

Tree: `/home/user/wt/aa`, branch `cachyos`. Line numbers are of 53dfb61. The program that was run is that tree's debug
build with lavapipe (software Vulkan). `REG` = `~/.cargo/registry/src/index.crates.io-*/`, `WINIT` =
`REG/winit-0.30.13/src`. KWin, XWayland and Mesa were read from their public source (KWin and Mesa: the current
development state, and the tags where one is named).

Every statement says how it is known:
- **T**: tried, watched in the running program. On **KWIN** = KWin 5.27.11 with its own XWayland, nested in Xvfb
  (appendix A), **X11** = Xvfb with openbox, **WESTON** = Weston 13 nested in Xvfb.
- **R**: read in the source, not seen.

Parts of this area are also in `ui.md` (ui-1, 2, 4, 5, 8, 10, 13, 18, 20), `gpu.md` (gpu-2, 8) and `ae-content.md`
(7). This file does not repeat them; it adds what was tried since, and section 6 says where it corrects them.

## 0. The answer

**Run BAE through XWayland (X11) by default on every Wayland desktop**, with an override by environment variable and
preference. Make native Wayland the default later, when the list in section 4 is done.

Why, for today's code:

| | X11 through XWayland | native Wayland (what happens now on KDE) |
| --- | --- | --- |
| Files dropped from a Wayland program (Dolphin is one; the test used a small one of its own, appendix B) | land where they are let go: 9 of 9 (T, KWIN) | refused by the system: "cancelled" (T, KWIN) |
| Dock a panel by dragging | works, zones are shown (T, X11) | impossible by default, every drag tears the panel off (T, WESTON; ui-1) |
| Window places | kept and restored (T, KWIN) | not available to a program |
| A project opened from outside | the running BAE comes to the front, also from minimised (T, KWIN) | the window cannot be raised (R) |
| 150 % scaling | sharp, right size (T, KWIN set like Plasma 6) | sharp (R) |
| Pen | works as a mouse (R) | does nothing on Plasma 6.3 and later (R, section 4) |
| Colours | plain sRGB like other programs (R) | floating-point surface with other dark tones (gpu-2) |
| What is broken | floating panels (windowing-2 to -4), each a small repair | the list in section 4, much longer |
| Windows of Wine (`.aex`) | the same system, can be tied to BAE's window (reasoning, not tried) | cannot be tied |

The price of XWayland (R): with monitors of different scale, KWin gives X11 programs the highest scale and shrinks the
picture on the others, which is slightly soft there; no HDR preview; a touchpad's scrolling comes as fractions of wheel steps
without begin and end; input methods go through XIM (fcitx5 then needs `XMODIFIERS=@im=fcitx`, from memory).

Repair order: windowing-1 to -4 together (all small; -1 makes -2 to -4 visible to everyone), then 7, 5, 8. Section 4 later.

## 1. X11 against Wayland, point by point

winit 0.30.13 is what egui 0.36 needs. winit 0.31 (beta) brings gestures, pens, popups and a data transfer interface; it is a model to
copy from, not an option now.

| Need | X11 (also XWayland) | Wayland |
| --- | --- | --- |
| Files from other programs | XDND in winit; it throws the place away and rejects the whole drop for one bad address (`WINIT/platform_impl/linux/x11/event_processor.rs:475`, `dnd.rs:147-166`) | nothing in winit: no `wl_data_device` |
| Endless scrubbing (grab, warp) | grab: Confined only, Locked is refused (`x11/window.rs:1496`). Warp: XWayland obeys only while the pointer is hidden (`xwayland-input.c:3352`) | Locked and Confined with relative motion; place only while locked (`wayland/window/mod.rs:563`, `:568`) |
| | BAE grabs and warps nowhere on any system; scrubbing stops at the edge of the screen (`crates/bae-ui/src/widgets.rs:438`) | same |
| Window places | read and set | none (`wayland/window/mod.rs:263`, `:273`) |
| Always on top | works; better: tie the window to its owner | no-op (`:430`); better: `xdg_toplevel.set_parent` |
| 125 %, 150 % | one scale for all windows, from XSETTINGS or `Xft.dpi` (`x11/util/randr.rs:40-53`), sharp at that scale | per window, sharp |
| Several monitors | real coordinates, one scale | own place unknown, no primary monitor |
| Input methods | XIM | text-input-v3 |
| Touchpad | scrolling as fractions of lines, no phases, no pinch | pixels with phases, no pinch |
| Pen pressure | winit has no pen, but the pressure arrives as `AxisMotion { axis: 2 }` (R: XWayland sends valuators 2 pressure, 3 and 4 tilt) | nothing |
| Clipboard | text and pictures; KWin bridges while an X11 window is active | text; pictures need `wayland-data-control` in arboard |
| Primary selection (middle click) | not used by BAE | not used by BAE |
| Keyboard layouts | xkbcommon: AltGr, dead keys; a shortcut matches the letter or the key's place (`crates/bae-ui/src/keymap.rs:96`) | same |
| Decorations | KWin's | KWin's through xdg-decoration; a plain frame elsewhere |
| Minimised | known | unknown: winit masks the state (`wayland/window/state.rs:388`), gpu-8 |
| HDR | none | scRGB surface (gpu-2) |
| Raise the window | works | no-op (`:629`), needs an activation token |
| NVIDIA | explicit sync is the driver's and KWin's matter, no code in BAE needed (R); not tried | same |
| X11 libraries | opened at run time, `ldd` does not show them: libX11, libXcursor, libXi, libxcb, libX11-xcb, libxkbcommon, libxkbcommon-x11 | libwayland-client, -cursor, libxkbcommon |

## 2. Gaps, in the order to repair them

### windowing-1 No choice of the window system, no way out when one is missing (major, S)

**Now.** `apps/bae/src/shell/mod.rs:545` builds the event loop without a choice. winit takes Wayland when `WAYLAND_DISPLAY` is not
empty, else X11 (`WINIT/platform_impl/linux/mod.rs:736-775`), and never tries the other. T (WESTON): with a `WAYLAND_DISPLAY`
nobody serves and a working X server BAE ends with "cannot open a window", code 1. winit's features `x11` and `wayland` reach
the program only through the default features of `accesskit_winit`; `Cargo.toml:142` names neither.

**macOS and Windows** have one window system.

**Do.**
1. `Cargo.toml:142` or `crates/bae-shell/Cargo.toml` for Linux: winit features `x11`, `wayland`, `wayland-dlopen` by name.
2. New file `apps/bae/src/shell/window_system.rs`, Linux only, called with the builder at `mod.rs:545` (`prefs` is a parameter of
   `run`, line 504, so the preference is known there):
   - asked = `BAE_DISPLAY` (`x11`, `wayland`, `auto`), else the preference, else `auto`;
   - is X11 there: `x11rb::connect(None).is_ok()` (also checks the permission; it starts XWayland, which winit would do anyway);
   - is Wayland there: `WAYLAND_SOCKET` set, or `UnixStream::connect` on `$WAYLAND_DISPLAY` (absolute, or in `$XDG_RUNTIME_DIR`) works.
     Never open `WAYLAND_SOCKET` as a test, it can be used once;
   - `auto`: X11 if it is there, else Wayland. What was asked but is missing: the other one, with a warning in the log;
   - `EventLoopBuilderExtX11::with_x11` (`WINIT/platform/x11.rs:116`) or `EventLoopBuilderExtWayland::with_wayland`.
   Look first and build once: after a failed `build()` winit refuses a second one (`WINIT/event_loop.rs:118`, `RecreationAttempt`).
3. Log the result, and show it in Help > About or the system report. Everything below needs to know it at run time:
   `ActiveEventLoopExtX11::is_x11()`.
4. Preference on the page Appearance (`crates/bae-prefs/src/pages.rs:15`, key e.g. `appearance.window_system`): "Window System
   (After Restart)": Automatic, X11 (XWayland), Wayland; with the Chinese texts.
5. Package: depend on `xorg-xwayland`. `distribution.md` lists the X11 libraries but not this program.

**Edge cases.** A pure X11 session (no Wayland): X11. A desktop without XWayland: Wayland.
Programs BAE starts inherit `WAYLAND_DISPLAY`; do not remove the variable from the environment, choose in winit.
`rfd` passes the parent window for both systems.

**Test.** Unit tests of the choice as a pure function (asked, X11 there, Wayland there) -> result. Then appendix A:
`BAE_DISPLAY=x11|wayland`; a dead `WAYLAND_DISPLAY` with a live `DISPLAY` and the reverse; `xdotool search --name '^BAE'` on
the X server finds a window only in the X11 case.

### windowing-2 Floating panels run away from the mouse, stick to it and do not dock; drags between windows are lost (major, S)

Goes further than ui-8. **T:**
- KWIN: the tab of a floating panel was dragged by 30 pixels, the panel moved 48. Dragged on over the viewer, the docking zone
  lights up; after letting go **it stays lit, the panel stays afloat and jumps along as soon as the mouse, without a button,
  passes over it**.
- X11: held by the tab with the mouse still, the panel wandered off by itself (x 1069, 1049, 1029, ... 969).
- X11: an effect dragged from the main window onto a layer in a floating Timeline is lost.

**Why (R).** `floating::os_pointer` is `None` on Linux (`apps/bae/src/shell/floating.rs:671`). So the dock adds the last pointer place
*inside* the moving window to that window's *old* corner (`crates/bae-ui/src/dock/native_drag.rs:134-146`) and overshoots, and nobody
hears the release outside. `carry_drag` returns at once (`mod.rs:5388`), and `mod.rs:4710` passes on nothing.

**macOS and Windows** ask the system for pointer and button (`floating.rs:623`, `:653`).

**Do.** New file `apps/bae/src/shell/x11.rs` (Linux only; used by -2 and -4) with `x11rb` 0.13.2, `default-features = false`: it is in the
lock file already, so nothing new is downloaded. One connection of its own, opened once and kept (`x11rb::connect(None)`),
is enough: these requests do not depend on which connection made the window.

```rust
#[cfg(target_os = "linux")]
pub(super) fn os_pointer(window: &Window, zoom: f32) -> Option<bae_ui::dock::ScreenPointer> {
    let (x, y, down) = super::x11::pointer(window)?;            // None on Wayland
    let scale = window.scale_factor() as f32 * zoom;            // as on Windows
    Some(bae_ui::dock::ScreenPointer { pos: egui::pos2(x as f32 / scale, y as f32 / scale), down })
}
// x11.rs: query_pointer(root).reply(): root_x, root_y, mask.contains(KeyButMask::BUTTON1);
// None unless the window's raw handle is RawWindowHandle::Xlib
```

**Proof that it works through XWayland (T, KWIN).** A stand-in window that asks `XQueryPointer` 60 times a second and moves itself
followed the mouse at most one step behind, did not shake, and ended exactly right: at 100 %, and at 150 % within one pixel. During a drag that began in one's own
window XWayland knows place and button even outside all X11 windows. (It does **not** during a drag that began in another
program: windowing-5.) BAE itself with this change was not built.

**Edge cases.** Escape; Ctrl; two floating panels one above the other; negative coordinates do not exist in X11; a second monitor;
150 % (rounding: compare with half a point of tolerance); on Wayland the function must return `None`.

**Test.** Appendix A or `tools/linux/window.sh`: pull "Effect Controls" out of the window; drag it by its tab, compare its move with the
mouse's (`xdotool getwindowgeometry`); keep the mouse still for 2 s, the place must not change; let go over the viewer, it must dock and the
window be gone; drag an effect from the main window onto a layer in a floating Timeline.

### windowing-3 Right-click menus and longer lists do not open in floating panels (major, S)

Same cause as ui-4, but it is not only drop-down lists. **T (X11):** a right-click on a layer in a floating Timeline of 360x420 shows **nothing**;
in a window of 440x960 the menu appears. The log says `popup shown as a system menu ... lines=0 chosen=false`.

**Why (R).** `instead_of_popup` (`crates/bae-ui/src/native_menu.rs:300`) asks for a system menu when the list does not fit
into the panel's window. On Linux the shell's answer is a stub (`apps/bae/src/shell/native_menus.rs:13-17`), and `mod.rs:5337` closes the menu.
Affected: `crates/bae-ui/src/widgets.rs:1055`, `:1347`, `crates/bae-ui-motion/src/context_menu.rs:171`,
`timeline/menus.rs:134`, `:214`, `:743`, `timeline/columns.rs:312`, `effects/controls.rs:844`, `:2697`.

**macOS and Windows** show the list as a system menu, which may be larger than the window.

**Do now.** In `instead_of_popup`: `Outcome::Draw` unless the shell shows system menus. The flag exists (`shown_everywhere`,
`native_menu.rs:386`, set only for macOS and Windows at `mod.rs:1489`). All callers draw in a scroll area as high as the window (read: the
right-click menus open through `native_menu::context_menu`, the two in `widgets.rs` through `scroll_within_window`). Correct the
comment in `native_menus.rs`, which says no other system has floating panels in windows of their own.

**Better, later (M).** Real popup windows that may leave the panel: on X11 a window with `with_override_redirect` and type
`PopupMenu`, drawn as an egui viewport; closing by a click elsewhere needs a pointer grab.

**Edge cases.** Submenus in a narrow window; keyboard use; a very low window (130 points high worked for a panel menu, T).
**Test.** Unit test beside `native_menu.rs:665`: a viewport of 360x420 without the flag gives `Draw` for 40 lines. Then the
right-click above.

### windowing-4 Floating panels vanish behind the main window (major, S)

= ui-5. New: **the fix was tried on KWIN and works.** Set from outside on BAE's running floating window: `WM_TRANSIENT_FOR` = main
window, type `_NET_WM_WINDOW_TYPE_UTILITY`, state `_NET_WM_STATE_SKIP_TASKBAR`. Before, one click into the main window put the
panel behind it. After, it stayed in front, was minimised and came back together with the main window: what Windows does with an
owned window (`floating.rs:556-569`).

**Do** at `floating.rs:571`, X11 only:
- winit's attributes: `WindowAttributesExtX11::with_x11_window_type(vec![WindowType::Utility])` (`WINIT/platform/x11.rs:165`);
- after `create_window`, before `set_visible(true)` (`:603`), with `x11.rs`: `WM_TRANSIENT_FOR` (type WINDOW), `_NET_WM_STATE` =
  `_NET_WM_STATE_SKIP_TASKBAR` (allowed as a property before the window is mapped), then `sync()`, so that it is there before winit maps it;
- wanted by Windows' version as well: a close button only. winit's `set_enabled_buttons` is empty on X11 (`x11/window.rs:1443`);
  the property is `_MOTIF_WM_HINTS` (flags 1, functions resize 2 | move 4 | close 32). KWin does not let utility windows be minimised anyway (R).

KWin 6.4 and later has no option any more that hides utility windows of an inactive program (R: `HideUtilityWindows` is in neither
`options.cpp` nor `kwin.kcfg` of 6.4, 6.6 and today); old KWin had one. Utility windows are not in Alt+Tab, as on Windows. On tiling
desktops the type also makes the panel float.

Native Wayland: `xdg_toplevel.set_parent`, recipe in ui-5.

**Edge cases.** Full-screen main window; the panel on another monitor or virtual desktop; the main window is made anew (new graphics
device): set it again. Windows of Wine plug-ins should get the same hint (area of the plug-ins).
**Test.** Appendix A; `xprop -id <panel> WM_TRANSIENT_FOR _NET_WM_WINDOW_TYPE _NET_WM_STATE`; click the main window, then
`xprop -root _NET_CLIENT_LIST_STACKING`: the panel's number comes last. `xdotool windowminimize <main>`: both have `_NET_WM_STATE_HIDDEN`.

### windowing-5 Files dragged over the X11 window: wrong panel lights up, and one foreign address loses all (minor, M)

Replaces ui-13. **T (KWIN, a Wayland program as source, like Dolphin):**
- the file is held over the Timeline: the **Project** panel lights up, and no insertion mark is shown;
- let go, it becomes a layer: right, 9 of 9 times, with pauses of 0 to 1 s before letting go. A project dropped on the viewer is opened, as on Windows;
- a selection of one good picture and one `smb://` address: **nothing** arrives, no message.

**T (X11, an X11 program as source):** when the source sends the drop before it lets go of the mouse (tried with 100 ms and 1.5 s),
the file is lost without a word, even over the Project panel. On KDE that concerns only X11 programs as source.

**Why (R).** winit's comment at `x11/event_processor.rs:475` says itself that it drops the coordinates. During a Wayland drag the
pointer of XWayland stands still (T: mouse at 300,760, XWayland said 100,186). It becomes right in the moment of the drop, because KWin
gives the window its pointer back then; the good result hangs on that order of two messages.
**Therefore asking for the pointer (`XQueryPointer`) does not repair this**, unlike in windowing-2; `pointer_over` (`mod.rs:5492`) may stay `None` on Linux.
Panels choose by egui's pointer (`crates/bae-ui-motion/src/project.rs:2486`, `import.rs:52`, `:72`, `:140`; `mod.rs:4688`).
`Dnd::parse_data` (`x11/dnd.rs:145-172`) gives up at the first address that is not `file:///`, names a host or does not exist.

**macOS and Windows** ask the system where the pointer is (`mod.rs:5492-5508`).

**Do.** A patched winit in `vendor/winit` with a line in `[patch.crates-io]` (`Cargo.toml:278`; nine crates are done that way), only in `x11/`:
1. At `XdndPosition`, before anything else: root place = `(l[2] >> 16) & 0xffff`, `l[2] & 0xffff`; into the window with
   `translate_coords(wt.root, window)` (`x11/util/geometry.rs:93`); send `CursorMoved` with `mkdid(util::VIRTUAL_CORE_POINTER)`. At every position, not only the first.
2. At `XdndLeave`: `CursorLeft` after `HoveredFileCancelled`. After a drop nothing: the real pointer follows.
3. `XdndDrop` that comes before the list of files (`SelectionNotify`): remember it and deliver when the list is there. Today it is
   answered as accepted and lost.
4. `parse_data`: skip what cannot be used instead of failing; decode each address by itself, as bytes (names that are not UTF-8);
   accept `file://localhost/` and the own host name; do not resolve links (`canonicalize` changes the path the project stores).
5. In BAE: when nothing usable is left, say so ("These files are not on this computer.").
winit 0.31 has the same idea (drag events with positions) and can be compared.

**Edge cases.** Several files; blanks, umlauts, `#`, `%` in names; folders; leaving and coming back; a floating window as target (each
window gets its own events); 150 % (KWin sends X11 pixels); Flatpak programs offer `application/vnd.portal.filetransfer`.
**Test.** Appendix B in A: hold over each panel and take a picture; drop with mixed addresses. Appendix C on Xvfb with
`HOLD_MS=0`, `100`, `1500`. Unit tests for the parser.

### windowing-6 What native Wayland needs before it can be the default (major while Wayland is used, L)

See section 4.

### windowing-7 The window does not come back maximised on X11 (minor, S)

**T (X11 and KWIN):** `window.json` with `"maximized": true`: the window starts at its normal size, `_NET_WM_STATE` without the maximised states. WESTON: it is
maximised. Full screen takes the same way (R).

**Why (R).** The attributes are set (`apps/bae/src/shell/window_state.rs:74`, `:82`), but the window is made hidden
(`mod.rs:1336`), and winit sends the state right after creation (`x11/window.rs:535-545`: "must be set after mapping"), when no window manager looks at it.
macOS and Windows keep the wish until the window is shown.

**Do.** At `mod.rs:5932`, on Linux: after `set_visible(true)` call `set_maximized(true)` and `set_fullscreen(...)` again if the saved state says so. Requests
reach the window manager in order, so it knows the window by then. (Usual way by the standard; not tried.)
Without a jump: write `_NET_WM_STATE` with both maximised atoms as a property before showing, with `x11.rs`.

**Edge cases.** The normal size must stay the one to return to (`capture`, `window_state.rs:90`); the first frame at the old size.
**Test.** Start twice with that file; `xprop _NET_WM_STATE`; un-maximise and compare the size.

### windowing-8 KDE takes three After Effects shortcuts for itself (minor, S)

Adds to ui-18. All default keys of KWin, Plasma and its programs were compared with all 676 rows of
`crates/bae-catalog/src/keys.rs` (R):

| Key | In After Effects and BAE | In KDE |
| --- | --- | --- |
| Ctrl+Alt+T | Enable Time Remapping (`keys.rs:439`) | opens Konsole |
| Alt+` | next mask (`:362`) | switches between windows of one program (KWin `tabbox.cpp:337`) |
| Alt+Shift+` | previous mask (`:363`) | the same backwards (`:338`) |
| Ctrl+F12 | Console, not built yet (`:273`) | shows the desktop |

KDE's window keys with Alt and the mouse are on Meta by default, so Alt+drag reaches BAE.
CachyOS' own changes to KDE's keys: not checked.

**Do.** Say it in the install notes with the way to change it: System Settings > Keyboard > Shortcuts. In BAE: at the first start on KDE
read `~/.config/kglobalshortcutsrc` (entries differ from the defaults only if changed), show one notice that names the keys, and offer to open that page
(`systemsettings kcm_keys`). Do not change KDE's settings without the user's yes. Do not hold all keys with the "shortcuts
inhibit" protocol: Alt+Tab would go too.
**Test.** The comparison as a unit test with a small table of KDE's keys, so that a new shortcut that clashes is noticed. The look only on a real KDE.

## 3. Small things seen on the way

- On openbox a panel moved by its title bar goes back and forth (36 of 100 recorded places went backwards), because BAE sends the
  window its own older place. Windows has a block against it (`floating.rs:526`); use it on Linux too. KWin ignores such requests while the user moves a window (R:
  `events.cpp:445`), so on KDE it should not show.
- winit's `AxisMotion` on axis 2 is a cheap first way to pen pressure on X11 (table in section 1), for Brush Dynamics in the Paint panel.
- Hidden windows get about one picture a second from XWayland (R: `xwayland-present.c:47`), so preview goes on slowly instead of stopping as in gpu-8.

## 4. What native Wayland needs before it can be the default

| What | Known | Where |
| --- | --- | --- |
| Dropped files: own `wl_data_device` on a second event queue of winit's connection, as `rfd` does for its parent window | T (KWIN): refused | recipe in ui-2 |
| Docking: panels inside the main window at first, `xdg_toplevel_drag_v1` later | T (WESTON): with `BAE_NATIVE_FLOATING=0` zones appear and the panel docks | ui-1 |
| Floating panels tied to the main window: `set_parent` | R | ui-5 |
| App id `io.github.felixdad.bae` on both kinds of window, `StartupWMClass` the same | T (WESTON): no `set_app_id` is sent | ui-10 |
| Colours: ordinary 8-bit surface unless the display is in HDR | R | gpu-2 |
| Hidden windows: preview stands still | R here, tried there | gpu-8 |
| Raise the window at a second launch: send `XDG_ACTIVATION_TOKEN` along in `single_instance::forward` (`crates/bae-platform/src/single_instance.rs:137`, today only paths), then `xdg_activation_v1.activate(token, surface)` on the running side; winit has it only for new windows (`WINIT/platform/startup_notify.rs:55`) | R | here |
| **Pen: on Plasma 6.3 and later a pen does nothing at all** in a program without tablet code. KWin stopped turning it into a mouse (`input.cpp` v6.3.0:2364, "deprecated"; `KWIN_WAYLAND_EMULATE_TABLET=1` brings it back). Needs `zwp_tablet_manager_v2`. XWayland has that code, so there the pen moves the pointer | R | here |
| Pictures on the clipboard: arboard feature `wayland-data-control` | R | ui-9 |
| Pinch: `zwp_pointer_gestures_v1` | R | ui-7 |

What works natively today: start, drawing, keyboard, dialogs, maximised state, title bar (T, WESTON and KWIN).

## 5. Works already

T on KWIN through XWayland: start, place and size, drawing, menus, dialogs; files and projects dropped from a Wayland program; second launch with
a file, from behind and from minimised; 150 % sharp.
T on X11: 150 %; docking inside the main window with zones; pasting text with umlauts and the euro sign, copying text out; panel menus that scroll in low
windows; window class and icon.
R: KDE's title bar; file dialogs with parent window; dead keys and AltGr; numpad keys (with Shift they arrive as navigation keys with Shift held, which is what After
Effects reads on Windows; numpad 0 is handled); minimised state on X11.

## 6. Corrections to the other notes

- **ui-13**: `XQueryPointer` does not repair drops, the pointer is stale during a drag from a Wayland program (windowing-5).
- **ui-18**: Ctrl+Alt+T is not the only clash, Alt+` and Alt+Shift+` too (windowing-8).
- **ui-20**: "the pen works as a mouse" is true through XWayland, no longer natively on Plasma 6.3 and later.
- **ae-content 7**: XWayland does not cost sharp scaling at 150 % (T, one monitor, KWin set like Plasma 6); with monitors of different scale it does on the lower one (R).
- **ui.md, section 1**: what was open there was tried and works on KWin 5.27: files from a Wayland program, sharpness at 150 %.
- **gpu-2, gpu-8** do not occur through XWayland; still worth doing for those who choose Wayland. gpu-2's statement about Mesa was checked again: the
  description that would make the window too dark is not in 25.1, 25.3, 26.0, 26.1, 26.2 or 26.3, only in 27.0-devel.

## 7. Not checked

- A real KDE desktop. KWin 5.27.11 was used; CachyOS has 6.x. Above all to be repeated there: dropping files from Dolphin (the order of the messages at the drop),
  floating panels after windowing-2 and -4, two monitors with different scales.
- Which versions of Plasma, XWayland and Mesa CachyOS ships today: archlinux.org is blocked here.
- NVIDIA's driver, any real graphics card, HDR displays, variable refresh rate.
- A real pen, touchpad or input method. GNOME, Hyprland, niri.
- BAE with these changes: nothing was built, the tree was read only.

---

## Appendix A: a KDE desktop without a screen

Same way as `ui.md`, section 0, with XWayland and a drag source. Needs `kwin-wayland`, `kwin-wayland-backend-x11`, `xwayland`, `xdotool`, `imagemagick` and `x11-utils`; it was run as root in the container.

```sh
D=/path/to/a/new/folder; mkdir -p $D/rt $D/config $D/home; chmod 700 $D/rt
cp /usr/bin/kwin_wayland $D/kwin_wayland          # the copy has no file capability, a container refuses the original
Xvfb -displayfd 7 -screen 0 1600x1000x24 -dpi 96 7>$D/number &   # its number N; mouse, keys and pictures go here
export XDG_RUNTIME_DIR=$D/rt XDG_CONFIG_HOME=$D/config
KWIN_COMPOSE=Q $D/kwin_wayland --x11-display :N --width 1600 --height 1000 --scale 1 --socket kw --xwayland \
    --no-lockscreen --no-kactivities --no-global-shortcuts &
ps -eo ppid,args | grep '[X]wayland :'            # the number M of KWin's own XWayland
env -u WAYLAND_DISPLAY DISPLAY=:M BAE_HOME=$D/home VK_LOADER_DRIVERS_SELECT='*lvp*' bae &     # through XWayland
env -u DISPLAY WAYLAND_DISPLAY=kw BAE_HOME=$D/home2 VK_LOADER_DRIVERS_SELECT='*lvp*' bae &    # native
WAYLAND_DISPLAY=kw ./wl_source file:///path/a.png &                                          # appendix B
DISPLAY=:N xdotool mousemove 800 480 mousedown 1  # then small steps with 0.1 s between them, mouseup 1
DISPLAY=:N import -window root shot.png; DISPLAY=:M xprop -root _NET_CLIENT_LIST_STACKING
```

- **150 % as in Plasma 6.** KWin 6 lets X11 programs scale themselves by default (`XwaylandClientsScale`, true in 6.2, 6.6 and today). 5.27 needs
  `[Xwayland] Scale=1.5` in `$D/config/kwinrc`, `--scale 1.5` and `--width 1066 --height 666` (that times 1.5 fits the screen). Plasma tells programs the scale; here do it by
  hand: `DISPLAY=:M xprop -root -f RESOURCE_MANAGER 8s -set RESOURCE_MANAGER "Xft.dpi: 144"`. Without `Scale` everything is enlarged twice, which looks like a
  fault of BAE and is none.
- On a bare Xvfb the property is lost when the last client leaves: set it while a window manager runs.
- KWin does not end when a wrapper like `dbus-run-session` is stopped: note its own process number.
- A debug BAE takes 3 GB of memory. The windows have no title bar because the Breeze decoration is missing.

## Appendix B: `wl_source.c`, a Wayland program to drag files from

Behaves like Dolphin: press in its orange window, move, let go. Prints what the target answers ("target takes text/uri-list", "finished", or
"cancelled" when the drop was refused).

```sh
X=$(ls ~/.cargo/registry/src/*/wayland-protocols-0.32.*/protocols/stable/xdg-shell/xdg-shell.xml | head -1)
wayland-scanner client-header $X xdg-shell.h; wayland-scanner private-code $X xdg-shell.c
gcc -w -o wl_source wl_source.c xdg-shell.c -I. -lwayland-client
```

```c
/* A Wayland drag source for tests: press the mouse in its orange window, move, release. It offers
 * the file URIs given on the command line as text/uri-list, as Dolphin does.
 * Build: gcc wl_source.c xdg-shell.c -lwayland-client  (xdg-shell.[ch] by wayland-scanner) */
#define _GNU_SOURCE
#include <wayland-client.h>
#include "xdg-shell.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <sys/mman.h>
static struct wl_compositor *comp; static struct wl_shm *shm; static struct wl_seat *seat; static struct xdg_wm_base *base;
static struct wl_data_device_manager *mgr; static struct wl_data_device *dev; static struct wl_surface *surf; static char uris[8192]; static int over;
static struct wl_data_source *src;
#define SAY(...) do { printf(__VA_ARGS__); fflush(stdout); } while (0)
static void s_target(void *d, struct wl_data_source *s, const char *m) { SAY("target takes %s\n", m ? m : "nothing"); }
static void s_send(void *d, struct wl_data_source *s, const char *m, int32_t fd) { SAY("asked for %s\n", m); if (write(fd, uris, strlen(uris)) < 0) perror("write"); close(fd); }
static void s_cancel(void *d, struct wl_data_source *s) { SAY("cancelled\n"); over = 1; }
static void s_dropped(void *d, struct wl_data_source *s) { SAY("drop performed\n"); }
static void s_finished(void *d, struct wl_data_source *s) { SAY("finished\n"); over = 1; }
static void s_action(void *d, struct wl_data_source *s, uint32_t a) { SAY("action %u\n", a); }
static const struct wl_data_source_listener sl = { s_target, s_send, s_cancel, s_dropped, s_finished, s_action };
static void p_enter(void *d, struct wl_pointer *p, uint32_t s, struct wl_surface *f, wl_fixed_t x, wl_fixed_t y) {}
static void p_leave(void *d, struct wl_pointer *p, uint32_t s, struct wl_surface *f) {}
static void p_motion(void *d, struct wl_pointer *p, uint32_t t, wl_fixed_t x, wl_fixed_t y) {}
static void p_button(void *d, struct wl_pointer *p, uint32_t serial, uint32_t t, uint32_t b, uint32_t st) {
  if (st != WL_POINTER_BUTTON_STATE_PRESSED || src) return;
  src = wl_data_device_manager_create_data_source(mgr); wl_data_source_add_listener(src, &sl, NULL);
  wl_data_source_offer(src, "text/uri-list"); wl_data_source_offer(src, "text/plain");
  wl_data_source_set_actions(src, WL_DATA_DEVICE_MANAGER_DND_ACTION_COPY | WL_DATA_DEVICE_MANAGER_DND_ACTION_MOVE);
  wl_data_device_start_drag(dev, src, surf, NULL, serial); SAY("drag starts\n");
}
static void p_axis(void *d, struct wl_pointer *p, uint32_t t, uint32_t a, wl_fixed_t v) {}
static const struct wl_pointer_listener pl = { p_enter, p_leave, p_motion, p_button, p_axis };
static void ping(void *d, struct xdg_wm_base *b, uint32_t s) { xdg_wm_base_pong(b, s); }
static const struct xdg_wm_base_listener bl = { ping };
static void draw(void) {
  int w = 200, h = 120, n = w * h * 4, fd = memfd_create("b", 0); if (ftruncate(fd, n)) return;
  uint32_t *p = mmap(NULL, n, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0); for (int i = 0; i < w * h; i++) p[i] = 0xffff8800;
  struct wl_shm_pool *pool = wl_shm_create_pool(shm, fd, n);
  wl_surface_attach(surf, wl_shm_pool_create_buffer(pool, 0, w, h, w * 4, WL_SHM_FORMAT_ARGB8888), 0, 0); wl_surface_damage(surf, 0, 0, w, h); wl_surface_commit(surf);
}
static void conf(void *d, struct xdg_surface *x, uint32_t s) { xdg_surface_ack_configure(x, s); draw(); }
static const struct xdg_surface_listener xl = { conf };
static void t_conf(void *d, struct xdg_toplevel *t, int32_t w, int32_t h, struct wl_array *a) {}
static void t_close(void *d, struct xdg_toplevel *t) { exit(0); }
static const struct xdg_toplevel_listener tl = { t_conf, t_close };
static void reg(void *d, struct wl_registry *r, uint32_t n, const char *i, uint32_t v) {
  if (!strcmp(i, "wl_compositor")) comp = wl_registry_bind(r, n, &wl_compositor_interface, 4);
  else if (!strcmp(i, "wl_shm")) shm = wl_registry_bind(r, n, &wl_shm_interface, 1);
  else if (!strcmp(i, "wl_seat") && !seat) seat = wl_registry_bind(r, n, &wl_seat_interface, 1);
  else if (!strcmp(i, "xdg_wm_base")) base = wl_registry_bind(r, n, &xdg_wm_base_interface, 1);
  else if (!strcmp(i, "wl_data_device_manager")) mgr = wl_registry_bind(r, n, &wl_data_device_manager_interface, 3);
}
static void unreg(void *d, struct wl_registry *r, uint32_t n) {}
static const struct wl_registry_listener rl = { reg, unreg };
int main(int argc, char **argv) {
  for (int i = 1; i < argc; i++) { strcat(uris, argv[i]); strcat(uris, "\r\n"); }
  struct wl_display *d = wl_display_connect(NULL); if (!d) { SAY("no compositor\n"); return 1; }
  struct wl_registry *r = wl_display_get_registry(d); wl_registry_add_listener(r, &rl, NULL); wl_display_roundtrip(d);
  xdg_wm_base_add_listener(base, &bl, NULL); dev = wl_data_device_manager_get_data_device(mgr, seat); wl_pointer_add_listener(wl_seat_get_pointer(seat), &pl, NULL);
  surf = wl_compositor_create_surface(comp); struct xdg_surface *x = xdg_wm_base_get_xdg_surface(base, surf); xdg_surface_add_listener(x, &xl, NULL);
  struct xdg_toplevel *t = xdg_surface_get_toplevel(x); xdg_toplevel_add_listener(t, &tl, NULL); xdg_toplevel_set_title(t, "drag source"); wl_surface_commit(surf);
  while (!over && wl_display_dispatch(d) != -1) {}
  wl_display_roundtrip(d); return 0;
}
```

## Appendix C: `xdnd_source.c`, an X11 program to drag files from

`xdnd_source X Y URI...`: a small window at X,Y; press in it, move, let go. With `HOLD_MS=100` the drop is sent first and the mouse let go 100 ms later, which some programs
do. `gcc -w -o xdnd_source xdnd_source.c -lX11`

```c
/* A tiny XDND source for tests: press the mouse in its window, move, release. It grabs the
 * pointer like Dolphin does, finds the XdndAware window below the pointer and drops the
 * file URIs given on the command line there. Build: gcc xdnd_source.c -lX11 */
#include <X11/Xlib.h>
#include <X11/Xatom.h>
#include <X11/Xutil.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
static Display *d; static Window win, root, target; static Atom A_sel, A_aware, A_enter, A_pos, A_status, A_leave, A_drop, A_fin, A_list, A_copy, A_targets;
static char uris[8192]; static int accepted, done;
static Window aware(Window w) {
  Atom t; int f; unsigned long n, a; unsigned char *p = NULL;
  if (XGetWindowProperty(d, w, A_aware, 0, 1, False, AnyPropertyType, &t, &f, &n, &a, &p) == Success && p) { XFree(p); if (n) return w; }
  return None;
}
static Window under(int *rx, int *ry) {
  Window r, c, w = root; int x, y; unsigned m; Window hit = None;
  while (XQueryPointer(d, w, &r, &c, rx, ry, &x, &y, &m) && c != None) { w = c; if (aware(w)) { hit = w; break; } }
  return hit;
}
static void say(Window to, Atom type, long a, long b, long c, long e) {
  XEvent ev; memset(&ev, 0, sizeof ev);
  ev.xclient.type = ClientMessage; ev.xclient.window = to; ev.xclient.message_type = type; ev.xclient.format = 32;
  ev.xclient.data.l[0] = win; ev.xclient.data.l[1] = a; ev.xclient.data.l[2] = b; ev.xclient.data.l[3] = c; ev.xclient.data.l[4] = e;
  XSendEvent(d, to, False, NoEventMask, &ev); XFlush(d);
}
#include <sys/time.h>
#include <poll.h>
static double until; static double now(void) { struct timeval t; gettimeofday(&t, 0); return t.tv_sec * 1e3 + t.tv_usec / 1e3; }
static void let_go(void) { if (until && now() >= until) { XUngrabPointer(d, CurrentTime); XUnmapWindow(d, win); XFlush(d); until = 0; printf("pointer let go\n"); fflush(stdout); } }
static int bad(Display *x, XErrorEvent *e) { (void)x; (void)e; return 0; }
int main(int argc, char **argv) {
  int px = atoi(argv[1]), py = atoi(argv[2]);
  for (int i = 3; i < argc; i++) { strcat(uris, argv[i]); strcat(uris, "\r\n"); }
  d = XOpenDisplay(NULL); XSetErrorHandler(bad); root = DefaultRootWindow(d);
#define AT(v, s) v = XInternAtom(d, s, False)
  AT(A_sel, "XdndSelection"); AT(A_aware, "XdndAware"); AT(A_enter, "XdndEnter"); AT(A_pos, "XdndPosition"); AT(A_status, "XdndStatus");
  AT(A_leave, "XdndLeave"); AT(A_drop, "XdndDrop"); AT(A_fin, "XdndFinished"); AT(A_list, "text/uri-list"); AT(A_copy, "XdndActionCopy"); AT(A_targets, "TARGETS");
  XSetWindowAttributes at; at.override_redirect = True; at.background_pixel = 0xff8800;
  win = XCreateWindow(d, root, px, py, 60, 40, 0, CopyFromParent, InputOutput, CopyFromParent, CWOverrideRedirect | CWBackPixel, &at);
  XSelectInput(d, win, ButtonPressMask | ButtonReleaseMask | PointerMotionMask); XMapRaised(d, win); XFlush(d);
  int dragging = 0; XEvent e;
  for (;;) {
    while (!XPending(d)) { let_go(); if (done && !until) return 0; struct pollfd f = { ConnectionNumber(d), POLLIN, 0 }; poll(&f, 1, 5); }
    XNextEvent(d, &e);
    if (e.type == ButtonPress) {
      XSetSelectionOwner(d, A_sel, win, e.xbutton.time);
      XGrabPointer(d, win, False, ButtonReleaseMask | PointerMotionMask, GrabModeAsync, GrabModeAsync, None, None, e.xbutton.time);
      dragging = 1; printf("drag starts\n");
    } else if (e.type == MotionNotify && dragging) {
      int x, y; Window t = under(&x, &y); if (t == win) t = None;
      if (t != target) { if (target) say(target, A_leave, 0, 0, 0, 0); target = t; accepted = 0; if (t) { say(t, A_enter, 5L << 24, A_list, 0, 0); printf("enter 0x%lx\n", t); } }
      if (target) say(target, A_pos, 0, ((long)x << 16) | y, e.xmotion.time, A_copy);
    } else if (e.type == ButtonRelease && dragging) {
      /* HOLD_MS: the drop goes out first and the pointer is let go that much later */
      int hold = getenv("HOLD_MS") ? atoi(getenv("HOLD_MS")) : -1;
      if (hold < 0) XUngrabPointer(d, e.xbutton.time);
      dragging = 0; printf("release, accepted=%d hold=%d\n", accepted, hold);
      if (target && accepted) say(target, A_drop, 0, e.xbutton.time, 0, 0); else { if (target) say(target, A_leave, 0, 0, 0, 0); XFlush(d); return 2; }
      if (hold >= 0) { until = now() + hold; }
    } else if (e.type == ClientMessage && e.xclient.message_type == A_status) { accepted = e.xclient.data.l[1] & 1; }
    else if (e.type == ClientMessage && e.xclient.message_type == A_fin) { printf("finished, taken=%ld\n", e.xclient.data.l[1] & 1); done = 1; }
    else if (e.type == SelectionRequest) {
      XSelectionRequestEvent *q = &e.xselectionrequest; XEvent r; memset(&r, 0, sizeof r);
      r.xselection.type = SelectionNotify; r.xselection.requestor = q->requestor; r.xselection.selection = q->selection; r.xselection.target = q->target; r.xselection.time = q->time; r.xselection.property = q->property;
      if (q->target == A_targets) XChangeProperty(d, q->requestor, q->property, XA_ATOM, 32, PropModeReplace, (unsigned char *)&A_list, 1);
      else if (q->target == A_list) XChangeProperty(d, q->requestor, q->property, A_list, 8, PropModeReplace, (unsigned char *)uris, strlen(uris));
      else r.xselection.property = None;
      XSendEvent(d, q->requestor, False, 0, &r); XFlush(d);
    }
    fflush(stdout);
  }
}
```
