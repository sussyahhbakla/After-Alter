#!/bin/bash
# newbase.sh: what /home/user/wt/aa has built becomes the new beginning of the helpers' build folders (worktree.sh).
# The checkouts that exist keep theirs. Nothing may be building in aa meanwhile.
set -euo pipefail
aa=/home/user/wt/aa warm=/home/user/warm
[ -z "$(git -C $aa status --porcelain --untracked-files=no)" ] || { echo "aa has changes that are not committed" >&2; exit 1; }
mkdir -p $warm/layers
n=$(printf %03d $(( $(ls $warm/layers | wc -l) + 1 )))
umount $aa/target
mv /home/user/overlay/aa/up "$warm/layers/$n"
rm -rf /home/user/overlay/aa/work
mkdir -p /home/user/overlay/aa/up /home/user/overlay/aa/work
git -C $aa rev-parse HEAD > $warm/commit
python3 /home/user/tools/times.py save $aa $warm/times
/home/user/tools/mount_target.sh aa $aa/target
echo "layer $n of $(cat $warm/commit): $(du -sm $warm/layers/$n | cut -f1) MB"
