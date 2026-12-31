# Guide for Claude

This is the owner's private After Effects replacement for **CachyOS Linux**. It is a port of
[BetterEffects](https://github.com/FELIXDAD/BetterEffects) ("BAE" in the code and in the window; Rust,
Apache-2.0), which its authors publish for macOS and Windows only. A new session needs nothing but this
file to change the program and hand over a new version.

The owner wants to say what should be different and get it. So: do the work yourself, explain in plain
words and with pictures of the program, push everything to this private repository, and never publish
anything from it elsewhere.

## Where what is

| Branch | Holds |
| --- | --- |
| `main` | the program for CachyOS |
| `cachyos` | the same while the port is being made: finished parts are merged and tried here, then `main` follows |
| `upstream` | untouched BetterEffects releases, one commit each (without its `.github`, `AGENTS.md` and `CLAUDE.md`). Only for merging newer ones, see below |
| `download` | the owner's download page: the newest package and the one before, nothing of the program's source |
| `paused-first-version` | a C++ version begun before the port. Finished parts are in it, nobody uses it |
| `backup/…` | only while the port is being made: what each helper has, finished or not, saved every few minutes. `backup/notes` has the plan and says how to go on from there |

| You want to change | Look in |
| --- | --- |
| Panels, timeline, viewer, tools, dialogs, context menus | `crates/bae-ui-motion/src` (large; one folder or file per panel) |
| Look, widgets, docking, title bar, fonts of the interface | `crates/bae-ui/src` |
| Windows, menu bar, file dialogs, start and end of the program | `apps/bae/src/shell` (compiled by `crates/bae-shell`; `apps/bae` is only its `main`) |
| Which key does what, the menus' content | `crates/bae-catalog/src/{keys,menu}.rs` |
| Preferences | `crates/bae-prefs/src` |
| Effects | `crates/bae-effects/src/effects` with their WGSL shaders beside them or in `shaders/` |
| Layers, blend modes, mattes, 3D, motion blur, export | `crates/bae-render/src` |
| Keyframes, expressions | `crates/bae-anim/src` |
| Text and shapes | `crates/bae-text`, `crates/bae-vector` |
| Reading and writing `.aep`, `.ffx`, `.mogrt` | `crates/bae-interop-ae/src` |
| Finding the files a project names, also of a Windows or a Mac | `crates/bae-model/src/asset.rs`, `crates/bae-platform/src/mounts.rs` |
| Scripts (`.jsx`, `.jsxbin`, ScriptUI) | `crates/bae-extendscript` (language), `crates/bae-script` (After Effects' objects) |
| Movies, pictures, sound, audio output | `crates/bae-media/src` (`component/` reads movies with FFmpeg's libraries, `linux_ffmpeg.rs` writes them with the `ffmpeg` program, `playback/server.rs` talks to PipeWire) |
| The graphics card: memory, a card that is lost | `crates/bae-gpu/src`; what the window does then: `recover_device` in `apps/bae/src/shell/mod.rs` |
| Log-out, crashes, copies of unsaved work | `crates/bae-platform/src/session_end*`, `apps/bae/src/shell/ends_linux.rs`, `apps/bae/src/emergency.rs` |
| The English manual, which `F1` opens | `docs/user/en`: one page per subject, each linked from `index.md`. `cargo xtask manual --out target/debug/manual` makes the pages for a debug build, packages have them |
| The package | `packaging/arch`, `xtask/src/dist.rs`, `tools/linux/package.sh` |
| After Effects plug-ins (`.aex`) | `crates/bae-aex` (in the app), `bae-aex-host` (protocol), `bae-aex-runner` (the process that loads them) |
| The project itself, undo | `crates/bae-model`; the operations on comps and layers: `crates/bae-motion` |

`docs/ARCHITECTURE.md` (Chinese) explains the design. What matters most: every change to a project is a
command of `bae-model`/`bae-motion`, so that undo, scripts and agents all work; interface crates only call
commands. Frames stay on the graphics card. Every text a user sees is written in English in the code and
gets its Chinese translation in the crate's table (`i18n.rs` or `const ZH`; tests of several crates complain
when one is missing, not of all).

Everything made for Linux is found with `git diff upstream main` and with
`grep -rn 'target_os = "linux"'`. Keep such changes small and beside the code of the other systems: that
is what makes the next merge of a BetterEffects release easy.

## Work on it

```sh
cargo build -p bae                     # target/debug/bae
tools/linux/window.sh start some.aep   # opens it on a virtual screen, no graphics card needed
tools/linux/window.sh shot /tmp/a.png  # look at it (then: key, click, type, drag, stop)
cargo run -p bae -- render --help      # renders without a window
cargo test -p bae -p <crate> --lib [name]      # or --test <file in tests/>; see below why "-p bae"
tools/linux/check.py                   # after every change: two minutes once it is built
tools/linux/check.py effects text      # the areas you touched (--list names them)
tools/linux/check.py full              # before a version goes to the owner
```

Name the program (`-p bae`) with every crate you test: cargo gives the libraries the options that the named
crates ask for, and builds half of them a second time when they are others than the program's.

`check.py` compares with After Effects' own pictures, opens the program and works it, and knows which tests
fail on a machine without a graphics card (`tools/linux/known-failures.txt`). Look at the program yourself as
well: a passing test says little about how something feels. `tools/linux/pretend_card/with.sh nvidia <command>`
runs it as if there were a card of NVIDIA's, AMD's or Intel's, with its memory full or its driver gone if you like.

Ubuntu and Debian need `libasound2-dev libxkbcommon-dev libwayland-dev libfontconfig1-dev pkg-config
libvulkan-dev mesa-vulkan-drivers xvfb xdotool openbox imagemagick ffmpeg`; `rustup` installs the right Rust by itself.
Give every checkout its own `target` folder: cargo reuses the output of another checkout otherwise. A debug
build takes about 10 GB of disk and the tests more; `~/.cargo/config.toml` with `[profile.dev]` and
`debug = false` saves a third.

## Hand over a new version

1. Commit everything: the number of the version is the time of the last commit (`0.2.14.r20261231.1618`), and the program says it
   in Help > About.
2. `tools/linux/check.py full` has to say "all is well".
3. `tools/linux/package.sh` builds, packs and looks at the result: a quarter of an hour on four processors, 5 GB of memory, 5 GB of
   disk. On Ubuntu and Debian it also needs `makepkg fakeroot libarchive-tools zstd`. In `target/package` is then the package for
   CachyOS (`bettereffects-cachyos-<version>-x86_64.pkg.tar.zst`), an archive for other systems, and a file `.debug`.
4. Push. Then put it on the owner's download page, the branch `download` of this private repository:
   `tools/linux/hand_over.sh target/package <a file with what is new, in a few plain sentences>`. (A session in the cloud may not make a
   release on GitHub.) Give the owner the link to the page, and say the same to them.

The page's branch keeps the `.debug` file of every version (in parts: `hand_over.sh` says how to put one together). A crash report
(`~/.local/state/bae/logs/crashes`) of that very version is read with it:
`python3 tools/crash/symbolize.py <report> --symbols <file>.debug`. `Help > Report a Problem...`, or `bae report` in a terminal, shows
what is to be known about the owner's computer.

## Take in a newer BetterEffects release

The branch `upstream` holds each release as it was published, and the program was merged from it. So git knows what both sides
changed, and a newer release is an ordinary merge:

```sh
git ls-remote --tags https://github.com/FELIXDAD/BetterEffects    # which releases there are
tools/linux/take_upstream.sh v0.2.15                              # puts one on the branch upstream, changes no file here
git merge upstream
```

- Never merge in a shallow clone (the script checks it): removed code would come back.
- Keep ours: `README.md`, `CLAUDE.md`, `docs/linux/`, `docs/user/en/`, `tools/linux/`, `packaging/`, the switch that turns the updater off
  (`SELF_UPDATE` in `crates/bae-platform/src/lib.rs`).
- Where both sides changed a place, take theirs first and put the Linux part back in: `git log upstream..main -- <file>`
  says why it is there.
- Upstream may bring its own Linux version one day. Compare it with ours then, area by area, and take the better one.
- Afterwards all checks, a look at the program with your own eyes, and only then a package. Push `upstream` too.
