# Distribution: network, self-update, CachyOS package, test userland

Read at commit `5f0a03c` of branch `cachyos` (/home/user/wt/aa). Line numbers move: search for the name too.
"Run" = I started the program or tool and saw it. "Read" = only seen in the code. Nothing in the tree was changed.
The program I ran is the debug build of that tree (made on Ubuntu 24.04), inside an unpacked Arch userland.

## 0. In short

1. No updater on Linux: one constant, five places (section 1.3). Today it would announce upstream's builds.
2. `xtask dist` forgets `market/` (13 shipped plug-ins: 10 effects, 34 presets in 3 packs) on Linux.
3. The windows have no app id: Plasma on Wayland cannot match them to the desktop file (icon, task bar, pinning).
4. When BAE cannot start (no graphics driver), Plasma shows nothing at all: the message needs `zenity`.
5. The package: both recipes below were run with makepkg; the ready-built one was installed with pacman in Arch.
   The ready-built one can be made on Ubuntu, so no Arch is needed in the session that builds.
6. Not run: a release build of the whole program (time, memory), real graphics cards, portals, sound, Plasma itself.

## 1. Network

### 1.1 By itself

| What | When | Where to | Governed by | Private copy |
| --- | --- | --- | --- | --- |
| New version of BAE | 40 s after the window, then every 6 h (`apps/bae/src/updates.rs:32-33`, `by_itself` :208, `look_for_versions` :228) | github.com/FELIXDAD/BetterEffects/releases/latest, then its downloads and `.sig` | `updates.check_automatically` (on); only if the folder counts as a package | OFF, in code |
| Plug-in catalogue and followed repositories | same clock, at most daily, only with a plug-in installed; the built-in ones count (`crates/bae-ui-market/src/service.rs:284`) | raw.githubusercontent.com/FELIXDAD/BetterEffects/market-catalog/catalog.signed; rimlight.studio/bae/market/catalog.signed (`crates/bae-market/src/market.rs:24-31`); github.com for followed ones (`github.rs`) | `updates.plug_ins_automatically` (on) and the one above | OFF by itself, stays on a click |

Run, with a stand-in `curl` that only writes down what it is asked:
- `LICENSE` and `ThirdPartyNotices/` beside the program: at 40 s it asked releases/latest and both catalogue
  addresses (each twice). User agent `BAE-update`; nothing about the user in it.
- without those two: no request in 65 s. Reason: `crates/bae-update/src/place.rs:36-64` calls a folder a package only
  if both are beside the program. `assets/linux/install.sh` puts both there, so its installs do ask.

A copy without upstream's signed `files.json` is `OwnCopy` (`crates/bae-update/src/own.rs:47`), and
`to_tell` (`updates.rs:376-384`) shows that box whatever the preferences say, with "Use the Official One". That is
exactly the nag, and the replacement, that must not happen here.

Not network, but listening on this computer only:
- agents (MCP): 127.0.0.1, random port, token, `mcp-endpoint.json` in the state folder; `agent.mcp_endpoint`, on
  (`apps/bae/src/agent_host.rs:5-7`). Keep: it lets Claude work the program.
- Illustrator link: 127.0.0.1, random port, no preference (`apps/bae/src/illustrator_link.rs:173`, started at
  `shell/mod.rs:945`). No use on Linux; may be left out there.
- one instance: a Unix socket (`crates/bae-platform/src/single_instance.rs`).

Crash reports stay on the computer: `~/.local/state/bae/logs/crashes`, 20 kept (`crates/bae-platform/src/crash.rs`).

### 1.2 On a click

| What | Where to | Keep? |
| --- | --- | --- |
| Window > Plug-in Market: look, pictures, install | catalogue addresses above, github.com | Keep. 19 plug-ins, all scripts/content, none has native code, so they fit Linux |
| Movie decoder download (`crates/bae-media/src/component/install.rs:20-34`; dialog `crates/bae-ui-motion/src/import/decoder.rs`) | github.com, FFmpeg-Builds linux64-lgpl-shared-8.1, 48,784,172 bytes, checked by sha256 | Keep: it is the way out when Arch moves to FFmpeg 9 |
| Help pages (`crates/bae-ui-motion/src/actions.rs:2552`) | github.com/FELIXDAD/BetterEffects/blob/dev/docs | Keep |
| Report a Problem, Feedback (`actions.rs:2505-2523`, `links.rs:52`) | upstream's issue form, filled with version, system, graphics card; sent only if the user presses the button there | Change, section 4.10 |
| About: website, video, QQ group, downloads (`apps/bae/src/ui/about.rs:40-47`, :409-422, :462-469) | github.com, rimlight.studio, bilibili.com, qm.qq.com | Drop the downloads, rest is harmless |
| Working together through a hub | the ws:// address the user types | Keep |
| Scripts: `Socket`, `system.callSystem` | whatever the script says; off until "Allow Scripts to Write Files and Access Network" | Keep |

