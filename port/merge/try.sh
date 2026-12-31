#!/bin/bash
# try.sh NAME...: would these branches merge into cachyos one after the other? (Changes no checkout and no branch. A conflict is taken with its marks, so that the next one can be tried.)
cd /home/user/after-alter || exit 1
at=$(git rev-parse cachyos)
for name; do
  out=$(git merge-tree --write-tree --name-only --messages "$at" "work/$name" 2>&1); code=$?
  tree=$(head -1 <<<"$out")
  if [ $code = 0 ]; then echo "$name: clean"; else echo "$name: CONFLICT"; grep '^CONFLICT\|^Auto-merging.*!!' <<<"$out" | sed 's/^/    /'; fi
  at=$(git commit-tree "$tree" -p "$at" -p "work/$name" -m "try $name")
done
echo "$at"
