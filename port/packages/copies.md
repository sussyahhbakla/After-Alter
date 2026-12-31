# Package `copies`: a copy of unsaved work is always made, always found again, and is as good as the project

Begin only when `leaving`, `session` and `footage` are on `cachyos`. The findings come from a review of the merged program: read them in full first, `python3 /home/user/tmp/interplay_show.py "read: files" "doubt: files" "read: threads-and-children" "doubt: threads-and-children"` (the numbers below are those of `read: files`; the second readers' corrections count more than the first text). Line numbers there are of commit `aaa87fb`.

What the owner must get: whatever ends the program (a crash, KDE's "Terminate", a log-out, the desktop gone, the power), the work since the last save is in a copy, the next start or the next opening of that project offers it, and what is opened from it can go on as the project it was.

In this order:
1. `[3]` (with `threads-and-children [0]`): the copy has to be on a disk within 4 s after SIGABRT and 8 s after SIGTERM, also where the project's folder does not answer. Write the one on this computer first, or both at once, and take the local one away when the other is there. Every error but "not found" ends the search for a free name at once. An untitled project whose copies go into a folder of the user's own choice has the same second place. Whoever is killed between the two: the report of the crash already names the one that is there. (`doubt: start-and-end`, verdict 2, says how: a shorter wait alone is wrong, because `rx.try_recv()` in `emergency.rs` returns without any copy while the project has not been read yet. Build the job first, then write.)
2. `[2]`: a copy on a disk or share that is not mounted yet at the start is not forgotten: it is handed on without looking, looked for on the thread `bae-left-copies`, kept in `away`, offered when its project is opened or its folder is back. `kept` and `opened` treat `away` like `before`. `[10]`: one share that does not answer holds up only its own copies. `[11]`: a copy beside a project makes only the last folder, never the project's own (an empty mount point).
3. `[4]`: a save that hangs (20 s) no longer blocks auto-save, a save to another folder, Quit, Open and the log-out. What the user is asked then: "The folder of the project does not answer", with Save As, Don't Save, Cancel.
4. `[5]`: an opened copy has the place of its project, for finding footage and for the next save.
5. `[1]`: the copy of an After Effects project saved over that project goes into the original file again (`encode_edits`), with its recorded paths and all BAE does not know. Where the original is gone, the sentence about it is said.
6. `[8]`: folder names that are no UTF-8 end nothing.
(`[0]` is repaired already.)

How it is tried: unit tests as the findings name them; and once in the running program with a folder that does not answer (`tools/linux` has none yet: a FUSE file system in Python or `sshfs` to a stopped `sshd` do, see `docs/linux/audit/media.md` for the one `footage` used), with `kill -ABRT`, then `kill -KILL` after 5 s, as KDE's "Terminate" does.

Files you own: `apps/bae/src/emergency.rs`, `apps/bae/src/autosave.rs` and `autosave/`, `apps/bae/src/document/saving.rs`, `apps/bae/src/session.rs`, the parts of `document.rs`, `files.rs`, `shell/ends_linux.rs`, `shell/mod.rs` the findings name, `crates/bae-platform/src/crash.rs`.
