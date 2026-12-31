# Shell: how BAE behaves as a desktop program on Linux

Area: `apps/bae/src/**` (above all `shell/`), `crates/bae-shell`, `crates/bae-platform`. Tree: branch `cachyos`,
line numbers are those of commit 53dfb61 (the shell files did not change up to 0e47dd9). `REG` =
`/root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`, `WINIT` = `REG/winit-0.30.13/src`.

How each statement is known:
- **run**: watched in the running program (debug build of that tree, software Vulkan). Desktops: Xvfb with openbox, Weston 13,
  KWin 5.27.11 nested in Xvfb with its own XWayland, KDE's file dialogs (xdg-desktop-portal-kde 5.27.11). A real Plasma 6 was not there.
- **read**: read in the source of BAE, of a crate, or of KDE (tags named). Not seen.
- **memory**: from memory, look it up before relying on it.

Other notes cover parts of this area. Where they do, this file says so, adds what was measured here, and does not repeat the
recipe: `windowing.md` (window system, floating panels, menus in panels, drops), `ui.md`, `distribution.md`, `gpu.md`, `ae-content.md`,
`tests.md`.

---

## 0. In short

BAE opens, works, saves and quits properly on a KDE desktop. As a native Wayland program (what happens today) panels cannot be
docked, dropped files are refused and the window cannot come to the front. Running it through XWayland by default repairs that
(`windowing.md`, section 0; the same result here). **But XWayland brings two faults of its own that the other notes do not have, and both have
to be repaired in the same step:**

1. KDE's file dialogs cannot belong to BAE's window any more. One click beside the dialog puts it behind BAE, and BAE, which waits for
   the answer, takes neither mouse nor keys: it looks frozen (shell-2, run).
2. At log-out KDE asks only native Wayland windows about unsaved work. BAE through XWayland is ended without a question, and
   when that happens by SIGTERM nothing is kept (shell-3, run and read).

### Gaps

