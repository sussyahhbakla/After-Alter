# Going on with the plug-ins

The build folder of `/home/user/w/aex` is gone (31 December, 17:15 UTC: the disk was full, and after the merges nearly all of it is built anew anyway). An empty one:
`rm -rf /home/user/overlay/aex && mkdir -p /home/user/w/aex/target && tools/mount_target.sh aex /home/user/w/aex/target`: it begins with the newest shared layer (`tools/newbase.sh`).

State: `work/aex` holds the finished foundation (part A). B1 (`aex-install`), B2 (`aex-windows`), B3 (`aex-real`) have not begun, apart from one small change of B3:
`0001-examiner-...patch` here, on top of 14fbbcd, and its little scripts in `scripts-real/`.

0. **Done at 20:55 UTC:** the joined program (branch `rehearsal` = all nine parts in the state of 20:41 UTC) is merged into `work/aex`, the conflicts are resolved, format and `Cargo.lock` are right. It was not
   compiled yet. A sentence of `session` that none runs on Linux became `RUNNER_GONE`: BAE without its own `bae-aex-runner.exe`. What comes to `cachyos` later is merged as usual.
1. In `/home/user/w/aex`: `git merge cachyos` (conflicts with `session`: `plugin_failures.rs`, `crates/bae-aex/src/lib.rs`; with `footage`: `scan.rs`; the report says which side to take). Build
   `cargo build -p bae`, `tools/linux/build_runner.sh --samples`, `cargo test -p bae -p bae-aex --no-run`; run the plug-in tests.
2. The three parts need this build folder without copying it (a copy is 2.4 GB for each, which filled the disk): make a layer of it. `umount` its target, move `overlay/aex/up` to `/home/user/warm/aex`, mount
   it again with that as the first lower folder (`tools/mount_target.sh` shows how), and mount the targets of `aex-install`, `aex-windows`, `aex-real` with the same lower folders. The times of the sources come
   from `tools/times.py save /home/user/w/aex FILE`, then `times.py set CHECKOUT FILE`. (`snapshot.py` here is what B1's engineer had made for it.)
3. `aex.js`: in the prompt of the parts replace "Make the checkout first: ... (cp -a) ..." by "The checkout is there, with a build folder that begins as the foundation's", and mention the patch to `aex-real`.
4. `Workflow({scriptPath: "/home/user/port/aex.js", resumeFromRunId: "wf_20c87524-a2c"})` in the same session: the foundation comes from the cache. In another session put `foundation-report.md` into the script instead.
5. Wine 11.23 to test with: https://github.com/Kron4ek/Wine-Builds/releases/download/11.23/wine-11.23-amd64-wow64.tar.xz (750 MB unpacked; a prefix 650 MB more). One copy for all three is enough.

Watch the disk: each of the three needs 2 to 3 GB.
