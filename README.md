# Working notes of the CachyOS port

This branch (`backup/notes`) is not the program. It holds the plan and the helper scripts of the session that makes the
port, saved every few minutes in case its machine goes away. The program is on the branch `cachyos` (later `main`); start
with `CLAUDE.md` there.

## Where it stands (31 December 2026)

First round, one helper each. Task sheets: `port/packages/<name>.md`, rules for all of them: `port/BRIEF.md`, the
workflow that runs one: `port/port_package.js`. What a helper has so far, finished or not, is on `backup/<name>`.

| Package | What |
| --- | --- |
| gpu | graphics memory: no false "out of memory", real numbers |
| window | XWayland by default, floating panels, docking |
| fonts | fonts and emoji like the original |
| media | movies, pictures, sound |
| footage | footage paths, import, scripts |
| desktop | package for CachyOS, start menu, file types, updater off |
| deblur | the missing effect Camera-Shake Deblur |
| manual | English manual, step 1 (the pages) |

Beside them: the audit's plan (`port/audit/PLAN.md` once it is there) and a real Plasma 6 to test on
(`port/packages/plasma.md`, `tools/plasma/`).

Second round, in this order: `frames` (after gpu), `session` (after window and desktop), `input`, `drops`, `panels`
(after window), `hwvideo` (after media), `tests` (after the first round), `manual` step 2 (last).

Then: a package, tried on Plasma 6, an independent review, `docs/linux/STATUS.md` brought up to date, `main` moved to
`cachyos`, a release in the private repository with install instructions.

**Waiting for the owner's yes:** After Effects plug-ins (`.aex`) through Wine. The permission check of the session (auto
mode) refused it; do not start it without that yes.

## To go on from here on another machine

```sh
git worktree add ../w/gpu -b work/gpu origin/backup/gpu     # a helper's work as it was at the last snapshot
```

Snapshots are commits that nobody checked. Look through the difference to `cachyos`, finish the package by its task
sheet, squash, run `tools/linux/check.py`, merge, then delete `backup/<name>`.