### 1.3 Switching the updater off

One constant in `crates/bae-platform/src/lib.rs`, so that a merge of upstream stays easy:

```rust
/// Whether BAE replaces itself by newer versions. On Linux the package manager does.
pub const SELF_UPDATE: bool = cfg!(not(target_os = "linux"));
```

| Place | Change |
| --- | --- |
| `apps/bae/src/shell/mod.rs:579` | the arm `(Some(dirs), Some(_))` gets `if bae_platform::SELF_UPDATE`; `workspace.updates` is `None` then, which every other use already allows (:907, :966, :1045, :4352, :4405, :5193, :6385, :6453, :6462, :6582) |
| `apps/bae/src/main.rs:85`, `:210` | no `step_if_asked`, no `UpdateCliModule` (`bae update`) |
| `apps/bae/src/shell/menu.rs:242-247` | leave out `shell.help.check_updates`. Else the entry is there and does nothing (`workspace.rs` `check_for_updates` with `None`) |
| `apps/bae/src/ui/about.rs:418-431` | leave out "Check for Updates...", "What's New" and the download links |
| `crates/bae-prefs/src/pages.rs:28` (made by `crates/bae-prefs/gen/pages.py:138-154`) | the page "Updates" away on Linux. `without_buttons` (`crates/bae-ui/src/settings.rs:496`) hides buttons only: a `without_pages(&["updates"])` beside it is needed. Keep the keys in the schema: a preferences file from Windows has them |

What this does to plug-ins: `keep_up` and `set(busy, automatic)` are only called by `Updates`
(`updates.rs:234`, `hold`), and `automatic` starts as false. So nothing of the market happens by itself any more, and the
Market panel still looks and installs on a click. But `busy` is not set either: a plug-in the user updates while
BAE plays or renders is swapped at once. `shell/mod.rs:6385` calls `updates.hold(playing || busy)`: where there is no updater, call the
market service's `set(playing || busy, false)` there.

Tests that name these: `apps/bae/src/acceptance/menus.rs:136`, `acceptance/startup.rs:114-123`, `about.rs` tests from
:564, `crates/bae-prefs/src/tests.rs:27`.

Second lock, in the package: licences only in `/usr/share/licenses`, never beside the program. And `/usr/lib/bae`
belongs to root, so nothing could be replaced anyway.

Test: put a `curl` first in `PATH` that writes its arguments to a file and exits 7, start with
`LICENSE` + `ThirdPartyNotices/` beside the program, wait 65 s, the file must be empty. Then open the Market panel: now
it must ask for the catalogue.

## 2. The package

### 2.1 Dependencies

From `readelf -d` (linked) and from the names in the program that it opens while running. Names and versions were looked up in the
package database of an Arch image of 2026-12-19/21, except those marked (n): not in that image.

| Package | Why |
| --- | --- |
| glibc | linked; a program built on Ubuntu 24.04 asks for 2.39, Arch has 2.44 |
| libgcc | linked `libgcc_s.so.1`. Not `gcc-libs`: that is a collection now and pulls every runtime |
| fontconfig, as `libfontconfig.so` | linked. makepkg turns it into `libfontconfig.so=1-64` |
| alsa-lib, as `libasound.so` | linked, all sound goes through ALSA (cpal). Becomes `libasound.so=2-64` |
| vulkan-icd-loader, vulkan-driver | drawing. `vulkan-driver` is provided by vulkan-radeon, vulkan-intel, NVIDIA's utils and vulkan-swrast: whoever has a card already has one |
| wayland, libxkbcommon | window on Wayland (opened at run time) |
| libxkbcommon-x11, libx11, libxcb, libxcursor, libxi | window under X11/XWayland (opened at run time) |
| dbus, xdg-desktop-portal (n) | file dialogs: `rfd` opens `libdbus-1.so.3` and talks to the portal |
| xdg-utils | links, "show in folder" |
| hicolor-icon-theme | owner of the icon folders |
| curl, tar, xz | the program starts them: market, decoder |
| ffmpeg (n; name and 2:8.1.2 from a web search) | `ffmpeg` writes movies (any version), its libraries read them (only libavcodec 62, avformat 62, avutil 60, swresample 6) |

