#!/usr/bin/env bash
# Runs a program as if this computer had a certain graphics card (README.md beside this file).
#
#   tools/linux/pretend_card/with.sh nvidia target/debug/bae gpu-info
#   PRETEND_VRAM_MB=2048 tools/linux/pretend_card/with.sh amd cargo test -p bae-gpu
#
# The cards: nvidia, amd, intel (without Resizable BAR), nvidia-rebar, amd-rebar, intel-rebar (with
# it), integrated, apu (graphics in the processor), plain (a card with the computer's memory), software,
# and twins: two NVIDIA cards of one name.
# Needs a C compiler, Vulkan's headers and Mesa's lavapipe (CachyOS: vulkan-headers vulkan-swrast).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
[[ $# -ge 2 ]] || { sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
card="$1"; shift

built="${CARGO_TARGET_DIR:-$here/../../../target}/pretend_card"
mkdir -p "$built"
built="$(cd "$built" && pwd)"
if [[ ! -f "$built/libvulkan.so.1" || "$here/card.c" -nt "$built/libvulkan.so.1" ]]; then
  "${CC:-cc}" -O1 -shared -fPIC -o "$built/new.$$" "$here/card.c" -ldl -lpthread
  mv "$built/new.$$" "$built/libvulkan.so.1"
  # (NVIDIA's library that knows who has a card's memory is in it, too.)
  ln -sf libvulkan.so.1 "$built/libnvidia-ml.so.1"
fi

if [[ "$card" == twins ]]; then
  # The same driver twice, by two lists.
  list="$(ls /usr/share/vulkan/icd.d/lvp_icd*.json | head -1)"
  cp "$list" "$built/lvp_1.json"; cp "$list" "$built/lvp_2.json"
  export VK_DRIVER_FILES="$built/lvp_1.json:$built/lvp_2.json" VK_ICD_FILENAMES="$built/lvp_1.json:$built/lvp_2.json"
  card=nvidia
fi
export PRETEND_CARD="$card" VK_LOADER_DRIVERS_SELECT='*lvp*' BAE_GPU_BACKEND=vulkan
[[ "$card" == software ]] || unset BAE_GPU_ADAPTER
export LD_LIBRARY_PATH="$built${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$@"
