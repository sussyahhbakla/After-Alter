#!/usr/bin/env bash
# A real Arch Linux with KDE Plasma 6 on a screen that does not exist, to try BAE on, worked like a user does.
#
#   plasma.sh start [--size 1920x1080] [--scale 1.5] [--fresh] [--bare] [--no-slot]
#                                    a system with one user logged in to Plasma (Wayland, with XWayland); BAE is in
#                                    its menu. BAE=<program> (/home/user/tmp/bae-release), TREE=<checkout> for the menu
#                                    entry and icon. --fresh: forget the user's files and settings of the last time.
#                                    --bare: without BAE. --no-slot: takes no place of window-slot, runs no BAE.
#   plasma.sh run COMMAND...         starts a program as the user, in the background with a log (bae, dolphin, kate ...)
#   plasma.sh run --x11 COMMAND...   the same through XWayland
#   plasma.sh sh COMMAND...          runs a command as the user, waits and prints (qdbus6, kscreen-doctor, wl-copy ...)
#   plasma.sh root COMMAND...        the same as root of that system (systemctl, journalctl, pacman -U ...)
#   plasma.sh put FILE... FOLDER     copies files into the user's home (FOLDER as he sees it: ., Pictures ...)
#   plasma.sh shot FILE.png          a picture of the whole screen
#   plasma.sh windows [--all|--json] the windows KWin knows, front one first: X11 or Wayland, place, state, title
#   plasma.sh key ctrl+n [more]      presses keys, as xdotool names them;   down KEY, up KEY: holds and lets go
#   plasma.sh type "some text"
#   plasma.sh click X Y [button] [times]
#   plasma.sh drag X1 Y1 X2 Y2       slow enough for real drag and drop (SLOW=2: twice as slow)
#   plasma.sh wheel X Y up|down [times]
#   plasma.sh move X Y | press [button] | release [button]     single steps, for a picture in the middle of a drag
#   plasma.sh no-hdr                 turns "HDR previews" off in BAE's preferences: without it BAE's native window is black
#                                    here (not through XWayland), which is the fault of this test bed, see README.md
#   plasma.sh log [NAME]             what the program started last said (or NAME); log list; log session [journalctl's options]
#   plasma.sh scale 1.25             changes the scale of the running session, as the user would in System Settings
#   plasma.sh status                 what is up and how much memory it takes
#   plasma.sh login                  logs the user in again after a log-out
#   plasma.sh stop                   ends it all; the user's home and the logs stay in the state folder
#
# STATE=<folder> keeps two sessions apart (/home/user/tmp/plasma/session). Places are pixels of the picture, whatever
# the scale. More in README.md beside this file.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
P="${PLASMA_ROOT:-/home/user/plasma}"
BASE="${PLASMA_BASE:-/tmp/claude-0/s/824852907853/scratchpad/roots/arch-desktop}"
slots="${WINDOW_SLOT:-/home/user/tools/bin/window-slot}"
state="${STATE:-/home/user/tmp/plasma/session}"
mkdir -p "$state/logs"; state="$(cd "$state" && pwd)"
group="$(findmnt -n -t cgroup2 -o TARGET | head -1)/plasma-$(printf %s "$state" | cksum | cut -d' ' -f1)"
do="${1:-help}"; shift || true

