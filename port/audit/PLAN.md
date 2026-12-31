# PLAN: from "it starts on Linux" to "it replaces After Effects on CachyOS"

Written on 31 December 2026 from the eight notes in this folder (`shell`, `ui`, `windowing`, `media`, `gpu`, `ae-content`,
`distribution`, `tests`). Line numbers are of commit 31c3e2f. `WINIT` = `winit-0.30.13/src`, `REG` = cargo's registry folder.
For this plan the source was opened, nothing was built, run or changed.

- The plan says what is true, who owns which file, in what order, and what counts as done. The long recipes and ready test
  programs stay in the notes; every entry is named by its number there (`gpu-1`, `shell-2`).
- How the numbers lead to the notes: `ae-content-N` is section N of `ae-content.md`. `distribution-N` is counted otherwise than `distribution.md`:
  1 = 4.2 and 1.3 (updater), 2 = 4.1 (`market/`), 3 = 4.3 (app id), 4 = 4.7 (nothing appears), 5 = 4.4 (files at the start), 6 = 4.5 (file types, icons), 7 = 4.6 (`Plug-ins`), 8 to 13 = 4.8 to 4.13.
- The rules for working on this machine are in `/home/user/port/BRIEF.md`. They are not repeated here.
- If `plasma6.md` (the trial on a real Plasma 6) appears in this folder, it is right where it differs from the notes: they were
  made with KWin 5.27 or by reading.
- Running Windows plug-ins (`.aex`) is left out. Nobody works on it now: it waits for the owner's yes (`/home/user/port/README.md`). See section 5.

Contents: 1 In short. 2 What was checked and corrected. 3 Files several people need. 4 The ten packages. 5 Blind spots.
6 Order, merging, release. 7 The owner's computer. 8 Decisions. 9 Left out. 10 Git.

---

## 1. In short

1. **`window` and `session` go out together or not at all.** Going through XWayland repairs docking, dropping files, window places and
   coming to the front in one step. It also brings two faults everybody would meet: KDE's file dialogs fall behind the program, which then looks
   frozen (shell-2), and at log-out nobody asks about unsaved work any more (shell-3).
2. **There is one blocker, gpu-1.** On a graphics card without Resizable BAR the program can crash at its start while other
   programs use the card, and a large picture can end a render.
3. **On git** (section 10): everything is saved to the private repository every five minutes, finished or not, and GitHub's front page shows the port.
4. All blocker and major entries were opened in the source. None had to be dropped. Eleven contradictions between the notes are settled in
   section 2, and section 5 lists what fell between the areas.
5. What nobody can settle on this machine: real graphics cards, sound devices, a pen, two screens. Section 7 has a list of ten minutes for the owner's
   computer and a command that collects the facts.

## 2. What was checked, and what is corrected

Opened at the cited lines and found right: gpu-1 to gpu-7, shell-1 to shell-11, ui-1 to ui-6, windowing-1 to windowing-4, media-1 to media-4,
ae-content-1 to ae-content-5 and ae-content-7, distribution-1 to distribution-4, tests-1 to tests-4. The parts that lie in KDE's own source (KWin, the portal,
kdialog) were not opened again: they are the auditors' reading or their trials.

| Notes | They say | Settled, and why |
| --- | --- | --- |
| gpu-5, media-3 | size of the card = sum of the DEVICE_LOCAL heaps, or the largest one | **The sum.** `sold_as` (`crates/bae-gpu/src/level.rs`) forgives 5 %. As far as I know AMD's driver, a 4 GB card without Resizable BAR shows 3.75 GB as its largest heap: 6 % less, so it would fall to the lowest level. NVIDIA's extra 246 MB never reach the next step (4, 8, 12, 24 GB). For use and budget (gpu-6) leave the small window out |
| ui-13, windowing-5 | ask X11 for the pointer during a drag, or take the place from the drag's own messages | **windowing-5.** During a drag from a Wayland program XWayland's pointer stands still (tried) |
| shell.md, windowing-5 | dropped files land in the right place, or the wrong panel lights up | Both are true: it lands right because KWin hands the pointer back at the drop. While dragging, the wrong panel lights up |
| ui-2 and ae-content-7, windowing-5 | build Wayland's own file drops first, or repair X11's | X11's first: that is what everybody gets |
| ae-content-5, shell-8 | import options inside KDE's dialog, or in a box of BAE's own | **Own box.** `kdialog` (shell-2) has no such fields |
| ui-23, shell-7 | "the system's dialog has asked already" is simply true on Linux | Only when the name was not changed afterwards. Without shell-7, ui-23 would replace a project without any question |
| ae-content-8, ui-21 | `Folder.appData`, `commonFiles`: `~/.local/share/bae/Common`, or `/usr/share` | The first: scripts write there |
| ae-content-15, distribution-7 | read `Plug-ins` too, or create `plugins` | The program reads both names. The package creates neither. `plugin_dirs()` (`crates/bae-platform/src/dirs.rs:244`) leaves the bundled folder out when it is the system's one: today a plug-in there is loaded twice |
| tests sheet, repository | write `check.sh` | `tools/linux/check.py` is there (31c3e2f). Go on from it |
| gpu, coordinator | two pretended cards: `tools/linux/pretend_card/` and `tools/linux/tests/pretend_card.c` | Keep one. gpu's also pretends memory; make it able to leave the memory alone, then let `check.py` build that one |
| ui-11, ui-12, shell-21, media-14 | the same entries under two owners | One owner each, see section 4 |

Two questions the notes left open have an answer now: the market's catalogue is fetched only on a click once the updater is off (`distribution.md` 1.1 and 1.3), and
turned phone videos, colour tags and frame rates are taken from the file on Linux too (read in `crates/bae-media/src/component.rs:88-200`, not tried).

## 3. Files several people need

The owner of a file decides what it looks like. Others make small edits there, or ask.

| File | Edited by | Rule |
| --- | --- | --- |
| `apps/bae/src/shell/mod.rs` | window and desktop now, both in `run()`; then session, gpu, input, panels | Who is ready first is merged first, the other one rebases. Everybody else puts code into files of their own and adds only the call |
| `apps/bae/src/ui/workspace.rs` | window, desktop | the same |
| `assets/linux/io.github.felixdad.bae.desktop` | window, desktop, at this moment | desktop's file, with `StartupWMClass=io.github.felixdad.bae`. Right only together with window's app id |
| `Cargo.toml`, `Cargo.lock` | window (x11rb), media (cpal's feature), footage (encoding_rs), input (arboard's feature, `vendor/winit`), panels (wry) | At a conflict take the lock file of `cachyos` and let one build add the missing lines. Never `cargo update` |
| `crates/bae-platform/src/lib.rs` | desktop, footage, session | one line per new module |
| `apps/bae/src/main.rs` | desktop; session needs its first line (blocking the signals, before any thread exists) | desktop first |
| `crates/bae-platform/src/process.rs` | session; gpu needs one call for priorities (`:342-356`) | gpu's code goes into the new file `thread_priority_linux.rs` |
| `crates/bae-platform/src/crash.rs` | desktop (`Farewell`), then session | in this order |
| `crates/bae-gpu/src/context.rs` | desktop (texts, list of backends), gpu | small, by hand |
| `apps/bae/src/shell/dialogs.rs` | footage adds `import` for Linux (about ten lines), then session | in this order |
| `crates/bae-ui-motion/src/import.rs` | media (decoder) now, footage, then input (drops) | in this order |
| `crates/bae-prefs/src/pages.rs` | window, desktop, media, panels | It is generated: change `crates/bae-prefs/gen/pages.py` and run it. Solve a conflict by running it again |
| `crates/bae-ui/src/keymap.rs`, `workbench.rs` | window (ui-6), then input | in this order |
| `apps/bae/src/acceptance/` | desktop now, then tests | in this order |
| Chinese tables (`i18n.rs`, `zh.rs`) | everybody | at a conflict keep both sides |

