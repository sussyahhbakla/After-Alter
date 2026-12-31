# Package `shares`: projects and footage on network disks

Begin only when `footage`, `session` and `desktop` are on `cachyos`. The findings come from a review of the merged program: `python3 /home/user/tmp/interplay_show.py "read: files" "doubt: files"` (numbers below; the second reader's corrections count more). Line numbers there are of commit `aaa87fb`.

What the owner must get: footage chosen from a NAS in KDE's dialog, in Dolphin or in the program's media browser is there again after the next log-in; a NAS that is off or asleep never makes the window stand still, least of all at the start.

1. `[7]` is repaired in `apps/bae/src/recent.rs` (`Projects`): each project of the list is looked for on a thread of its own, the page waits 0.15 s at most, one that has not answered stays in the list. Only see that it holds with a real share that does not answer: at the start, with File > Open Recent and with Open Most Recent, and that opening that project then keeps the window alive.
2. `[6]` (`footage` has a first part of it in `Origin::of` of `mounts.rs`: look what is left): `/run/user/<n>/kio-fuse-XXXXXX/smb/<user@server>/<share>/…` (another name after every log-in) and `/run/user/<n>/gvfs/smb-share:…` are read as that server's share, without the user's name, and found again wherever it is now. What is recorded from now on should be what lasts: think about writing `smb://server/share/…` or `\\server\share\…` where After Effects and BetterEffects read it, and say in the report why you did or did not. Also what `autosave/left.rs` and the recent projects noted that way.
3. `[9]`: Revert reads on Open's thread (`FileOutcome::Read`), and the project stays when the file cannot be read. The two smaller cases named there, too.
4. `[12]`: Save As of a `.bae` from Windows keeps the way from the project to its footage.

Try it with a real Samba server on this machine and `kio-fuse` in the test bed `/home/user/tools/plasma/README.md` (`footage` did so: its report in `/home/user/tmp/footage`), and with a FUSE folder that does not answer.

Files you own: `crates/bae-platform/src/mounts.rs`, `crates/bae-package/src/embed.rs`, the parts of `ui/workspace.rs`, `files.rs`, `shell/mod.rs`, `crates/bae-ui-motion/src/{media_browser,import,script_services}.rs` the findings name.