say() { echo "plasma.sh: $*" >&2; }
die() { say "$@"; exit 1; }
# (An ended process can stay as a zombie: nothing here takes care of orphans.)
born() { sed 's/.*) //' "/proc/$1/stat" 2>/dev/null | awk '$1 != "Z" { print $20 }'; }
# Every program writes its own number and birth time, so that a number used again is never taken for ours.
launch() { # NAME COMMAND...: in the background, away from this shell
  local name="$1"; shift
  rm -f "$state/$name.pid"
  setsid bash -c 'echo "$$ $(sed "s/.*) //" /proc/$$/stat | cut -d" " -f20)" >"$0"; exec "$@"' "$state/$name.pid" "$@" \
    >"$state/logs/$name.log" 2>&1 </dev/null &
  for _ in $(seq 50); do [[ -s "$state/$name.pid" ]] && return 0; sleep 0.05; done
}
running() { # NAME: its number, if it still is the same process
  local pid birth
  [[ -s "$state/$1.pid" ]] && read -r pid birth <"$state/$1.pid" && [[ $birth && "$(born "$pid")" == "$birth" ]] && echo "$pid"
}
end() {
  local pid; pid="$(running "$1")" || { rm -f "$state/$1.pid"; return 0; }
  kill "$pid" 2>/dev/null || true
  for _ in $(seq 50); do running "$1" >/dev/null || break; sleep 0.1; done
  kill -9 "$pid" 2>/dev/null || true
  rm -f "$state/$1.pid"
}
members() { find "$group" -name cgroup.procs -exec cat {} + 2>/dev/null | tr '\n' ' ' || true; }
# The first process of the system: number 1 for itself.
system() {
  local p
  for p in $(cat "$group/init.scope/cgroup.procs" "$group/cgroup.procs" 2>/dev/null); do
    [[ "$(awk '/^NSpid:/ { print $NF }' "/proc/$p/status" 2>/dev/null)" == 1 ]] && { echo "$p"; return; }
  done
  return 1
}
manager="user.slice/user-1000.slice/user@1000.service/init.scope"
# Goes in as root, with no more rights over the kernel than the system itself has (the file fence: what is taken away).
# The process joins a group of the system first: a scope can only be made of processes in there.
enter() {
  local first join="init.scope"
  first="$(system)" || die "no session here (state folder $state): plasma.sh start"
  [[ "${1:-}" == --user ]] && { shift; [[ -d "$group/$manager" ]] || die "nobody is logged in: plasma.sh login"; join="$manager"; }
  ( cd /; echo "$BASHPID" >"$group/$join/cgroup.procs"
    exec setpriv --bounding-set="$(<"$here/fence")" nsenter -t "$first" -m -p -n -i -u -C /usr/bin/env -i PATH=/usr/local/bin:/usr/bin LANG=en_US.UTF-8 HOME=/root TERM=dumb "$@" )
}
user() { enter --user /opt/testbed/as-user "$@"; }
outer() { SWAYSOCK="$(cat "$state/short")/ipc" LD_LIBRARY_PATH="$P/outer/usr/lib/x86_64-linux-gnu" "$P/outer/usr/bin/swaymsg" -q "$@"; }
# Waits until KWin works with this scale: it takes a new one only when it is told its size again.
fit() {
  local want; want="$(awk -v s="$1" 'BEGIN { print s + 0 }')"; echo "$want" >"$state/scale"
  for _ in $(seq 12); do
    [[ "$(user /opt/testbed/windows.py --scale 2>/dev/null)" == "$want" ]] && return
    outer fullscreen disable; sleep 0.2; outer fullscreen enable; sleep 0.6
  done
  die "KWin did not take the scale $want"
}
pointer() { # the keyboard and mouse of the outer screen
  system >/dev/null || die "no session here (state folder $state): plasma.sh start"
  DISPLAY="$(cat "$state/display")" xdotool "$@"
}
go() { pointer mousemove $(($1 > 0 ? $1 - 1 : 1)) "$2" mousemove "$1" "$2"; }   # from one pixel beside: only a movement is noticed
pause() { sleep "$(awk -v a="$1" -v b="${SLOW:-1}" 'BEGIN { print a * b }')"; }

