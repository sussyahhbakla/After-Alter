#!/bin/bash
# backup.sh: every five minutes sends what the helpers have, committed or not, to the private repository, so that
# nothing is lost if this machine goes away: one branch backup/<name> for each checkout in /home/user/w, and backup/notes
# with the plan, the task sheets and these scripts.
# Nothing changes in the checkouts, a snapshot is made with an index of its own. Delete the branch there once the
# work is merged. Ends after LOOPS rounds (23 are just under two hours).
set -o pipefail
state=/home/user/tmp/backup
mkdir -p "$state"
say() { echo "$(date -u +%H:%M) $*"; }

save() {
  local name=$1 dir=/home/user/w/$1 index=$state/$1.index
  local head tree file size skip=()
  g() { git -C "$dir" "$@"; }
  head=$(g rev-parse HEAD) || return
  cp "$(g rev-parse --path-format=absolute --git-path index)" "$index" || return
  while IFS= read -r -d '' file; do                      # new files that do not belong into the repository
    size=$(stat -c %s "$dir/$file" 2>/dev/null) || continue
    case ${file,,} in *.aex) size=999999999 ;; esac
    if [ "$size" -gt 5000000 ]; then skip+=(":(exclude,literal)$file"); say "$name: left out $file"; fi
  done < <(g ls-files --others --exclude-standard -z)
  GIT_INDEX_FILE=$index g add -A -- . "${skip[@]}" || { say "$name: could not be read, next round again"; return; }
  tree=$(GIT_INDEX_FILE=$index g write-tree) || return
  record "$name" "$dir" "$tree" "$head"
}

# The plan and the scripts, which are in no checkout. (Pictures and logs are not worth it.)
save_notes() {
  local from=$state/notes tree
  rm -rf "$state/notes" && mkdir -p "$from/port" "$from/tools" "$from/workflows" &&
    cp /home/user/port/README.md "$from/" &&
    cp -r /home/user/port/{BRIEF.md,port_package.js,aex.js,packages,audit,aex-pause} "$from/port/" &&
    tar -c -C /home/user/tools --exclude=./media --exclude=./slots --exclude='*.lock' --exclude=__pycache__ . | tar -x -C "$from/tools" &&
    cp /root/.claude/projects/-home-user/*/workflows/scripts/*.js "$from/workflows/" &&
    mkdir -p "$from/deblur" && cp -r /home/user/tmp/deblur/lab/src "$from/deblur/" ||     # the experiments for Camera-Shake Deblur
    { say "notes: NOT COPIED, next round again"; return; }
  find "$from" -name __pycache__ -prune -exec rm -rf {} +
  if [ "$(du -sm "$from" | cut -f1)" -gt 5 ]; then say "notes: NOT SENT, more than 5 MB: something is in there that should not be"; return; fi
  tree=$(cd "$from" && export GIT_DIR=$(git -C /home/user/wt/aa rev-parse --absolute-git-dir) GIT_WORK_TREE=$from GIT_INDEX_FILE=$state/notes.index &&
    git add -A && git write-tree) || return
  record notes /home/user/wt/aa "$tree" ""
}

# record NAME CHECKOUT TREE HEAD: makes a commit of it if something is new, and sends what was not sent yet.
record() {
  local name=$1 dir=$2 tree=$3 head=$4 prev commit
  g() { git -C "$dir" "$@"; }
  prev=$(g rev-parse -q --verify "refs/backup/$name")
  if [ -n "$head" ] && [ "$tree" = "$(g rev-parse "$head^{tree}")" ] && g merge-base --is-ancestor "$head" cachyos; then
    :                                                    # nothing of its own (any more)
  elif [ -n "$prev" ] && [ "$tree" = "$(g rev-parse "$prev^{tree}")" ] && { [ -z "$head" ] || g merge-base --is-ancestor "$head" "$prev"; }; then
    :                                                    # the same as last time
  else
    commit=$(g commit-tree "$tree" ${head:+-p "$head"} ${prev:+-p "$prev"} -F - <<M
Snapshot of $name, not finished

Made by itself every few minutes, so that nothing is lost.

Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01UHTcVzaKJ3eDpYB5siTZ1m
M
) || return
    g update-ref "refs/backup/$name" "$commit"
  fi
  commit=$(g rev-parse -q --verify "refs/backup/$name") || return 0
  [ "$commit" = "$(g rev-parse -q --verify "refs/backup-sent/$name")" ] && return 0
  if g push -q origin "$commit:refs/heads/backup/$name" 2>"$state/err"; then
    g update-ref "refs/backup-sent/$name" "$commit"
    say "$name ${commit:0:9}:$(g diff --shortstat "$(g merge-base "$commit" cachyos || g hash-object -t tree /dev/null)" "$commit")"
  else say "$name NOT SENT: $(grep -v '^remote' "$state/err" | head -2 | tr '\n' ' ')"; fi
}

for round in $(seq "${LOOPS:-23}"); do
  [ "$round" -gt 1 ] && sleep 300
  for dir in /home/user/w/*/; do save "$(basename "$dir")"; done
  save_notes
done
