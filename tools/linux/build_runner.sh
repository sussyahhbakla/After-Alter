#!/bin/sh
# Builds the program that After Effects' plug-ins (.aex) run in. It is one for Windows, made with
# MinGW, and runs in Wine (docs/linux/plugins-design.md). Then puts it beside BAE, which looks for
# it there. Prints where it is.
#
#   tools/linux/build_runner.sh              beside target/debug/bae
#   tools/linux/build_runner.sh --release    beside target/release/bae, as the package has it
#   tools/linux/build_runner.sh --samples    and BAE's own test plug-ins, for the tests in Wine
#
# Needs MinGW: mingw-w64-gcc (Arch), gcc-mingw-w64-x86-64 (Ubuntu). (Rust's part for it is named
# in rust-toolchain.toml.)
set -eu
cd "$(dirname "$0")/../.."

target=x86_64-pc-windows-gnu
profile=debug
release=
samples=
for arg in "$@"; do
    case $arg in
        --release) profile=release release=--release ;;
        --samples) samples=yes ;;
        *) sed -n '2,12s/^# \{0,1\}//p' "$0"; exit 2 ;;
    esac
done

if ! command -v x86_64-w64-mingw32-gcc >/dev/null; then
    echo "build_runner.sh: there is no MinGW (Arch: mingw-w64-gcc, Ubuntu: gcc-mingw-w64-x86-64)" >&2
    exit 1
fi
cargo build $release --target "$target" -p bae-aex-runner >&2
if [ -n "$samples" ]; then
    cargo build $release --target "$target" -p bae-aex-samples --examples --features samples >&2
fi

built=${CARGO_TARGET_DIR:-target}
runner=$built/$target/$profile/bae-aex-runner.exe
# (Cargo leaves a file that is up to date as it is. The tests compare it with the sources.)
touch "$runner"
mkdir -p "$built/$profile"
cp -f "$runner" "$built/$profile/bae-aex-runner.exe"
echo "$built/$profile/bae-aex-runner.exe"