| Id | What | Weight | Work | See also |
| --- | --- | --- | --- | --- |
| shell-1 | Native Wayland by default: no docking, no file drops, not to the front | major | S | windowing-1, ui-1, ui-2 |
| shell-2 | Through XWayland: file dialogs fall behind BAE, which then looks frozen | major | M | new |
| shell-3 | Log-out, shutdown, `kill`: unsaved work is lost without a question | major | S | new |
| shell-4 | Undocked panels vanish behind the main window; drags between windows are lost | major | S | windowing-2, -4 |
| shell-5 | Long lists and right-click menus open nothing in undocked panels | major | S | windowing-3, ui-4 |
| shell-6 | Ctrl+V after copying layers does nothing when the clipboard holds no text | major | S | ui-3 |
| shell-7 | Save As can replace another project without a question, and asks twice for `.aep` | major | S | ui-23 (only the second) |
| shell-8 | Import has no options; one numbered picture becomes a sequence | major | M | ae-content 5 |
| shell-9 | BAE cannot start or restart: nothing appears | major | S | distribution 4.7, gpu-13 |
| shell-10 | The update box offers the authors' official version in place of this port | major | S | distribution 1.3 |
| shell-11 | KDE takes Ctrl+Alt+T and Alt+` for itself | major | S | windowing-8, ui-18 |
| shell-12 | A project opened from outside can stay unseen behind other windows | minor | S | windowing section 4 |
| shell-13 | The Tab key leaves a question box and lands in the menu bar | minor | S | new |
| shell-14 | A maximised window comes back unmaximised on X11 | minor | S | windowing-7 |
| shell-15 | Restart and safe mode fail after the package was updated | minor | S | new |
| shell-16 | Kept frames cannot be copied; pictures on the clipboard are fragile | minor | M | ui-9 |
| shell-17 | Preview, caching and scripts stand still while a native Wayland window is not shown | minor | M | gpu-8 |
| shell-18 | HDR preview has no effect | minor | L | gpu-2 |
| shell-19 | `.mogrt` and `.ffx` are not known to the desktop | minor | S | distribution 4.4, 4.5 |
| shell-20 | Show in Folder does not select the file | minor | S | ae-content 16, ui-24 |
| shell-21 | Fonts installed meanwhile appear only after a restart | minor | S | gpu-12, ui-22 |
| shell-22 | The Audio Hardware button does nothing | minor | S | ui-15 |
| shell-23 | The installer makes `Plug-ins`, the program reads `plugins` | minor | S | distribution 4.6 |
| shell-24 | Native Wayland: no app id, so a general icon and no grouping | minor | S | ui-10, distribution 4.3 |
| shell-25 | Small ones | cosmetic | S | |

### Order

1. **One step, one release:** shell-1, 2, 3, 4, 5. XWayland by default without 2 and 3 trades visible faults for a frozen-looking program
   and lost work.
2. Data: shell-7. Keys: shell-6.
3. shell-9, 10 (before the package goes out), 8, 11.
4. The rest.

---

## 1. Major

### shell-1 Native Wayland by default: panels cannot be docked, dropped files are refused, BAE cannot come to the front

Recipe: **windowing-1** (choice of the window system in a new `shell/window_system.rs`, override `BAE_DISPLAY`, preference, X11 first).
What was seen here, independently:

| | native Wayland | through XWayland |
| --- | --- | --- |
| Dock a panel by dragging its tab | never; every drag tears it off (run: Weston, KWin) | 4 of 5 tries; once the release got lost, that is shell-4 (run: KWin); always on plain X11 (run) |
| File from another program | refused, the source reports failure (run: KWin, a GTK 3 Wayland window as source) | 4 of 4 to the panel under the mouse (run: KWin) |
| Place of an undocked panel | not kept, the program may neither ask nor set it (read) | kept (run) |
| Desktop at 150 % | sharp | sharp, right size: 2160x1350 pixels for 1440x900 (run: KWin set as Plasma 6 does it) |
| Ctrl+\ (maximise and back) | not tried | works, three times in a row (run: KWin) |

Places: `apps/bae/src/shell/mod.rs:545` (event loop without a choice), `WINIT/platform_impl/linux/mod.rs:736-767` (Wayland as soon as
`WAYLAND_DISPLAY` is not empty), `WINIT/platform_impl/linux/wayland/window/mod.rs:263` (no places), `:629` (no coming to the front). winit's
`x11` and `wayland` features reach the program only through the default features of `accesskit_winit`; `Cargo.toml:142` and
`crates/bae-shell/Cargo.toml:68` name neither. `egui-winit` does not get them, so its `with_app_id` and window types
do nothing: use winit's own traits.

Two details for the choice:
- KWin 6.4 runs XWayland at the scale of the monitor with the highest scale, and tells programs through `Xft.dpi` (read:
  `kwin src/workspace.cpp:439-452`, `plasma-workspace kcms/fonts/fontinit.cpp`, v6.4.0). winit takes that value
  (`WINIT/platform_impl/linux/x11/util/randr.rs:41-53`). `WINIT_X11_SCALE_FACTOR` overrides it, for a user whose size is wrong.
- `builder.build()` works only once per process, also after a failure (`WINIT/event_loop.rs:118-120`). Ask the X server first
  (`x11rb::connect(None).is_ok()`), then build.

If somebody chooses native Wayland all the same, `floating::enabled` (`shell/floating.rs:86`) should answer no there unless
`BAE_NATIVE_FLOATING=1`: then panels undock and dock inside the main window (run: `BAE_NATIVE_FLOATING=0` on Weston shows the zones and docks). The
test at `floating.rs:95` checks `as_preferred` only and stays.

**Test.** `windowing.md`, appendix A: with `BAE_DISPLAY=x11` drag the tab "Effect Controls" onto the Composition panel, slowly, with
0.1 s between steps; the blue zone must show and the panel must dock. Same with `wayland`.

### shell-2 Through XWayland, KDE's file dialogs fall behind BAE, and BAE then looks frozen (new)

**run (KWin, BAE through XWayland, KDE's dialog as the Wayland program it is on a Wayland desktop):** Ctrl+O shows the dialog in front. One
click into BAE's window: the dialog is gone, BAE is the active window, and nothing in it reacts (Ctrl+N opened nothing). The dialog
is still open behind it; only the task bar or Alt+Tab bring it back. With BAE as a native Wayland program the same click leaves the
dialog in front (run). So does a pure X11 desktop, where the dialog says `WM_TRANSIENT_FOR` = BAE's window (run: `xprop`).

This concerns every file dialog: Open, Save As, Import, Replace Footage, output files, folders, skins.

**Why.** `rfd` hands the portal BAE's window as `x11:<number>` (`REG/rfd-0.18.0/src/backend/xdg_desktop_portal.rs:36`). KDE's portal passes that to
`KWindowSystem::setMainWindow` with a window number, which needs a "foreign window", and Qt has none on Wayland; the source says so
in a comment (read: `xdg-desktop-portal-kde src/utils.cpp:32-40`, `kwindowsystem src/kwindowsystem.cpp:87-96`; the same in 6.4, 6.5 and in
the development state of today). KWin offers no protocol that ties an X11 window to a Wayland one (read: the list of protocols in
`src/wayland/CMakeLists.txt`, v6.4.0 and today). And BAE waits on its main thread: `pick_file()` and the like block
(`shell/dialogs.rs:80-107`, `:365-410`).

**macOS and Windows**: the dialog is a sheet or an owned, modal window (`dialogs.rs:198` even repairs a case where the owner stays without input).

**Do.** KDE's own `kdialog` (part of CachyOS' KDE installation; make the package depend on it) shows the same dialogs and can be an X11
program that belongs to our window. **run:** `QT_QPA_PLATFORM=xcb kdialog --attach <window>` over BAE in KWin: `WM_TRANSIENT_FOR` = BAE's window,
state modal; after a click into BAE it stays in front.

1. New file `apps/bae/src/shell/file_dialog.rs` with a `FileDialog` that has the methods BAE uses of rfd's: `new`, `set_parent`, `set_title`,
   `add_filter`, `set_directory`, `set_file_name`, `pick_file`, `pick_files`, `pick_folder`, `save_file`. On macOS and Windows it is `pub use rfd::FileDialog`.
   On Linux it keeps the values and decides at the end:
   - kdialog, when the parent's raw handle is `RawWindowHandle::Xlib` **and** `WAYLAND_DISPLAY` is not empty **and** `XDG_CURRENT_DESKTOP`
     contains `KDE` **and** the program is there;
   - else rfd as today (native Wayland and real X11 sessions are fine).
2. Use it in all places that make a dialog: `shell/dialogs.rs:69` (`Native::files`, used by Open, Save As and `NativePicker`),
   `shell/mod.rs:3160`, `:3177`, `:3231`, `:3252`, `:3276`, and `cep.rs:1279` once that is compiled on Linux.
3. The calls (read: `kdialog src/kdialog.cpp`, v25.04):

   ```
   QT_QPA_PLATFORM=xcb kdialog --attach <window id> --title <title> …
     … --multiple --separate-output --getopenfilename <folder>/  "<filters>"
     … --getsavefilename <folder>/<name>  "<filters>"
     … --getexistingdirectory <folder>
   ```
   - filters are Qt's, joined with `|`: `All Acceptable Files (*.bae *.baez *.aep)|After Effects Project (.aep) (*.aep)`. KDE takes the text up to the
     last bracket as the name. (`*.aep|After Effects Project`, the old way round, shows only the pattern: run.)
   - end 0: one path per line on standard output. End 1: cancelled. Anything else, or it cannot be started: use rfd.
   - it asks itself before a file is replaced (run). It does not say which type was chosen; rfd does not either.
4. Keep the last folder per kind of dialog in BAE and pass it (not checked whether kdialog remembers one).

**Edge cases.** Undocked panels: attach to the window that has the focus, else the main one. BAE's window is ended while the dialog is open: end the
child too (`PR_SET_PDEATHSIG` in the child, or remember its number). A name with a line break cannot be told apart: accept only paths that exist
(open) or whose folder exists (save). Files in capitals (`CLIP.MP4`) are shown, KDE compares without case (read: `kio
src/core/kcoredirlister.cpp:2349`, v6.14.0). GNOME and others: rfd as today, not checked whether their dialogs have the same fault.

**Not a way out:** keeping BAE's window "below" while the dialog is open would push it behind every other program too. Raising the dialog from BAE is not
possible, it is another program's Wayland window.

**Test.** Section 5, with `portals.sh`: Ctrl+O, click into BAE beside the dialog, picture: the dialog must still be there. Then Cancel; Open a file; Save
As over an existing file (asked once). Unit tests: the filter text from BAE's lists; the choice as a pure function (handle, session, desktop,
program there); reading the answer (several lines, umlauts, empty, end 1).

### shell-3 Log-out, shutdown and `kill` lose unsaved work without a question (new)

**run:** `Film.aep` opened, a solid added ("Film (converted) *"), then `kill -TERM`: BAE ends at once (143). No recovery copy, no report. The next
start shows Home and says nothing; the work is gone. (`session-running`, `bae-gui.pid` and `bae-gui.sock` stay behind; the next start copes.)

**run:** the same, but the X server is taken away: winit panics, BAE's panic hook writes `BAE Auto-Save/Film.aep crash recovery.bae`, and the next
start offers it in Crash Repair Options. So everything needed is there, only not for a signal.

**What KDE does at log-out** (read: `kwin src/sm.cpp:422-465` in v6.4.0, the same in 6.5, 6.6 and today; `plasma-workspace
startkde/plasma-shutdown/shutdown.cpp`):
1. ksmserver asks X11 programs that take part in the X session protocol (XSMP). winit and BAE do not.
2. KWin asks every **native Wayland** window to close and waits for them; the user can cancel. BAE as a native window then shows "Save
   changes?" (run: a close request from KWin). Windows from XWayland are not asked.
3. The session's services are stopped, then the computer goes down.

So with XWayland by default nobody asks any more, and BAE ends by the loss of the X server (copy kept) or by SIGTERM (nothing kept).
Which comes first on a real Plasma was not tried. The auto-save copy of some minutes ago is what remains.

**macOS and Windows**: on macOS the system asks the program first (`shell/mac_quit.rs`). On Windows no code for the end of the session was found
(search for `ENDSESSION` in BAE and in winit), so there it depends on what the system does with a program that does not answer.

**Do (S).** `bae_platform::crash::report_fatal(message)` already does "the emergency saves and the report the next launch finds them by"
for an end that is no panic, and `run_emergency_saves` says it is meant for "an OS shutdown request" (`crates/bae-platform/src/crash.rs:185-197`, `:251-255`).
1. `crates/bae-platform/src/process.rs`, Unix: `on_end_request(f)`. Block SIGTERM, SIGHUP and SIGINT with `pthread_sigmask` as the first
   thing in `main`, before any other thread is made, and wait for them in one thread with `sigwait`. (Not a signal handler: nothing may be locked or
   allocated in one.) Children must not inherit the mask; Rust's `Command` clears it (memory, test it: `kill` must still end `bae-aex-runner` and `ffmpeg`).
2. The thread sends `UserEvent::SessionEnds` to the event loop. There: if the project has unsaved changes, `report_fatal("the session ended")`, then quit
   without a question the way `ids::QUIT` does after "Don't Save".
3. If the main thread does not answer within 3 s (a dialog is open, a script runs), the waiting thread calls `report_fatal` itself, removes the marker, socket and
   pid file, and ends the process. `emergency.rs` was made for being called from any thread (a snapshot in a slot, `try_lock`).
   It does not know whether the project was saved: put `unsaved: bool` into `Pending` (`apps/bae/src/emergency.rs:89`), so that a saved project leaves no copy.
4. The next start says "We detected a crash in your last session". Better, with its Chinese text: "BAE was closed by the system before your changes were
   saved. A copy of your project was saved at …". `PreviousCrash` has a field `card` for such a second reason (`emergency.rs:40-44`); add one.

**Later (M):** be asked at log-out like other programs: XSMP through `libSM.so.6` and `libICE.so.6`, opened at run time like the other X libraries. `SESSION_MANAGER`
is set in a Wayland session too (read: `ksmserver/server.cpp:592`, v6.4.0). On "save yourself, with interaction" bring the window forward, show the existing question, answer with
"cancel" or "done".

**Edge cases.** Render queue running: ending is right, the unfinished file goes the way Cancel does. Several signals: the first counts. Terminal
closed (SIGHUP) the same. SIGTERM while a file is being saved: let the save finish first (3 s, then the copy).

**Test (no desktop needed, 2 min).** Open an `.aep`, Ctrl+Y, Return, `kill -TERM $(pid)`: a file `… crash recovery.bae` in `BAE Auto-Save` beside
the project, end below 4 s; the next start offers it and it holds the solid. The same after Save: no copy, no box. The same while a file
dialog is open. `BAE_DEBUG_STAND_STILL` for a main thread that does not answer. Log-out itself only on a real Plasma.

### shell-4 Undocked panels vanish behind the main window; drags between windows are lost

Recipes: **windowing-2** (pointer) and **windowing-4** (belongs to the main window). Seen here as well, on X11 and KWin:
- one click into the main window puts the undocked panel behind it (run, X11, KWin native and XWayland);
- after `XSetTransientForHint(panel, main)` from outside it stays in front (run, KWin). `xprop -set WM_TRANSIENT_FOR` does not work for this, it writes
  the wrong type;
- `XQueryPointer` follows place and button of a drag that began in BAE also outside its windows, over Wayland windows and over the empty desktop, and
  sees the release (run, KWin). So it repairs docking, panels that stick to the pointer and drags between windows. During a drag that began in **another** program it stands
  still until the release (run), so it does not repair the highlight while a file is held over BAE.

Places: `shell/floating.rs:570` (owner only on Windows), `:671` (`os_pointer` is `None`), `shell/mod.rs:4709` and `:5388` (use it),
`crates/bae-ui/src/dock/native_drag.rs:251-275`.

A second thought on the window type: windowing-4 wants `UTILITY`. With type NORMAL plus `WM_TRANSIENT_FOR` the panel also stays in front, keeps its asked
place and is minimised with its owner (run for the first; read for the others: `kwin src/x11window.cpp:667`, `:1314`). Both work on KWin 6.4;
only UTILITY keeps it out of the task bar and Alt+Tab without further properties.

### shell-5 Long lists and right-click menus open nothing in undocked panels

Recipe: **windowing-3**. The blending mode list in an undocked Timeline of 200 and of 460 pixels height opens nothing (run); docked it is
drawn (read). Short menus are drawn (run: panel menu, magnification, resolution).

The change is one condition: `crates/bae-ui/src/native_menu.rs:300-311`, `instead_of_popup`: draw unless this shell shows system menus. The flag is there (`everywhere_id`,
`:381-388`) and is set only on macOS and Windows (`shell/mod.rs:1489-1491`). All callers draw inside `scroll_within_window` (`:238`; followed up in
windowing-3), so a long list scrolls. The tests at `native_menu.rs:630-836` call `instead_of_popup` without the flag, except the one that sets it at 665: they need it from then on.
Also correct the comment in `shell/native_menus.rs:13`, which says no other system has panels in windows of their own.

**Test.** Undock the Timeline, make it 200 high, F4, click a blending mode: a scrolling list; choose "Multiply" with the wheel and a click.

### shell-6 Ctrl+V after copying layers does nothing when the clipboard holds no text

Same as **ui-3**. run: Ctrl+C, Ctrl+V of a layer with an empty clipboard does nothing; Edit > Paste works; with any text on the clipboard Ctrl+V
works. On a fresh session or after copying a picture this is the normal case.

**Why (read).** `egui-winit` looks for text and drops the key press when there is none (`REG/egui-winit-0.36.2/src/lib.rs:1027-1035`). BAE repairs that with
`win_keys::restore_paste` (`shell/win_keys.rs:181-191`), which is compiled for Windows only. macOS has the shortcut in its menu.

**Do.** Turn the condition into "not macOS" at `shell/mod.rs:70` (module), `:3604` and `:6086` (argument), `:6078` (`typing` of the main window), `:5558` (parameter),
`:5602` (`restore_paste`). Leave `:5580-5589` (`clipboard::busy`, Illustrator's late data) and `:5616` ff. (AltGr of Windows) as they are. In `win_keys.rs` the hook for F10
stays Windows only; mark it so, or move `pastes` and `restore_paste` into a file of their own. `Float::typing` is set on every system already
(`shell/mod.rs:4952`). `reads` must then use `win_keys::pastes` on Linux as well (`:5576-5581`), which also brings Shift+Insert.

**Edge cases.** In a text field with an empty clipboard nothing is pasted (that is what `typing` is for); a held key pastes once.
**Test.** The test at `win_keys.rs:198` runs on every system already. Live, on a fresh virtual screen, where the clipboard is empty: Ctrl+N, Return, Ctrl+Y, Return, Ctrl+C, Ctrl+V: two
layers. Then `printf x | xclip -selection clipboard`, the same: one more layer, not two. Then Ctrl+V in a text field: `x`.

### shell-7 Save As can replace another project without a question, and asks twice for `.aep`

**run (KDE's dialog, its box "Automatically select filename extension" off):** Save As, name `Film v3`, while another project `Film v3.bae` is there. No
question from anybody; the other project was replaced (checksum changed). With the box on (KDE's default) KDE adds the extension first and then asks (read: `kio
src/filewidgets/kfilewidget.cpp:781`, `:836`, v6.14.0). **run:**
saving over an existing `.aep`: KDE asks, then BAE asks again.

**Why (read).** The desktop asks about the name it returns. BAE adds the extension afterwards (`apps/bae/src/files.rs:1027`, `with_project_extension`) and asks only for `.aep` files
(`:1035-1042`) and old `.bae` folders (`:1053-1073`); an existing `.bae` file is written over (`:1082-1089`). For the double question:
`save_dialog_confirms_replace` is false on Linux (`shell/dialogs.rs:158`).
The same hole: `save_a_copy` (`files.rs:1140-1173`) refuses to replace a project but does not look at a `.bae` file; `NativePicker::save` adds the extension after
the question for frames, presets, reports, skins and the like (`dialogs.rs:394-410`, `crates/bae-actions/src/files.rs:42`).

**macOS and Windows** add the extension inside the dialog, before the system's question.

**Do.** In `save_picked_as` keep what the dialog gave (`given`) and compare: `renamed = with_project_extension(given) != given`.
1. `renamed` and `path` is a file and not the open project: `confirm_replace`, on every system (no dialog can have asked about that name).
2. `save_dialog_confirms_replace` is true on Linux (KDE, kdialog, GNOME and zenity with rfd's `--confirm-overwrite` all ask), and is used as
   `native_confirmed && !renamed` for `.aep` and folders.
3. `save_a_copy`: `renamed && path.exists()` gives the existing "already exists. Choose another name." box.
4. `NativePicker::save`: when `with_extension` changed the name and that file exists, open the dialog again with the full name; the desktop then asks.

**Edge cases.** The open project's own file under the short name: no question. A name with dots (`take 1.2`) gets `.bae` after it (is so already). Upper case
`.BAE` is turned into `.bae`: that is `renamed` too, right on Linux, where both can exist.
**Test.** Unit tests beside `acceptance/files_flow.rs:1398` with a picker that returns a name without extension while the file exists: asked once; `.aep` with a
confirming dialog: not asked. Live: section 5 with KDE's box off (`Alt+X` in the dialog).

### shell-8 Import has no options; one numbered picture becomes a sequence

Same as **ae-content 5**. run: choosing `shot_0002.png` through KDE's dialog imports the whole row `shot_[0001-0003].png`. There is no way to take one picture, to import alphabetically, a
Photoshop file as a composition, or to have a composition made.

Places: Linux has no `import` of its own (`shell/dialogs.rs:344-354` is macOS and Windows), so the default of `FilePicker::import` counts:
`sequences: true` (`crates/bae-actions/src/files.rs:80-88`). `chosen_mode` (`crates/bae-ui-motion/src/import.rs:397-405`) makes a sequence of it. The rules AE follows are written down
in `shell/import_options.rs` (`in_series`, `sequence_check`, `is_layered`), compiled for macOS, Windows and tests only (`shell/mod.rs:36`).

**Do.**
1. (S) `import` for Linux: `sequences: import_options::in_series(first)` when one file is chosen, false for several; the filters of `acceptable_extensions` plus "All Files".
2. (M) A box of BAE's own after the dialog, shown when there is something to choose: one still picture ("PNG Sequence", ticked by the rule; "Force alphabetical order") or a layered
   Photoshop file ("Import As"), and "Create Composition". The portal could show such fields inside KDE's dialog ("choices": KDE 6.4 has them, read:
   `xdg-desktop-portal-kde src/filechooser.cpp`), but rfd 0.18 does not pass them on and kdialog (shell-2) has none. A box of BAE's own is one way for all desktops.

**Test.** `tests.md` 6.5 (`fake_portal.py`) or section 5: `shot_0002.png` with neighbours, `IMG_1234.jpg` without, two pictures, a `.psd`.

### shell-9 BAE cannot start or restart: nothing appears

run: Ctrl+O and Ctrl+Shift+S without session bus, portal and zenity do nothing, no message. read: BAE's last words are shown with
`rfd::MessageDialog`, and on Linux rfd shows message boxes only through `zenity` (`REG/rfd-0.18.0/src/backend/xdg_desktop_portal.rs:292-343`), which CachyOS'
KDE installation does not bring (its list has `kdialog`, no `zenity`). Four places, two of them without any box:

| Place | When | Today |
| --- | --- | --- |
| `shell/mod.rs:523-534` | BAE runs already and does not answer | text on the terminal |
| `shell/mod.rs:551-561` | no window can be opened | text on the terminal |
| `shell/mod.rs:1007-1014` | restart or safe mode failed | zenity |
| `shell/mod.rs:1029-1036` | no graphics card; a crash of the card; what was saved | zenity |

**Do.** One function `bae_platform::tell(title, text)` for Linux: `kdialog --title T --error TEXT` (`--sorry` for smaller matters), else `zenity --error --no-markup`, else
`notify-send`, always also on standard error. Use it at the four places. The text for a missing driver should name the package: `vulkan-radeon`, `vulkan-intel`,
`nvidia-utils` (memory). Wait for the box to be closed; do not pass it the parent window, there is none.
For file dialogs: when rfd finds neither portal nor zenity it answers like Cancel. Ask first whether `org.freedesktop.portal.Desktop` can be reached (zbus is in the lock file through
rfd), and say "No file dialog is available. Install xdg-desktop-portal-kde." The package depends on it (`distribution.md` 2.1).

**Test (not tried yet).** A `kdialog` script in `PATH` that writes its arguments to a file, then: `VK_DRIVER_FILES=/nonexistent bae`; `DISPLAY=:99 WAYLAND_DISPLAY= bae`; a running BAE stopped with
`kill -STOP` and a second start.

### shell-10 The update box offers the authors' official version in place of this port

Recipe: **distribution 1.3** (constant `SELF_UPDATE`, all places). read: `shell/mod.rs:577-592` starts the updater for every run with a home folder; it looks 40 s after the start and every six
hours (`apps/bae/src/updates.rs:32-33`). A copy it cannot replace by itself (`crates/bae-update/src/place.rs:36-74`, `own.rs:47-53`) is told of the new version all the same (`updates.rs:342-346`, `:376-384`), and the
version offered is upstream's, which has no Linux build.

### shell-11 KDE takes Ctrl+Alt+T and Alt+` for itself

