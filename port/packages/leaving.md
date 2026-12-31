# Package `leaving` (`session`, step 2): log-out, shutdown, kill, start errors

After `window`, `desktop` and `session` are merged. **The first version for the owner waits for this package**, at least for its first four steps.

Read `/home/user/port/audit/plasma6.md` first, section 3 "plasma-3" and "plasma-4", section 5, and section 6 (how to try it on the Plasma 6 bed): it was measured there and goes before everything else. Then `/home/user/port/audit/PLAN.md` 4.2 (`shell-3`, the rest of
`shell-9`, `shell-12`, `shell-15`: edge cases and tests). **The order in the plan is wrong for `shell-3`:** signals come 10 seconds after the X server is gone, so they do not help at a log-out.

What was seen: the owner shuts the computer down with unsaved work, nobody asks, the program is gone after a second, and in 3 of 4 cases the work is gone, too. With nothing unsaved the next start spoke of a crash.

What the owner must get: when they log out, restart or shut down with unsaved work, BAE asks as After Effects does, and "Cancel" stops the log-out; whatever else ends the program (kill, a crash of the desktop, "Log Out Anyway"), a copy is there and is offered at the next start, the newest
one and never an older one as if it were the last; with nothing unsaved the next start says nothing; when the program cannot start, a window says why and what to do; a project opened by double click brings the program to the front; after an update everything still works until the program is started anew.

In this order:
1. **Being asked** through KDE's session protocol (XSMP; `libSM.so.6`, `libICE.so.6` opened at run time, no new hard dependency). It works on Plasma 6; `/home/user/tmp/plasma/files/xsmp.py` does it in 60 lines. (GNOME and others: nothing gets worse without it.)
2. **The connection to the X server breaks** without notice: a handler for that, a copy, no "crash" at the next start, with a sentence of its own. The same natively in `exiting()`.
3. **Signals** (SIGTERM, SIGINT, SIGHUP; look at the idea about SIGABRT from Plasma's "Terminate").
4. **The next start** offers the newest copy, never an older one as the last work.
5. `plasma-4` (a log-out closes undocked panels for good), the rest of `shell-9`, `shell-12`, `shell-15`.
6. Look whether `shell-20`, `shell-21`, `shell-22` are done by `footage`, `fonts`, `media`, and finish what is not.

Files you own: `apps/bae/src/{emergency.rs,session.rs}`, `apps/bae/src/shell/leaving.rs`, `crates/bae-platform/src/{process.rs,single_instance.rs,session_end.rs,crash.rs}`, `crates/bae-plugin/src/native/runner.rs`, the first lines of `apps/bae/src/main.rs`.

Try the release program too: it aborts on a panic (`Cargo.toml`, `panic = "abort"`), test programs unwind.
