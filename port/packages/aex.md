# Package `aex`: After Effects plug-ins (`.aex`) on Linux, through Wine

**The owner decided it** (31 December, in their own words: "Yeah, build plugin support."). What they agreed to, and nothing beyond it:

1. a small Windows program that loads `.aex` plug-ins inside Wine;
2. trying it with free plug-ins on this temporary machine;
3. a command that runs plug-in installers in a separate Wine folder and tells them After Effects is installed;
4. the result on its own branch in the owner's private repository (`work/aex`; the coordinator pushes and merges).

What the owner must get: put `.aex` files into a folder, or give BAE the installer the plug-in came with. The effects then are in the Effects menu and in Effects & Presets, their parameters
in Effect Controls, projects made with them in After Effects show the right picture, previews and exports use them. A plug-in that crashes or hangs never takes the program or the project with it.
Nothing that costs time or shows a message for somebody who has no `.aex` files.

## Limits

- Free plug-ins only, from hosts this machine may reach, whose licence allows trying them. No accounts, no mail addresses, no forms, nothing about the owner. A refused host stays refused.
- **Never** weaken, patch or get around a plug-in's licence check, trial limit or activation, and nothing that helps with it. A plug-in that wants a licence shows its own window, and that is that.
- Third-party plug-ins and installers run only inside Wine, in a prefix below `/home/user/tmp/aex`. Never copy them into the checkout (it is saved to the repository every five minutes).
- No Adobe SDK text, headers or binaries, no Microsoft SDK. `after-effects-sys` (in Cargo.lock already) has the bindings; Windows programs are built with MinGW (`x86_64-pc-windows-gnu`).
- No plug-in code in a native process of BAE. Only the runner inside Wine loads it.

## What is there

`docs/spec/aex-compat.md` (Chinese, 1,072 lines) describes the whole design; `docs/user/ae-plugins.md` what Windows users get. In short: `bae-aex` (in the app) finds plug-ins, registers effects and
renders with them; `bae-aex-host` has the protocol (`ipc.rs`), the folder search (`scan.rs`), reading PiPL resources without running anything (`binary.rs`) and the windows plug-ins open (`windows.rs`);
`bae-aex-runner` is the process that loads one plug-in and speaks length-prefixed JSON over stdin/stdout; frames are in shared memory (`crates/bae-ipc/src/shm.rs`: Unix passes a descriptor over
the stdin socket, Windows names a mapping). `bae-platform/src/unseen.rs` starts the runner on a desktop nobody sees (Windows). `Runner::started` in `ipc.rs` (about line 2228) is where it is started.
The Linux build leaves the runner out (`xtask/src/util.rs:127`), so nothing of it ever ran on Linux.

Here: Wine 9.0 (`/usr/bin/wine`), MinGW GCC 13 (posix and win32), `rustup target add x86_64-pc-windows-gnu` works. CachyOS has a much newer Wine (10 or 11, built in the "new WoW64" way: no separate 32-bit loader).
Test with one of these too: `https://github.com/Kron4ek/Wine-Builds` has them as release files (the releases web page is refused here, direct downloads of release files work; the search API or `git ls-remote --tags` name the versions).
Known here: Wine 9 crashes with `TMPDIR=/tmp` set, so take TMPDIR out of its environment.

Real plug-ins, S = /tmp/claude-0/s/824852907853/scratchpad: 152 MIT ones in `$S/ref/fs-plugins/NF-Plugins_release` with their C++ sources in `$S/ref/fs-plugins`, `$S/ref/peek/lachrymaLF_Coloramen/AEColorPicker.aex`,
`$S/ref/aexlo/fixtures/plugins/windows/SDK_Noise.aex`. BAE's own samples: `crates/bae-aex-runner/examples/*` (among them `examiner`, which asks its host for everything; `tests/examiner/ae-26.2.1.tsv` has After Effects' own
answers), `crates/bae-aex-host/tests/data/glow.aex`. Plug-in guide: `$S/ref/plugin-guide/docs`. A Rust host to compare with (MIT): `$S/ref/aexlo`.

## Decided (change it only with evidence, and say so)

- **Start.** `wine <bae-aex-runner.exe>` as a child process of BAE, one per plug-in file as on Windows. Its environment: `WINEPREFIX`, `WINEDEBUG=-all` (more when somebody looks for a fault), no `TMPDIR`, no library paths of
  BAE's own FFmpeg, a UTF-8 locale, `winemenubuilder.exe=d` in `WINEDLLOVERRIDES` (no plug-in installer may put entries into the owner's KDE menu or change what opens which file).
  stdin/stdout are pipes; look whether a Unix socket works as stdin in Wine, otherwise use pipes for this runner.