Same as **windowing-8** (which adds Alt+Shift+`), weight "major" here because the owner asked for After Effects' keys and Enable Time Remapping is a daily one: instead of it
a terminal opens. read: `konsole desktop/org.kde.konsole.desktop:11` (v25.04), `kwin src/tabbox/tabbox.cpp:346` (v6.4.0), against `crates/bae-catalog/src/keys.rs:439`, `:362`. Checked
as well: Meta combinations, Alt+F3, Alt+F4, Ctrl+F1 to F4, F7, F9, F10 of KWin, Spectacle, KRunner, Klipper, the keyboard layout switch: no other clash with BAE's list.
CachyOS' own KDE settings: no `kglobalshortcutsrc` at the usual places of its repository (404); the package itself was not opened.

**Do.** The program cannot take a key KDE has. At the first start on KDE one notice names the keys, with a button that opens System Settings > Shortcuts
(`systemsettings kcm_keys`), and the README says it. Change nothing in KDE's settings without the owner's yes. Both commands stay reachable: Layer > Time > Enable Time
Remapping, and a second shortcut can be set in BAE's shortcut editor.

---

## 2. Minor

### shell-12 A project opened from outside can stay unseen behind other windows

run (KWin 5.27, BAE through XWayland, project handed over by a second start):

| In front before | After |
| --- | --- |
| a Wayland program (weston-terminal) | BAE comes to the front with its question |
| an X11 program (xev) used after BAE | BAE stays behind and only "demands attention" (task bar) |

read, why: winit asks with source 1, "a program" (`WINIT/platform_impl/linux/x11/window.rs:1757-1793`). KWin then compares the last use of both windows, and Wayland windows have none, so
they always lose (`kwin src/x11window.cpp:4691-4773`, `src/netinfo.cpp:157-175`, v6.4.0). With source 2, "a tool", it always obeys (run: the same request with source 2 brought BAE forward).
Dolphin is a Wayland program, so on Plasma this mostly works; it fails with a browser or a chat program that runs through XWayland. On native Wayland the window never comes
(`WINIT/platform_impl/linux/wayland/window/mod.rs:629`).

**Do.** In `dialogs::to_front` (`shell/dialogs.rs:239-246`), X11 only, with the connection of `x11.rs` (windowing-2): a client message `_NET_ACTIVE_WINDOW`, data
`[2, 0, 0, 0, 0]`, to the root window. Only here, where the user has just asked for the file; not for plug-ins. Native Wayland: pass `XDG_ACTIVATION_TOKEN` along with the paths
(`crates/bae-platform/src/single_instance.rs:137`; a first entry that cannot be a path) and `xdg_activation_v1.activate`, see `windowing.md` section 4.
**Test.** Section 5: `xev` in front, second start with a file, `xprop -root _NET_ACTIVE_WINDOW`.

### shell-13 The Tab key leaves a question box and lands in the menu bar

run (KWin, native and XWayland): "Save changes?" is open, Tab, Return: the File menu opens; the question is not answered. After Effects moves between the buttons.
read: the drawn menu bar is what gets the focus. Its titles are made with `Sense::click()` (`crates/bae-ui/src/menu_bar.rs:301-305`), which can have the keyboard focus. macOS and Windows
have system menus and never see this.

**Do.** Titles that cannot be focused: `Sense::CLICK` without `FOCUSABLE` (egui 0.36 has them as flags; check that hovering and opening stay). Alt and F10 open menus by another way. While a question is open the
menu bar should not take clicks either.
**Test.** Unit test with `egui::Context`: a question box and the bar, three times Tab, `focused()` is never a title. Live: `xdotool key Tab Return`.

### shell-14 A maximised window comes back unmaximised on X11

**windowing-7**, tried there; not repeated here. It becomes visible to everyone with shell-1. Places: `shell/window_state.rs:60-108`, `shell/mod.rs:1324-1348`.

### shell-15 Restart and safe mode fail after the package was updated

read, not run. `pacman` replaces `/usr/bin/bae` while BAE runs. `std::env::current_exe()` then gives `/usr/bin/bae (deleted)`, and "Start in Safe Mode", "Restart" and the restart after an update
(`shell/mod.rs:981`, `:997`) cannot start it: the user reads "No such file". **Do:** remember `current_exe()` at the very start of `main` in a `OnceLock` and use that everywhere a program of ours is started; if the
remembered path is gone, the name in `PATH`. The process for BAE's own native plug-ins is started the same way (`crates/bae-plugin/src/native/runner.rs:57-59`): use the same function there. The `.aex` runner is
looked up beside the program (`crates/bae-aex/src/lib.rs:204`, `:221`) and is still found.
**Test.** Copy the program, start it, `mv` a new copy over it, choose Restart.

### shell-16 Kept frames cannot be copied; pictures on the clipboard are fragile

Same as **ui-9**. Places: `crates/bae-ui-motion/src/frames.rs:187-195`, `crates/bae-platform/src/clipboard.rs:156` and the stubs at `:844-883`. arboard is built with pictures but without
`wayland-data-control` (`crates/bae-ui-motion/Cargo.toml:59`), so on native Wayland it uses the X11 clipboard, which KWin connects only while an XWayland window is active
(read: `kwin src/xwayland/clipboard.cpp`). With shell-1 that is the normal case and works. What is left: on X11 the owner of a picture must live on, so keep one `arboard::Clipboard` for as long
as the program runs, and give a true message when it fails.

### shell-17 Preview, caching and scripts stand still while a native Wayland window is not shown

Recipe: **gpu-8** (`about_to_wait`). Places: `shell/mod.rs:4604-4640` (`is_hidden` relies on `is_minimized`, which Wayland does not tell). Minimised, on another virtual desktop or behind
the lock screen KWin sends no frame callbacks (read: `kwin src/scene/windowitem.cpp:153-183`); merely covered windows get them. Gone with shell-1: X11 tells the minimised state.

### shell-18 HDR preview has no effect

See **gpu-2**. Through XWayland there is no HDR; on native Wayland the preference changes nothing useful and the present surface even shows other dark tones. Until HDR is done, hide the
preference on Linux or say so beside it.

### shell-19 `.mogrt` and `.ffx` are not known to the desktop

Recipes: **distribution 2.6, 4.4, 4.5**. `assets/linux/io.github.felixdad.bae.xml` and `.desktop` know `.bae .baez .aep .aet .aepx`. BAE opens `.mogrt` itself (`shell/dialogs.rs:95`). `bae x.ffx` says "is not a BAE
project" (run in `distribution.md` 4.4); handed over to a running BAE it goes to Import File (`shell/mod.rs:5866-5884`). **Do:** both types in the two files; in `open_paths_invocation` sort `.ffx` out and apply it to the
selected layers as Animation > Apply Animation Preset does (`import::drop_presets`, `crates/bae-ui-motion/src/import.rs:52`, does that for dropped files), and without a selection say what AE
says.

### shell-20 Show in Folder does not select the file

`crates/bae-platform/src/lib.rs:166-192` opens the folder with `xdg-open`. **Do:** D-Bus `org.freedesktop.FileManager1.ShowItems(["file:///…"], "")` on the session bus (Dolphin answers it), else as now.
Percent-encode the path as bytes. **Test:** a small D-Bus service with that name that prints what it is asked.

### shell-21 Fonts installed meanwhile appear only after a restart

Recipe: **gpu-12**. `shell/font_changes.rs` is macOS and Windows only (`shell/mod.rs:33`, `:605-623`). `notify` 8.2.2 is in the lock file: watch `~/.local/share/fonts`, `~/.fonts` and the folders fontconfig names, wait 1 s
after the last change, then the same call as the other systems.

### shell-22 The Audio Hardware button does nothing

`shell/mod.rs:3096-3104`: the request is handled on macOS and Windows only. **Do:** `systemsettings kcm_pulseaudio` (name from memory; the page is Sound), else `pavucontrol`, else a notice. See also ui-15 for
the "device class" list, which names Windows' systems.

### shell-23 The installer makes `Plug-ins`, the program reads `plugins`

`assets/linux/install.sh:25`, `:31` and `xtask/src/dist.rs:507` make `Plug-ins`; `crates/bae-platform/src/dirs.rs:317-329` reads `plugins`. Linux tells the two apart. See distribution 4.6: read both.

### shell-24 Native Wayland: no app id, so a general icon and no grouping

Recipes: **ui-10, distribution 4.3**. run: `WAYLAND_DEBUG=client` shows no `set_app_id`. Through XWayland it is right already: class `bae` (run) matches `StartupWMClass=bae`. If the class is changed to
`io.github.felixdad.bae` for Wayland, change `StartupWMClass` with it: `with_name` sets both (`WINIT/platform/wayland.rs:108`, `platform/x11.rs:159`), in `shell/mod.rs:1324` and `shell/floating.rs:538`.

---

## 3. Cosmetic (shell-25)

- Preference "use the system colour picker" does nothing (`shell/system_color.rs:11-23` is a stub): hide it (ui-26 has the way to a real one).
- Preferences > File Association is hidden on Linux (`apps/bae/src/file_association.rs:95-119`): `distribution.md` 4.9.
- Native Wayland: the windows stay on the screen for the about 2.25 s that quitting takes, because Wayland ignores `set_visible(false)` (`shell/mod.rs:4385-4400`). Gone with shell-1.
- Double-click time is fixed at 0.5 s (`shell/mod.rs:5800-5819`). KDE's value: `~/.config/kdeglobals`, `[KDE] DoubleClickInterval`, 400 ms if not set (memory).
- "Maximize on Main Monitor" (Ctrl+Alt+\\) needs the primary monitor, which Wayland does not tell (`shell/mod.rs:1741-1755`). Gone with shell-1.

---

## 4. Works already

**run**
- Start on Weston, KWin, Xvfb and through XWayland, also with the desktop at 150 %; drawn menus, dialogs, Home, Ctrl+N, Ctrl+Y, Ctrl+C, Ctrl+I, Ctrl+Q, Ctrl+Shift+S, Ctrl+\\.
- Ctrl+Q with unsaved work: Save, Don't Save, Cancel; a clean end after about 2.25 s. The window's close request asks as well (native Wayland).
- Crash (`BAE_DEBUG_PANIC=ui`, or the X server goes away): report, recovery copy, Crash Repair Options at the next start.
- KDE's file dialogs: right owner on native Wayland and on a real X11 desktop; `.aep` opens as "Film (converted)"; typing `.aep` in Save As writes a real `.aep`.
- A second start with a file gives it to the running BAE within 0.3 to 0.6 s.
- Undock and dock, zones, remembered places: on X11 and through XWayland. Files dropped from a Wayland program through XWayland: into Project, Timeline and picture.
- Icon and window class on X11. The panel's own menus in small undocked windows.

**read**
- Ctrl, numpad and F keys, Caps Lock; text on the clipboard; the lock of the single instance; size and place of the window (maximised: shell-14).
- No sleep during rendering (`systemd-inhibit`); exit watchdog; graphics card lost and found again; title bar light or dark; render queue in a thread of its own; BAE's own cursors at any
  scale; recent projects; full-screen preview (Preview panel); memory, disks and network disks; desktop entry and installer; file types of Save As in the order of the open project (bd1bcbb).

---

## 5. How it was tried: KDE's window manager and file dialogs without a screen

KWin in a virtual screen is described in `windowing.md`, appendix A. In addition, for the dialogs, the log-out and `kdialog`:

Packages (Ubuntu 24.04): `xdg-desktop-portal xdg-desktop-portal-kde kdialog qtwayland5` besides those of that appendix. **`qtwayland5` matters:** without it KDE's dialog program can only be an X11 program, and
the fault of shell-2 does not show.

```sh
R=/a/short/path/r; mkdir -p $R; chmod 700 $R        # sockets: the path must be short, or KDE's dialogs fail
export XDG_RUNTIME_DIR=$R XDG_CURRENT_DESKTOP=KDE DBUS_SESSION_BUS_ADDRESS=unix:path=$R/bus HOME=/some/empty/home
dbus-daemon --session --nofork --address=unix:path=$R/bus &                     # before KWin
# KWin as in windowing.md, --socket wl-kwin; its XWayland is :M
# portals.sh, the dialogs as they are on a Plasma Wayland desktop:
( unset DISPLAY; export WAYLAND_DISPLAY=wl-kwin QT_QPA_PLATFORM=wayland XDG_SESSION_TYPE=wayland
  /usr/lib/x86_64-linux-gnu/libexec/xdg-desktop-portal-kde & sleep 3; /usr/libexec/xdg-desktop-portal -v & )
WAYLAND_DISPLAY= DISPLAY=:M bae film.aep &         # through XWayland
xdotool key ctrl+o; sleep 5; xdotool mousemove X Y click 1; import -window root shot.png       # DISPLAY = the Xvfb
```

- kdialog on BAE's window: `DISPLAY=:M QT_QPA_PLATFORM=xcb kdialog --attach $((0x400002)) --getopenfilename DIR 'Pictures (*.png)'`; the number from `xprop -display :M -root _NET_CLIENT_LIST`.
- For the X11 case the same with `QT_QPA_PLATFORM=xcb`, `XDG_SESSION_TYPE=x11`, openbox instead of KWin.
- A close request as at log-out, with a KWin script: `workspace.clientList().forEach(w => w.closeWindow())` (6.x: `windowList()`) in a file, then
  `dbus-send --session --print-reply --dest=org.kde.KWin /Scripting org.kde.kwin.Scripting.loadScript string:FILE string:NAME` and `… /0 org.kde.kwin.Script.run`.
- Which window is active and in what order they lie: `xprop -display :M -root _NET_ACTIVE_WINDOW _NET_CLIENT_LIST_STACKING`.

Traps:
- `apt-get install --assume-no` installs all the same when nothing has to be asked; use `apt-get -s install` to look.
- `/usr/bin/kwin_wayland` does not start in the container because of its file capability; a copy does. After ending KWin wait 3 s and delete `wl-kwin` and `wl-kwin.lock` in the runtime folder.
- `xdotool windowclose` destroys the window instead of asking and makes BAE panic; it is no test of closing.
- In this container `kdialog` shows Qt's own dialog, not KDE's, because KDE's platform theme is not installed. The window, its owner and the question are the same mechanism.
- A debug BAE needs about 25 s until it answers and 3 GB of memory.

---

## 6. Differences to the other notes

- `windowing.md`, section 0, lists the price of XWayland. To be added: file dialogs without an owner (shell-2) and no question at log-out (shell-3).
- `windowing.md`, section 0: "a project opened from outside: the running BAE comes to the front". True when a Wayland program was in front, not when an X11 one was (shell-12).
- `ui.md` ui-23 (Save As asks twice) must not be repaired by simply trusting the desktop's question: then the case of shell-7 loses its last guard.
- `ae-content.md` 5 suggests the portal's own fields for Import; with shell-2 KDE's dialog no longer comes from the portal, so a box of BAE's own is the better way.

---

## 7. Not checked

- Plasma 6 itself, CachyOS itself, any real graphics card, several monitors, monitors with different scales, GNOME and other desktops, the real Dolphin.
- What ends BAE first at a real log-out, and how long it gets. Whether KDE's "Not responding" box appears while a dialog is open.
- kdialog 25 with KDE's own dialog inside and at 150 %; whether it remembers folders; `kdialog` under X11 needs `xcb-util-cursor` on Arch (memory).
- Input methods (fcitx5) through XWayland; keys of the lock screen; full contents of CachyOS' KDE settings.
- The change of Save As in bd1bcbb was read, not run. shell-15 was read, not run.
- Use of `LANG` for the language of the interface; the acceptance tests; `document/*`, `folders.rs`, `misplaced.rs`, `autosave*` beyond what is named above; in `bae-platform` the
  files `logging`, `stack`, `alias`, `registry`, `settings`, `plain_temp`, `curl`, `cli`, `time`; `shell/{redraws,project_read,aex_dialog,script_bindings,play_report}.rs`.
- Extension panels and the message loops of plug-ins belong to other areas. `invent.kde.org`, `codeberg.org` and `archlinux.org` are blocked here; KDE's source was read from its mirror on GitHub.

---

## 8. What this audit changed on the machine

Nothing in the tree. Packages installed in the container: `weston wl-clipboard xdg-desktop-portal xdg-desktop-portal-kde kwin-wayland kwin-wayland-backend-x11 kwin-wayland-backend-virtual xwayland
wayland-utils gir1.2-gtk-3.0 qtwayland5 kdialog` with what they need. Scripts and pictures of the runs are in the session's scratch folder (`shell-audit`), which does not last. All programs
started for it were stopped.