Optional: pipewire-alsa (n), xdg-desktop-portal-kde (n), wine (`wine-cachyos` provides it), noto-fonts-cjk, noto-fonts-emoji,
libcanberra (n), zenity (n). CachyOS's installer list for KDE has pipewire-alsa, xdg-desktop-portal, xdg-desktop-portal-kde,
noto-fonts, noto-fonts-cjk, noto-fonts-emoji, xdg-utils and kdialog, but not zenity and not ffmpeg by name.

Why `ffmpeg` without a library version: writing `libavcodec.so=62-64` would make pacman refuse the WHOLE system update on
the day Arch brings FFmpeg 9, until this package is removed. Without it the update goes through, BAE does not find the
libraries (`crates/bae-media/src/component/ffi.rs:222`) and offers its own decoder download. (makepkg cannot add the version by itself for
libraries that are not linked: `/usr/bin/makepkg` only looks at linked ones.)

To build: cargo, lld, git, pkgconf. `rust-version` is 1.100 (Cargo.toml:39). Both `rust` and `rustup` provide `cargo`. A web
search shows Arch's rust packages at 1.100.1 in December 2026; not checked on a real system. No clang needed (bindgen is only
for `after-effects-sys`, which the program does not contain).

### 2.2 Files

```
/usr/bin/bae -> ../lib/bae/bae          (current_exe() gives the real place: run)
/usr/lib/bae/bae
/usr/lib/bae/bae-aex-runner(.exe)       (from the plug-in work; looked for beside the program, crates/bae-aex/src/lib.rs:198-220)
/usr/lib/bae/market/catalog.signed, built-in/<id>/, packages/
/usr/share/applications/io.github.felixdad.bae.desktop
/usr/share/mime/packages/io.github.felixdad.bae.xml
/usr/share/icons/hicolor/<16..512>/apps/io.github.felixdad.bae.png, scalable/apps/io.github.felixdad.bae.svg
/usr/share/licenses/bae-cachyos/LICENSE, ThirdPartyNotices/
```

- The user's things stay out of it: `~/.config/bae`, `~/.local/share/bae` (plugins, Scripts), `~/.cache/bae`,
  `~/.local/state/bae` (`crates/bae-platform/src/dirs.rs:191-211`). Removing the package leaves them. Run: a folder the user made
  in `/usr/lib/bae/plugins` also survives an update and a removal.
- No `.install` file: pacman's own hooks refreshed file types, icons and desktop files (run).
- Do not create `/usr/lib/bae/plugins`: section 4.6.
- Package name: not one that may exist in the AUR, because `paru` (installed on CachyOS) updates packages by name. I could not look (host
  refused); `bae-cachyos` is my guess at a free one.

### 2.3 Recipe for a ready-built program

`packaging/arch/ready/PKGBUILD`. Run with makepkg 7.1 of CachyOS and with Ubuntu's `makepkg` 6.0.2; both packages installed with
`pacman -U` in Arch, program started from `/usr/bin/bae`, 207 files, `pacman -Qkk` clean. (ffmpeg and
xdg-desktop-portal were declared present with `--assume-installed`, that image lacks them.)