- **It ends with BAE**, also when BAE is killed and the plug-in stands in a window: the runner sees the end of its stdin on a thread of its own and ends its process. (Not `PR_SET_PDEATHSIG`: it fires when the *thread* that started the
  child ends.) Nothing may be left running, nor a wineserver for long.
- **Frames.** One piece of memory both sides map: the runner opens the host's file by a Unix path (`\\?\unix\proc\<pid>\fd\<n>` if Wine opens it, so that nothing can be left behind; else a file with mode 0600 in `/dev/shm`,
  deleted as soon as the runner has it, leftovers of dead processes removed at start), `CreateFileMappingW`, `MapViewOfFile`. Prove with a test that each side sees what the other writes, without copying through a file on disk.
- **Which Wine.** `BAE_WINE`, then `wine` in PATH, then the places `wine-cachyos` uses. None there: nothing is said unless there are `.aex` files; then one notice that says what to do (`sudo pacman -S wine`), once.
- **Which prefix.** BAE's own, `wine` in BAE's data folder (`~/.local/share/bae/wine`), made on first need in the background, without Wine's windows about Mono and Gecko. `BAE_WINEPREFIX` names another one.
  A plug-in found inside another prefix (`~/.wine/drive_c/…`, where a double-click on an installer in Dolphin puts it) runs in *that* prefix: its licence and settings are there. BAE changes nothing in it.
  Prefixes of Steam/Proton are left alone.
- **Folders.** BAE's own folder for plug-ins first (`~/.local/share/bae/Plug-ins`, see `AppDirs::own_folders`; make it, so that there is a folder to drop files into), then in BAE's prefix and in `~/.wine` the folders After Effects uses on Windows
  (`C:\Program Files\Adobe\Adobe After Effects <year>\Support Files\Plug-ins`, `C:\Program Files\Adobe\Common\Plug-ins\7.0\MediaCore`), those added in the preferences, `BAE_AEX_PLUGIN_PATH`. Extension and folder names without regard to upper and lower case.
- **Paths.** Translated in one place, where BAE speaks to the runner: inside a prefix `C:\…` (a plug-in looks for its data beside itself and compares paths), else `Z:\…`; back again for every path a plug-in gives. Umlauts, Chinese, spaces, `:` in names.
- **Graphics card.** First without: plug-ins are told there is none and use the processor. DirectX, OpenCL, CUDA inside Wine only if it is shown to work and cannot hurt; then off by default behind a switch. OpenGL is another matter: plug-ins make their own context
  (Optical Flares, Saber, Element 3D do), and it has to work, also in the runners whose windows nobody sees (Wine without a display has no OpenGL).
- **Small and beside.** The Windows and macOS code stays as it is; what is Linux's goes into files of its own (`wine.rs` or a small crate `bae-wine`), so that the next BetterEffects release merges.

## The parts

**A `aex` (first, alone): the foundation.** The runner builds for `x86_64-pc-windows-gnu` and runs in Wine; host side for Linux (start, end, memory, paths, prefix, search in the folders above); CPU and memory watching of the runner as on Windows
(`/proc/<pid>`); the app registers effects on Linux and renders a real project frame with `NF` plug-ins from the command line and in the window. Tests that run the runner in Wine (skipped with a line that says so where there is no Wine or no Windows runner). A script
`tools/linux/aex_check.py FOLDER` that takes every `.aex` below a folder and prints a table: read, effects, rendered, crashed, time per frame. `tools/linux/` gets the command that builds the Windows runner (`build_runner.sh`), used by tests, script and package.
Finish this quickly and solidly: three others build on it.

**B1 `aex-install`: getting plug-ins in.** `bae plugins install FILE…` (`.aex`, `.zip`, `.exe`, `.msi`; look first at what `bae plugin` does, and choose the name that fits), the same from **Preferences ▸ Plug-ins & Script Folders** (button and list; what is not used and why), plug-ins dropped onto the
window. Installers run in BAE's prefix, which gets the registry values and folders installers look for (`HKLM\SOFTWARE\Adobe\After Effects\<version>`: `InstallPath`, `CommonPluginInstallPath`, `PluginInstallPath`; what `scan.rs` reads on Windows; several versions if installers want it), so that they believe After Effects is there; afterwards the
folders are searched again and it is said what came in. An installer's window is in front of BAE and has the keyboard. Test with real installers that are free to use and reachable, and with small ones made here (Inno Setup and NSIS are the usual kinds; `makensis` is in Ubuntu). `bae plugins list`. Making the prefix takes a while: progress,
cancel, never the interface thread; a failed one is repaired or made again. Dialogs at the size of the screen's scale (`LogPixels` from the scale; Wine does not look at `Xft.dpi`). `xtask dist` for Linux takes the runner with it; notes for the package (`desktop` owns `PKGBUILD`: `wine` as optional dependency, MinGW to build).
`docs/linux/plugins.md` in English for the owner: how to install a plug-in, what works, what to do when not.

