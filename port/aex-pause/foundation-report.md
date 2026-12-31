# What the engineer of part A (foundation) reported, 31 December 2026, 14:49 UTC

PART A: THE FOUNDATION STANDS. /home/user/w/aex, branch work/aex, 16 commits on c06f3f0 (one merges cachyos), last 14fbbcd, tree clean. Read /home/user/w/aex/docs/linux/plugins-design.md first.

SEEN WORKING (Wine 9.0 and 11.23)
- /home/user/w/aex/tools/linux/aex_check.py over 152 files (3 frames at 8, 16, 32 bits, 480x270): 150 read, 150 effects, 150 rendered every frame (1,350); same with either Wine and with the release runner. The other two lie in a folder "(Fake)", which After Effects skips, too. Pictures equal between Wines except two effects with random grain. 61 effects change nothing with their own values. Tables, sheets: /home/user/tmp/aex/all9b.*, all11.*, all11r.*
- `describe`/`try`: 153 of 153 (not 154: SDK_Noise.aex is a dangling link).
- Fresh BAE, four plug-ins in its folder, no Wine folder yet, Wine 11.23: window after 2 s, prefix made behind it, effects there after 18 s; Effects & Presets, Effect Controls, viewer, save. `bae render` gives the window's picture: first time 17 s, then 0.9 s.
- No .aex files: no message, no Wine process, no prefix. No Wine: one notice, "Show Why" says `sudo pacman -S wine`.
- Costs: runner start 0.1-0.2 s, 8 MB; frame 3.3 ms in the plug-in (median, release runner).

BUILD, RUN
tools/linux/build_runner.sh [--release] [--samples]
cargo test -p bae -p bae-aex --test wine
BAE_WINEPREFIX=FOLDER tools/linux/aex_check.py PLUGINS --sheet out.png
Current Wine: https://github.com/Kron4ek/Wine-Builds/releases/download/11.23/wine-11.23-amd64-wow64.tar.xz; name it with BAE_WINE. Prefixes and downloads are deleted; small scripts for window visits are in /home/user/tmp/aex (look2.sh, do.sh).

TESTS
- Pass: bae-wine 10, bae-ipc 1 (2 in Wine), bae-aex-host 112, bae-aex 101+3+4, the 7 in Wine (each Wine).
- Runner's unit tests in Wine 9: 212 pass, 3 fail: Direct3D 12, code page 54936 (Wine has none), OpenGL without display.
- bae-shell: 536 pass, 5 fail, the same five as without my changes (file association, menu commands by script, switches just opened, glyph fonts, unwritable folder as root). bae without_a_window: one fails, FFmpeg 8's libraries are missing here (passes the import with them).
- fmt and clippy clean (Linux; Windows with -D warnings). `-p bae-aex` alone with -D warnings stops in bae-render, untouched here.

CHANGED FOR ALL SYSTEMS
- crates/bae-aex/src/effect.rs: a frame was read after the runner was released; viewer, thumbnail and playback then crashed BAE or mixed pictures. Now read before. Test fails without it.
- Render queue suite answers "stopped" while a plug-in sets up (NF plug-ins showed an alert).
- "Show Why" lists plug-ins with one reason together.

DIFFERENT FROM "DECIDED"
- Paths are translated at the runner's end, by Wine's own functions; new messages with paths go into bae-aex-host/src/paths.rs.
- `wineserver -p60` before each start in BAE's own prefix only.
- After a Wine update BAE updates its own prefix quietly; otherwise Wine asks about Mono and every plug-in waits.
- Before the runner's first line "runs in Wine ..." every fault counts as Wine's, not the plug-in's.
- New crates: bae-wine, bae-aex-samples. rust-toolchain.toml names x86_64-pc-windows-gnu.

SURPRISES IN WINE (more on the page)
- PeekNamedPipe always fails on input from Linux; runners ended themselves after ten seconds until a thread read stdin.
- Sections not on whole pages are copied into each process: 36 MB per runner, now 8.
- Wine 11 gives no Windows name for files in absent folders, and begins the reverse with two slashes. Test with both versions.
- `wineserver -k` of Wine 9 crashes with TMPDIR set.
- Without a display the prefix's first program spoils windows for later ones while the server lives.
- Exit codes have 8 bits.

NOT DONE, OR NOT TRIED
B1: xtask/src/util.rs:127 still leaves the runner out of Linux builds; Arch's `rust` lacks the Windows target, the package needs rustup. The release runner is one file of 4.3 MB and needs no MinGW library. No progress is shown while the prefix is made.
B2: CreateDesktop does not hide windows in Wine 9. Windows-only code: effect.rs:591 and 819, effect/dialog.rs:502, ipc.rs `windows`. OpenGL untried. "Options..." was tried only with NF-BurstLines, which opens no window.
B3: runner's tests/* do not run from Linux yet. Sample general plug-ins need a PiPL (tests/install/mod.rs). Untried: Wine updated while BAE runs, two different wineservers, full /dev/shm, 4K. PiPL names that are not UTF-8 lose letters (binary.rs, `letters`). Paths like C:\ inside a plug-in's own scripts are not translated. By Wine's source, files with * ? < > | " in their names cannot be opened.
In a user's own prefix Wine still asks about Mono after an update; the runner waits up to 180 s.

FOR MERGING
- work/session: scan.rs, catalog.rs, bae-aex/src/lib.rs, plugin_failures.rs. Take its "said only to who has .aex files" for a missing runner, but with another sentence than NOT_ON_LINUX; its count test (0 on Linux) no longer holds. Until then this branch posts a notice at every start if the runner is not beside BAE.
- work/footage: scan.rs.
- Now untrue on cachyos: docs/linux/STATUS.md:25, docs/user/en/linux.md:91 and 275-277.

MY MISTAKE
At 13:24, for a minute, the check ran the real plug-ins in a prefix inside /home/user/w/aex/target (git-ignored), not below /home/user/tmp. I stopped it and deleted that prefix; no .aex was copied into the checkout. The script now refuses to start without BAE_WINEPREFIX.

No licence check was touched. Nothing of mine is running.