```bash
# Packs a program that is already built (cargo xtask dist, or a release of the private repository).
pkgname=bae-cachyos
pkgver=0.2.14
pkgrel=1
pkgdesc='Motion graphics and compositing that opens After Effects projects (private build)'
arch=('x86_64')
url='https://github.com/FELIXDAD/BetterEffects'
license=('Apache-2.0')
depends=(
  # linked (readelf -d): the sonames keep a library with another ABI from being installed under it
  'glibc' 'libgcc' 'libfontconfig.so' 'libasound.so'
  # opened while it runs: no window without them
  'vulkan-icd-loader' 'vulkan-driver'
  'wayland' 'libxkbcommon' 'libxkbcommon-x11'
  'libx11' 'libxcb' 'libxcursor' 'libxi'
  # file dialogs, links, desktop files
  'dbus' 'xdg-desktop-portal' 'xdg-utils' 'hicolor-icon-theme'
  # programs it starts
  'curl' 'tar' 'xz' 'ffmpeg'
)
optdepends=(
  'pipewire-alsa: sound through PipeWire'
  'xdg-desktop-portal-kde: file dialogs in Plasma'
  'wine: After Effects plug-ins for Windows (.aex)'
  'noto-fonts-cjk: Chinese, Japanese and Korean text'
  'noto-fonts-emoji: emoji in text layers'
  'libcanberra: sound when a render is finished'
  'zenity: messages when the window itself cannot open'
)
provides=("bae=$pkgver")
conflicts=('bae')
options=('!strip' '!debug' '!lto')
_dir="BAE-$pkgver-$CARCH-linux"
source=("$_dir.tar.gz")
sha256sums=('SKIP')

package() {
  cd "$srcdir/$_dir"
  local app="$pkgdir/usr/lib/bae"
  install -Dm755 bae "$app/bae"
  local more; for more in bae-aex-runner bae-aex-runner.exe; do
    [[ -e $more ]] && install -Dm755 "$more" "$app/$more"
  done
  cp -r --no-preserve=ownership market "$app/market"
  install -d "$pkgdir/usr/bin"
  ln -s ../lib/bae/bae "$pkgdir/usr/bin/bae"
  cp -r --no-preserve=ownership share "$pkgdir/usr/share"
  # Never LICENSE and ThirdPartyNotices beside the program: that is how the updater knows a folder it may replace.
  install -Dm644 LICENSE -t "$pkgdir/usr/share/licenses/$pkgname/"
  cp -r --no-preserve=ownership ThirdPartyNotices "$pkgdir/usr/share/licenses/$pkgname/"
  find "$pkgdir" -type d -exec chmod 755 {} +
}
```

The archive is what `cargo xtask dist` makes, once it packs `market/`, the icons and the runner (section 4.1).

### 2.4 Recipe that builds from the source tree

`packaging/arch/source/PKGBUILD`. Run up to the finished package with a stand-in for `cargo` that wrote down its arguments and handed over the
ready program; the compilation itself was NOT run.

```bash
# Builds BAE from the source tree this file is in (packaging/arch/source/PKGBUILD of the private
# repository) and packs it:   cd packaging/arch/source && makepkg -si
pkgname=bae-cachyos
pkgver=0.2.14
pkgrel=1
pkgdesc='Motion graphics and compositing that opens After Effects projects (private build)'
arch=('x86_64')
url='https://github.com/FELIXDAD/BetterEffects'
license=('Apache-2.0')
depends=(
  'glibc' 'libgcc' 'libfontconfig.so' 'libasound.so'
  'vulkan-icd-loader' 'vulkan-driver'
  'wayland' 'libxkbcommon' 'libxkbcommon-x11'
  'libx11' 'libxcb' 'libxcursor' 'libxi'
  'dbus' 'xdg-desktop-portal' 'xdg-utils' 'hicolor-icon-theme'
  'curl' 'tar' 'xz' 'ffmpeg'
)
optdepends=(
  'pipewire-alsa: sound through PipeWire'
  'xdg-desktop-portal-kde: file dialogs in Plasma'
  'wine: After Effects plug-ins for Windows (.aex)'
  'noto-fonts-cjk: Chinese, Japanese and Korean text'
  'noto-fonts-emoji: emoji in text layers'
  'libcanberra: sound when a render is finished'
  'zenity: messages when the window itself cannot open'
)
makedepends=('cargo' 'lld' 'git' 'pkgconf')
provides=('bae')
conflicts=('bae')
# !lto: makepkg's -flto=auto makes GCC bytecode of the C parts, which lld cannot link.
options=('!lto' '!debug')
_tree="$(git -C "$startdir" rev-parse --show-toplevel)"

pkgver() {
  cd "$_tree"
  local base
  base="$(sed -n '/^\[workspace\.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' Cargo.toml)"
  printf '%s.r%s.g%s' "$base" "$(git rev-list --count HEAD)" "$(git rev-parse --short=7 HEAD)"
}

_environment() {
  export CARGO_TARGET_DIR="$srcdir/target"   # stays between two runs: only what changed is built again
  export RUSTUP_TOOLCHAIN=stable             # not rust-toolchain.toml, which also fetches the Mac's and Windows' libraries
  # apps/bae/build.rs asks the linker for --icf=all, which only lld and gold know.
  export RUSTFLAGS="-C target-cpu=native -C link-arg=-fuse-ld=lld --remap-path-prefix=$_tree=/usr/src/bae"
  export BAE_BUILD_SHA="$(git -C "$_tree" rev-parse HEAD)"
  unset BAE_UPDATE_KEY BAE_UPDATE_RELEASES
}

prepare() {
  _environment
  cargo fetch --locked --manifest-path "$_tree/Cargo.toml" --target x86_64-unknown-linux-gnu
}

build() {
  _environment
  cd "$_tree"
  cargo build --frozen --release -p bae
  cargo xtask dist --no-build
}

package() {
  cd "$srcdir/target/dist"/BAE-*-x86_64-linux
  local app="$pkgdir/usr/lib/bae"
  install -Dm755 bae "$app/bae"
  local more; for more in bae-aex-runner bae-aex-runner.exe; do
    if [[ -e $more ]]; then install -Dm755 "$more" "$app/$more"; fi
  done
  cp -r --no-preserve=ownership market "$app/market"
  install -d "$pkgdir/usr/bin"
  ln -s ../lib/bae/bae "$pkgdir/usr/bin/bae"
  cp -r --no-preserve=ownership share "$pkgdir/usr/share"
  install -Dm644 LICENSE -t "$pkgdir/usr/share/licenses/$pkgname/"
  cp -r --no-preserve=ownership ThirdPartyNotices "$pkgdir/usr/share/licenses/$pkgname/"
  find "$pkgdir" -type d -exec chmod 755 {} +
}
```

