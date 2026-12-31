#!/bin/bash
# worktree.sh NAME [START]: an own checkout /home/user/w/NAME on the branch work/NAME (from START, else cachyos)
# with a build folder that begins as a copy of the warm one and only stores what changes.
# worktree.sh --remove NAME: takes the checkout and its build folder away; the branch stays.
set -euo pipefail
main=/home/user/after-alter warm=/home/user/warm
if [ "$1" = --remove ]; then
  name=$2
  umount "/home/user/w/$name/target" 2>/dev/null || true
  git -C "$main" worktree remove --force "/home/user/w/$name"      # refuses nothing: commit first
  rm -rf "/home/user/overlay/$name"
  exit
fi
name=$1 start=${2:-cachyos} wt=/home/user/w/$1
[ -e "$wt" ] && { echo "$wt is there already" >&2; exit 1; }
mkdir -p /home/user/w
git -C "$main" worktree add -q -B "work/$name" "$wt" "$start"
# The sources get the times of those the warm folder was built from, so only what differs is built again.
mapfile -t changed < <(git -C "$wt" diff --name-only "$(cat $warm/commit)" HEAD)
python3 /home/user/tools/times.py set "$wt" "$warm/times" "${changed[@]}"
/home/user/tools/mount_target.sh "$name" "$wt/target"
# bae-shell is compiled from apps/bae/src, outside of its own folder: its record names those files in /home/user/wt/aa, so a change to them here
# would not be noticed, and tests would go on with the old program. Without the record it is compiled at the first use, and has one of its own then.
rm -rf "$wt"/target/debug/build/bae-shell/*/fingerprint
echo "$wt is ready (branch work/$name)"
