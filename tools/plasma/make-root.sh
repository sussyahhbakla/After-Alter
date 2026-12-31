#!/usr/bin/env bash
# make-root.sh: makes the Arch Linux root with KDE Plasma 6 that plasma.sh runs, in /home/user/plasma.
# It is there already; this is for the day it is lost or a newer image is wanted.
#
#   kde/     the KDE layer of linuxserver/webtop:arch-kde (without compilers): all of it Arch's own packages
#   newer/   the packages of that image's base that are newer than those of the base below (Mesa, systemd ...)
#   nested/  two files of the image's last layer: KWin's library, built by the image's makers from the same 6.8.4 so
#            that it can draw without a graphics card inside another compositor. Arch's own build ends there.
#   own/     what this test bed adds: a normal user, a software Vulkan driver, copies for links (below)
#   outer/   sway from this machine's own Ubuntu, the compositor around KWin. It runs outside the root.
#
# Under all lies the base, $S/roots/arch-desktop (from arch-xfce, three hours older), which others use too:
# plasma.sh only ever puts it at the bottom of an overlay, so nothing is written there.
#
# The image comes from somebody else. Its programs run only inside the root, in namespaces of their own and
# without a network. The tar of this container saves a link that leads outside the folder as a plain file with
# the target's name in it, and that is left so: the few that matter get a copy of what they should lead to.
set -euo pipefail
S=/tmp/claude-0/s/824852907853/scratchpad
here="$(cd "$(dirname "$0")" && pwd)"
P="${PLASMA_ROOT:-/home/user/plasma}"
BASE="${PLASMA_BASE:-$S/roots/arch-desktop}"
LAYERS=/home/user/tmp/webtop-layers.json
scratch=/home/user/tmp/plasma
step="${1:-all}"
mkdir -p "$P" "$scratch"

fetch() {
  mkdir -p "$P/dl"
  python3 -I -c 'import json,sys; json.dump({"layers": json.load(open(sys.argv[1]))["arch-kde"]}, open(sys.argv[2], "w"))' \
    "$LAYERS" "$scratch/m-webtop-kde.json"
  nice -n 10 python3 -I "$S/pull.py" linuxserver/webtop "$scratch/m-webtop-kde.json" "$P/dl" 0,7,9,11 | tee "$scratch/pull.log"
  ! grep -q WRONG "$scratch/pull.log"
}

