# BAE on a real KDE Plasma 6

Area: how BAE behaves on the desktop the owner has. Test bed: `/home/user/tools/plasma` (Arch Linux of 21 December 2026, Plasma and KWin 6.8.4, Frameworks 6.33.0, Qt 6.12.1,
XWayland 26.1.0, xdg-desktop-portal-kde 6.8.4, Dolphin, Kate and Konsole 26.12.0; screen in memory, drawn by the processor). Tried on 31 December 2026, 12:00 to 13:46 UTC.

Program: `/home/user/tmp/bae-release`, release build of 53dfb61, **before all packages of the port**. Nothing of the branches `work/*` was run here; where a branch says it
repaired something, this file says "repaired on `work/…`, read". Line numbers are of 2fa9ebf (`apps/bae/src/shell`, `emergency.rs`, `session.rs` and `crates/bae-platform` are
the same as in 53dfb61).
`WINIT` = `/root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/winit-0.30.13/src/platform_impl/linux`.

How each statement is known:
- **BAE**: seen with BAE's own window on this bed, natively (Wayland, what bae-release does by itself) or through XWayland (`WAYLAND_DISPLAY=` empty). A number in brackets says
  how often, if not once.
- **stand-in**: seen on this bed with a small program in BAE's place, which does what winit or BAE does. Scripts: `/home/user/tmp/plasma/files`.
- **measured**: asked of the system, without a window.
- **read**: source only.

Where this file and another note differ, this one was seen on Plasma 6. Section 5 lists the differences.

## 0. In short

- XWayland as the default is right: drops from Dolphin, docking a tab inside the window and coming to the front work there and not natively.
- The known faults of undocked panels, file dialogs, Save As and the clipboard show on Plasma 6 as well (section 1; what is different there: section 5).
- Through XWayland a log-out or shutdown ends BAE after one second without a question. Unsaved work was gone in 3 of 4 runs, and after a log-out with
  **nothing** unsaved (1 run) the next start said "We detected a crash in your last session" (plasma-3). Signals, the first step planned for this, come 10 seconds too late.
- KDE's session protocol works on Plasma 6, for programs from the start menu too: with it BAE can be asked, and its "Cancel" stops the log-out.
- While a file dialog is open, one click on BAE's close button makes Plasma offer to end BAE (plasma-2). Both ways.
- Arch has FFmpeg 9.1 already. bae-release opens no movie with it, and its advice (`pacman -S ffmpeg`) cannot help (media-1; repaired on `work/media`, read).

### New faults

| Id | What | Weight | Work | Where | State on 31 December, 13:35 UTC |
| --- | --- | --- | --- | --- | --- |
| plasma-1 | A change of the scale while BAE runs is not followed | minor | S | XWayland | open |
| plasma-2 | Plasma offers to end BAE while a file dialog is open | major | M | both | XWayland: repaired on `work/session`, read. Natively open |
| plasma-3 | Log-out: work lost, or a "crash" although all was well | major | M | both, worse through XWayland | open (package `leaving`) |
| plasma-4 | A log-out closes undocked panels for good | minor | S | natively | open |
| plasma-5 | Light title bar on the dark program | cosmetic | S | both | open |
| plasma-6 | The window sinks by its title bar at every start, undocked panels sink by themselves | major | S | XWayland | repaired on `work/window`, read |

## 1. Point by point