case "$do" in
start)
  size=1920x1080 scale=1 fresh="" slot=1 bae="${BAE-/home/user/tmp/bae-release}" tree="${TREE:-/home/user/wt/aa}"
  while (($#)); do
    case "$1" in
    --size) size="$2"; shift ;;
    --scale) scale="$2"; shift ;;
    --fresh) fresh=1 ;;
    --bare) bae="" ;;
    --no-slot) slot="" ;;
    --x11) die "Plasma 6.8 has no X11 session any more, and Arch no kwin-x11. For a program through XWayland: run --x11 COMMAND" ;;
    *) die "start does not know $1" ;;
    esac
    shift
  done
  [[ $size =~ ^[0-9]+x[0-9]+$ && $scale =~ ^[0-9]+(\.[0-9]+)?$ ]] || die "a size like 1920x1080 and a scale like 1.5"
  system >/dev/null && die "it is running already (state folder $state)"
  running keeper >/dev/null && die "it is starting already, or waits for a place (plasma.sh stop ends that)"
  [[ -z $bae || -x $bae ]] || die "no program $bae"
  for f in own nested kde newer outer; do [[ -d $P/$f ]] || die "$P/$f is missing: make-root.sh"; done
  [[ -d $BASE/usr ]] || die "the base $BASE is missing"
  bae="${bae:+$(realpath "$bae")}" tree="$(realpath "$tree")"

  echo "$$ $(born $$)" >"$state/start.pid"   # stop ends a start that still waits
  "$0" stop   # what a start that failed may have left
  mkdir -p "$state/home"
  [[ $fresh ]] && { rm -rf "$state/home" "$state/logs"; mkdir -p "$state/home" "$state/logs"; }
  echo "${slot:-0}" >"$state/slot"

  # Xvfb, in it sway, in that KWin: KWin 6.8 draws into a Wayland compositor without a graphics card, but not into Xvfb.
  # Why sway: a nested KWin takes its scale from the compositor around it (not from --scale, nor from kscreen-doctor).
  # Weston 13 cannot say one, and KWin 5.27 lacks wp_single_pixel_buffer_manager_v1, without which KWin 6.8 ends.
  short="$(mktemp -d /tmp/plasma-bed-XXXXXX)"; echo "$short" >"$state/short"   # (a socket's path has at most 108 letters)
  launch xvfb bash -c 'exec Xvfb -displayfd 5 -screen 0 "$1x24" -dpi 96 -s 0 -noreset 5>"$2"' x "$size" "$short/number"
  for _ in $(seq 100); do [[ -s "$short/number" ]] && break; sleep 0.1; done
  [[ -s "$short/number" ]] || { cat "$state/logs/xvfb.log"; "$0" stop; die "Xvfb did not start"; }
  echo ":$(cat "$short/number")" >"$state/display"
  { cat "$here/outer/sway.conf"; echo "output X11-1 mode $size scale $scale"; } >"$short/sway.conf"
  launch outer env -i PATH="$P/outer/usr/bin:/usr/bin:/bin" LANG=C.UTF-8 HOME="$short" XDG_RUNTIME_DIR="$short" DISPLAY="$(cat "$state/display")" \
    LD_LIBRARY_PATH="$P/outer/usr/lib/x86_64-linux-gnu" SWAYSOCK="$short/ipc" WLR_BACKENDS=x11 WLR_RENDERER=pixman \
    LD_PRELOAD="$P/outer/for-kwin.so" \
    "$P/outer/usr/bin/sway" -c "$short/sway.conf"
  for _ in $(seq 100); do [[ -S "$short/wayland-1" ]] && break; sleep 0.1; done
  [[ -S "$short/wayland-1" ]] || { tail -20 "$state/logs/outer.log"; "$0" stop; die "sway did not start"; }

  mkdir -p "$group"
  export up="$state/up" home="$state/home" outer="$short/wayland-1" layers="$P/own:$P/nested:$P/kde:$P/newer:$BASE" tree bae size scale here
  inside=(bash -c 'echo $$ >"$0/cgroup.procs"; exec "$@"' "$group"
    unshare --mount --pid --net --ipc --uts --cgroup --fork --kill-child -- "$here/inside.sh")
  if [[ $slot ]]; then launch keeper "$slots" "${inside[@]}"; else launch keeper "${inside[@]}"; fi
  sleep 1.5
  if ! system >/dev/null && running keeper >/dev/null && [[ $slot && ! -s "$state/logs/keeper.log" ]]; then
    say "waits for a free place (window-slot: two programs with a window at a time)"
  fi
  while ! system >/dev/null; do
    running keeper >/dev/null || { cat "$state/logs/keeper.log"; "$0" stop; die "the system did not start"; }
    sleep 0.5
  done
  for _ in $(seq 60); do [[ -d "$group/$manager" ]] && user true 2>/dev/null && break; sleep 0.5; done
  if user /opt/testbed/windows.py --wait-desktop 90; then
    fit "$scale"
    rm -f "$state/start.pid"
    echo "Plasma is up on ${size}, scale $scale, state in $state"
  else
    say "the desktop did not come within 90 s; plasma.sh log session, plasma.sh shot say more"; exit 1
  fi
  ;;