**B2 `aex-windows`: what plug-ins open and draw.** What `bae-platform/src/unseen.rs` and `bae-aex-host/src/windows.rs` do on Windows, on Linux: windows a plug-in opens unasked (while it is read, while it renders) are not seen and never take the keyboard, and BAE says that a plug-in waits for the user (`apps/bae/src/plugin_waits.rs`);
"Options…" and other clicks open the plug-in's window in front of BAE's (belongs to it: `WM_TRANSIENT_FOR`; X11 and Wayland), with keyboard, and BAE goes on when it closes. On Windows BAE watches from outside; in Wine the runner has to do it from inside (a desktop of its own by `CreateDesktopW`, listing its own windows) and tell the host.
Crash windows of Wine (`winedbg`) never appear. Custom controls in Effect Controls (drawbot), handles in the viewer, keyboard and mouse in them, cursors, clipboard. General plug-ins that stay (`stay.rs`, FX Console). OpenGL plug-ins, seen and unseen. Then, last: whether GPU rendering inside Wine is worth offering.

**B3 `aex-real`: does it do the same as on Windows.** BAE's own tests of the runner (`crates/bae-aex-runner/tests/*`, `crates/bae-aex/tests/*`) with their sample plug-ins built for Windows, run in Wine from `cargo test` on Linux; `examiner` in BAE under Wine against After Effects' answers, with every difference explained. The 154 real plug-ins: each rendered at 8, 16 and 32 bits
with default and with changed parameters, over two layers, with keyframes, from a project saved and opened again; pictures compared with what their sources compute (write the same in a small script for a good part of them), and looked at. Free plug-ins of other makers that can be reached, as different as possible (built with other compilers, with DLLs beside them, with
OpenGL, with sequence data, with sound). Then what goes wrong in life: a plug-in that crashes, hangs, fills the memory, writes to stdout; `kill -9` for the runner, for the wineserver, for BAE; two BAEs at once; Wine updated between two starts; full `/dev/shm`; 4K; eight runners at once. Speed: the time to start a runner (keep a wineserver while BAE runs, if that helps), per frame against the
same work natively, first search with 150 plug-ins. Repair what is wrong in the runner or the host.

After that one engineer puts the three branches together on `work/aex`; two others check; repairs; last look.

## Practical

- `/home/user/tools/worktree.sh aex-install work/aex` makes the checkout of a part from the foundation's branch. The Windows build is in `target/x86_64-pc-windows-gnu`; copy that folder from `/home/user/w/aex/target` into the new checkout's `target` first (`cp -a`), it saves building all libraries again.
- Builds for Windows go through the same queue (`PATH=/home/user/tools/bin:$PATH cargo build --target x86_64-pc-windows-gnu -p bae-aex-runner`; if the wrapper gets in the way, take a slot yourself as it does, never build past the queue).
- `WINEPREFIX` below `/home/user/tmp/aex*/`, `Xvfb -displayfd` for windows, `wineserver -k` with your own `WINEPREFIX` at the end. Prefixes are 300 MB to 1 GB: one or two each, delete what you no longer need. The disk is short.
- Files others change now: `crates/bae-aex/src/lib.rs` (the notice in `load_installed`/`no_runner`: package `session`), `apps/bae/src/shell/dialogs.rs` (`session`, `footage`), `crates/bae-prefs` (`fonts`, `media` a little; `pages.rs` is generated by `crates/bae-prefs/gen/pages.py`), `xtask`, `packaging/` (`desktop`). Few lines there, close together.

## Found by the review of the merged program
- `crates/bae-aex/src/effect.rs:3938` (`memory_buffer`) finds a runner's graphics buffers by the memory's id only, not by the graphics context. After a lost card BAE goes on with a new device (`bae_gpu::Context` stays, its device is another): remember the context or its generation beside the id, or a plug-in goes on with buffers of the lost card. Try it with `BAE_GPU_VALIDATION=0` (a debug build behaves like a release build then) and `BAE_DEBUG_LOSE_CARD=<file>` while a plug-in draws.