| Statement | Number | Native Wayland | Through XWayland | How known |
| --- | --- | --- | --- | --- |
| **Start and window** | | | | |
| Entry "BAE", "Motion Graphics", with icon in the start menu; starts BAE | | yes | yes | BAE |
| Icon in title bar and Alt+Tab | ui-10, shell-24 | Wayland's general one | BAE's | BAE, picture 09 |
| Icon in the task bar | | right | right | BAE |
| First size at 100 % | | 1440x900 and title bar, in the middle, not maximised | the same | BAE |
| Maximise and back | | right: button, Meta+PgUp, Ctrl+\\ | right: button | BAE |
| Maximised comes back at the next start | windowing-7, shell-14 | yes | no, although `window.json` says so | BAE |
| Place comes back at the next start | plasma-6 | Wayland tells no place: always the middle | 28 pixels lower each time, down to the task bar | BAE (4 starts), picture 06 |
| A project by double click or second start while BAE runs | shell-12 | taken over, but BAE stays behind and its question waits unseen | BAE comes to the front when a Wayland program (Dolphin, Konsole) was in front | BAE |
| Closing with unsaved work | | asks | asks | BAE |
| Tab, Return in that question | shell-13 | opens the File menu | the same | BAE |
| Window gone after "Don't Save" or X | shell-25 | 0.8 s | 0.74 s, process 1.2 s | BAE |
| Title bar follows light and dark of the desktop | plasma-5 | yes, but BAE's wish for a dark one is not heard | the same, live | BAE |
| **Scale** | | | | |
| 125, 150, 200 % | windowing 0 | sharp, right size | sharp in the screen's own pixels, right size, when started at that scale. At 150 and 200 % 1440x900 does not fit 1920x1080 and KWin maximises it, at 125 % it takes the full height | BAE |
| Changed while BAE runs | plasma-1 | followed at once | window resized by KWin, content stays as it was | BAE, picture 05 |
| **Panels** | | | | |
| Drag a tab inside the window | ui-1 | no zones, every drag tears the panel off | zones light up, it docks | BAE |
| Where a torn-off panel appears | ui-1, plasma-6 | in the middle of the screen | where it was let go, then it sinks by itself | BAE |
| Dock it again by its tab | windowing-2 | impossible | 0 of 4: zones light up, it stays afloat. With Ctrl in one drag, without letting go in between: 1 of 1 | BAE, picture 07 |
| After a click into the main window | windowing-4, ui-5 | behind it | behind it | BAE |
| Alt+Tab, task bar | windowing-4 | entry of its own | entry of its own in Alt+Tab, one button for both in the task bar | BAE, picture 09 |
| Main window minimised | windowing-4 | panel stays | panel stays | BAE |
| Right click on a layer in the undocked Timeline | windowing-3, ui-4 | nothing (the panel's own small menu is drawn in the panel) | layer selected, no menu | BAE |
| **File dialogs** | | | | |
| Whose they are | | KDE's, by the portal. kdialog is not in this image | the same | BAE |
| Stays in front after a click beside it | shell-2 | yes, belongs to BAE | no: one click and it is behind BAE, which reacts to nothing. The way back is its own button in the task bar | BAE, picture 02 |
| BAE's close button while it is open | plasma-2 | "not responding" within 8 s | within 9 s | BAE, picture 01 |
| Folder it begins in | | Documents | Import: the last import's; Save As: the project's | BAE |
| Types in Save As | | begins with the present type; list not opened | BAE Project, BAE Package, After Effects Project (.aep), After Effects XML Project (.aepx); the present one first | BAE |
| Save As, KDE's box "Automatically select filename extension" off | shell-7 | the same (1 run); no backup of the replaced project | another project `wichtig.bae` was replaced without a question. New: type `.aep` was chosen and BAE wrote `.bae`, the choice is lost | BAE |
| Save As over another existing `.aep`, box on (KDE's default) | shell-7, ui-23 | asked twice as well. Over the open project itself: once, by KDE | asked twice, by KDE and by BAE. An existing `.baez`: once | BAE, picture 11 |
| Import of `shot_0002.png` | shell-8 | the same | becomes the sequence `shot_[0001-0003].png`, nothing asked | BAE |
| **Drops from Dolphin** | | | | |
| Onto Project, Timeline | ui-2, windowing-5 | refused, without a word (2 of 2) | land where they are let go: 9 of 9 (5 at 100 %, 4 at 150 %); onto the Timeline as a layer, too | BAE |
| Onto the viewer | windowing-5 | refused, without a word | imported and a layer, always in the middle of the composition, wherever it was let go (2 of 2) | BAE |
| The place lights up during the drag | windowing-5 | no | none, or the wrong one: the panel where the pointer was before the drag | BAE, picture 08 |
| Folder, two files at once, blanks, umlauts, `#`, `%` | windowing-5 | | right | BAE |
| Movie | media-1 | | "This computer has no decoder for these files"; Retry: "That did not work" | BAE, picture 10 |
| **Clipboard** | | | | |
| Ctrl+C, Ctrl+V of a layer while the clipboard is empty or holds a picture | shell-6, ui-3 | nothing happens | nothing happens. With any text there it pastes | BAE |
| Text with umlauts to and from Kate, Klipper | | right both ways, tried with `wl-copy` and `wl-paste` instead of Kate | right both ways, Klipper keeps it | BAE |
| Ctrl+V of files copied in Dolphin | | nothing happens, no message (2 of 2). With Dolphin closed since, when Klipper offers them as text: "There is nothing on the clipboard that can be pasted here." | "What was copied cannot be pasted here." | BAE |
| **Log-out** (details in plasma-3, plasma-4) | | | | |
| With unsaved work | shell-3 | BAE asks. "Cancel" there does not stop the log-out: after 2 minutes, or "Log Out Anyway", BAE is ended without a copy (2 of 2) | nobody asks, BAE is gone after a second; copy kept in 1 of 4 | BAE, picture 03 |
| With nothing unsaved | plasma-3, -4 | ends properly in 0.7 s, but undocked panels are gone | the next start speaks of a crash (1 run), arrangement of the panels not kept | BAE, picture 04 |
| Next log-in | | Plasma starts BAE by itself, with the start page | the same | BAE (8) |
| `kill` (SIGTERM) with unsaved work | shell-3 | the same, gone in 0.4 s | gone in 1.5 s, no copy, nothing said at the next start | BAE |
| **Desktop** | | | | |
| Show in Folder | shell-20, ui-24 | (same command) | Dolphin opens the folder and marks nothing | BAE, picture 12 |
| Help menu's link | | not tried | `xdg-open` hands the right address to KDE (the image has no working browser) | BAE |
| Programs that BAE starts | windowing-1 | not tried | through XWayland as well, because they inherit the empty `WAYLAND_DISPLAY`. `builder.with_x11()` (`work/window`) avoids that | BAE; read |
| Desktop notifications | | BAE sends none on Linux; `notify-send -i bae` shows BAE's icon | | read; measured |
| **The program itself** | | | | |
| `--version`, `ldd`, `gpu-info`, `--headless --smoke-test 3` | | all right; every library is there | | measured |
| Libraries opened at run time | media-1 | there, except `libheif.so.1` and FFmpeg 8.1's (`libavcodec.so.62`; Arch 9.1 has `.63`) | | measured |
| Fonts | ui-11, ui-12 | with this image's fonts the log says: none for Japanese, Korean, symbols | | measured |
| Sound | | | arrives. 440 Hz without a break when only sound is previewed; with the picture 42 breaks in 9 s, on purpose while the picture is late (`crates/bae-media/src/playback.rs:470`). Says nothing about a real computer | BAE |

## 2. Facts of Plasma 6.8.4 that packages build on

| Statement | For | Result | How known |
| --- | --- | --- | --- |
| KWin and the frame of an X11 window | windowing-2, plasma-6 | No frame window: the window lies directly on the root window. `_NET_FRAME_EXTENTS` = 0, 0, 28, 0 at 100 %, 42 at 150 %. winit takes that for "no title bar" (`WINIT/x11/util/geometry.rs:203-212`). Setting the place one read back moves the window down by a title bar (12 of 12); less the frame it stays (12 of 12) | stand-in |
| A panel tied to the main window: `WM_TRANSIENT_FOR`, type `UTILITY`, `SKIP_TASKBAR`, before mapping | windowing-4 | In front after a click into the owner, with the owner maximised, after Alt+Tab. Minimised and brought back with it. Not in task bar and Alt+Tab. No minimise button; maximise and close stay | stand-in |
| `XQueryPointer` during a drag begun in one's own window | windowing-2 | exact at 100 and 150 %, also over the empty desktop; the pressed window hears the release | stand-in |
| `XQueryPointer` during a drag begun in Dolphin | windowing-5 | stands still until the drop, then right. Only `XdndPosition` is right all the time; at 150 % one single position came scaled twice (1010,1020 for 673,680), the next was right: use the last one, not the first | stand-in |
| Start maximised | windowing-7 | winit's message before mapping is lost. The property `_NET_WM_STATE` before mapping, or the message right after it, both work and keep the normal size | stand-in |
| `_NET_ACTIVE_WINDOW` | shell-12 | Source 1 (winit): forward if a Wayland window is in front, also from minimised; only "demands attention" if an X11 one is. Source 2: always | stand-in |
| The portal's dialog for `x11:<number>` | shell-2 | marked modal, but one click into the owner puts it behind; button of its own in the task bar | stand-in, BAE |
| "Terminate" in "Not Responding" | plasma-2, shell-3 | SIGABRT at once, SIGKILL 4 s later (16 times 250 ms in KWin's `killer.cpp`). No SIGTERM | stand-in |
| Order at a log-out, for an X11 program without session protocol | shell-3 | not asked; X server gone 0.6 to 1.2 s after the order; SIGTERM 10 s after that; still alive 18 s after SIGTERM | stand-in, BAE (5) |
| Session protocol (XSMP: `libSM`, `libICE`) | shell-3 | works on Wayland, also for a program from the start menu (`SESSION_MANAGER` is in its environment). Asked before all others; may ask the user, and KDE waits; "cancel" stops the whole log-out. After `Die` close the connection and end: a stand-in that stayed cost 10 s (ksmserver: "SmsDie timeout") | stand-in (3) |
| `Xft.dpi` | windowing, shell-1 | set by Plasma, live: 96, 120, 144, 168, 192 for 100, 125, 150, 175, 200 %. No XSETTINGS here (kde-gtk-config is not in the image; the owner may have it) | measured |
| What tells an X11 program of a new scale | plasma-1 | KWin resizes the windows by the factor, 0.1 s later the root window has the new `RESOURCE_MANAGER` (6 of 6). RandR's event, the only one winit asks for, came in 1 of 6 and 80 ms before the value | stand-in |
| Dark title bar on a light desktop | plasma-5 | `_KDE_NET_WM_COLOR_SCHEME`, type `STRING`, value `/usr/share/color-schemes/BreezeDark.colors`: at once. The bare name, or `_GTK_THEME_VARIANT` (winit's way): nothing. Natively KWin offers `org_kde_kwin_server_decoration_palette_manager` (not tried) | stand-in, measured |
| `org.freedesktop.FileManager1.ShowItems` | shell-20, ui-24 | Dolphin marks the file (blanks, umlauts) and uses its open window. `xdg-open <folder>` marks nothing | measured, picture 12 |
| Wayland protocols of KWin 6.8.4 | ui-1, ui-9, windowing 4 | there: `xdg_toplevel_drag_v1`, `xdg_activation_v1`, `ext_data_control_v1`, `zwp_tablet_v2`, `zwp_pointer_gestures_v1`, `xdg_foreign_v2`, `xdg_dialog_v1`, `xdg_toplevel_icon_v1`, `wp_pointer_warp_v1`, `xdg_session_manager_v1`, `wp_color_manager_v1`. **Not** there: `zwlr_data_control_v1`, so whatever brings pictures to the clipboard natively has to speak the `ext_` one | measured |
| File types | shell-19 | `.aep`, `.aepx`, `.bae` open with BAE's entry; `.aep` files have a blank sheet as icon, `.bae` BAE's; `.ffx`, `.mogrt` unknown | measured |

### Keys (windowing-8, shell-11, ui-18), complete

KDE's 110 keys were read from the running kglobalaccel and compared with all 676 rows of `crates/bae-catalog/src/keys.rs`; the doubtful ones were pressed. Four clash, and none
of them reaches a program (`work/window` names the same four to the user at the first start, read):

| Key | BAE | Plasma 6.8.4 |
| --- | --- | --- |
| Ctrl+Alt+T | Enable Time Remapping | opens Konsole over BAE (BAE: seen with a layer selected) |
| Alt+` | next mask | next window of the same program |
| Alt+Shift+` | previous mask | the same backwards |
| Ctrl+F12 | Console (not built) | shows the desktop |

Also taken, but nothing of BAE's: Meta, Alt+F1 to F4, Alt+Space, Alt+Tab, Ctrl+F1 to F4, Ctrl+Alt+Del. Heard by the program: Ctrl+F5, F7, F9, F10, Ctrl+Space, Ctrl+Alt+arrows,
Ctrl+Alt+Y, D and L, Ctrl+Shift+Esc, Ctrl+\\, Alt+[, F10, Print. Not covered: Spectacle and CachyOS' own settings, both not in the image.

## 3. New faults

### plasma-1 A change of the scale while BAE runs is not followed (minor, S)

**Seen** (BAE, XWayland): 100, 150, 125, 100 % while BAE was open. KWin made the window 1920x1011, 1600x843, 1440x928; everything in it stayed at 100 % size, tiny on the
enlarged desktop, until the next start (picture 05, left; right the same scale after a new start). Natively the change is followed at once. It happens when somebody changes the
scale in System Settings, or a laptop gets a screen of another scale.

**Why** (read, and proved with a message sent by hand): winit waits for the news that `RESOURCE_MANAGER` changed (`WINIT/x11/event_processor.rs:847-861`) but never asks for it:
it selects property changes on its own windows (`WINIT/x11/window.rs:273`) and on the XSETTINGS owner (`WINIT/x11/xdisplay.rs:162`), on the root window only RandR's events
(`WINIT/x11/mod.rs:221`). With the news sent to BAE by `tellscale.py` the interface was right at once, **but the window grew a second time by the factor** (1600x843 became
1920x1023; back at 100 %: 922x604, one panel black for a while), because winit scales the window itself (`WINIT/x11/window.rs:884-925`) and KWin had done so already.

**Do.** Both together: the first alone makes the window grow twice.
1. `vendor/winit` (package `drops` has it): select `PROPERTY_CHANGE` on the root window beside `select_xrandr_input`.
2. `ScaleFactorChanged` in `apps/bae/src/shell/mod.rs:6125` (main window) and `:3632` (panels): on KWin's XWayland write the present `window.inner_size()` into
   `inner_size_writer`; winit then asks for no other size.

**Edge cases.** Only where the window manager scales X11 windows itself (KDE on Wayland: `_NET_SUPPORTING_WM_CHECK` says KWin and the X server has the extension `XWAYLAND`);
elsewhere winit's way stays. The size comes 0.1 s before the scale: one or two pictures in the old scale are normal. XSETTINGS (`Xft/DPI`), where kde-gtk-config is installed:
the same event a second time must change nothing.
**Test.** Bed: start at 100 %, `plasma.sh scale 1.5`, picture, `scale 1`: window as KWin made it (1920x1011, then 1440x928 again), interface as after a new start. With an
undocked panel, too.

### plasma-2 Plasma offers to end BAE while a file dialog is open (major, M)

**Seen** (BAE, both ways): a file dialog open, a click on BAE's close button. After 8 to 9 seconds: "“BAE 0.2.14 - …” of BAE is not responding. Do you want to terminate this
application? … Any unsaved data will be lost." with "Terminate BAE" and "Wait Longer" (picture 01), and the title says "(Not Responding)"; natively an undocked panel gets that
already by being clicked. Through XWayland it is the obvious thing to do: the dialog is behind BAE, BAE takes no click, so one wants to close it (picture 02). "Terminate" ended
BAE in 5 seconds without a copy; the next start offered the last automatic one, of two minutes before. After "Wait Longer" and "Cancel" in the dialog BAE carried out the
waiting close and ended.

**Why** (read): every dialog is rfd's blocking call on the main thread (`apps/bae/src/shell/dialogs.rs:80-107`, `:365-410`); KWin's question "are you alive" is answered only by
winit's event loop. "Terminate" sends SIGABRT, for which BAE keeps no copy.

**Do.** XWayland: `work/session` shows the dialogs with kdialog, tied to BAE's window, and does not promise KWin an answer while one is open (read, not run here). The package
depends on kdialog, but this image has none: a check on the bed tries the way without it by itself, and the box must not come there either.
Natively the promise cannot be taken back: there the event loop has to go on, with rfd's asynchronous dialogs and the answer as a `UserEvent`. Worth it only when native Wayland
becomes the default.
For a BAE that really hangs: the thread that waits for signals (shell-3) could take SIGABRT as well; Plasma leaves 4 seconds until SIGKILL. BAE's own `abort()` raises it in its
own thread and would still end the program. An idea, not tried.
**Test.** Bed: Ctrl+I, click beside the dialog, click BAE's X, wait 12 s, picture: no box of Plasma's. Cancel: BAE is still there.

### plasma-3 Log-out: work lost, or a "crash" although all was well (major, M; the new part of shell-3)

**Seen** (BAE, five log-outs through XWayland, three natively; exit codes from `guard.sh` or the journal; logs and pictures of all runs: `/home/user/tmp/plasma/keep`):

| | Unsaved work | BAE's end | Copy | Next start |
| --- | --- | --- | --- | --- |
| XWayland, 12:58 | yes | 1.5 s after the order, code 1, "X connection to :0 broken" | none | start page, not a word |
| XWayland, 13:16 | yes | 0.9 s, crash (134) | kept | "Crash Repair Options … We detected a crash in your last session", offers the copy |
| XWayland, 13:17 | yes | 1.0 s, code 1 | none | offers the copy of the log-out **before** as if it were the last work |
| XWayland, 13:41 | yes | 0.7 s, code 1, the same line | none | start page, not a word |
| XWayland, 13:28 | **no** | 0.8 s, crash | made anyway | "We detected a crash … We recommend starting a Safe Mode session" (picture 04) |
| natively, 12:35 | yes | asks; "Cancel"; after 2 minutes ended, code 1 | none | start page, not a word |
| natively, 13:18 | yes | asks; "Log Out Anyway" (picture 03): 1.1 s, code 1 | none | (not looked) |
| natively, 13:27 | no | closed properly in 0.7 s, code 0 | | start page |

Through XWayland what was changed in the arrangement of the panels since the last normal end is lost as well, because nobody tells BAE to end. It can happen every time
somebody switches the computer off with BAE open.

**Why.** Through XWayland the X server goes first. Who notices it first is chance:
- Xlib's own handler for a lost connection prints that line and calls `exit(1)`. Neither BAE nor winit sets another (searched). No panic, no copy.
- or an `unwrap` in winit, `WINIT/x11/window.rs:1200` (`inner_position_physical`): a panic, so BAE's hook writes copy and crash report.

Natively winit leaves its loop with an error. `exiting()` (`apps/bae/src/shell/mod.rs:6542-6565`) takes that for a normal end, saves the layout and removes the mark of the
running session (`crate::session::end()`), hence the silence at the next start; `mod.rs:950-952` only logs "event loop error: Exit Failure: 1".

SIGTERM comes 10 s after the X server has gone. BAE never lives to see it: **step 1 of shell-3 (signals) helps against `kill` and `systemctl`, not at a log-out.**

**Do**, in this order:
1. *Be asked.* The session protocol, which shell-3 has as "later", is the part that repairs log-out and shutdown. It works here for a program from the start menu. `libSM.so.6`
   and `libICE.so.6` opened at run time, a thread that waits on the connection, answers by `UserEvent`. `SaveYourself` with shutdown and interaction: nothing unsaved:
   `save_window_state()`, then `SmcSaveYourselfDone`. Unsaved: `SmcInteractRequest`, then BAE's own question in front; "Cancel" is `SmcInteractDone(conn, True)` and stops the
   log-out, unlike today natively. `Die`: `SmcCloseConnection` and end at once, or KDE waits 10 s. The first `SaveYourself`, right after connecting, is no log-out: answer it.
   `/home/user/tmp/plasma/files/xsmp.py` does all of this in 60 lines. Plasma starts BAE again at the next log-in anyway, with the start page; the protocol's restart command
   could name the project (an idea, not tried).
2. *The connection breaks without notice* (XWayland or KWin crashes, "Log Out Anyway"). XWayland: `XSetIOErrorHandler` through `x11-dl` (in `Cargo.lock` by winit) once the
   event loop is there; in it `crash::report_fatal` (`crates/bae-platform/src/crash.rs:255`), then `_exit`; it must not return. The panic from winit with the same cause: say
   the same thing instead of "crash". Natively: in `exiting()`, when nobody asked BAE to quit, `report_fatal` first and leave the mark. The model for an end that is no crash is
   there: `CARD_GONE` (`apps/bae/src/emergency.rs:47`), with its own sentence at the next start.
3. Signals as planned.
4. The next start must not offer an older copy as the last work: compare its time with that of the mark `session-running`.

**Edge cases.** Nothing unsaved: no copy, no notice. A file dialog or script is running when the question comes: the thread answers KDE after a few seconds by itself. A second
BAE (it hands its file over and ends) must not join the session.
**Test.** Bed, section 6: "Log-out". With unsaved work: BAE's question, "Cancel": still logged in. "Don't Save": gone in 2 s, code 0. Nothing unsaved: next start without a
notice, panels as left. `$P root kill -KILL $($P sh pgrep -x Xwayland)` (KWin starts it again after 0.3 s): copy, no "crash".

### plasma-4 A log-out closes undocked panels for good (minor, S; natively only)

**Seen** (BAE, natively, 3 of 3): a panel undocked, log-out. The panel is closed at once. After "Cancel" in BAE it stays gone, neither docked nor afloat, also at the next start
(2 runs, one with "Cancel Logout" in Plasma as well). The same with nothing unsaved (1 run): after the next log-in the panel is missing, `workspaces.json` has no trace of it.

**Why** (read): Plasma asks every window to close, also the panels'. `apps/bae/src/shell/mod.rs:3625` hands that to `floating.rs:496`, where it means that the user closed the
panel; then the main window's turn comes (`mod.rs:6103`) and the layout is saved without it.

**Do.** Keep a panel's close request for 0.2 s. If the main window is asked to close in that time, drop it.
**Edge cases.** With the session protocol (plasma-3) BAE is asked before and may be gone by then; not tried whether KWin still sends the closes. **Test.** Panel out, log-out,
"Cancel" twice: the panel is still there.

### plasma-5 Light title bar on the dark program (cosmetic, S)

**Seen** (BAE, both ways): with KDE's default Breeze Light BAE, always dark, has a light title bar (all pictures); with a dark scheme it is dark, live.

**Why** (read): BAE asks winit for it (`apps/bae/src/shell/mod.rs:1338`, `floating.rs:555`), winit sets `_GTK_THEME_VARIANT` (`WINIT/x11/window.rs:633`), which KWin does not
read.

**Do.** With the X11 connection of `x11.rs` (`work/window`) the property `_KDE_NET_WM_COLOR_SCHEME`, `STRING`, `/usr/share/color-schemes/BreezeDark.colors` (light theme of BAE:
`BreezeLight.colors`), only if the file is there; again when BAE's theme changes (`menu.rs:516`).
Seen with a stand-in: dark at once. **Edge cases.** The owner may have another scheme with a dark title bar of its own: then this sets Breeze's; leave it alone when the
desktop's scheme is dark already. **Test.** Bed, picture; `xprop _KDE_NET_WM_COLOR_SCHEME`.

### plasma-6 The window sinks at every start, undocked panels sink by themselves (major, S; repaired on `work/window`)

**Seen** (BAE, XWayland): four starts, each closed normally: the window stood at y 53, 81, 106, 106 (106 is the lowest place that fits, picture 06). `window.json` had 81, 109,
134, 134. An undocked panel nobody touched went from 248 to 276; when the mouse moved over it, without a button, to 304, 444, 500, 528, 584, 586. Docking it by its tab failed 4
of 4 times (picture 07; the stale pointer of windowing-2 plays into that).

**Why.** See "KWin and the frame" in section 2: `outer_position()` says where the content is, `set_outer_position` moves the title bar there. `window_state.rs:104` saves the
one and restores with the other; `floating.rs:518-536` sends each panel its last place back (the block against that is `cfg(windows)`).

**Do.** Done by 2985793 on `work/window` in the way that proved right here with a stand-in at 100 and 150 %: content less `_NET_FRAME_EXTENTS`, and Windows' block for Linux
too. Read, not run.
**Test.** Four starts: the same place in `plasma.sh windows`. A panel out, the mouse over it for 5 s: the same place.

## 4. Known faults with a new side

- **shell-7**: with KDE's box off the type chosen in the dialog is lost, not only the question: `.aep` chosen, `.bae` written, both ways. Cause: `with_project_extension` in
  `apps/bae/src/files.rs:1027` adds `.bae` to any name without an extension; which type was chosen BAE never hears, because rfd's `save_file()` gives back only the path. KDE
  remembers that the box is off. The project that was replaced is gone for good (looked for after the native run): "BAE Backups" keeps only an `.aep` that is saved over.
  (`work/session` repairs the missing question, read; look whether it does so for the type as well.)
- **media-1**: no longer in the future. On today's Arch the notice's advice "install FFmpeg 8 with your package manager (… sudo pacman -S ffmpeg), then click Retry" leads to
  "That did not work" for ever. Look at the text again when `work/media` is merged.
- **shell-2**: the dialog's button in the task bar has KDE's icon, not BAE's; somebody who does not know that finds no way back.

## 5. Wrong, or to be put more sharply, in the other notes

| Note | It says | On Plasma 6.8.4 |
| --- | --- | --- |
| shell-3 | natively "the user can cancel" | Not in BAE: its "Cancel" does not stop the log-out. Only "Cancel Logout" in Plasma's notice does; else BAE is ended after 2 minutes |
| shell-3 | "the loss of the X server (copy kept)" | only in 2 of 5 runs. In the other 3 Xlib ended BAE first, without a copy |
| shell-3, PLAN 4.2 | signals first, being asked "later" or "only if it works" | It works. Signals come 10 s after the X server is gone: at a log-out only being asked helps, and the handler for the lost connection |
| shell.md 7 | open: does "Not responding" appear while a dialog is open | yes, both ways (plasma-2) |
| shell-25 | natively the window stays for about 2.25 s when quitting | 0.8 s with the release program |
| shell-11, ui-18 | KWin uses Ctrl+F7, F9, F10 | free in 6.8.4: they reach the program |
| windowing 0 | "Window places: kept and restored" | not with KWin 6.8.4, which has no frame windows (plasma-6) |
| windowing 3 | the panels' echo of their own place: "on KDE it should not show" | it shows: they sink |
| ui-13 | dropped files go to where the pointer was last | they land under the mouse; only the light is on the wrong panel (windowing-5 is right) |
| README of the bed (corrected now) | "through XWayland it is" maximised; gaps in the tone, cause unknown | only at 150 and 200 %, where the window does not fit; BAE waits for the picture on purpose |

## 6. How to use the test bed

The commands are in `/home/user/tools/plasma/README.md`. Here is what saves time when a package is to be checked.

    export STATE=/home/user/tmp/<yours>/plasma BAE=<your program> TREE=<your checkout>
    . /home/user/tmp/plasma/files/do.sh          # $P = plasma.sh, and the short words below
    $P start --fresh; $P put /home/user/tmp/plasma/files/* bed; $P put /home/user/tmp/plasma/files/eyes.aep "/home/user/tmp/plasma/files/Bilder und Filme" Documents
    $P no-hdr                                           # only for a native BAE, whose window is black here otherwise
    $P run bae "$D/eyes.aep"; sleep 7; w; s first       # w: list of windows, s NAME: picture in $STATE/shots
    $P stop

With 1920x1080 at 100 % and a fresh `window.json` BAE's window is at 240,53. Then: title bar y 67 with minimise 1618, maximise 1642, close 1664; menus y 93 (File 257 … Window
636, Help 688); tab "Effect Controls" 395,160; Project 400,600; free part of the Timeline 700,880; viewer 960,450; question on closing: Save 898,580, Don't Save 978,580, Cancel
1070,580. "Resolve Fonts" of `eyes.aep` swallows every click: OK 1132,568. After `--fresh` the choice of a performance level lies under it: "Start Using BAE" 1124,642. The BAE
that Plasma starts at the log-in stands at 240,76: everything 23 lower.

| To check | Do | Right is |
| --- | --- | --- |
| Place, size, maximised (`window`) | four times: `$P run bae`, `w`, close with `$P click 1664 67` | the same place each time |
| Panels (`window`) | `slow 395 160 1790 250 12; $P release; pl "/ Effect Controls"` several times, then `slow` from its tab onto the viewer | place stands still; docks |
| Scale (`drops`, `window`) | `$P scale 1.5; s a; $P scale 1; s b` with BAE open | interface grows with the desktop, window is KWin's size |
| Dialogs (`session`) | `$P key ctrl+i`, click into BAE, click 1664,67, 12 s, picture | dialog in front, no "Not Responding" |
| Save As (`session`) | name without extension, the box off (it is remembered), an existing file of that name | asked once |
| Drops (`drops`) | `dolph "$D/Bilder und Filme"`; `read x y <<<"$(at 'Bilder und Filme' 524 121)"`; `slow $x $y 700 880 10; s during; $P release; items` | the panel under the file lights up; item and layer |
| Log-out (`leaving`) | `$P run bash $B/guard.sh one bae "$D/eyes.aep"`; `js 'app.project.items.addComp("x",400,300,1,2,25).name'`; `leave`; 15 s; `cat $STATE/home/guard-one.log`; `ls "$STATE/home/Documents/BAE Auto-Save"`; `$P login` | asked; code 0. No folder "BAE Auto-Save" means: no copy at all |
| Keys (`input`) | `$P run --x11 python3 $B/xkeys.py`, then `$P key …`: log `$STATE/home/xkeys.log` | |

Small programs in `/home/user/tmp/plasma/files`, each with its use in the first lines: `ask.py` (asks the running BAE by script: `js CODE`), `guard.sh` (exit code and times),
`xid.py -p TITLE` (X11 numbers and properties), `tellscale.py` (the missing event of plasma-1), `xsmp.py` (session protocol), `hang.py` (a window that does not answer),
`portal.py`, `raise.py`, `xmax.py`, `xwatch.py`, `xown.py`, `sink.py` (stand-ins for one fact of section 2 each), `kga.py` with `compare_keys.py` (KDE's keys against BAE's),
`heard.py` (breaks in a tone).

Traps that cost time here:
- The program from before `work/window` runs natively by itself: `$P run --x11 …` for XWayland.
- Drop only where the target is not covered: a new Dolphin window lies over the viewer, and after a click into BAE the file lies under BAE. Take Dolphin by its title bar first
  (`slow 960 242 1540 242 8; $P release`).
- Escape in the type list of KDE's file dialog closes the whole dialog. Letters typed too early go to BAE as keys.
- BAE keeps the panels' arrangement only at a normal end. After a `kill` the one before comes back; that is no fault of the thing you test.
- bae-release takes 3.2 GB after some work, and the kernel ends the largest program when the machine is full: exit code 137, `dmesg | tail`. Repeat, it is not BAE.
- "1 plug-in could not be loaded" and "bae-aex-runner" in the log come from the bed: only `bae` itself lies in `/usr/lib/bae` there.
- After `login` Plasma starts what was open. That BAE is the one a second `run bae FILE` hands over to: end it first.
- A dump of a crashed program's memory is switched off since 12:50 (`bed/etc/systemd/*.conf.d/bed.conf`): one had written 0.9 GB into Documents.

## 7. Not checked

- A real graphics card, HDR, speed, video by hardware; more than one screen, screens of different scale; pen, touchpad, input methods: the bed has none.
- CachyOS' own theme, keys and settings; Spectacle, Gwenview, kdialog, Discover with a package; GNOME and other desktops. An X11 session: Plasma 6.8 has none.
- Natively: Kate itself, links. A native start at 150 % was seen by the colleague who built the bed (its README), not here.
- The download of the decoder (no network). Copy of a kept frame (shell-16, ui-9). Screen lock and suspend.
- The branches `work/*`: none was run here.
- One machine that was full of other work: times are upper bounds.
