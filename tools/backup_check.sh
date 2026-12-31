#!/bin/bash
# backup_check.sh: fetches what the private repository has as backups and compares it with the files here.
cd /home/user/wt/aa || exit 1
git fetch -q origin '+refs/heads/backup/*:refs/backup-seen/*' 2>&1 | grep -v 'moved\|^remote'
for dir in /home/user/w/*/ /home/user/tmp/backup/notes/; do
  name=$(basename "$dir") same=0 other=()
  seen=$(git rev-parse -q --verify "refs/backup-seen/$name") || { echo "$name: no backup ($(git -C "$dir" status --short 2>/dev/null | wc -l) files changed here)"; continue; }
  if [ "$name" = notes ]; then list=$(cd "$dir" && find . -type f | sed 's#^\./##')
  else list=$(git -C "$dir" ls-files --modified --others --exclude-standard; git -C "$dir" diff --name-only cachyos HEAD); fi
  while read -r file; do
    [ -f "$dir/$file" ] || continue
    if [ "$(git rev-parse -q --verify "$seen:$file")" = "$(git hash-object "$dir/$file")" ]; then same=$((same + 1)); else other+=("$file"); fi
  done < <(sort -u <<<"$list")
  echo "$name: $same files the same there, ${#other[@]} different or missing ${other[*]}"
done
