#!/usr/bin/env bash
# Runs the program in a virtual screen and works it like a user does: for trying a change on a
# machine without a screen or a graphics card (Mesa's software Vulkan draws).
#
#   tools/linux/window.sh start [project.aep ...]   open it (BAE=<program>, SIZE=1920x1080)
#   tools/linux/window.sh shot out.png              take a picture of the whole screen
#   tools/linux/window.sh key ctrl+n [more keys]    press keys, as xdotool names them
#   tools/linux/window.sh type "some text"
#   tools/linux/window.sh click X Y [button] [times]
#   tools/linux/window.sh drag X1 Y1 X2 Y2
#   tools/linux/window.sh wheel X Y up|down [times]
#   tools/linux/window.sh log                       what it said, without the sound card's complaints
#   tools/linux/window.sh stop                      end it and its screen
#
# STATE=<folder> keeps several apart (default: one per checkout). The program gets a data folder of
# its own there (BAE_HOME), so nothing of the user's is touched. Needs xvfb, xdotool, imagemagick,
# openbox, mesa-vulkan-drivers (CachyOS: xorg-server-xvfb xdotool imagemagick openbox vulkan-swrast).
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
state="${STATE:-${TMPDIR:-/tmp}/bae-window-$(printf %s "$root" | cksum | cut -d' ' -f1)}"
do="${1:-help}"; shift || true

running() { [[ -f "$state/$1" ]] && kill -0 "$(cat "$state/$1")" 2>/dev/null; }
end() {
  running "$1" || return 0
  local pid; pid="$(cat "$state/$1")"
  kill "$pid" 2>/dev/null || true
  for _ in $(seq 40); do kill -0 "$pid" 2>/dev/null || return 0; sleep 0.1; done
  kill -9 "$pid" 2>/dev/null || true
}
[[ -f "$state/display" ]] && DISPLAY="$(cat "$state/display")" && export DISPLAY
window() { cat "$state/window"; }

case "$do" in
start)
  running bae && { echo "it is running already: tools/linux/window.sh stop"; exit 1; }
  mkdir -p "$state/home"
  size="${SIZE:-1920x1080}"
  if ! running screen; then
    # The X server picks a free number itself and says which.
    rm -f "$state/number"
    Xvfb -displayfd 5 -screen 0 "${size}x24" -dpi 96 5>"$state/number" >/dev/null 2>&1 &
    echo $! >"$state/screen"
    for _ in $(seq 50); do [[ -s "$state/number" ]] && break; sleep 0.1; done
    echo ":$(cat "$state/number")" >"$state/display"
    DISPLAY="$(cat "$state/display")"; export DISPLAY
    openbox >/dev/null 2>&1 &
    echo $! >"$state/manager"
  fi
  bae="${BAE:-$root/target/debug/bae}"
  unset WAYLAND_DISPLAY
  # (Compiling every effect ahead takes the processor a minute and 2 GB: BAE_WARM_EFFECTS=1 for that.)
  BAE_HOME="$state/home" VK_LOADER_DRIVERS_SELECT="${VK_LOADER_DRIVERS_SELECT:-*lvp*}" \
    BAE_WARM_EFFECTS="${BAE_WARM_EFFECTS:-0}" "$bae" "$@" >"$state/said.txt" 2>&1 &
  echo $! >"$state/bae"
  for _ in $(seq 150); do
    running bae || { echo "it ended:"; tail -30 "$state/said.txt"; exit 1; }
    found="$(xdotool search --onlyvisible --pid "$(cat "$state/bae")" 2>/dev/null | head -1 || true)"
    [[ -n "$found" ]] && break
    sleep 0.2
  done
  [[ -n "${found:-}" ]] || { echo "no window came:"; tail -30 "$state/said.txt"; exit 1; }
  echo "$found" >"$state/window"
  # All of the screen, without the window manager's frame.
  xdotool windowsize "$found" "${size%x*}" "${size#*x}" windowmove "$found" 0 0 windowfocus "$found"
  echo "window $found on $DISPLAY, state in $state"
  ;;
shot) import -window root "${1:?a file}" ;;
key) xdotool windowfocus "$(window)"; for k in "$@"; do xdotool key --clearmodifiers "$k"; sleep 0.15; done ;;
type) xdotool type --delay 30 "${1:?text}" ;;
click)
  xdotool mousemove "$1" "$2"; sleep 0.1
  xdotool click --repeat "${4:-1}" --delay 60 "${3:-1}"
  ;;
drag)
  xdotool mousemove "$1" "$2"; sleep 0.1; xdotool mousedown 1
  for i in 1 2 3 4 5 6 7 8; do xdotool mousemove $(($1 + ($3 - $1) * i / 8)) $(($2 + ($4 - $2) * i / 8)); sleep 0.04; done
  xdotool mouseup 1
  ;;
wheel)
  xdotool mousemove "$1" "$2"; button=5; [[ "$3" == up ]] && button=4
  xdotool click --repeat "${4:-1}" --delay 60 "$button"
  ;;
log) grep -v "^ALSA lib" "$state/said.txt" || true ;;
stop)
  if running bae; then
    # (Asked to end it would keep a copy of what is not saved beside the project, and the next start would
    # speak of it. Here nobody wants that back.)
    kill -9 "$(cat "$state/bae")" 2>/dev/null || true
    rm -f "$state/home/state/"{session-running,unsaved-copies.json}
  fi
  end manager; end screen; rm -f "$state"/{bae,manager,screen,display,number,window}
  ;;
*) sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'; exit 2 ;;
esac