login)
  enter systemctl start bed-login.service
  for _ in $(seq 60); do [[ -d "$group/$manager" ]] && user true 2>/dev/null && break; sleep 0.5; done
  user /opt/testbed/windows.py --wait-desktop 90 || die "the desktop did not come within 90 s"
  fit "$(cat "$state/scale")"
  ;;
run)
  x11=(); [[ "${1:-}" == --x11 ]] && { x11=(--x11); shift; }
  (($#)) || die "run what?"
  name="$(basename "$1")" app="$(basename "$1")"
  if [[ $name == bae ]]; then
    app=io.github.felixdad.bae
    [[ "$(cat "$state/slot" 2>/dev/null)" == 1 ]] || die "this session was started with --no-slot: no BAE in it"
  fi
  system >/dev/null || die "no session here (state folder $state): plasma.sh start"
  n=1; while [[ -e "$state/logs/$name-$n.txt" ]]; do n=$((n + 1)); done
  log="$state/logs/$name-$n.txt"; : >"$log"; echo "$log" >"$state/last"
  user --app "$app" ${x11[@]+"${x11[@]}"} "$@" >"$log" 2>&1 </dev/null &
  sleep 1.5
  if kill -0 $! 2>/dev/null; then
    echo "$name runs, it writes to $log"
  else
    code=0; wait $! || code=$?
    echo "$name has ended already ($code):"; tail -20 "$log"
    ((code == 0)) || exit "$code"
  fi
  ;;
scale)
  [[ ${1:-} =~ ^[0-9]+(\.[0-9]+)?$ ]] || die "a scale like 1.5"
  system >/dev/null || die "no session here (state folder $state): plasma.sh start"
  outer output X11-1 scale "$1"; sleep 0.3
  fit "$1"
  ;;
no-hdr)
  user python3 -c '
import json, os
file = os.path.expanduser("~/.config/bae/preferences.json")
os.makedirs(os.path.dirname(file), exist_ok=True)
try:
    all = json.load(open(file))
except (OSError, ValueError):
    all = {"kind": "bae-preferences", "version": 1, "data": {}}
all["data"]["video.enable_hdr_previews"] = False
json.dump(all, open(file, "w"), indent=1)'
  echo "BAE's windows are plain 8 bit from its next start on"
  ;;
