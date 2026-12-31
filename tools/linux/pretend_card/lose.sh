#!/usr/bin/env bash
# Takes the pretended graphics card away while BAE draws its window, at each call that may be the first to say so, on
# X11 and on Wayland. BAE must go on with a new device each time, also where that one is lost at once as well.
#
#   tools/linux/pretend_card/lose.sh [PROGRAM]        default: target/debug/bae; half a minute
#
# Needs Xvfb, and weston for the Wayland half.

set -u
here="$(cd "$(dirname "$0")" && pwd)"
bae="$(realpath -e "${1:-$here/../../../target/debug/bae}")" || exit 2
own="$(mktemp -d)"
servers=()
trap 'kill "${servers[@]}" 2>/dev/null; wait; rm -rf "$own"' EXIT
export XDG_RUNTIME_DIR="$own" HOME="$own" BAE_HOME="$own/home" BAE_WARM_EFFECTS=0 MALLOC_ARENA_MAX=2
export PRETEND_LOG=1 PRETEND_LOSE="$own/lose" PRETEND_LOST_FOR=2
unset DISPLAY WAYLAND_DISPLAY
failed=0

try() {  # try DESKTOP CALL [CALL OF THE NEW DEVICE]
  local says="$2" then="${3:-}" end
  echo "$says" >"$PRETEND_LOSE"
  if [[ -n "$then" ]]; then
    # (No new device is made for two seconds: time to say what happens to it.)
    (while [[ -e "$PRETEND_LOSE" ]]; do sleep 0.02; done; echo "$then" >"$own/next"; mv "$own/next" "$PRETEND_LOSE") &
    local writer=$!
  fi
  BAE_DISPLAY="$1" timeout 300 "$here/with.sh" nvidia "$bae" --smoke-test 6 >"$own/said.txt" 2>&1
  end=$?
  [[ -z "$then" ]] || kill "$writer" 2>/dev/null
  if ((end == 0)) && [[ ! -e "$PRETEND_LOSE" ]]; then
    echo "ok $1, lost at $says${then:+, the new device at $then}"
  else
    echo "FAILED $1, lost at $says${then:+, the new device at $then}: ended with $end$([[ ! -e "$PRETEND_LOSE" ]] || echo ", was never asked")"
    grep -av ALSA "$own/said.txt" | tail -8 | sed 's/^/    /'
    failed=1
  fi
  rm -f "$PRETEND_LOSE"
}

all() {
  try "$1" acquire
  try "$1" submit
  try "$1" present
  try "$1" submit swapchain
}

Xvfb -displayfd 5 -screen 0 1400x900x24 5>"$own/number" >/dev/null 2>&1 &
servers+=($!)
for _ in {1..100}; do [[ -s "$own/number" ]] && break; sleep 0.1; done
[[ -s "$own/number" ]] || { echo "FAILED no Xvfb"; exit 1; }
DISPLAY=":$(<"$own/number")" all x11

if ! command -v weston >/dev/null; then
  echo "weston is not installed: Wayland was not tried"
  exit $failed
fi
printf '[core]\nidle-time=0\n' >"$own/weston.ini"
weston --backend=headless --renderer=pixman --width=1400 --height=900 --socket=lose-here --config="$own/weston.ini" >"$own/weston.txt" 2>&1 &
servers+=($!)
for _ in {1..100}; do [[ -S "$own/lose-here" ]] && break; sleep 0.1; done
[[ -S "$own/lose-here" ]] || { echo "FAILED no weston"; tail -3 "$own/weston.txt"; exit 1; }
WAYLAND_DISPLAY=lose-here all wayland
exit $failed
