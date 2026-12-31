#!/usr/bin/env bash
# Installs a Linux package as a user does and tries it in a real window:
#   tools/linux/start_check.sh BAE-0.2.8-x86_64-linux.tar.gz <folder for pictures and logs>
# In a virtual X display with Mesa's software Vulkan driver, so it runs on a machine without a
# screen and a graphics card. Needs xvfb, xdotool, imagemagick and mesa-vulkan-drivers.
set -euo pipefail
package="$(realpath "${1:?the package}")"
mkdir -p "${2:?a folder}"
out="$(realpath "$2")"
work="$(mktemp -d)"
trap 'kill $(jobs -p) 2>/dev/null || true; rm -rf "$work"' EXIT
export HOME="$work/home" PREFIX="$work/prefix" BAE_HOME="$work/bae" RUST_BACKTRACE=1
export VK_LOADER_DRIVERS_SELECT='*lvp*' DISPLAY=:97
unset WAYLAND_DISPLAY
mkdir -p "$HOME" "$work/package"

echo "== installs"
tar -xzf "$package" -C "$work/package"
"$work"/package/*/install.sh
bae="$PREFIX/bin/bae"
"$bae" --version
ldd "$(readlink -f "$bae")" | tee "$out/libraries.txt"
! grep -q "not found" "$out/libraries.txt"

echo "== draws without a window"
"$bae" --headless --smoke-test 30

echo "== opens its window"
Xvfb "$DISPLAY" -screen 0 1600x1000x24 >/dev/null 2>&1 &
for _ in $(seq 50); do xdotool getdisplaygeometry >/dev/null 2>&1 && break; sleep 0.2; done
LANG=zh_CN.UTF-8 "$bae" >"$out/said.txt" 2>&1 &
bae_pid=$!
window=""
for _ in $(seq 120); do
  kill -0 "$bae_pid" 2>/dev/null || { echo "BAE ended"; tail -40 "$out/said.txt"; exit 1; }
  window="$(xdotool search --onlyvisible --name 'BAE' 2>/dev/null | head -1 || true)"
  [[ -n "$window" ]] && break
  sleep 0.5
done
[[ -n "$window" ]] || { echo "no window"; tail -40 "$out/said.txt"; exit 1; }
xdotool windowsize "$window" 1600 1000 windowmove "$window" 0 0
shot() { sleep "${2:-2}"; import -window root "$out/$1.png"; }
shot 1-start 12
colours="$(identify -format %k "$out/1-start.png")"
[[ "$colours" -gt 50 ]] || { echo "an empty window ($colours colours)"; exit 1; }

echo "== its menus open"
xdotool mousemove 24 12 sleep 0.5 click 1
shot 2-menu
xdotool mousemove 24 60
shot 3-line 1
different="$(compare -metric AE "$out/1-start.png" "$out/2-menu.png" null: 2>&1 | grep -o '^[0-9]*' || true)"
[[ "${different:-0}" -gt 5000 ]] || { echo "no menu came ($different pixels)"; exit 1; }
xdotool key Escape
shot 4-closed 1

echo "== it closes"
xdotool windowfocus "$window" sleep 0.3 key ctrl+q
for _ in $(seq 60); do kill -0 "$bae_pid" 2>/dev/null || break; sleep 0.25; done
if kill -0 "$bae_pid" 2>/dev/null; then echo "BAE does not close"; exit 1; fi
code=0; wait "$bae_pid" || code=$?
echo "ended with $code"
[[ "$code" -eq 0 ]] || { tail -40 "$out/said.txt"; exit 1; }
cp "$BAE_HOME"/logs/*.log "$out/" 2>/dev/null || true
! ls "$BAE_HOME"/logs/crashes/crash-* 2>/dev/null
[[ -z "$(find "$BAE_HOME" -name session-running)" ]] || { echo "it ended before its end"; exit 1; }
echo "== the package works"
