# What was missing on Linux (31 December 2026)

Notes of the search for everything the program could not do, or did wrong, on Linux after the first port
(commit `5f0a03c`). One file per area. Each entry has a number (`gpu-1`, `ui-3`), where the code is, how
macOS and Windows do it, how to do it here, and how to test it. Line numbers are of that commit.

They are kept for whoever works on one of these places later: they hold recipes that took long to find,
such as running the program on a real Wayland desktop without a screen (`ui.md`, section 0), pretending a
graphics card (`gpu.md`, appendix) or answering file dialogs in a test (`tests.md`, section 6).

What has been done since: `../STATUS.md` and the history of the files.

[PLAN.md](PLAN.md) puts the eight notes together: what was corrected in them, who does what in which order, what the first
version needs, and a list of ten minutes for the owner's own computer.

[manual-faults.md](manual-faults.md) (`man-1` to `man-44`) came later: what turned out to be wrong while the English manual was written, on every system.

[plasma6.md](plasma6.md) is what a real Plasma 6.8 (Arch Linux) showed, with pictures in [plasma6/](plasma6): the program from before the first packages were merged, natively and through XWayland. Where it differs from
another note, it is right. New there: `plasma-1` to `plasma-6`.
