#!/bin/bash
# The steps with a window, of check.py, with a program that lies elsewhere: joined_steps.sh PROGRAM STEP…
cd /home/user/wt/trial2 || exit 1
export PATH=/home/user/tools/bin:$PATH CHECK_WINDOW_WITH=window-slot BAE_PROGRAM=$1; shift
for step in "$@"; do
  python3 -B -c "
import sys, os, pathlib, time
sys.path.insert(0,'tools/linux')
import check
check.OUT.mkdir(parents=True, exist_ok=True)
check.BAE=pathlib.Path(os.environ['BAE_PROGRAM'])
t=time.time(); ok,text=check.PARTS[sys.argv[1]](sys.argv[1])
print('ok    ' if ok else 'FAILED', sys.argv[1], round(time.time()-t), 's', text)
" "$step"
done
