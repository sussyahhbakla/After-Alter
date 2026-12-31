# Package `desktop`: package, updater, start-up, KDE

Entries: everything in `docs/linux/audit/distribution.md` sections 1.3 and 2 to 4 (`4.1`, `4.2`, `4.4` to `4.13`; not `4.3`, the app id: package `window`), `gpu-13` in `gpu.md`.

What the owner must get: one file to install with `pacman -U` (or by a double click in KDE), after which BetterEffects is in the start menu with its icon, opens `.aep`, `.aepx`, `.aet`, `.bae` … by double
click, never offers or fetches upstream's builds, tells in a window what is missing when it cannot start, and is removed without a trace of the program (the user's own files stay).

Decisions:
- Package name `bettereffects-cachyos`, command `bae`, program in `/usr/lib/bae/`, architecture `x86_64`, built for the baseline x86-64 (no `-march=native`; an optional x86-64-v3
  build is fine as a switch of the script). `provides`/`conflicts` with nothing that is in a repository.
- `packaging/arch/ready/PKGBUILD` packs a finished build, `packaging/arch/source/PKGBUILD` builds from the tree. One command makes everything: `tools/linux/package.sh` (release build, `xtask dist`, makepkg or its Ubuntu version,
  check of the result, `SHA256SUMS`), working on Ubuntu without Arch and on CachyOS. It must work as root in a container, too (makepkg refuses root: use a throwaway user or `fakeroot` as the report found).
- FFmpeg: the package brings the LGPL 8.1 libraries in `/usr/lib/bae/ffmpeg/lib/` (names and sums as in `crates/bae-media/src/component/install.rs`; fetched when packing, checked by hash, never in git) with
  their licence. The program finds them itself (package `media`). `ffmpeg` of the system stays a dependency, for writing movies.
- Report a Problem: nothing goes to upstream from this copy. It opens a window with the text and a button to copy it.
- `assets/linux/install.sh` stays for people without pacman, with the same content.
- Never write into the user's `~/.config` for KDE at install time.

Files you own: `packaging/`, `assets/linux/`, `xtask/src/dist.rs` and its neighbours, `tools/linux/package.sh`, the updater's switches, About, Report a Problem, start-up errors (`apps/bae/src/main.rs`, `crates/bae-platform`), `crates/bae-platform/src/crash.rs`.

Useful: a release build of the whole program took 7 minutes and 5 GB here (thin LTO, 16 codegen units; `/home/user/tmp/release_build.sh` shows how it is kept within a memory limit). Do it at most twice, never while `free -m`
shows less than 7 GB available, in the background, with an own `CARGO_TARGET_DIR` under `/home/user/tmp/desktop` that you delete afterwards. For everything else use a debug build or the finished release program `/home/user/tmp/bae-release`.
An unpacked CachyOS and an Arch desktop are in `/tmp/claude-0/s/824852907853/scratchpad/roots/{cachyos-v3,arch-desktop}` (how to work in them: `distribution.md` section 3): install the package there with pacman, start the program from the menu entry's command, remove it again.
Mirrors of Arch and CachyOS cannot be reached from here: do not try other ways to them.
