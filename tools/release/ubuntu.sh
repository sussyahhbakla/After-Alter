#!/usr/bin/env bash
# This machine's Ubuntu with makepkg laid over it, in a namespace of its own: nothing of the machine changes.
#   TREE=/path/of/the/checkout ubuntu.sh COMMAND...   (/out is /home/user/tmp/desktop/out, /tmp a folder on the disk)
set -euo pipefail
export TREE=${TREE:?} X=/tmp/claude-0/s/824852907853/scratchpad/umk/x W=/home/user/tmp/desktop
mkdir -p $W/ubuntu/{up,wk,m,tmp} $W/out
rm -rf $W/ubuntu/up $W/ubuntu/tmp; mkdir -p $W/ubuntu/up $W/ubuntu/tmp; cp -a $X/. $W/debs/x/. $W/ubuntu/up/
exec unshare -m -p -f --kill-child -- bash -c '
  set -e
  mount --make-rprivate /
  M=$W/ubuntu/m
  mount -t overlay overlay -o lowerdir=/,upperdir=$W/ubuntu/up,workdir=$W/ubuntu/wk $M
  mount -t proc proc $M/proc; mount --rbind /dev $M/dev; mount --rbind /sys $M/sys
  # (That of the machine was replaced by a file at 16:30: a right one, in here only.)
  rm -f $W/ubuntu/null; mknod -m 666 $W/ubuntu/null c 1 3; mount --bind $W/ubuntu/null $M/dev/null
  mkdir -p $M/tmp $M/out; mount --bind $W/ubuntu/tmp $M/tmp; chmod 1777 $M/tmp; mount --bind $W/out $M/out
  mount --bind /home $M/home
  exec chroot $M /usr/bin/env -i HOME=/root PATH=/usr/local/sbin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin LANG=C.UTF-8 bash -c "
    ln -sf fakeroot-sysv /usr/bin/fakeroot; ln -sf faked-sysv /usr/bin/faked; ldconfig 2>/dev/null; cd $TREE; exec \"\$@\" </dev/null" run "$@"
' ubuntu "$@"
