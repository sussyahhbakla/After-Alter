#!/usr/bin/env bash
# `sample` can stop returning, for every process. aectl then goes by whether After Effects answers, and does not wait
# for `sample` again and again. With a made-up `sample` and AE; After Effects itself is not touched.
set -uo pipefail
TOOLS=$(cd "$(dirname "$0")/.." && pwd)
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
export BAE_AE_STATE="$dir/state" BAE_AE_LOCK_DIR="$dir/locks" AE_APP="$dir/fake.app" BAE_AE_SOURCE_ONLY=1
export BAE_AE_SAMPLE="$dir/sample" BAE_AE_SAMPLE_LIMIT=1 BAE_AE_OSASCRIPT="$dir/osascript"
mkdir -p "$AE_APP/Contents/MacOS" "$dir/state"
cat > "$AE_APP/Contents/Info.plist" <<'PLIST'
{ CFBundleIdentifier = "test.fake"; CFBundleShortVersionString = "99.9"; }
PLIST
fake() { printf '#!/bin/bash\n%s\n' "$2" > "$dir/$1"; chmod +x "$dir/$1"; }
fake sample "echo x >> '$dir/asked'; exec /bin/sleep 60"
fake osascript 'exit 0'
# shellcheck source=/dev/null
source "$TOOLS/aectl" status
set +e
failed=0
# expect NAME WHAT SECONDS: what AE is said to be doing, and how long that may take.
expect() {
  local from=$SECONDS now; now=$(doing 123)
  [[ $now == "$2" ]] || { echo "FAIL: $1: $now"; failed=1; }
  (( SECONDS - from <= $3 )) || { echo "FAIL: $1 took $((SECONDS - from)) s"; failed=1; }
}
expect "no sample, but AE answers" idle 3
fake osascript 'exit 1'
expect "no sample, and no answer" busy 1
[[ $(wc -l < "$dir/asked") -eq 1 ]] || { echo "FAIL: it was asked for a sample again"; failed=1; }

# A minute later it is tried again.
touch -t 202001010000 "$dir/state/no-samples"
# (It writes where it is told to: <pid> 1 -mayDie -file <path>.)
fake sample 'cat > "$5" <<S
    739 Thread_1   DispatchQueue_1: com.apple.main-thread  (serial)
    + 739 dvaui::ui::OS_Dialog::ModalLoop()  (in dvaui) + 148
    739 Thread_2
S'
expect "a sample again" modal 2
[[ -z $(ls "$dir/state" | grep '^sample-') ]] || { echo "FAIL: a sample is left behind"; failed=1; }
(( failed )) || echo "PASS"
exit "$failed"
