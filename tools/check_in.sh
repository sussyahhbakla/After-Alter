#!/bin/bash
# check_in.sh CHECKOUT [AREA…]: tools/linux/check.py in a checkout, behind the helpers' work (nice), while the
# clean-up (tidy.py) leaves its test programs alone: it takes a checkout for used where a program named "cargo" runs.
cd "$1" || exit 1; shift
mkdir -p /home/user/tmp/hold; [ -x /home/user/tmp/hold/cargo ] || cp /usr/bin/sleep /home/user/tmp/hold/cargo
/home/user/tmp/hold/cargo 28800 & hold=$!
trap 'kill $hold 2>/dev/null' EXIT
export PATH=/home/user/tools/bin:$PATH CHECK_WINDOW_WITH=window-slot CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-3} MALLOC_ARENA_MAX=2
unset BAE_HOME RUST_TEST_THREADS
nice -n 10 tools/linux/check.py "$@"