---

## 4. The packages

Seven run already (window, gpu, fonts, media, footage, desktop, session). The names are those of the sheets in `/home/user/port/packages`. Where a sheet is a second
step on the same files, it is step 2 here: `leaving` of session, `frames` of gpu, `hwvideo` of media, `drops` of input. That makes ten packages with files of their own. `plasma`,
`deblur` and `manual` run beside these and come from no note.

Short names in the tables below. Where the owner's list of a package names the file, that one is meant; else:

| Short | Folder |
| --- | --- |
| `mod.rs`, `dialogs.rs`, `floating.rs`, `seen.rs`, `win_keys.rs`, `system_color.rs` | `apps/bae/src/shell` |
| `cep.rs`, `files.rs`, `emergency.rs`, `windowless.rs`, `view_state.rs` | `apps/bae/src` |
| `crash.rs`, `process.rs`, `sound.rs`, `clipboard.rs`, `dirs.rs` | `crates/bae-platform/src` |
| `context.rs`, `surface.rs`, `level.rs` | `crates/bae-gpu/src` |
| `layout.rs`, `fonts.rs`, `render.rs` (4.4), `named.rs` | `crates/bae-text/src` |
| in 4.5: `lib.rs`, `component.rs`, `playback.rs`, `small.rs`, `audio.rs`, `wav.rs`, `prores.rs`, ...; `ffi.rs`, `install.rs`, `reader.rs`, `queue.rs`, `admission.rs` | `crates/bae-media/src`; its folder `component` |
| `session.rs` (4.5), `render_queue.rs`, `dialogs/`, `import/`, `script_services.rs`, `footage_status.rs`, `media_browser.rs`, `frames.rs`, `graph.rs`, `viewer/` | `crates/bae-ui-motion/src` |
| `asset.rs`, `asset/`, `ids.rs`; `disk.rs`, `relink.rs`, `aep/` | `crates/bae-model/src`; `crates/bae-interop-ae/src` |
| `keys.rs`; `pages.rs`; `runner.rs`; `effect.rs` | `crates/bae-catalog/src`; `crates/bae-prefs/src`; `crates/bae-plugin/src/native`; `crates/bae-render/src` |

| Package | Entries | Weight | Size | After |
| --- | --- | --- | --- | --- |
| window | shell-1, 4, 5, 11, 14, 24; windowing-1, 2, 3, 4, 7, 8; ui-1, 4, 5, 6, 8, 10, 18; distribution-3 | major | M | - |
| session | shell-2, 3, 7, 9 (rest), 12, 13, 15; ui-23, 27 | major | M | window, desktop |
| gpu | gpu-1, 2, 5 to 11, 14, 16, 18, 19; media-3, 9; shell-17, 18 | blocker | L | - |
| fonts | gpu-3, 4, 12, 17; ui-11, 12, 22; shell-21 | major | M | - |
| media | media-1, 2, 4 to 8, 10 to 14; ui-15; shell-22; tests-4, 6 | major | L | - |
| footage | ae-content-1, 2, 5, 6, 8 to 17; shell-8, 20; ui-16, 21, 24 | major | L | - |
| desktop | distribution-1, 2, 4 to 13; gpu-13; shell-9 (first half), 10, 19, 23, 25 | major | M | - |
| input | ui-2, 3, 7, 9, 13, 14, 17, 19, 20, 25, 26; shell-6, 16; windowing-5, 6; ae-content-7 | major | L | window |
| panels | ae-content-3, 4 | major | L | window |
| tests | tests-1, 2, 3, 5, 7, 8, 9, 10 | major | M | window, desktop |

### 4.1 `window`: XWayland by default, panels that behave

**Afterwards:** the program opens sharp at the desktop's scale. Panels can be pulled out, follow the mouse exactly, stay in front of the main window, are minimised with it
and dock again. Every menu and list opens in them. The window comes back where it was, maximised too.

**Owns:** `apps/bae/src/shell/{mod.rs,window_system.rs,x11.rs,floating.rs,window_state.rs,native_menus.rs}`, `apps/bae/src/ui/workspace.rs`, `crates/bae-shell/Cargo.toml`,
`crates/bae-ui/src/{native_menu.rs,dock.rs,dock/,keymap.rs,workbench.rs}`.

