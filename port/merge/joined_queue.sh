#!/bin/bash
# The tests of the render queue and of movie files in the joined program, without root's rights; their programs are deleted afterwards.
cd /home/user/w/repairs || exit 1
/home/user/tmp/hold/cargo 7200 & hold=$!; trap 'kill $hold 2>/dev/null' EXIT
export RUST_TEST_THREADS=2 MALLOC_ARENA_MAX=2 BAE_HOME=/home/user/tmp/repairs/home CARGO_BUILD_JOBS=3 BAE_REQUIRE_GPU=1 BAE_GPU_BACKEND=vulkan BAE_GPU_ADAPTER=software VK_LOADER_DRIVERS_SELECT='*lvp*' BAE_LANG=en
nice -n 5 python3 tools/linux/tests/offline.py --plain /home/user/tools/bin/cargo test --offline --no-fail-fast -p bae -p bae-ui-motion -p bae-media -p bae-render --lib -- render_queue movie_file export encoder >/home/user/tmp/rehearsal2.log 2>&1
echo "end $? at $(date -u +%H:%M:%S)"
grep "Running\|^test result\|FAILED\|panicked\|^error" /home/user/tmp/rehearsal2.log | cut -c1-220
grep -o "target/debug/build/[^)]*" /home/user/tmp/rehearsal2.log | sort -u | xargs -r rm -f