Why like this:
- `lld`: `apps/bae/build.rs:48` passes `-Wl,--icf=all`. Run: GNU ld ends with "unrecognized option '--icf=all'"; lld takes it.
- `!lto`: CachyOS's makepkg.conf has `lto` on, and its `-flto=auto` turns the C parts (rquickjs, ufbx, blake3) into GCC bytecode. Run:
  lld then ends with "undefined symbol".
- `RUSTFLAGS` set, not extended: CachyOS's `rust.conf` has `-C opt-level=3`, which overrides the sizes chosen per crate in Cargo.toml.
- `target-cpu=native` only here. A ready-built package needs `x86-64-v3` or nothing, never native.
- `RUSTUP_TOOLCHAIN=stable`: otherwise rust-toolchain.toml has rustup fetch the libraries for macOS and Windows.
- `pkgver()` writes into the PKGBUILD, and the tree then counts as changed, which stops the next `git pull` (run). So a small script should
  copy it first: `mkdir -p target/arch && cp packaging/arch/source/PKGBUILD target/arch/ && cd target/arch && makepkg -si`.
  Run: the tree stays clean, `src/` and `pkg/` are in the ignored `target/`.
- Versions sort right (`vercmp`, run): 0.2.14 < 0.2.14.r2.g… < 0.2.14.r3.g… < 0.2.15.r….

### 2.5 Handing it over

Recommended: the session builds the release on Ubuntu, makes the package there and attaches it to a release of the private repository. The
owner downloads it in the browser and runs `sudo pacman -U ~/Downloads/bae-cachyos-*.pkg.tar.zst`. The source recipe is the second way.
- On Ubuntu: `apt install makepkg fakeroot libarchive-tools`, `mkdir -p /var/lib/pacman`, as a normal user
  `PKGEXT=.pkg.tar.zst makepkg --nodeps`. (Run from unpacked .deb files, with the default `.tar.gz` ending.)
- No GitHub Actions: minutes on a private repository are limited, and the owner does not want costs.

### 2.6 Desktop entry and file types

