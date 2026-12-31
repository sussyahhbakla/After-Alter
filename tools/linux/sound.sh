#!/usr/bin/env bash
# Runs a command with a sound server of its own: PipeWire with two outputs that nobody hears,
# "left", the default one, and "right". For trying the sound on a machine without a sound card,
# and without changing anything of the user's.
#
#   tools/linux/sound.sh                  the test of the preview's sound with a real server
#   tools/linux/sound.sh COMMAND...       in it `pactl` shows and changes things, for example
#                                         pactl list sink-inputs, pactl set-default-sink right
#
# Needs pipewire, wireplumber, pactl and dbus-run-session (CachyOS: pipewire-pulse wireplumber
# libpulse dbus).
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
if [[ -z "${BAE_SOUND_DIR:-}" ]]; then
  # (A bus of its own: on the user's it would get in the way of the real server.)
  BAE_SOUND_DIR="$(mktemp -d "${TMPDIR:-/tmp}/bae-sound.XXXXXX")"
  export BAE_SOUND_DIR
  trap 'rm -rf "$BAE_SOUND_DIR"' EXIT
  dbus-run-session -- "$0" "$@"
  exit
fi

unset PULSE_SERVER PULSE_RUNTIME_PATH PIPEWIRE_REMOTE
export XDG_RUNTIME_DIR="$BAE_SOUND_DIR" XDG_STATE_HOME="$BAE_SOUND_DIR/state"
servers=()
trap 'kill "${servers[@]}" 2>/dev/null || true; wait' EXIT
serve() { "$@" >"$BAE_SOUND_DIR/$1.log" 2>&1 & servers+=($!); }
until_there() {
  for _ in $(seq 100); do "$@" >/dev/null 2>&1 && return; sleep 0.1; done
  echo "the sound server does not start:" >&2
  tail -n 5 "$BAE_SOUND_DIR"/*.log >&2
  exit 1
}

serve pipewire
until_there test -S "$BAE_SOUND_DIR/pipewire-0"
# Only the part that says what plays where: not the one that opens the sound cards.
if wireplumber --help | grep -q -- --profile; then
  serve wireplumber --profile policy
elif compgen -G '/proc/asound/card*' >/dev/null; then
  echo "WirePlumber 0.5 is needed: older ones would take the sound card." >&2
  exit 1
else
  serve wireplumber
fi
serve pipewire-pulse
until_there pactl info
for name in left right; do
  pactl load-module module-null-sink "sink_name=$name" "sink_properties=device.description=${name^}" >/dev/null
done
until_there pactl set-default-sink left

if (($#)); then
  "$@"
else
  cd "$root"
  cargo test --locked -p bae-media --lib -- --ignored --nocapture the_sound_server_plays
fi
