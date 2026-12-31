#!/bin/bash
# DRAFT for the environment "After-Alter" (create_environment, setup_script): what it takes to build, try and pack the
# program. Not saved anywhere yet, and not run as a whole yet: run it from /home/user before it is proposed.
set -e
export DEBIAN_FRONTEND=noninteractive
apt-get update -q
# To build it; to draw without a graphics card; to work its window; to pack it.
apt-get install -y -q --no-install-recommends \
  libasound2-dev libudev-dev libxkbcommon-dev libwayland-dev libfontconfig1-dev libvulkan-dev pkg-config \
  mesa-vulkan-drivers libvulkan1 fonts-liberation fonts-noto-core ffmpeg imagemagick \
  xvfb xdotool xclip openbox wmctrl x11-utils kdialog \
  makepkg fakeroot libarchive-tools zstd
python3 -c 'import numpy, PIL' || apt-get install -y -q --no-install-recommends python3-numpy python3-pil
# The pinned Rust and the sources of all libraries (rust-toolchain.toml, Cargo.lock).
if [ -d After-Alter ]; then
  (cd After-Alter && cargo fetch --locked)
fi
