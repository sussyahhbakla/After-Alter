# Test bed `plasma`: BAE on a real Arch Linux with KDE Plasma 6, inside this container

The owner runs CachyOS (Arch based, KDE Plasma 6 on Wayland). Until now everything was tried with Ubuntu's KWin 5.27 or without a desktop. Docker Hub has
`linuxserver/webtop:arch-kde` of 21 December 2026: Arch with Plasma 6 (plasma-desktop, KWin, Dolphin, Konsole, xdg-desktop-portal-kde, XWayland, Discover, Kate). That is the closest thing to the owner's computer that can be had here.

## 1. Build it

- Layers and digests: `/home/user/tmp/webtop-layers.json` (`arch-kde`); 0 to 8 are the base (940 MB), 9 is KDE (1.1 GB), 10 and 11 small. Nearly the same base is unpacked in `$S/roots/arch-desktop` (from `arch-xfce`, three hours older;
  `S=/tmp/claude-0/s/824852907853/scratchpad`). Others use that folder: never write into it. Use it read-only as the lower layer of an overlay and unpack only 9 to 11 over it, if the package versions fit (compare `var/lib/pacman/local`); else fetch the changed base too.
- `$S/pull.py` fetches layers and checks their sums; `docs/linux/audit/distribution.md` section 3 has the traps (links that become plain files with this container's `tar`, missing software Vulkan driver, how `$S/inroot.sh` enters such a folder). Mind `.wh.` files.
- Put it into `/home/user/plasma/`. Disk is short: at most 6 GB, delete the archives after unpacking. Downloaded files are untrusted: unpack into the folder only, run them only inside the root (own mount, pid and network namespace, no network).
- Mirrors of Arch and CachyOS are refused by the network settings: do not try other ways to them. Only what the image has.

## 2. Make it easy to use: `/home/user/tools/plasma/plasma.sh`

    plasma.sh start [--size 1920x1080] [--scale 1.5] [--x11]     a Plasma session: KWin (Wayland, with XWayland), plasmashell with its task bar, kglobalaccel, the portals, a session bus
    plasma.sh run COMMAND...          runs a command in the session (as the user of the session), in the background with a log
    plasma.sh shot FILE.png           a picture of the whole screen
    plasma.sh key|type|click|drag|wheel ...     as in /home/user/wt/aa/tools/linux/window.sh; drag slowly enough for real drag and drop
    plasma.sh windows                 the windows KWin knows: title, class, X11 or Wayland, place, active, order (KWin script or `qdbus6`)
    plasma.sh log | stop

- `STATE=<folder>` keeps two sessions apart, `/tmp/window-slot` places apply (`/home/user/tools/bin/window-slot`): at most two programs with a window at a time on this machine.
- KWin nested in an Xvfb of its own (`--x11-display`) can be worked with xdotool. If KWin 6 has no such backend in the image: `--virtual` with KWin's own `EIS`/fake input, or `kwin_wayland_wrapper` in weston; find what works.
- A user that is not root inside (Plasma behaves differently for root). Software drawing (llvmpipe, `KWIN_COMPOSE=Q` if needed; Mesa's lavapipe for Vulkan: the image has none, `$S/lvp` has Ubuntu's).
- `BAE=/home/user/tmp/bae-release` (release program of the state before the port's packages) or `/home/user/tmp/bae-now` (debug, newest): bind the file and `/home/user/wt/aa` read-only into the root.
- The session must be stopped completely by `stop` (only its own processes, by number). Memory: say how much a session takes.

## 3. Look at BAE there, and write down what is true

Read `docs/linux/audit/README.md`, then `windowing.md`, `shell.md` (`/home/user/port/audit/shell.md`) and sections of `ui.md`. Many statements there were made with KWin 5.27 or read in the source. Try on Plasma 6, natively (Wayland) and through XWayland (`WAYLAND_DISPLAY=` for BAE), with the present program:

1. Start from the menu entry (`assets/linux/*.desktop`, icon): right icon and name in the task bar, in Alt+Tab, in the title bar; size, title bar, maximise and back, close with unsaved work, second start with a file.
2. Scale 1, 1.25, 1.5, 2 (`--scale` or `kscreen-doctor`): sharp? right size through XWayland? is `Xft.dpi` set by Plasma itself?
3. Panels: pull one out, dock it again, does it stay in front, minimise with the main window, Alt+Tab, task bar.
4. File dialogs: Open and Save As with KDE's own dialog: in front, modal, behind after a click (shell-2), names, filters, the last folder; `kdialog` there or not in the image.
5. Drops from the real Dolphin: a picture, a movie, a folder, names with blanks and umlauts, onto Project, Timeline, viewer.
6. Keys KDE takes: Ctrl+Alt+T, Alt+`, Alt+Shift+`, Ctrl+F12, Meta and whatever else kglobalaccel has against `crates/bae-catalog/src/keys.rs`: compare the two lists completely (`kglobalshortcutsrc`, `qdbus6 org.kde.kglobalaccel`).
7. Clipboard both ways with Kate (text) and with a picture copied in Dolphin/Kate/Gwenview, if there; Klipper.
8. Log-out (`qdbus6 org.kde.Shutdown /Shutdown logout` or what 6.x has) with unsaved work in BAE, natively and through XWayland: is anybody asked, what is lost, in what order do things end (shell-3)?
9. Notifications, "Show in Folder" (Dolphin selects the file?), links opened with `xdg-open`, dark and light colour scheme.
10. The program in general in this root: `bae --version`, `gpu-info`, smoke test, does every library resolve (`ldd`), sound without a device (PipeWire is in the image: does BAE play into it? a null sink is enough).

Result: `/home/user/port/audit/plasma6.md`, in the style of the other reports: a table first (statement, other report's number, native, XWayland, how known), then only the new faults, each with what was seen, the likely cause in the source with file and line, and the way to repair it. Pictures of what matters
under `/home/user/port/audit/plasma6/` (WebP or PNG under 200 KB, at most 12). Then a section "How to use the test bed" for whoever checks a package later.

Rules: read `/home/user/port/BRIEF.md` first (machine, queue, style, no personal data). You change nothing in the program and nothing in `/home/user/wt/aa`, `/home/user/w/*`. Nothing of Wine or `.aex`. Put your own scratch files under `/home/user/tmp/plasma`.