sh) user "$@" ;;
root) enter "$@" ;;
put)
  (($# > 1)) || die "put FILE... FOLDER"
  to="${*: -1}"; [[ $to == /* ]] || to="/home/tester/$to"
  for f in "${@:1:$#-1}"; do [[ -e $f ]] || die "no file $f"; done
  user mkdir -p "$to"
  # Unpacked by the user himself: written from outside, it would follow a link that a program has laid in his folder.
  for f in "${@:1:$#-1}"; do tar -C "$(dirname -- "$f")" -chf - -- "$(basename -- "$f")" | user tar -C "$to" -xf -; done
  ;;
shot)
  system >/dev/null || die "no session here (state folder $state): plasma.sh start"
  DISPLAY="$(cat "$state/display")" import -window root "${1:?a file}" ;;
windows) user /opt/testbed/windows.py "$@" ;;
key) for k in "$@"; do pointer key "$k"; pause 0.2; done ;;
down) pointer keydown "${1:?a key}" ;;
up) pointer keyup "${1:?a key}" ;;
type)
  [[ ${1:?text} == *[!\ -~]* ]] && die "type knows what a US keyboard has. For the rest: printf %s 'TEXT' | plasma.sh sh wl-copy, then key ctrl+v"
  pointer type --delay 40 "$1"
  ;;
move) go "$1" "$2" ;;
press) pointer mousedown "${1:-1}" ;;
release) pointer mouseup "${1:-1}" ;;
click)
  go "$1" "$2"; pause 0.15
  pointer click --repeat "${4:-1}" --delay 80 "${3:-1}"
  ;;
drag)
  # A program begins a drag after some pixels and some time, asks the one under the pointer, and waits for its answer:
  # small steps, and a rest at both ends.
  go "$1" "$2"; pause 0.3; pointer mousedown 1; pause 0.3
  steps=30
  for i in $(seq $steps); do
    pointer mousemove $(($1 + ($3 - $1) * i / steps)) $(($2 + ($4 - $2) * i / steps)); pause 0.06
  done
  pause 0.3; pointer mousemove $(($3 + 2)) $(($4 + 1)); pause 0.3; pointer mousemove "$3" "$4"; pause 0.6
  pointer mouseup 1
  ;;
wheel)
  button=5; [[ "$3" == up ]] && button=4
  go "$1" "$2"; pause 0.15; pointer click --repeat "${4:-1}" --delay 80 "$button"
  ;;
log)
  case "${1:-}" in
  session)
    shift
    if system >/dev/null; then enter journalctl -b --no-pager "$@"
    else cat "$state/logs/session.txt" 2>/dev/null || die "no log of a session in $state/logs"; fi ;;
  list) ls -la "$state/logs" ;;
  *)
    file="${1:+$(ls -t "$state/logs/$1"*.txt 2>/dev/null | head -1)}"; file="${file:-$(cat "$state/last" 2>/dev/null || true)}"
    [[ -f $file ]] || die "nothing was started with run yet"
    echo "== $file"; grep -v "^ALSA lib" "$file" || true ;;
  esac
  ;;
status)
  first="$(system)" || { running keeper >/dev/null && echo "waits for a place" || echo "not running"; exit 3; }
  echo "running, screen $(cat "$state/display"), first process $first, state in $state"
  enter loginctl list-sessions --no-legend --no-pager | awk '$6 == "user" { print $3 " is logged in"; one = 1 }
    END { if (!one) print "nobody is logged in: plasma.sh login" }'
  python3 -I - "$group" "$(running xvfb || true)" "$(running outer || true)" <<'E'
import os, signal, sys
signal.signal(signal.SIGPIPE, signal.SIG_DFL)
group, outer = sys.argv[1], [p for p in sys.argv[2:] if p]
pids = {}
for folder, _, files in os.walk(group):
    if "cgroup.procs" in files:
        try:
            for p in open(f"{folder}/cgroup.procs").read().split():
                pids[p] = folder[len(group):]
        except OSError:
            pass
rows = []
for p in [*pids, *outer]:
    try:
        # A share of what is used together (Pss), so the sum is right.
        share = next(int(l.split()[1]) for l in open(f"/proc/{p}/smaps_rollup") if l.startswith("Pss:")) // 1024
        rows.append((share, os.path.basename(open(f"/proc/{p}/cmdline").read().split("\0")[0]) or "?"))
    except (OSError, StopIteration):
        pass
rows.sort(reverse=True)
print(f"{sum(r[0] for r in rows)} MB in {len(rows)} processes: " + ", ".join(f"{n} {m}" for m, n in rows[:8]) + " ...")
E
  ;;
stop)
  starter=""; [[ -s "$state/start.pid" ]] && read -r starter _ <"$state/start.pid"
  [[ $starter == "$PPID" ]] || end start
  if first="$(system)"; then
    # The journal is read while its writer lives.
    ( enter timeout 20 journalctl -b --no-pager -o short-precise ) >"$state/logs/session.txt" 2>&1 || true
    kill -9 "$first" 2>/dev/null || true   # The kernel ends every process of its namespace with it.
  fi
  end keeper
  for _ in $(seq 100); do
    [[ -z "$(members)" ]] && break; sleep 0.1
  done
  [[ -d $group ]] && { find "$group" -depth -type d -exec rmdir {} \; 2>/dev/null || true; }
  end outer; end xvfb
  [[ -s "$state/short" ]] && short="$(cat "$state/short")" && [[ $short == /tmp/plasma-bed-* ]] && rm -rf "$short"
  rm -rf "$state"/{up,work,root,display,short,slot,scale}
  [[ -d $group ]] && die "these are still there: $(members)"
  true
  ;;
*) awk 'NR > 1 && !/^#/ { exit } NR > 1 { sub(/^# ?/, ""); print }' "$0"; exit 2 ;;
esac
