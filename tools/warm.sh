#!/bin/bash
# Builds the program and the tests most used in a folder every worker's build folder starts from.
set -uo pipefail
cd /home/user/wt/aa
mkdir -p /home/user/warm
t=/home/user/warm/target
s=$(date +%s)
cargo build -p bae --target-dir $t 2>&1 | grep -E "^(warning: unused|error)|Finished|could not" 
cargo test -p bae-shell -p bae-ui-motion --lib --no-run --target-dir $t 2>&1 | grep -E "^(warning: unused|error)|Finished|could not"
git rev-parse HEAD > /home/user/warm/commit
python3 /home/user/tools/times.py save /home/user/wt/aa /home/user/warm/times
echo "$(( $(date +%s) - s )) s"; du -sm $t | cut -f1
