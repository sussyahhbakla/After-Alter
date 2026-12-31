#!/usr/bin/env bash
# inside.sh: started by plasma.sh in fresh namespaces (mounts, processes, network, names, cgroups), still with
# the files of this container. Puts the root together under $up/../root, changes into it for good, and becomes its
# systemd. Fenced in as systemd-nspawn does it: nothing of this container is visible but what is bound here, /proc/sys
# and /sys are read only, there are no devices but the harmless ones, no network, and no rights over the kernel.
set -euo pipefail
: "${up:?}" "${layers:?}" "${home:?}" "${outer:?}" "${tree:?}" "${bae?}" "${size:?}" "${scale:?}" "${here:?}"
M="$(dirname "$up")/root"
work="$(dirname "$up")/work"

mount --make-rprivate /
mkdir -p "$up" "$work" "$M" "$home"

# What this session adds to the system, before the overlay is put together.
cp -r --no-preserve=ownership "$here/bed/." "$up/"
mkdir -p "$up/etc/systemd/user/plasma-kwin_wayland.service.d"
cat >"$up/etc/systemd/user/plasma-kwin_wayland.service.d/bed.conf" <<E
# KWin draws into a window of the outer compositor instead of a graphics card. Its own small windows (the one of
# Alt+Tab) would stay empty without a card's memory: Qt draws them in software.
[Service]
Environment=QT_QUICK_BACKEND=software
ExecStart=
ExecStart=/usr/bin/kwin_wayland_wrapper --xwayland --wayland-display /run/bed/outer --width ${size%x*} --height ${size#*x} --scale $scale --no-lockscreen
E
( umask 077; cat "${layers##*:}/etc/shadow" >"$up/etc/shadow"; echo 'tester:!*:20000::::::' >>"$up/etc/shadow" )

mount -t overlay plasma -o "lowerdir=$layers,upperdir=$up,workdir=$work" "$M"

mount -t proc -o nosuid,noexec,nodev proc "$M/proc"
for f in sys sysrq-trigger irq bus acpi fs; do
  [[ -e $M/proc/$f ]] || continue
  mount --bind "$M/proc/$f" "$M/proc/$f"; mount -o remount,bind,ro "$M/proc/$f"
done
mount -t sysfs -o ro,nosuid,noexec,nodev sysfs "$M/sys"
mount -t cgroup2 -o nosuid,noexec,nodev cgroup2 "$M/sys/fs/cgroup"

mount -t tmpfs -o mode=755,size=4m,nosuid dev "$M/dev"
while read -r name major minor; do mknod -m 666 "$M/dev/$name" c "$major" "$minor"; done <<'E'
null 1 3
zero 1 5
full 1 7
random 1 8
urandom 1 9
tty 5 0
fuse 10 229
E
mkdir "$M/dev/pts" "$M/dev/shm" "$M/dev/mqueue"
mount -t devpts -o newinstance,ptmxmode=0666,mode=620,gid=5 devpts "$M/dev/pts"
mount -t tmpfs -o mode=1777,size=3g,nosuid,nodev shm "$M/dev/shm"
ln -s pts/ptmx "$M/dev/ptmx"
ln -s /proc/self/fd "$M/dev/fd"; ln -s fd/0 "$M/dev/stdin"; ln -s fd/1 "$M/dev/stdout"; ln -s fd/2 "$M/dev/stderr"
touch "$M/dev/console"; mount --bind "$M/dev/null" "$M/dev/console"
mount -t tmpfs -o mode=1777,size=3g,nosuid,nodev tmp "$M/tmp"
mount -t tmpfs -o mode=755,size=512m,nosuid,nodev run "$M/run"

# read_only FROM TO: shows a file or folder of this container in the root
read_only() {
  if [[ -d $1 ]]; then mkdir -p "$M$2"; else mkdir -p "$(dirname "$M$2")"; [[ -e $M$2 ]] || : >"$M$2"; fi
  mount --bind "$1" "$M$2"; mount -o remount,bind,ro,nosuid,nodev "$M$2"
}

# The outer compositor's socket, and the user's home, which stays when the session is gone.
mkdir -p "$M/run/bed"; : >"$M/run/bed/outer"; mount --bind "$outer" "$M/run/bed/outer"; chown 1000:1000 "$M/run/bed/outer"
mkdir -p "$M/home/tester"; mount --bind "$home" "$M/home/tester"
chown 1000:1000 "$M/home/tester"; chmod 700 "$M/home/tester"

read_only "$tree" "$tree"
if [[ $bae ]]; then
  # The program as an installed package has it: /usr/lib/bae, the menu entry, the file types, the icon
  # (which file goes where is read from the list that packs them, xtask/src/dist.rs).
  read_only "$bae" /usr/lib/bae/bae
  [[ -d $tree/market ]] && read_only "$tree/market" /usr/lib/bae/market
  ln -sf ../lib/bae/bae "$M/usr/bin/bae"
  python3 -I - "$tree" "$M/usr" <<'E'
import os, re, shutil, sys
tree, usr = sys.argv[1:]
files = [("linux/io.github.felixdad.bae.desktop", "share/applications/io.github.felixdad.bae.desktop"),
         ("linux/io.github.felixdad.bae.xml", "share/mime/packages/io.github.felixdad.bae.xml"),
         ("icons/app/bae.svg", "share/icons/hicolor/scalable/apps/bae.svg")]
try:
    table = re.search(r"const LINUX_FILES[^=]*=\s*&\[(.*?)\];", open(f"{tree}/xtask/src/dist.rs", encoding="utf-8").read(), re.S)
    files = re.findall(r'\(\s*"([^"]+)",\s*"([^"]+)",?\s*\)', table.group(1)) or files
except (OSError, AttributeError):
    pass
for source, to in files:
    source, to = f"{tree}/assets/{source}", os.path.normpath(f"{usr}/{to}")
    if to.startswith(f"{usr}/share/") and os.path.isfile(source):
        os.makedirs(os.path.dirname(to), exist_ok=True)
        shutil.copyfile(source, to)
E
fi

hostname plasma-bed
cd "$M"
mkdir -p .outside
pivot_root . .outside
# shellcheck disable=SC2093
exec chroot . /usr/bin/bash -c '
  umount -l /.outside && rmdir /.outside
  cd /
  exec setpriv --bounding-set=-sys_module,-sys_rawio,-sys_time,-syslog,-mac_admin,-mac_override,-wake_alarm,-block_suspend,-perfmon,-bpf,-checkpoint_restore,-mknod,-audit_control,-audit_read \
    env -i container=other PATH=/usr/local/bin:/usr/bin LANG=en_US.UTF-8 \
    /usr/lib/systemd/systemd --system --unit=bed.target --show-status=no --log-target=journal'
