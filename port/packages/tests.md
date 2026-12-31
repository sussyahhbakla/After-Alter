# Package `tests`: the tests that are switched off, and one command to check everything

Entries: all of `docs/linux/audit/tests.md` (tests-1 to tests-10) except the movie tests (`tests-4`, `tests-6`: package `media`).

What the owner must get: whoever changes the program later (a new session that knows nothing) finds out with one command in a few minutes whether they broke something, and with a second one, longer, whether a version can go out.

Decisions:
- `tools/linux/check.sh`: `quick` (about two minutes on 4 cores after a build), `area <name>` (projects, effects, render, text, media, interface, desktop, package), `full`. It prints one line per part, keeps logs, ends with
  a plain summary, and compares with a list of the failures known on a machine without a card (`tools/linux/known-failures.txt`, each with its reason), so that a new failure stands out and a cured one is noticed.
- Switch on for Linux what is switched off (265 tests), and repair what then fails: a wrong expectation in the test, or a fault in the program. A fault in a file another package owns: repair it if it is small, else report it.
- Pretending a real card (`pretend/card.c`) becomes part of `tools/linux/`, so that the drawing path of real cards runs in the tests.
- Wayland and X11 windows: a handful of tests that start the program, press keys, drag a panel and compare pictures; robust against slow machines (wait for a state, not for a time).

Files you own: `tools/linux/*check*`, `tools/linux/tests/`, `apps/bae/src/acceptance`, `apps/bae/tests`, `cfg` lines of tests everywhere.

The report's proposed gates (section 7) are the starting point; keep their times in mind: `quick` must stay near two minutes.
Later sessions run in a container without a card, as root, on Ubuntu, with 4 cores, 15 GB of memory and about 30 GB of disk: the scripts must say at the start what is missing (packages, disk) and must not fill the disk.

Already there (made by the coordinator): `tools/linux/check.py` (`quick`, areas, `full`; it replaces the `check.sh` named above), `tools/linux/known-failures.txt`, `tools/linux/tests/{offline.py,pretend_card.c,window_check.py}`. Go on from these: try every area once, correct the lists and the times,
add what is missing (dialogs through a stand-in portal, a Wayland window, movies, the package), and keep the way it prints. `/home/user/tools/plasma/README.md` tells how to start a real Plasma 6 here; if that turns out to be of use for later sessions, put a script that fetches and starts it into `tools/linux/tests/`.

## The interface tests need more memory than a computer may have (added 13:20 UTC; done in `check.py` at 17:25: forty tests in a process. The question about the driver's or BAE's memory is still open)

One process that runs all 227 `acceptance::` tests with the software graphics driver grows to more than 5 GB, also with `--test-threads=1` (seen three times: ended by the system for lack of memory). `check.py` has to run them in
parts, a new process for each module or for each 40 tests, so that it stays below 2 GB each; and somebody should look once whether what stays in memory is the driver's (a device for each test) or BAE's own (a cache kept for
each device in a static): in the program itself there is one device, but after a lost card there is a second one.

## The Plasma 6 test bed belongs into the repository (added 14:00 UTC)

`/home/user/tools/plasma` (with `files/`, the small programs that stand in for BAE or ask KWin) starts a real Arch Linux with KDE Plasma 6 in a container and tries BAE on it. It was the best source of faults of the whole port. Put it into `tools/linux/plasma/` with its README, so that a later session can use it: without anybody's
binaries (it downloads them: `make-root.sh`, which was not run again from the start since its last changes: do that once), without absolute paths of this machine, and with one command that does the usual round: start from the menu, file windows, a panel out and in, a file from Dolphin, scale, log-out with unsaved work.

## Done by the coordinator at 17:25 UTC, commit "tools: the full check fits into 6 GB of disk and 15 GB of memory"

`check.py` builds areas in portions of twelve test programs and deletes each after it has run where less than 30 GB are free; `tests/pretend_card.c` is gone, `tools/linux/pretend_card` (card `plain`) does its work.
(The area `lint`, `cargo fmt --check` and clippy over the workspace, is on `work/repairs2`.) Still to do here: what else is named above.

## Steps for `tools/linux/tests/window_check.py` and `leaving_check.py` (added 18:55 UTC, from the review of the merged program)

Each was shown by hand and is repaired; without a test it can come back at the next merge:
- Full-screen preview (`workspaces.json` with `panels.preview.profiles[0].fullscreen = true`, Space, wait for `_NET_WM_STATE_FULLSCREEN`), SIGTERM: `window.json` says `fullscreen` false and the size from before; once more with the window maximized before: `maximized` true.
- Floating Project panel 300x260, project changed, right-click a composition (its menu is a window of its own), `wmctrl -i -c` on the main window: after a second no override-redirect window of BAE is mapped, and one Esc takes the question away.
- A stand-in `kdialog` that writes `xwininfo -root -tree` (with `WAYLAND_DISPLAY` set and `XDG_CURRENT_DESKTOP=KDE`): the same menu, keys s, Right, Return: no override-redirect window named "BAE" is mapped while the dialog is there. Ten times: without the repair it passes by chance.
- A second start without a display (`env -u DISPLAY -u WAYLAND_DISPLAY`) with a chosen graphics card leaves no `graphics-card-trying` in the state folder; a start that is killed while it opens the driver does.
- `BAE_DEBUG_STAND_STILL='what BAE had open'`, Ctrl+Q, another start with a file: it waits, becomes the one and opens the file; no box.
