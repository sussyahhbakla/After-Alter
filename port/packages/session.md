# Package `session`, step 1: file dialogs in front, nothing replaced without a question

Read `/home/user/port/audit/PLAN.md`: section 2 (corrections), section 3 (files several people need), 4.2 (this package, with edge cases, tests and what not to do), section 8. Where it differs from the notes, it is right. The long recipes are in `docs/linux/audit/shell.md`.
Also `/home/user/port/audit/plasma6.md`, if it is there: what a real Plasma 6 showed. It goes before all notes.

What the owner must get: File > Open, Save As, Import … show KDE's own dialog, in front of the program and staying there; the program never looks frozen; no file is ever replaced without exactly one question; the menu bar does not take the Tab key; the notice about a plug-in that could not be loaded does not come at every start.

This step, in this order:
1. `shell-7` with `ui-23` (Save As; a wrong step here loses a project: first the tests, then the change).
2. `shell-2` (dialogs through `kdialog`, tied to the window; else the portal as today). Every user gets this, because the window goes through XWayland by default (package `window`, being made now, not merged yet: try it with `WAYLAND_DISPLAY` set and winit told to use X11, as `shell.md` describes).
3. `shell-13` (menu titles take no keyboard focus; the bar takes no clicks while a question is open).
4. `ui-27` (double-click time from `kdeglobals`), small.
5. The notice "1 plug-in could not be loaded" at every start (`crates/bae-aex/src/lib.rs`: `load_installed`, `no_runner`): only for somebody who has `.aex` files in the plug-in folders, with a true sentence (this version cannot run After Effects plug-ins) instead of the one about antivirus programs. Nothing else about plug-ins: running them needs a decision of the owner.

Not in this step, because `window` and `desktop` are changing those files now: `shell-3`, `shell-9`, `shell-12`, `shell-15` (sheet `leaving`). Leave `main.rs`, `crash.rs`, `lib.rs` of `bae-platform` alone. In `shell/mod.rs` only the calls you need, a few lines.

Files you own: `apps/bae/src/shell/dialogs.rs` (the package `footage` adds about ten lines for `import`: it is merged first), the new `shell/file_dialog.rs`, `apps/bae/src/files.rs`, `crates/bae-ui/src/{menu_bar.rs,clicks.rs}`, the notice in `crates/bae-aex/src/lib.rs`.

The package will depend on `kdialog`; say it in your report, the package list belongs to `desktop`.

## Seen on a real Plasma 6 (added 13:55 UTC)

`/home/user/port/audit/plasma6.md` is finished (what the program from before this package did there; it goes before the notes). For this package:

- `shell-7`: with KDE's box "Automatically select filename extension" off, the type chosen in the dialog is lost as well: `.aep` chosen, a name without extension, and `.bae` was written. KDE remembers that the box is off. Look whether `kdialog` tells the chosen type
  in any way; if not, a name without extension should get the extension of the type that was offered first (the present type of the project), never silently another one than the project has, and the title bar shows it afterwards.
- With the box on, another existing `.aep` was asked about twice, by KDE and by BAE: once is right.
- `plasma-2`: a file window open, a click on BAE's close button: after 8 seconds Plasma offered to end BAE. It must not come, with `kdialog` and without it (the portal's dialog, where `kdialog` is not installed).
- A folder that does not exist (Create Proxy and "Output To:" propose one): the dialog has to open in the nearest folder that does. Whenever no dialog can be shown at all, a message says so (`man-3` in `docs/linux/audit/manual-faults.md`).