| Entry | Place | Do |
| --- | --- | --- |
| windowing-1 (= shell-1, ui-1) | `shell/mod.rs:545-551`; winit takes Wayland whenever `WAYLAND_DISPLAY` is set (`WINIT/platform_impl/linux/mod.rs:734-767`) | Ask `BAE_DISPLAY`, then the preference, then `auto` = X11 if there, else Wayland. Look first and build once: winit refuses a second event loop in one process (`WINIT/event_loop.rs:118`). Under way in `window_system.rs` |
| windowing-2 (= shell-4, ui-8) | `floating.rs:670-673` (`os_pointer` is `None`), `mod.rs:4710`, `:5388` | `XQueryPointer` on the root window through the connection of `x11.rs`: place and button 1, in the units of `floating.rs:653-667`. `None` on Wayland. Let Windows' block against moving a window by its own older place (`:526`) work here too |
| windowing-3 (= shell-5, ui-4) | `crates/bae-ui/src/native_menu.rs:300-320`, `:381-395`; `shell/native_menus.rs:13-17` | `instead_of_popup` answers `Outcome::Draw` unless the shell shows system menus (`shown_everywhere`). Correct the comment in `native_menus.rs` |
| windowing-4 (= shell-4, ui-5) | `floating.rs:556-571`, `:603` | Before the window is mapped: type `_NET_WM_WINDOW_TYPE_UTILITY`, `WM_TRANSIENT_FOR` = main window, `_NET_WM_STATE_SKIP_TASKBAR`, `_MOTIF_WM_HINTS` without minimise and maximise; then a round trip. Again whenever the main window is made anew (new graphics device). Tried from outside on KWin: works |
| ui-6 | `crates/bae-ui/src/keymap.rs:365-390`; callers `floating.rs:223`, `mod.rs:4777`, `workbench.rs:1989`, `save_roundtrip.rs:436`, `:606`, `quick_apply/tests.rs:1211`, `:1218` | Keep the key presses by viewport: `note_presses(ctx, viewport_id, events)` |
| windowing-7 (= shell-14) | `shell/window_state.rs:60-108`, `mod.rs:5932` | After `set_visible(true)` ask again for maximised and full screen. The normal size stays the one to return to |
| ui-10 (= distribution-3, shell-24) | `mod.rs:1324`, `floating.rs:548-574` | `with_name("io.github.felixdad.bae", "bae")` on both kinds of window. winit keeps it in one field for X11 and Wayland |
| windowing-8 (= shell-11, ui-18) | `crates/bae-catalog/src/keys.rs:273`, `:362`, `:363`, `:439` | One notice at the first start on KDE: Ctrl+Alt+T, Alt+\` and Alt+Shift+\` belong to KDE; a button opens `systemsettings kcm_keys`. Nothing in KDE's settings is changed without a yes |

**Edge cases.** A server that takes the connection and never answers (time limit). `WAYLAND_SOCKET` must not be opened as a test, it works once. `WAYLAND_DISPLAY` stays in the environment: child programs
need it. Two floating panels over each other, Escape and Ctrl during a drag, 150 % (allow half a point), the panel on another virtual desktop.

**Tests.** The choice as a pure function over (asked, X11 there, Wayland there). `native_menu.rs`: a view of 360x420 with 40 lines gives `Draw`. `keymap.rs`: Enter noted for the main window is still there after another
viewport noted nothing. In a window (`windowing.md` appendix A, or the Plasma test bed): drag a panel by its tab for 30 pixels, it moves 30; hold still for 2 s, it does not move; let go over the viewer, it docks; click the main window,
`xprop -root _NET_CLIENT_LIST_STACKING` has the panel last; right-click in a small floating Timeline shows the menu.

**Not:** no change to `vendor/winit` (that is input's), no popup windows of their own yet, no grab of the keyboard, no "shortcuts inhibit" (it takes Alt+Tab away), no Wayland by default.

### 4.2 `session`: dialogs in front, nothing replaced or lost

**Afterwards:** Open, Save As and Import show KDE's own dialog, in front of the program and staying there. No file is replaced without exactly one question. When the computer is shut down or the program is ended from outside,
a copy of unsaved work is kept and offered at the next start.

**Owns:** `apps/bae/src/shell/{dialogs.rs,file_dialog.rs,leaving.rs}`, `apps/bae/src/{files.rs,emergency.rs,session.rs}`, `crates/bae-platform/src/{process.rs,single_instance.rs,session_end.rs}`, `crates/bae-ui/src/{menu_bar.rs,clicks.rs}`,
`crates/bae-plugin/src/native/runner.rs`.

**Step 1, running** (sheet `session`): shell-7, shell-2, shell-13, ui-27 and the sentence about plug-ins; they lie in files nobody else touches. **Step 2** (sheet `leaving`): shell-3, 9, 12 and 15 need `mod.rs` and `crash.rs` as
window and desktop leave them.

| Entry | Place | Do |
| --- | --- | --- |
| shell-7 (with ui-23) | `apps/bae/src/files.rs:1027` adds the extension after the dialog, `:1082-1089` writes over an existing `.bae`; `:1140-1173`; `shell/dialogs.rs:158-165`, `:394-410` | `renamed` = the name changed after the dialog closed. Renamed and the file is there: BAE asks, on every system. Not renamed: the dialog has asked. `save_a_copy` refuses an existing file. `NativePicker::save` opens the dialog again with the full name |
| shell-2 | `dialogs.rs:69-107`, `:343-410`; `mod.rs:3160`, `:3177`, `:3231`, `:3252`, `:3276`; `cep.rs:1279` | New `file_dialog.rs` with rfd's methods. `QT_QPA_PLATFORM=xcb kdialog --attach <window>` when the parent is an Xlib window **and** `WAYLAND_DISPLAY` is set **and** the desktop is KDE **and** kdialog is there; else rfd. Calls, filters and end codes: `shell.md`, shell-2 |
| shell-3 | `crates/bae-platform/src/crash.rs:185-197`, `:251-263`; `emergency.rs:40-44`, `:89-98`; first lines of `main` | Block SIGTERM, SIGHUP and SIGINT before any thread exists, one thread waits with `sigwait` and sends `UserEvent::SessionEnds`; there: keep a copy if something is unsaved, then quit without a question. No answer in 3 s: the thread does it itself. A sentence of its own at the next start, instead of "crash" |
| shell-3, second part | `libSM.so.6`, `libICE.so.6`, opened at run time | Be asked at log-out like other programs. Only if it works on Plasma 6; the kept copy is the part that must work |
| shell-9, rest | `mod.rs:523-534`, `:551-561`, `:997-1036`; file dialogs without any portal | desktop brings `message::say`. Check that all four places use it; say so when no file dialog can be shown at all, instead of behaving like Cancel |
| shell-12 | `dialogs.rs:239-246` (`to_front`) | On X11 send `_NET_ACTIVE_WINDOW` with source 2, only where the user has just opened a file |
| shell-13 | `crates/bae-ui/src/menu_bar.rs:301-305` | Menu titles take no keyboard focus; the bar takes no clicks while a question is open |
| shell-15 | `mod.rs:981`, `:997`; `runner.rs:57-59` | Remember `current_exe()` at the very start: after an update it reads "bae (deleted)" |
| ui-27 | `mod.rs:5800` | `[KDE] DoubleClickInterval` from `kdeglobals`, else 0.5 s |
| new | `crates/bae-aex/src/lib.rs` (`load_installed`, `no_runner`) | "1 plug-in could not be loaded" only for people who have `.aex` files, with a true sentence |

**Edge cases.** The dialog program hangs or dies: the program must come back. The main window ends while a dialog is open: end the child. SIGTERM during a save: let the save finish, at most 3 s. A child program must not inherit the blocked signals. The open project's own
name typed without extension: no question.

**Tests.** Save As with a picker that returns `Film v3` while `Film v3.bae` is there: one question, "No" leaves every byte. `.aep` over `.aep`: one question. Filter texts, the choice of the dialog, and reading its answer as pure functions. `kill -TERM` with unsaved work: a `… crash recovery.bae` appears, the end takes
under 4 s, the next start offers it; after a save, no copy. The same with a dialog open. Then the Plasma test bed: Ctrl+O, click into BAE, the dialog is still in front; a log-out with unsaved work.

**Not:** never lock or allocate in a signal handler; do not keep BAE "below" while a dialog is open; do not start a second dialog when the first was cancelled; leave plug-ins alone except for the sentence.

### 4.3 `gpu`: memory first, then a picture that never stands still

**Afterwards:** the program starts on every card with a Vulkan driver, also when other programs fill it. It knows how much memory the card has and how much is free, uses a large card and spares a small one. The interface never stands still for a second.

**Owns:** `vendor/wgpu-hal`, `vendor/wgpu-core`, `crates/bae-gpu`, `crates/bae-vector`, `crates/bae-media/src/{memory.rs,gpu.rs}`, `crates/bae-render/src/{exec.rs,exec/,effect.rs,gpu/,pool.rs,renderer.rs}`, `crates/bae-effects/src/{lib.rs,module.rs}`,
`crates/bae-platform/src/{sound.rs,thread_priority_linux.rs}`, `apps/bae/src/{graphics_card.rs,view_state.rs}`, `apps/bae/src/ui/{card_memory.rs,renderer.rs}`, `apps/bae/src/shell/{seen.rs,redraws.rs}`, `tools/linux/pretend_card/`.

**Step 1, running: memory and lost cards.**

| Entry | Place | Do |
| --- | --- | --- |
| gpu-1 | `vendor/wgpu-hal/src/vulkan/device.rs:894-981` picks the small window of the card's memory and refuses when it is 95 % full (`crates/bae-gpu/src/context.rs:1067`); `vendor/wgpu-core/src/resource.rs`, `StagingBuffer::new`, then loses the whole device | When the preferred heap has no room, accept ordinary memory, **and** narrow `requirements.memory_type_bits` in `create_buffer`, or the allocator takes the window anyway. Never refuse up to 16 MiB; a budget of 0 means "unknown". Large passing buffers prefer ordinary memory. Use `handle_hal_error_with_nonfatal_oom` for staging buffers |
| gpu-5 (= media-3) | `crates/bae-gpu/src/memory.rs:64-92`, `level.rs:68-80` | Sum of the DEVICE_LOCAL heaps. Integrated graphics stay "unified". `BAE_GPU_MEMORY` works on Linux too |
| gpu-6 (= media-3) | `crates/bae-media/src/memory.rs:503-525`, `:629-647`, `:969-986`; `crates/bae-render/src/exec/steps.rs:902-923`, `effect.rs:1880-1900` | `VK_EXT_memory_budget` (wgpu switches it on already): use and budget of the DEVICE_LOCAL heaps without the small window, asked at most every 100 ms. This also gives Time Displacement all its steps |
| gpu-14 | `context.rs:832-844`, `:886-911`; `apps/bae/src/ui/renderer.rs:315-320` | Poll the device before egui writes its buffers; a refused buffer costs one picture, not the program |
| gpu-19 | `apps/bae/src/graphics_card.rs:22-65` | Add the PCI address when two cards have the same name |

**Step 2 (sheet `frames`).**

| Entry | Place | Do |
| --- | --- | --- |
| gpu-7 | `vendor/wgpu-core/src/present.rs:34`; `mod.rs:4585`, `:5105`; `surface.rs:601-615` | Wait 50 ms as on Windows, then ask for another picture. A hidden window must not become a loop |
| gpu-9 | `mod.rs:4733-4747`, `surface.rs:488-536`, `vendor/wgpu-hal/src/vulkan/swapchain/native.rs:379-416` | One present mode on Linux; configure at most once per picture shown |
| gpu-11 (= media-9) | `process.rs:342-356`, `warm_up.rs:152-190`, `sound.rs:5-19` | `setpriority` on the thread's own number, only for threads that stay in the background: an ordinary user cannot raise them again |
| gpu-10 | `crates/bae-render/src/gpu/mod.rs:1064-1073`, `crates/bae-effects/src/lib.rs:57-60`, `view_state.rs:50`, `:175` | Let the warm-up of Windows run here, at low priority. Then a pipeline cache in BAE's cache folder: new file and rename, ignored when card, driver or version differ |
| gpu-2 (= shell-18) | `surface.rs:216-240` | On Linux as on Windows: floating point only when the display is known to be in HDR, never PQ. Say in the preference's hint that it has no effect yet |
| gpu-8 (= shell-17) | `mod.rs:6373`, `seen.rs:49-52` | Native Wayland only: no redraw for 250 ms means hidden; go on working without a picture |
| gpu-16, 18 | `crates/bae-vector/src/render.rs:944` ff.; the tests of `gpu.md` | Read why the sharing of drawings was limited before opening it. One step of a half float is allowed in `kept_pictures` |

**Tests.** The pretended card (`gpu.md`, appendix): `PRETEND_BAR_MB=256 PRETEND_BAR_OTHERS_MB=240 bae --headless --smoke-test 3` ends with 0; an 8K 16-bit PNG with `PRETEND_BAR_MB=246` gives the same picture as with 8192; `PRETEND_VRAM_MB=2048` and `24576` give different levels;
`PRETEND_VRAM_OTHERS_MB=1500` with many 4K layers renders without an error. `BAE_DEBUG_LOSE_CARD` 20 times: the window comes back. With a slow effect playing and the pointer moving, no gap above 150 ms.

**Not:** change nothing for cards with one heap (integrated graphics, Resizable BAR); no small-card mode or `lend()` of Windows yet; no shared memory with plug-ins (gpu-15); mark every change in `vendor/*/BAE-PATCH.md`.

### 4.4 `fonts`: text as in After Effects

**Afterwards:** a project that uses Arial, Times New Roman, Courier New, Helvetica or Calibri keeps its line breaks, bold is bold, Courier is monospaced. Emoji appear in colour and whole. New fonts show up without a restart. The interface has no "?" instead of a sign.

**Owns:** `crates/bae-text`, `crates/bae-ui/src/theme.rs`, `apps/bae/src/shell/font_changes.rs`, `crates/bae-ui-motion/src/dialogs/project_fonts.rs`.

| Entry | Place | Do |
| --- | --- | --- |
| gpu-3 | `crates/bae-text/src/layout.rs:1953-1966`, `fonts.rs:999-1080` | A table by PostScript name: Arial, Helvetica to Liberation Sans; Times to Liberation Serif; Courier to Liberation Mono; Calibri to Carlito; Cambria to Caladea; Georgia to Gelasio, with the style read from the name. Then `FcFontMatch` with family, weight and slant. The stored name stays, saving still says ArialMT |
| gpu-4 | `layout.rs:264-305` (only outlines have a box), `fonts.rs:666-689`, `render.rs:693-695` | Reduce fontconfig's "sans-serif" to its first family: fontique appends all of them (`REG/fontique-0.13.0/src/backend/fontconfig.rs:675-717`), and the first with a black and white emoji wins. Give bitmap glyphs the box of their bitmap |
| gpu-12 (= ui-22, shell-21) | `font_changes.rs:6-91` | Watch fontconfig's folders, wait for quiet, then `installed_fonts_changed()` |
| gpu-17 | `crates/bae-text/src/named.rs:14`, `:97-112` | `NotoColorEmoji` is written as After Effects' own emoji font |
| ui-11 | `theme.rs:786` | Add DejaVu Sans and Noto's symbol fonts. Surest: ship one small font with the signs used |
| ui-12 | `theme.rs:732-748` | KDE's interface font from `kdeglobals`, then Noto Sans, Inter, Cantarell, DejaVu Sans; Chinese: Noto Sans CJK SC, then Source Han Sans CN |
| tests | `bae-text` `layout`, `named_instances` | The two known failures: find the cause ("No segmentation model for complex script" may be a real fault of vertical text) |

**Edge cases.** A project that brings its fonts goes before the table. No faux bold on a real bold face. Adobe's own fonts (Myriad, Minion) take only the second step. U+FE0E asks for black and white. Three stand-ins with equal widths (Arial, Times, Courier) should not open the "missing fonts" box at every project; they stay in the list
of missing fonts.

**Tests.** `FONTCONFIG_FILE` with only the fonts of a CachyOS installation: one layer per name, bold wider than regular, all lines of Courier New equally wide. `ae_layouts.rs` compares with After Effects' own positions for Arial: with Liberation Sans it can run instead of skipping. A layer with only U+1F600: not empty, contains yellow, also with the pretended card (Vello's path).

**Not:** ship no fonts whose licence is not beside them; do not change what is stored in a project; nothing of this on macOS and Windows.

### 4.5 `media`: movies and sound

**Afterwards:** movies open whichever FFmpeg the system has, today and after an update. Sound goes to the output KDE shows and follows it. HEIC photos open; M4A, MP3 and AVI can be written. Later the graphics card decodes, and the program is no worse off when it cannot.

**Owns:** `crates/bae-media` without `src/memory.rs` and `src/gpu.rs`; `crates/bae-render/src/export.rs`; `crates/bae-ui-motion/src/{session.rs,render_queue.rs,render_queue/,dialogs/render_output.rs,import/decoder.rs}`; `crates/bae-host/src/prefs.rs`; `tools/media`.

**Step 1, running.**

| Entry | Place | Do |
| --- | --- | --- |
| media-1 | `component/ffi.rs:252-333`, `component.rs:60-64`, `component/install.rs:103-121`, `import/decoder.rs:230-231` | Accept two checked sets of library versions, 60/6/62/62 (8.1) and 61/7/63/63 (9.0), never a mixture. Order: `BAE_FFMPEG`, the user's component, `/usr/lib/bae/ffmpeg/lib`, the system. No `LD_LIBRARY_PATH`: the `ffmpeg` program would inherit it. When packing, compile a C file of `_Static_assert(offsetof(...))` against the shipped headers |
| media-4 | `Cargo.toml:206`, `playback.rs:183-208`, `:264-290`, `:537-553`, `bae-ui-motion/src/session.rs:1394-1417` | cpal's feature `pulseaudio` (PipeWire answers it), ALSA as the last resort. Set `by_name` on Linux, so a changed default is followed |
| media-5 | `small.rs:705-715`, `still/photo.rs:70-104` | `libheif.so.1` at run time; it turns pictures upright itself. Without it, name the package |
| media-6 | `crates/bae-render/src/export.rs:1212` | Let Linux tag H.264 and HEVC; the writer can do it |
| media-7, 10 | `wav.rs:9-120`, `render_queue.rs:415-423`, `lib.rs:51`, `:165` | M4A and MP3 through the `ffmpeg` program, AVI with BAE's own writer |
| media-8 | `dialogs/render_output.rs:2151-2160` | Say "Software Encoding" while that is true |
| media-11, 12, 13 | `component.rs:161-163`, `install.rs:165-168`, `reader.rs:98-104` | Know MP4 by its first bytes; replace a broken component folder; names that are not UTF-8 |
| media-14, ui-15, shell-22 | `crates/bae-prefs/src/pages.rs:21`, `mod.rs:3096-3104`, `ui/workspace.rs:622` | One true line for the sound system instead of ASIO and MME; the button opens KDE's sound page, else `pavucontrol` |
| tests-6 | `prores.rs:76`, `:126`, `mov_animation.rs:989`, `:1022` | ProRes: use the file's `colr` tag when the frame header is silent (up to 23 levels off today) |
| tests-4 | `crates/bae-media/Cargo.toml:89-91` | Movie tests on, with the component in a folder of their own |
| new | `audio.rs:478-515`, `system_sound.rs:149-163` | HE-AAC and AAC with more than two channels: Linux has no decoder of the system for them, so FFmpeg's libraries do it. Without them the program plays only the lower half of the sound and says nothing. Offer the decoder then. `tests/low_rate_sound.rs` covers it and needs the libraries |

**Step 2 (sheet `hwvideo`): media-2.** `component.rs:172-175`, `component/reader.rs:207-242`, `:465-489`, `admission.rs`, `queue.rs`. NVIDIA through CUDA, AMD and Intel through VAAPI on the card BAE draws with. Copy back as soon as a picture is there, on the decoder's thread. Try it once in a separate process first: a crashing driver
must not take the program along. `BAE_HW_DECODE=0` switches it off, the preference works. A failure falls back to the processor on the same frame. Encoders of the card only as a choice, after one test picture was encoded: the list of `ffmpeg -encoders` proves nothing.

**Tests.** Movie tests against FFmpeg n8.1.2 and n9.0, each built shared in a scratch folder; a folder with a mixed set is refused. `ffprobe` on every format written. PipeWire in a private D-Bus session with a null output: play, change the default, remove it. HEVC tagged 9/16/9 reads back so.

**Not:** no new library that must be there at build time; no zero copy in this round; do not raise priorities with rtkit; do not "fix" 8.1's offsets by hand: 88 of them were compared and match.

### 4.6 `footage`: projects from another computer, import, scripts

**Afterwards:** a project from Windows or a Mac finds its footage beside it, on a mounted disk or share, whatever the letter case or accents. One located file brings the others, also in the next project. Import asks as After Effects does. Scripts find their folders and encodings.

**Owns:** `crates/bae-interop-ae`, `crates/bae-model/src/{asset.rs,asset/,ids.rs}`, `crates/bae-platform/src/{dirs.rs,mounts.rs,code_page_linux.rs}`, `crates/bae-package/src/{resolve.rs,resolve/}`, `crates/bae-render/src/assets.rs`, `crates/bae-script`, `crates/bae-extendscript`, `crates/bae-host/src/ae_prefs.rs`,
`crates/bae-actions/src/files.rs`, `apps/bae/src/{ae_import/,windowless.rs}`, `apps/bae/src/shell/import_options.rs`, `crates/bae-ui-motion/src/{import.rs,import/locate.rs,import/auto_reload.rs,footage_status.rs,media_browser.rs,script_services.rs,script_services/}`.

| Entry | Place | Do |
| --- | --- | --- |
| ae-content-1 | the table in `ae-content.md` section 1; `disk.rs:134-160`, `relink.rs:59-64`, `:395-427`, `asset.rs:555-588`, `script_services.rs:812` | One function (`asset/spelling.rs`) that gives a path as the disk spells it, with `bae_model::file_key` (`ids.rs:153`). An exact match wins; two candidates count as missing. Only after an exact miss, in the threads that search today, every folder read once |
| ae-content-2 | `relink.rs:347-359`, `aep/found.rs:119-125`, `footage_status.rs:544`, `import/auto_reload.rs:180` | `mounts.rs`: candidates for `X:\…`, `\\server\share\…`, `/Volumes/…`, home folders, from `/proc/self/mountinfo` (`\040` is a space). Remember what the user locates. A file reached through a mount counts as unchanged, so `D:\…` stays in the `.aep` |
| ae-content-5 (= shell-8) | `crates/bae-actions/src/files.rs:78-88`, `crates/bae-ui-motion/src/import.rs:397-425`, `shell/import_options.rs`, `mod.rs:36`, `dialogs.rs:344-354` | At once: `import` for Linux with `sequences: in_series(first)` for one file, off for several, plus "All Files". Then a box of BAE's own: sequence, alphabetical order, Import As for layered Photoshop files, Create Composition, and Import Folder |
| ae-content-6 | `crates/bae-media/src/sequence.rs:221-306` (media's crate: small, tell them) | Keep the real name of frames whose ending is written differently |
| ae-content-8, ui-21 | `script_services.rs:113-150` | Folders that exist and can be written; never null |
| ae-content-9 | `crates/bae-extendscript/src/vm.rs:388-392`, `script_services.rs:160-190` | Stay a Mac for scripts, and be one everywhere (`File.fs`). Small stand-ins for `open`, `pbcopy`, `pbpaste`, `afplay` in a private folder for `callSystem` only |
| ae-content-10 | `script_services/text.rs:38-45`, `sockets.rs:87-103`, new `code_page_linux.rs` | `encoding_rs` (new, pure Rust) |
| ae-content-11, 12 | `crates/bae-host/src/ae_prefs.rs:21-103`; `crates/bae-aex-host/src/scan.rs:76-250` (the only change in a plug-in crate: it reads folders, it starts nothing) | Look for After Effects' settings on mounted Windows disks and in Wine prefixes, read only. Recognise the Windows layout by what is in the folder |
| ae-content-13, 14, 16, 17; ui-16 | `asset/places.rs:327-334`, `windowless.rs:46` and `mod.rs:671-680`, `crates/bae-platform/src/lib.rs:185-188`, `asset.rs:187`, `media_browser.rs:260-271`, `:429-441` | `/run/media/<user>/<label>` is a disk; relative paths become absolute once; `FileManager1.ShowItems` before `xdg-open`; `name_of` in `file_name`; translated folder names and drives in the Media Browser |
| ae-content-15 | `dirs.rs:244`, `:317-329` | as settled in section 2 |

**Edge cases.** An unreachable share: time limit, never on the interface thread. Two files that differ only in case. A dual-boot disk. A Windows disk that is locked by fast start: read only, never write.

**Tests.** `ae-content.md` appendix A: after the change its third listing says four times "found". `unshare -m` with a tmpfs on `/run/media/test/DATA` for `D:\…`. A saved `mountinfo` text for shares. `shot_0002.png` with neighbours, `IMG_1234.jpg` without, two pictures, a `.psd`.

**Not:** never pick one of two candidates; never rewrite the paths of untouched items; do not search the whole disk.

### 4.7 `desktop`: one file to install

**Afterwards:** one package installs with `pacman -U` or a double click. The program is in the menu with its icon, opens `.aep`, `.aepx` and `.ffx` by double click, never offers the authors' builds, says in a window what is missing when it cannot start, and is removed cleanly.

**Owns:** `packaging/`, `assets/linux/`, `xtask/`, `tools/crash/`, `tools/linux/package.sh`, `Cargo.toml`, `Cargo.lock`, `apps/bae/build.rs`, `apps/bae/src/{main.rs,i18n.rs,updates.rs,file_association.rs}`, `apps/bae/src/ui/{about.rs,report.rs}`, `apps/bae/src/shell/{menu.rs,no_start_linux.rs}`,
`crates/bae-platform/src/{lib.rs,message.rs,crash.rs,system.rs,links.rs}`, `crates/bae-prefs`, `crates/bae-ui/src/{settings.rs,settings/}`, `crates/bae-update`, `crates/bae-market`, `crates/bae-ui-market`.

| Entry | Do |
| --- | --- |
| distribution-1 (= shell-10) | `SELF_UPDATE` is false on Linux, at the five places of `distribution.md` 1.3. Where there is no updater, `mod.rs:6385` tells the market service `set(playing \|\| busy, false)`, or a plug-in is swapped during a render |
| distribution-2 | `package_linux` (`xtask/src/dist.rs:482-520`) forgets `market/`: 13 plug-ins (10 effects and 3 packs with 34 presets) |
| shell-9 (= distribution-4, gpu-13) | `message::say`: kdialog, else zenity, else notify-send, always also on standard error. The text names `vulkan-radeon`, `vulkan-intel`, `nvidia-utils`, `vulkan-swrast` |
| distribution-5, 6 (= shell-19) | Files given at the start go through the same door as later ones; `.ffx` is a preset, `.baeplugin` goes to the installer. File types with `.aepx` (its reader is in now) and icons as PNG |
| distribution-7 (with ae-content-15) | The package creates no plug-in folder, see section 2 |
| distribution-8 to 13, shell-25 | as in the notes: `--icf=all` only with lld; default program through `xdg-mime`; Report a Problem stays on this computer; readable crash reports; a closed pipe is no crash |
| new: open files | Raise `RLIMIT_NOFILE` from the soft to the hard limit at the start of `main`. Desktops usually give 1024 (general knowledge, `bae report` will show it); the media library alone keeps up to 64 files open (`crates/bae-media/src/library.rs:66`) with several readers each. This container has 20000, so no test here sees it |
| new: `bae report` | The facts of section 7 as text, in the window (Report a Problem) and on the command line. No names, no paths inside the home folder |

**Packages it needs, one list for everybody.** Needed: `glibc`, `libgcc`, `fontconfig`, `alsa-lib`, `vulkan-icd-loader`, `vulkan-driver`, `wayland`, `xorg-xwayland`, `libx11`, `libxcb`, `libxcursor`, `libxi`, `libxkbcommon`, `libxkbcommon-x11`, `dbus`, `xdg-desktop-portal`, `xdg-utils`, `kdialog`, `hicolor-icon-theme`, `noto-fonts`, `ttf-liberation`, `curl`, `tar`,
`xz`, `ffmpeg` (no version: a fixed one would block the owner's whole system update). Optional: `xdg-desktop-portal-kde`, `pipewire-pulse`, `pipewire-alsa`, `noto-fonts-emoji`, `noto-fonts-cjk`, `ttf-dejavu` (needed, if fonts ships no signs of its own), `ttf-carlito`, `ttf-caladea`, `libheif`, `libsm` and `libice` (shell-3, second part), `webkit2gtk-4.1` with `glib-networking` and `gsettings-desktop-schemas` (panels). Names are from the notes; look
each up in the Arch image before using it.

**Tests.** `distribution.md` 1.3: a stand-in `curl`, 65 s, no request. `bae plugin list` from the unpacked archive says 13. Install, start by the menu entry's command, remove, in the Arch root. No Vulkan driver: a stand-in `kdialog` gets the text.

**Not:** no licences beside the program (that is how the updater knows a folder it may replace), no `/usr/lib/bae/plugins`, no `-march=native` in a ready package, nothing written into the user's settings while installing, nothing sent to the authors.

### 4.8 `input`: drops, clipboard, touchpad, small things

**Afterwards:** files dragged from Dolphin light up the right place and land there, and one unusable address does not spoil the others. Ctrl+C, X and V always work, with other programs too. Two fingers move, Ctrl zooms. The tracker's arrow keys and a colour picker for the whole screen work.

**Owns:** `vendor/winit` (new), `apps/bae/src/shell/{win_keys.rs,system_color.rs,wayland_linux.rs}`, `crates/bae-catalog/src/keys.rs`, `crates/bae-platform/src/clipboard.rs`, `crates/bae-ui/src/color_picker.rs`, `crates/bae-ui-motion/Cargo.toml`, `crates/bae-ui-motion/src/{project.rs,frames.rs,frames/,graph.rs,text_outlines.rs,paint_panels.rs,viewer/,tracker/,dialogs/project_settings.rs}`.

| Entry | Place | Do |
| --- | --- | --- |
| ui-3 (= shell-6) | `mod.rs:70`, `:3599-3606`, `:5558`, `:5578-5614`, `:6078-6088`; `win_keys.rs:160-191` | First: it is small and hits everyone. The repair exists for Windows; make its conditions `not(target_os = "macos")`, floating windows too |
| windowing-5 (= ui-13, ae-content-7) | `WINIT/platform_impl/linux/x11/event_processor.rs:473-568`, `dnd.rs:145-172` | Copy winit 0.30.13 to `vendor/winit`. Send the place of every `XdndPosition` as a pointer move; keep a drop that comes before its list of files; skip addresses that cannot be used; decode names as bytes. Asking X11 for the pointer does not help |
| new | `event_processor.rs:1830`, called from `:856` | winit ends the program with `expect("failed to reload Xft database")` when the desktop's scale changes and that fails: make it a warning |
| ui-9 (= shell-16) | `crates/bae-platform/src/clipboard.rs:844-884`, `frames.rs:187-194`, `viewer/mod.rs:121-160` | One clipboard object that lives as long as the program; arboard's feature `wayland-data-control` |
| ui-14 | `clipboard.rs:844-884` | Read `application/pdf` and `image/svg+xml` from Inkscape |
| ui-7 | `viewer/mod.rs:356-363`, `graph.rs:1893` | Smooth scrolling pans on Linux too |
| ui-17 | `keys.rs:698-715` | The tracker's 18 keys; compare with After Effects' published list first |
| ui-19, 26 | `color_picker.rs:19-24`, `:917-1026`, `system_color.rs:19-20` | The portal's `PickColor` on a thread |
| ui-20 | X11 `AxisMotion`, axis 2 | Pen pressure for Paint, Roto and Puppet; untested here |
| ui-25 | `frames/window.rs:482-485`, `dialogs/project_settings.rs:214-218` | "Show in Folder", "Vulkan" |
| windowing-6 (with ui-1, ui-2) | `windowing.md` section 4 | Last, for those who choose native Wayland: dropped files, panels tied to the main window, coming to the front. Stop where it becomes shaky and say so |

**Edge cases.** Blanks, umlauts, `#` and `%` in names, folders, leaving and coming back, a floating panel as target, 150 %. Ctrl+V in a text field with an empty clipboard does nothing. A picture stays on the clipboard when the program ends, if a clipboard manager runs.

**Tests.** The two drag sources of `windowing.md` (appendix B and C) go into `tools/linux/tests/`; `HOLD_MS=0`, `100`, `1500`; one good picture and one `smb://` address. `shortcut_sweep`. `xclip` and `wl-paste` in both directions.

**Not:** nothing in `vendor/winit` beyond these two repairs, each marked, with a `BAE-PATCH.md`; no change to egui; no repairs at single widgets where one translating place will do.

### 4.9 `panels`: extension panels

**Afterwards:** a `.zxp` can be installed from the menu, its panel appears under Window > Extensions, sits in BAE's window and works with the project: Bodymovin exports, AEUX imports, HTML panels of BAE's own plug-ins show. Without WebKitGTK the program runs as before and says what to install.

**Owns:** `crates/bae-web` (new), `crates/bae-cep`, `apps/bae/src/cep.rs`, `apps/bae/src/shell/{cep_views.rs,cep_views/,cep_views_stub.rs,cep_cut.rs}`.

1. **ae-content-4 first, it needs no web view:** search folders (`crates/bae-cep/src/discover.rs:14-28` returns none on Linux), a switch for unsigned extensions (off), Linux paths for the page (`cep.rs:917-939`), file dialogs (`cep.rs:1222`, `:1276`), "Install Extension…" for `.zxp` (refuse paths that leave the folder, keep the signature
   check).
2. **ae-content-3:** a program of its own, `/usr/lib/bae/bae-web`, with wry 0.57 and webkit2gtk-4.1. Length-prefixed JSON over a socket pair, messages as listed in `ae-content.md` 3c. As the window goes through XWayland, the view becomes an X11 child of BAE's window; on native Wayland a window of its own.
3. GTK never enters BAE's own process. `bae-web` stays out of `default-members`, so that a machine without WebKitGTK still builds.
4. Set `allow-file-access-from-file-urls` and `allow-universal-access-from-file-urls` on webkit2gtk's own object: without them module scripts and requests to other sites fail (measured).
5. The page must take the computer for a Mac: `navigator.platform` = `MacIntel`, "Mac OS X" in the user agent. Otherwise Adobe's `CSInterface.js` leaves `file://` in every path.

**Edge cases.** A synchronous call from the page blocks the page, never BAE. The helper crashes: a message and "Reopen". NVIDIA: `WEBKIT_DISABLE_DMABUF_RENDERER=1`. Menus and dialogs of BAE over the panel (`cep_cut.rs`). The keyboard comes back. `localStorage` is kept.

**Tests.** `crates/bae-cep/tests/panel` (checks taken from After Effects) under Xvfb, `node.test.cjs`, Bodymovin's published source as an extension on this machine only, never in the repository.

**Not:** no CEF, no Chromium, no server on 127.0.0.1 without a token; do not switch the signature check off by default.

### 4.10 `tests`: know in minutes whether something broke

**Afterwards:** whoever changes the program later runs one command and learns in two minutes whether they broke something, and with a second one whether a version can go out. The owner sees fewer faults come back.

**Owns:** `tools/linux/{check.py,known-failures.txt,window.sh,start_check.sh,projects_check.py,tests/}`, `apps/bae/src/acceptance`, `apps/bae/tests`.

| Entry | Do |
| --- | --- |
| tests-10, tests-7 | `check.py` is there. Try every area once, correct lists and times |
| tests-1 | 265 tests are off on Linux. Order: `apps/bae/tests/acceptance_cli.rs:8` (32, nothing in it needs a Mac; can start now); the six modules Windows runs; dialogs, layers, tools, stress, startup, render_queue, files_flow, release_001. `cfg!(target_os = "macos")` for key chords, no copies |
| tests-2 | Vello's drawing, which real cards use, is skipped on software cards (`crates/bae-vector/tests/gpu.rs:17-30`, `crates/bae-text/tests/gpu.rs:15-25`): skip on Windows only |
| tests-3 | `start_check.sh:14` and `window.sh:51` take Wayland away: add `--wayland`. Cover docking, floating panels, dialogs, drops, on the Plasma test bed too |
| tests-5 | File dialogs with `fake_portal.py` and a stand-in `kdialog` |
| tests-8 | Count what skipped itself; fail when the number grows |
| tests-9 | A window's surface that is lost or resized, on X11 and Wayland |
| new | The packed **release** program: start, crash on purpose, `kill -TERM`, no driver, lost card. It aborts on a panic (`Cargo.toml:356`), every other test unwinds |
| new | `check.py media` first installs the decoder into a folder of its own; `low_rate_sound` and the movie tests fail without it |

**Not:** never `BAE_UPDATE_DOCS` or `BAE_UPDATE_AE_BASELINE` in a check; no wait for a time where a state can be waited for; do not widen a tolerance without a reason in `known-failures.txt`; `quick` stays near two minutes.

---

## 5. Blind spots between the areas

| What | Why it matters | Who |
| --- | --- | --- |
| **Windows plug-ins (`.aex`)** | The owner counts them among what must work, and nobody works on them now. It waits for a yes only the owner can give. Until then the program has to say so plainly (4.2, last row) | coordinator asks the owner |
| XWayland without `session` | dialogs behind the window, nobody asks at log-out | coordinator: one release |
| Open files | 1024 by default on a desktop, 20000 in this container | desktop |
| Release build | `panic = "abort"`: crash recovery, lost card and signals are tested only with unwinding builds | tests |
| Dependencies in seven notes | one missing name, and a dialog or a font is missing on the owner's computer | desktop (list in 4.7) |
| Child programs | `ffmpeg`, `kdialog`, `bae-web` must not inherit blocked signals or library paths, and end with BAE | session, media, panels |
| Changing the scale while the program runs | winit can end the program (4.8); nobody tried it | input |
| HE-AAC and surround sound | half the sound, silently, without FFmpeg's libraries | media |
| **How close the effects come** | 299 of 303 effects are there. 74 match almost exactly, 145 differ or are random, 80 were never compared (`docs/linux/STATUS.md`). No area covered this, and there is no After Effects here to make more pictures | see below |
| Hardware nobody has | cards, drivers, sleep and wake, two screens with different scales, pen, touchpad, input methods | section 7 |
| Later merges | `vendor/winit`, `pages.rs` and the Chinese tables will conflict at every BetterEffects release | all: small edits |

**The effects.** After the current round this is the largest open part of "every After Effects effect". A way: a project that uses each of the 80 with two settings, and a script the owner runs once in their own After Effects, which writes one picture per comp. The pictures then join the existing comparison
(`crates/bae-effects/tests/ae`). The owner has to agree; it needs a working After Effects.

## 6. Order, merging, release

1. `session` runs beside the first round, because the first version waits for it.
2. Merge fonts, footage, media, gpu step 1 as they become ready: they hardly overlap.
3. Merge desktop and window, who is first; the other rebases `mod.rs`, `workspace.rs` and the `.desktop` file.
4. session step 1, then step 2 (`leaving`), on top. Then the second round at the same time: gpu step 2, media step 2, input, panels, tests.
5. `tools/linux/check.py` after every merge, `git push` after every merge.

**The first version for the owner** needs all of this:

- merged: window, session (at least shell-2, 3, 7), gpu step 1, fonts, footage, media step 1, desktop;
- `tools/linux/check.py full` ends with "all is well";
- the release package, installed with pacman in the Arch root: starts on X11 and Wayland, 13 plug-ins, no request to the network in 65 s, `pacman -Qkk` clean, removed cleanly;
- with that release program: a crash on purpose and `kill -TERM` leave a copy the next start offers; without a Vulkan driver a window says what to install;
- on the Plasma 6 test bed: start from the menu with the right icon; Open and Save As stay in front; a file from Dolphin; a panel out and in again; 150 % sharp; log-out with unsaved work;
- `docs/linux/STATUS.md` says what is true, `main` and `cachyos` are the same commit on GitHub.

Panels, card decoding and native Wayland are not needed for it.

## 7. The owner's computer

`bae report` (package desktop) prints: version and commit; desktop, X11 or Wayland, scale, screens; card, driver, heaps, Resizable BAR yes or no, level; FFmpeg libraries and program with their versions; sound system and number of outputs; what stands in for Arial, Times, Courier, whether there are emoji and Chinese fonts; kdialog,
portal, xdg-open; limit of open files; WebKitGTK; free space of the cache's disk. No names, no paths inside the home folder.

Ten minutes, in this order: `bae report`; open a project of one's own and play it with sound; change the output device while it plays; drag a movie from Dolphin into the Timeline; pull Effect Controls out, click the main window, dock it again; Save As over an old copy; copy a picture from another program and paste; render H.264 and look at
the result; let the computer sleep and wake it; log out with an unsaved change, log in, look whether the copy is offered. With a second screen, a pen or a touchpad: once each.

## 8. Decisions

| Question | Pick | Why |
| --- | --- | --- |
| X11 or Wayland | XWayland by default, `BAE_DISPLAY` and a preference | winit 0.30 has no window places and no file drops on Wayland; docking depends on both |
| File dialogs | `kdialog` tied to BAE's window on KDE with XWayland, else the portal | The portal's dialog cannot belong to an X11 window and falls behind |
| End of the session | Signals and a kept copy first, asking at log-out later | The copy works on every desktop; the other needs a trial on Plasma 6 |
| Import options | A box of BAE's own after the dialog | Works with every dialog program |
| FFmpeg | Pinned LGPL 8.1 libraries in the package, first in the search; 8.1 and 9.0 of the system accepted | The next Arch update must not close every movie |
| Sound | cpal through PulseAudio's protocol, ALSA last | No library at build time, real device names |
| Colour of the window | Plain 8 bit unless the display is known to be in HDR | Otherwise dark tones are wrong on every ordinary screen |
| Size of the card | Sum of its own heaps | section 2 |
| Missing Arial and others | Liberation and its kin for drawing only | Same widths; the project keeps its names |
| Extension panels | Helper process with WebKitGTK, view as an X11 child | GTK and its faults stay out of BAE |
| What scripts are told | A Mac, consistently | Scripts know two systems; with a Mac the slashes are right |
| winit | A marked copy with two repairs | 0.31 is not released and egui needs 0.30 |
| Updates | pacman only | The authors' build would replace this one |

## 9. Left out

| What | Why |
| --- | --- |
| gpu-15, shared memory with plug-ins | Of use only once `.aex` plug-ins run |
| gpu-2, second half, and shell-18: real HDR | None through XWayland; hide or explain the preference |
| windowing-6 beyond 4.8, `xdg_toplevel_drag` | Large, and nobody needs it while XWayland is the default |
| media-2, zero copy | wgpu does not hand out Vulkan's handles yet; copying back brings most of it |
| media-9, raising priorities with rtkit | Lowering the background is enough and needs no rights |
| ui-13 | Replaced by windowing-5 |
| ui-20 through the tablet protocol | X11 gives the pressure already |
| A job on GitHub for the tests | Costs minutes of a private repository; the owner decides |
| tests-9, the plug-in runner's tests | Only with `.aex` plug-ins, which wait for the owner's yes |

## 10. Git

The owner asked: "make sure you're putting all this new stuff on GIT". Looked up at 10:17 UTC; the repository is private.

| Branch on GitHub | Holds |
| --- | --- |
| `main`, `cachyos` | the port as far as it is merged, `check.py`, the eight notes and this plan (`docs/linux/audit`) |
| `backup/<package>` | what each engineer has, committed or not, every five minutes (`/home/user/tools/backup.sh`) |
| `backup/notes` | the sheets, the rules, the tools, the newest form of this plan |
| `upstream`, `paused-first-version` | as described in `CLAUDE.md` |

Left to do:

- `backup.sh` ends by itself after 23 rounds, just under two hours. Start it again as long as somebody works. `backup_check.sh` compares what arrived.
- Copy this plan into the tree once more when the port is done (the copy there is the form of 10:15 UTC): the `backup` branches are deleted then.
- Engineers still commit, one topic at a time. A snapshot saves the work, but says nothing about why.
- Files over 5 MB are left out of the snapshots on purpose, and git is no place for the finished package (GitHub refuses files over 100 MB). It goes into a release of the private repository. Whether a session may create one was not tried.
