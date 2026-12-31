#!/bin/bash
# mount_target.sh NAME DIR: the build folder of a checkout: all layers of the warm build, and on top what NAME changes.
set -euo pipefail
warm=/home/user/warm lower=
for l in $(ls -r $warm/layers 2>/dev/null); do lower+="$warm/layers/$l:"; done
mkdir -p "$2" "/home/user/overlay/$1/up" "/home/user/overlay/$1/work"
mount -t overlay "target-$1" -o "lowerdir=$lower$warm/target,upperdir=/home/user/overlay/$1/up,workdir=/home/user/overlay/$1/work" "$2"
