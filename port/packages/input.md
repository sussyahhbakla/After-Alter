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

Read `/home/user/port/audit/PLAN.md` 4.8 (and sections 2, 3) first; where it differs from the notes, it is right.

## Keys that the table calls missing (added 10:40 UTC)

The owner asked for the same keys as in After Effects. `docs/ui/ae-commands.md` has 42 rows of shortcuts that are not marked as done. Pressed in the running program on 31 December: 1, 2, 3 (camera tools), 4, 5, 6 (3D gizmo) and Ctrl+T work, the table is out of date there. Still to do:

- `apps/bae/src/acceptance/shortcut_sweep.rs` presses every shortcut and says which does nothing. It is switched off on Linux and was never run here: run it first.
- Return in the Timeline (rename the selected layer), Shift+1, Shift+2, Shift+3 (next camera tool of the group), Ctrl+Shift+1 (After Effects: the older gizmo; here the picture did not change after 6), F10, moving and selecting by words in the text tool (Ctrl+arrow keys, Ctrl+Shift+arrow keys): try each, repair what does nothing.
- The tracker's 18 keys (`ui-17`) and the console (Ctrl+F12), if a console is within reach: the program has a script window already.
- Correct the table where a key works (`crates/bae-catalog/src/`; the rows that say another part of the program binds them), because Edit > Keyboard Shortcuts and the manual are made from it.
- `app.project.toolType` in a script run over MCP answers 9012 (selection tool) whatever tool is active: look whether scripts run from the window get the right one.

A ready script that opens the program, makes a 3D layer and a camera and presses keys: `/home/user/port/packages/keys_try.py`.

## Found while the manual was written (added 12:50 UTC)

`man-27` to `man-30` in `docs/linux/audit/manual-faults.md` belong to this package: letters by their place on an American keyboard win over the letter that is printed on the key (German keyboard: Ctrl+Y undoes, Y takes the Zoom tool), Shift with the
number pad while NumLock is on, two names for the same key, a row of the table that is out of date. Whoever repairs `man-27` has to keep what works on an American keyboard and on AZERTY; Windows' and macOS' way of the same rule is in the code beside it.
After that look at `docs/user/en/shortcuts.md`, "Shortcuts that do nothing here", and make it true again.

## Seen on a real Plasma 6 (added 13:55 UTC; `/home/user/port/audit/plasma6.md`, "Keys, complete")

Exactly four of KDE's 110 keys clash with BAE's: Ctrl+Alt+T, Alt+`, Alt+Shift+`, Ctrl+F12. Ctrl+F7, F9 and F10 are free, other than `ui-18` says. Ctrl+V does nothing while the clipboard is empty or holds a picture although a layer was copied (`ui-3`): confirmed there.

## From the reports of the first round (added 17:16 UTC, 31 December)

- (Repaired by `session`; only look at it once.) **Tab in the program's own questions moves a focus nobody sees**: in "Save changes?" three Tabs and Space are "Don't Save", which throws the work away (`dialog.rs`, `alert_button`; seen by the engineer of `session`). Show the focus as a ring as
  After Effects and Windows do, begin on the first button, Enter = the default button, Space = the one with the ring, Esc = Cancel; a test that presses the keys.
- A menu that is open stays open when somebody clicks on a task bar that takes no keyboard (minor; found while reading `window`).
- After playing had just stopped `Home` and `Ctrl+S` were lost once in one of two runs of `tools/linux/tests/window_check.py` (not seen again): look for keys that come in the frame in which the preview ends.

- (Repaired by `session`: a menu that stayed painted behind a file dialog.)
- (Repaired on `work/repairs2`, commit `4da3654`, and seen in the running program: `ui-3`'s Ctrl+V. A layer that was copied is pasted while the clipboard holds a picture, nothing, or text. Still
  open of `ui-3`: pictures and vector art of other programs cannot be pasted.)