unpack() {
  [[ -e $P/kde ]] && { echo "$P/kde is there already"; return 1; }
  mkdir -p "$P/kde"
  # Compilers, static libraries and headers stay out: 1.2 GB that no desktop needs. All of the compiler or nothing:
  # with /usr/bin/cpp alone xrdb fails, and then Plasma's Xft.dpi, the scale of X11 programs, is missing.
  cat >"$scratch/leave-out.txt" <<'E'
usr/lib/rustlib
usr/bin/cargo
usr/bin/cargo-*
usr/bin/rust*
usr/bin/clippy-driver
usr/lib/librustc_driver-*
usr/lib/gcc
usr/bin/c++
usr/bin/c89
usr/bin/c99
usr/bin/cc
usr/bin/cpp
usr/bin/g++
usr/bin/gcc
usr/bin/gcc-*
usr/bin/gcov*
usr/bin/x86_64-*linux-gnu-*
usr/lib/clang
usr/include
usr/lib/*.a
usr/bin/llvm-*
usr/bin/lli*
usr/bin/llc
usr/bin/opt
usr/bin/lld*
usr/bin/bugpoint
usr/bin/chromedriver
usr/lib/qt6/webenginedriver
usr/share/gir-1.0
usr/lib32
usr/share/doc
usr/share/man
usr/share/info
usr/src
E
  nice -n 15 ionice -c3 tar -xzpf "$P"/dl/09-*.tar.gz -C "$P/kde" --numeric-owner --anchored --wildcards \
    --exclude-from="$scratch/leave-out.txt"
  # A deleted file is ".wh.<name>" in an image and a device 0:0 in an overlay.
  find "$P/kde" -name '.wh.*' | while read -r w; do
    f="$(dirname "$w")/$(basename "$w" | sed 's/^\.wh\.//')"
    rm "$w"; mknod "$f" c 0 0
  done
  # Layer 10 is left out: start scripts and a systemctl that only pretends. The root starts Arch's own systemd.
}

nested() {
  rm -rf "$P/nested"; mkdir -p "$P/nested"
  nice -n 15 tar -xzpf "$P"/dl/11-*.tar.gz -C "$P/nested" --numeric-owner \
    usr/lib/libkwin.so.6.8.4 usr/lib/qt6/plugins/kwin/plugins/screencast.so
}

# sway and the four libraries that this machine lacks for it, unpacked here and not installed.
outer() {
  rm -rf "$P/outer"; mkdir -p "$P/outer" "$scratch/deb"
  ( cd "$scratch/deb"; apt-get download sway libwlroots12t64 libdisplay-info1 libliftoff0 libxcb-ewmh2 )
  local d; for d in "$scratch"/deb/*.deb; do dpkg-deb -x "$d" "$P/outer"; done
  rm -rf "$scratch/deb"
  cc -shared -fPIC -O2 -Wall -o "$P/outer/frame-number.so" "$here/outer/frame-number.c"
}

# KWin is linked to the libdisplay-info of its own image's base; with the older base alone it does not start.
newer() {
  [[ -e $P/newer ]] && { echo "$P/newer is there already"; return 1; }
  mkdir -p "$P/newer" "$scratch/db"
  local l; for l in 00 07; do
    nice -n 15 tar -xzf "$P"/dl/$l-*.tar.gz -C "$scratch/db" --numeric-owner --anchored --wildcards 'var/lib/pacman/local/*' 2>/dev/null || true
  done
  python3 -I "$here/newer.py" "$scratch/db" "$BASE" "$P/newer" "$scratch/newer.txt"
  for l in 00 07; do   # (tar complains about the names that are in the other archive)
    nice -n 15 ionice -c3 tar -xzpf "$P"/dl/$l-*.tar.gz -C "$P/newer" --numeric-owner --no-recursion \
      --files-from="$scratch/newer.txt" 2>/dev/null || true
  done
  rm -rf "$scratch/db"
}

own() {
  rm -rf "$P/own" "$P/own.work"; mkdir -p "$P/own/etc" "$P/own.work"
  local o="$P/own"

  # A normal user: Plasma does things differently for root.
  sed '/^abc:/d' "$BASE/etc/passwd" >"$o/etc/passwd"
  echo 'tester:x:1000:1000:Tester:/home/tester:/bin/bash' >>"$o/etc/passwd"
  sed -E -e '/^abc:/d' -e 's/(:|,)abc(,|$)/\1\2/' -e '/^(wheel|audio|video|users|input|storage):/s/$/,tester/' -e 's/:,/:/' "$P/kde/etc/group" >"$o/etc/group"
  echo 'tester:x:1000:' >>"$o/etc/group"
  echo 'plasma-bed' >"$o/etc/hostname"
  printf '127.0.0.1 localhost plasma-bed\n::1 localhost\n' >"$o/etc/hosts"
  echo 'LANG=en_US.UTF-8' >"$o/etc/locale.conf"

  # The machine's number: a made-up one, as a file in both places.
  mkdir -p "$o/var/lib/dbus"
  tr -d - </proc/sys/kernel/random/uuid >"$o/etc/machine-id"; cp "$o/etc/machine-id" "$o/var/lib/dbus/machine-id"

  # Copies for the links that are plain files in the unpacked folders.
  # XWayland reads its keyboard tables from here; the base has a file in the place of the folder.
  mkdir -p "$o/usr/share/X11" "$o/usr/share/kglobalaccel" "$o/usr/bin"
  cp -a "$BASE/usr/share/xkeyboard-config-2" "$o/usr/share/X11/xkb"
  # The default global shortcuts of Dolphin (Meta+E) and System Settings.
  for f in org.kde.dolphin.desktop systemsettings.desktop; do
    cp "$P/kde/usr/share/applications/$f" "$o/usr/share/kglobalaccel/$f"
  done
  cp "$P/kde/usr/bin/plasma-apply-lookandfeel" "$o/usr/bin/lookandfeeltool"

  # The software Vulkan driver: Ubuntu's Mesa with the libraries it needs (hard links, no space), as Arch's
  # package vulkan-swrast would put it, so that programs started from the menu find it as well.
  mkdir -p "$o/opt/lvp" "$o/etc/ld.so.conf.d" "$o/usr/share/vulkan/icd.d"
  ln "$S"/lvp/*.so* "$o/opt/lvp/"
  cp "$S/lvp/lvp_icd.json" "$o/usr/share/vulkan/icd.d/lvp_icd.x86_64.json"
  echo /opt/lvp >"$o/etc/ld.so.conf.d/lvp.conf"

  # What pacman's hooks would do, inside the merged root: the list of libraries, the fonts.
  P="$P" BASE="$BASE" m="$P/own.root" unshare -m -p -n -f --kill-child -- bash -euc '
    mount --make-rprivate /
    mkdir -p "$m"
    mount -t overlay plasma-own -o "lowerdir=$P/kde:$P/newer:$BASE,upperdir=$P/own,workdir=$P/own.work" "$m"
    mount -t proc proc "$m/proc"
    chroot "$m" /usr/bin/env -i PATH=/usr/bin LANG=C.UTF-8 ldconfig
    chroot "$m" /usr/bin/env -i PATH=/usr/bin LANG=C.UTF-8 HOME=/root fc-cache -s
  '
  rm -rf "$P/own.work"; rmdir "$P/own.root"
}

case "$step" in
all) fetch; unpack; newer; nested; own; outer; rm -rf "$P/dl" ;;
fetch|unpack|newer|nested|own|outer) "$step" ;;
*) echo "usage: make-root.sh [all|fetch|unpack|newer|nested|own|outer]"; exit 2 ;;
esac
du -sh "$P"/* 2>/dev/null
