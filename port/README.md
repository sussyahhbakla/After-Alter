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
| manual | English manual, step 1 (the pages): **merged** 31 December, 12:47 UTC. Step 2 (F1 opens it, checked again against the merged program) comes last |
| session | file dialogs in front, nothing replaced without a question (step 1; step 2 is `leaving`) |
| leaving | being asked at log-out and shutdown, a copy whatever ends the program, start errors. Begun at 13:55 UTC on 6d57c5d, a trial merge of `cachyos` with `desktop`, `window` and `session` as they were then; it merges `cachyos` when those are in |

The real Plasma 6 to test on is ready (`tools/plasma/`, its README and section 6 of `port/audit/plasma6.md` say how), and what it showed is sorted into the task sheets. **`leaving` is needed for the first
version**: at a log-out unsaved work is lost.

Builds wait in one line (`tools/bin/cargo`): what the first version does not need (`tools/later`) counts as if it had come a quarter of an hour later.

`port/audit/PLAN.md` puts everything together: section 4 has the packages, section 6 the order, what the first version for the owner
needs, and how to merge. In short: the first round, then `leaving`, then a first package tried on Plasma 6; after it `frames`,
`hwvideo`, `input`, `drops`, `panels`, `tests`, `manual` step 2, and an independent review.

Two new packages came out of the manual (`docs/linux/audit/manual-faults.md` on `cachyos`): `expressions` (can start as soon as the machine has room: when two of
the first round are finished) and `gaps` (after `media`, `footage`, `session` and `window` are merged).

**After Effects plug-ins (`.aex`) through Wine:** the owner said yes on 31 December ("Yeah, build plugin support."), after the permission
check of the session (auto mode) had refused it. Task sheet `port/packages/aex.md` (with the limits of what they agreed to), script
`port/aex.js`: foundation on `work/aex`, then `aex-install`, `aex-windows` and `aex-real` at the same time, put together, checked, repaired.
It is not needed for the first version the owner installs; it comes in as soon as it is good.

**Paused at 14:57 UTC**, because the disk was full and the first version needs the processors: part A (the foundation, `work/aex`, last commit 14fbbcd) is finished
and reported (`port/aex-pause/foundation-report.md`); B1 to B3 had run for six minutes only. Go on when the first round is merged: `port/aex-pause/README.md` says how.

## State at 19:40 UTC

- **`cachyos` (local, not pushed yet)** has the first of the nine merges: `desktop`. The others follow in the order fonts, footage, media, gpu, window, session, leaving, deblur as their checks end; each
  has a merge message in `port/merge/<name>.txt` and its known conflicts are in `port/merge/README.md`.
- **`backup/repairs2`** = `work/repairs2` (last commit `db7f20f`): my own repairs after the review of the merged program and after two re-readers (made on a trial merge, so they are cherry-picked onto `cachyos`
  after the merges: `git rev-list --reverse --no-merges 7de9ca6..work/repairs2`), and before them the two commits of the trial branch (`aaa87fb`, `7de9ca6`). All built, their tests pass; seen in the running
  program: a lost graphics card while playing and while the render queue works, F1 also on the start page, a layer pasted while the clipboard holds a picture or nothing.
- `port/merge/movie_names.py` is run once `media` is merged (it fits the state of 19:20 UTC): a movie has its final name only when it is complete.
- The review of the merged program (`port/interplay.js`) is finished. What it found and what is not repaired yet stands in `port/packages/copies.md` and `shares.md`; these two begin after the first version.
  (`leaving` and `footage` have repaired much of both meanwhile: compare first.)
- Then: `check.py`, `check.py lint` (new: formatter and linter over everything), `check.py full`, `tools/linux/package.sh`, `port/first_version.js` (six people try the finished package), repairs,
  release (`port/release-notes.md`). Last: an environment of the repository's own with `port/setup.sh` as its set-up script.

## State at 21:40 UTC

