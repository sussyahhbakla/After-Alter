# Package `session`: file dialogs, saving, log-out, start and end

Entries in `docs/linux/audit/shell.md`: `shell-2`, `shell-3`, `shell-7` (with `ui-23`), `shell-9` (with `distribution` 4.7 and `gpu-13`: the package `desktop` has begun this one, look at what is merged and finish it), `shell-12`, `shell-13`, `shell-15`,
`shell-20` (= `ae-content` 16, `ui-24`: look whether the package `footage` has done it), `shell-21` (= `gpu-12`, `ui-22`: look whether `fonts` has), `shell-22` (= `ui-15`), and of `shell-25` the double-click time and the preferences that do nothing on Linux.
Also `/home/user/port/audit/plasma6.md`, if it is there: what a real Plasma 6 showed about these.

What the owner must get: File > Open, Save As, Import … show KDE's own dialog, in front of the program and staying there; the program never looks frozen; no file is ever replaced without exactly one question; when the computer is shut down, logged out or the program is ended from
outside, the work is not lost: a copy is there and offered at the next start; when the program cannot start, a window says why and what to do.

Decisions:
- The window goes through XWayland by default (package `window`, merged before you), so `shell-2` is what every user gets: do it first and well. Follow the report's way (KDE's `kdialog` as an X11 program that belongs to our window; the portal in all other cases). The package then depends on `kdialog`
  (`packaging/`: add it). If `plasma6.md` found a better way on Plasma 6, take that and say why.
- `shell-3`: signals first (as the report describes), and then being asked at log-out like other programs (XSMP through `libSM`/`libICE` opened at run time), because through XWayland nobody else asks. If XSMP turns out not to work on Plasma 6 Wayland, say so and leave it out; the kept copy is the part that must work.
- Nothing may block the interface thread for good: a dialog program that hangs or dies must give the program back.
- The notice "1 plug-in could not be loaded" at every start on Linux comes from `crates/bae-aex/src/lib.rs` (`load_installed`, `no_runner`): the Linux build has no `bae-aex-runner`. Show it only to somebody who has `.aex` files in the plug-in folders, with a true sentence (this version cannot run After Effects plug-ins) instead of
  the one about antivirus programs. Nothing else about plug-ins: running them needs a decision of the owner.

Files you own: `apps/bae/src/shell/dialogs.rs`, a new `shell/file_dialog.rs`, `apps/bae/src/files.rs`, `apps/bae/src/emergency.rs`, `crates/bae-platform/src/{process,crash,single_instance}.rs`, `crates/bae-actions/src/files.rs`, `crates/bae-ui/src/menu_bar.rs` for `shell-13`.