Run in Arch: `desktop-file-validate` accepts it (one hint about two main categories, upstream's has it too),
`update-mime-database` too, `.aep` and `.ffx` are recognised by content without an ending, and after installing BAE is the default for
both. `.aepx` gets a type but is NOT in `MimeType`: at 5f0a03c nothing in BAE
reads it. Somebody is adding a reader right now (`crates/bae-interop-ae/src/aep/xml.rs`, not committed when I looked): once it is in, add
`application/x-after-effects-project+xml` to `MimeType`. `.ffx` and `.baeplugin` belong in it only once
section 4.4 is done (`.aep` and `.mogrt` open already, `crates/bae-host/src/files.rs:149`).

```ini
[Desktop Entry]
Type=Application
Version=1.5
Name=BAE
GenericName=Motion Graphics and Compositing
GenericName[zh_CN]=动效制作
Comment=Motion graphics and compositing; opens After Effects projects
Comment[zh_CN]=动效与合成
Exec=bae %F
TryExec=bae
Icon=io.github.felixdad.bae
Terminal=false
Categories=AudioVideo;Video;AudioVideoEditing;Graphics;2DGraphics;
Keywords=animation;compositing;motion;video;After Effects;aep;
Keywords[zh_CN]=动画;合成;动效;视频;After Effects;
StartupWMClass=io.github.felixdad.bae
StartupNotify=true
SingleMainWindow=true
MimeType=application/x-bae-project;application/x-bae-package;application/x-after-effects-project;application/x-after-effects-preset;application/x-motion-graphics-template;application/x-bae-plugin;
```

```xml
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-bae-project">
    <comment>BAE project</comment>
    <sub-class-of type="application/zip"/>
    <generic-icon name="x-office-presentation"/>
    <glob pattern="*.bae"/>
  </mime-type>
  <mime-type type="application/x-bae-package">
    <comment>BAE project package</comment>
    <sub-class-of type="application/zip"/>
    <glob pattern="*.baez"/>
  </mime-type>
  <mime-type type="application/x-bae-plugin">
    <comment>BAE plug-in</comment>
    <sub-class-of type="application/zip"/>
    <glob pattern="*.baeplugin"/>
  </mime-type>
  <mime-type type="application/x-after-effects-project">
    <comment>After Effects project</comment>
    <magic priority="60">
      <match type="string" offset="0" value="RIFX">
        <match type="string" offset="8" value="Egg!"/>
      </match>
    </magic>
    <glob pattern="*.aep"/>
    <glob pattern="*.aet"/>
  </mime-type>
  <mime-type type="application/x-after-effects-project+xml">
    <comment>After Effects XML project</comment>
    <sub-class-of type="application/xml"/>
    <glob pattern="*.aepx"/>
  </mime-type>
  <mime-type type="application/x-after-effects-preset">
    <comment>After Effects animation preset</comment>
    <magic priority="60">
      <match type="string" offset="0" value="RIFX">
        <match type="string" offset="8" value="FaFX"/>
      </match>
    </magic>
    <glob pattern="*.ffx"/>
  </mime-type>
  <mime-type type="application/x-motion-graphics-template">
    <comment>Motion Graphics template</comment>
    <sub-class-of type="application/zip"/>
    <glob pattern="*.mogrt"/>
  </mime-type>
</mime-info>
```

## 3. An Arch or CachyOS userland in this container

| Host | Result |
| --- | --- |
| Docker Hub: auth.docker.io, registry-1.docker.io, layers from production.cloudfront.docker.com | works, anonymous |
| ghcr.io | token and manifest work, layers come from pkg-containers.githubusercontent.com: refused (403) |
| quay.io, archlinux.org, gitlab.archlinux.org, aur.archlinux.org, geo.mirror.pkgbuild.com, mirror.cachyos.org | refused |
| github.com, raw.githubusercontent.com | work (CachyOS's recipes and installer lists read there) |

So pacman cannot install anything in there: the images have no package databases and the mirrors are refused. If the owner wants that, the
environment's settings need geo.mirror.pkgbuild.com, fastly.mirror.pkgbuild.com, cdn77.cachyos.org, us.cachyos.org (the hosts in the images' mirror lists).

| Image | Compressed | Good for |
| --- | --- | --- |
| cachyos/cachyos-v3 | 431 MB | makepkg, compiler; no X, Vulkan, fonts |
| archlinux (library/archlinux) | 131 MB | pacman only |
| linuxserver/webtop:arch-xfce, layers 0-8 | 940 MB | X and Wayland libraries, Vulkan loader, fonts: the program runs in it |

Downloaded in all: 1,371.6 MB. Unpacked, 3.7 GB, still there: `/tmp/claude-0/s/824852907853/scratchpad/roots/{cachyos-v3,arch-desktop}`;
the scripts `pull.py` and `inroot.sh` are one folder up. All of it goes with the container.

Getting one, without a Docker daemon:
```sh
R=cachyos/cachyos-v3
T=$(curl -sS "https://auth.docker.io/token?service=registry.docker.io&scope=repository:$R:pull" | python3 -c 'import json,sys;print(json.load(sys.stdin)["token"])')
curl -sSL -H "Authorization: Bearer $T" -H 'Accept: application/vnd.oci.image.index.v1+json, application/vnd.docker.distribution.manifest.list.v2+json, application/vnd.oci.image.manifest.v1+json, application/vnd.docker.distribution.manifest.v2+json' https://registry-1.docker.io/v2/$R/manifests/latest
# a list: ask again with the digest for amd64. Then each layer, in order, checked with sha256sum, unpacked over the last:
curl -sSL -H "Authorization: Bearer $T" https://registry-1.docker.io/v2/$R/blobs/<digest> -o layer.tar.gz
```
Entering: `unshare -m -p -n -f --kill-child`, bind the root, `/proc`, `/dev`, `/tmp/.X11-unix`, then `chroot`. Traps:
- The container's `tar` saves links that point outside the folder as plain files. In the Arch root that broke `/etc/fonts/conf.d`.
- The Arch root has no software Vulkan driver. Ubuntu's works in it: `libvulkan_lvp.so` with libLLVM.so.20.1, libedit.so.2, libxml2.so.2,
  libicuuc/libicudata.so.74 in one folder, `LD_LIBRARY_PATH` and `VK_DRIVER_FILES` pointing there.
- Wayland: weston is installed on the Ubuntu side (`--backend=headless-backend.so --renderer=pixman`); bind its socket folder into the root.

Run there: `--version`, `gpu-info`, `--headless --smoke-test 30` (26.7 ms a picture on the software driver), window under Xvfb after 1 s with the home
screen right, ctrl+q ends with 0, window under weston.

## 4. Gaps

### 4.1 `market/` is not packed on Linux (major, S)
`xtask/src/dist.rs:482` `package_linux` has no `copy_market` (macOS :408, Windows :434) and no runner. Run: without the folder `bae plugin list`
says "No plugins installed.", with it 13 load. Add `copy_market(ws, &stage)?`, the PNG icons, and `bae-aex-runner` when the plug-in work has one;
add `market` to `install.sh`. No `write_list`: it serves the updater. Test: `linux_package_layout` (dist.rs:1414) checks
`market/built-in`; `bae plugin list` from the unpacked archive.

### 4.2 Updater (major, S)
Section 1.3.

### 4.3 No app id (major, S)
`apps/bae/src/shell/mod.rs:1324` and `shell/floating.rs:548-574` set none. Run under weston with `WAYLAND_DEBUG=1`: no `set_app_id` request at all.
Under X11 the class is `bae`,`bae` from argv[0] and there is no icon. winit cannot set an icon on Wayland, so the desktop file is the only way to one. egui's
`with_app_id` does nothing here, because egui-winit is built without its `wayland`/`x11` features. Do it on winit's attributes in both places:
```rust
#[cfg(target_os = "linux")]
let attributes = {
    use winit::platform::wayland::WindowAttributesExtWayland as _;
    attributes.with_name("io.github.felixdad.bae", "bae")
};
```
The one call does for both: winit 0.30.13 keeps the name for Wayland and X11 in the same field (`src/platform/wayland.rs:113`, `x11.rs`, read). The value must be the desktop file's name, and
`StartupWMClass` the same. Test: the weston run again, `set_app_id("io.github.felixdad.bae")` for the main and a floating window; `xprop WM_CLASS` under Xvfb.
What Plasma shows was not seen.

### 4.4 Files given at the start (minor, S)
Run: `bae x.ffx`, `x.baeplugin`, `pic.png` say "... is not a BAE project. Open a .bae or .baez file." While BAE is running the same files are imported as footage
(`open_paths_invocation`, `shell/mod.rs:5866`), also wrong for the first two. The start only knows projects (`shell/mod.rs:680-693`). Send the start's files through the same function
and add two cases to it: `.ffx` applies the preset to the selected layers, `.baeplugin` goes to the market's installer. Double-clicking a preset in Dolphin lands here.

### 4.5 File types and icons (minor, S)
`assets/linux/io.github.felixdad.bae.xml` knows .bae, .baez, .aep; the icon is SVG only and called `bae`. Files in 2.6. PNGs: `xtask/src/icon.rs` `render` + `encode_png` already make
them for the .ico; I used `rsvg-convert -w N -h N`.

### 4.6 `Plug-ins` or `plugins` (minor, S)
`package_linux` and `install.sh` create `Plug-ins`; Linux looks in `plugins` (`dirs.rs:206-207`, :325-327). Whoever uses the folder that came with BAE finds
nothing. In `/usr/lib/bae`, "system" and "bundled" are the same folder: run, a plug-in there is loaded twice. Create `plugins`, and
leave the bundled one out of `plugin_dirs` (:244) when it equals the system one.

### 4.7 Nothing appears when BAE cannot start (major, S)
Run without a graphics driver: the program ends with 1, the reason is only on stderr, then "Failed to open zenity dialog: No such file". `rfd::MessageDialog` on Linux
always starts `zenity` (`shell/mod.rs:1007`, :1031), and CachyOS's KDE list has `kdialog` instead. From the menu: a bouncing icon, then nothing. One function `say(title, text)` in `bae-platform`:
`kdialog --title T --error TEXT`, else `zenity --error --no-markup`, else `notify-send`. Name the Arch packages in the text of `NO_CARD` (:160): vulkan-radeon, vulkan-intel, nvidia-utils.
Test: Xvfb, no `VK_DRIVER_FILES`, a stand-in `kdialog` that writes down its arguments.

### 4.8 Release build outside the recipe (minor, S)
A plain `cargo build --release -p bae` with GNU ld fails at the link (2.4). In `apps/bae/build.rs:48` pass `--icf=all` only when the linker is lld, or set
`-fuse-ld=lld` for x86_64-unknown-linux-gnu in `.cargo/config.toml`. What rustc 1.100 links with by default on Arch: not checked.

### 4.9 Preferences > File Association (minor, S)
`apps/bae/src/file_association.rs:95-118`: on Linux `query` knows nothing and `set_default` does nothing, so the row shows a dash and dead buttons. Read `xdg-mime query default application/x-after-effects-project`,
set with `xdg-mime default io.github.felixdad.bae.desktop <type>`. "Give back to After Effects" has no meaning here: hide it.

### 4.10 Report a Problem goes to upstream (minor, S)
Upstream would get reports about a program it does not publish. On Linux open the folder with the logs and copy version, system and card to the clipboard, to be given to
Claude. About says "macOS · Windows" (`about.rs:413`): make it "Linux".

### 4.11 Crash reports cannot be read back (minor, S)
`tools/crash/symbolize.py` has no Linux entry (`parse`, the table of targets). Run with a small program that has this profile: the stripped program and its `.dwp` name nothing. What works: build with
`--config 'profile.release.strip="none"' --config 'profile.release.split-debuginfo="off"' --config 'profile.release.package.bae.strip="none"'`
(environment variables alone do not, the package's own `strip` wins), then `objcopy --only-keep-debug bae bae.debug`, `objcopy --strip-all bae`, keep `bae.debug` with the release, and
`llvm-symbolizer --obj=bae.debug <offset>`.

### 4.12 A closed pipe counts as a crash (minor, S)
Run: `bae gpu-info | head -1` panics with "Broken pipe", writes a crash report, and the next window says BAE crashed. Reset SIGPIPE to its default for subcommands, before the first output.

### 4.13 Small ones (cosmetic, S each)
- `crates/bae-platform/src/lib.rs:132`, :186: `xdg-open` children are never waited for (zombies until BAE ends); "show in folder" opens the folder without selecting the file.
  `org.freedesktop.FileManager1.ShowItems` over D-Bus selects it, Dolphin offers it.
- `alert_sound` (:245) needs `canberra-gtk-play`, which according to the web needs gtk3 beside libcanberra.
- `crates/bae-ui/src/theme.rs:797`: "no system font for ui-ja / ui-ko / ui-symbols" on Arch with Noto installed: the lists only name Mac and Windows fonts.
- The proxy of Plasma's settings is not read (`crates/bae-update/src/fetch.rs:61`); `https_proxy` works as curl reads it.
- "Import from After Effects" looks in `~/Library/Preferences/Adobe` on Linux and names that path (`crates/bae-host/src/ae_prefs.rs:25`, `ae_import/window.rs:617-622`).
  Better: `drive_c/users/*/AppData/Roaming/Adobe` of the Wine prefix. Choosing a copied folder works by the code, not run.

## 5. Not checked

Release build of the whole program (time, memory, size); the source recipe with the real cargo; Plasma, KWin, real NVIDIA/AMD/Intel cards; file dialogs through the portal; sound;
installing with ffmpeg and xdg-desktop-portal really there; whether `bae-cachyos` is free in the AUR; the first-start tour beyond the home screen; `bae update` itself.