- The joined program (branch `rehearsal`) is `0aefb865` now: with the repairs of `session` (package finished, its checkout removed), `leaving` (eb1e17b7), `media` (6e9c87d7) and `window` (2ed64c64, one refinement still to come). It is
  being built. `fonts` comes next, as soon as everything there is committed.
- Render queue and movie files on 7b979849: all 117 tests passed.
- **The owner's download page is the branch `download`** (GitHub does not let a session like this one make releases: HTTP 403). `tools/linux/hand_over.sh FOLDER NOTES` puts a package there (tried with made-up packages and a local
  repository). README, manual and CLAUDE.md of the joined program say so. The text for the first version: `/home/user/port/release-notes.md`.
- Decisions for the repairs of `gpu` and `footage` are at the end of their task sheets.

## State at 21:12 UTC

- The joined program (branch `rehearsal`, now `7b979849`) **builds**; its window steps (18 of 18), the lost graphics card (8 of 8, new area step "lost card" in `check.py`) and the ways to end it (45 of 47) are right. The two
  that failed are known: one waited for a line of the log that `check.py` switches off, the other is the message "not connected" standing before the question about the copy; both are repaired in what `leaving` has not committed yet.
- The snapshots of 20:52 of window, fonts, media and leaving fit onto it without a conflict, also one after the other.
- `work/aex` has it already (`ecf736f4`).
- Next: (1) `/home/user/tmp/joined_queue.sh` (render queue and movie files; log `/home/user/tmp/rehearsal2.log`); (2) when the repairs of media, window, leaving and fonts are committed: merge them in one go, build once, then
  `/home/user/tools/check_in.sh /home/user/w/repairs` (quick; it keeps the clean-up away from its test programs), then `cachyos` goes there and is pushed.

## State at 20:55 UTC: the joined program goes first

All nine parts are joined in the local branch `rehearsal` (saved as `backup/repairs`; checkouts `/home/user/w/repairs`, which builds, and `/home/user/wt/trial2`): the merges in the state of 20:41 UTC with their messages, then my own commits, then
"A movie has its final name once it is complete". Nothing of it is done a second time:

1. It is built and checked (`check.py`, then `check.py lint`, the areas, `full`), and repaired there.
2. When it holds, `cachyos` moves to it (it begins at `cachyos`, so that is a fast-forward) and is pushed.
3. What a part commits after 20:41 UTC comes in by an ordinary merge of its branch, as soon as its *repair* is done; the last look goes on meanwhile and may bring one more. Message: `Merge work/<name>: what its
   checks found`.
4. When all parts have ended: once more `check.py full`, `cachyos` and `main` pushed, then the package.

## To go on from here on another machine

```sh
git worktree add ../w/gpu -b work/gpu origin/backup/gpu     # a helper's work as it was at the last snapshot
```

Snapshots are commits that nobody checked. Look through the difference to `cachyos`, finish the package by its task
sheet, squash, run `tools/linux/check.py`, merge, then delete `backup/<name>`.

## How a finished package gets into the program

1. Read the workflow's result: entries, checks, repairs, last look, `untested`, `for_the_owner`, `merge_notes`.
2. Look through the change oneself: `git diff cachyos...work/<name>` (big files, `.aex`, names of people or models, anything of
   Adobe's, texts without Chinese, changes to macOS and Windows).
3. In the checkout of `cachyos`, clean: `git -C /home/user/after-alter rev-parse --is-shallow-repository` must print `false`
   (else fetch the whole history first, or removed code may silently come back). Then `git merge --no-ff work/<name>`.
4. `tools/linux/check.py`, and the areas the package touched (`--list` names them).
5. `docs/linux/STATUS.md`: what works now. The sheet's `untested` goes there too.
6. Push `cachyos`, then `cachyos:main`. Take the checkout away (`tools/worktree.sh --remove <name>`).

Order: `port/audit/PLAN.md`, sections 3 and 6.

