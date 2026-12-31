#!/usr/bin/env bash
# Puts a release of BetterEffects on the branch `upstream`, as it was published, and says how to go on.
# (Without its .github, AGENTS.md and CLAUDE.md: they are for the people who work on that project.)
#
#   tools/linux/take_upstream.sh v0.2.15
#
# The program was merged from that branch, so git knows what both sides changed since. Nothing here
# changes the files of this checkout.
set -euo pipefail
tag="${1:?which release? e.g. v0.2.15}"
source="${SOURCE:-https://github.com/FELIXDAD/BetterEffects}"
root="$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
here() { git -C "$root" "$@"; }

if [[ "$(here rev-parse --is-shallow-repository)" == true ]]; then
  echo "This clone does not have the whole history: a merge could bring back removed code." >&2
  echo "First: git fetch --unshallow origin" >&2
  exit 1
fi
old="$(here rev-parse --verify -q refs/heads/upstream || here rev-parse --verify refs/remotes/origin/upstream)"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
GIT_LFS_SKIP_SMUDGE=1 git -c advice.detachedHead=false clone -q --depth 1 --branch "$tag" "$source" "$work/theirs" 2>"$work/said" || cat "$work/said" >&2
[[ -f "$work/theirs/Cargo.toml" ]] || { echo "could not get $tag from $source" >&2; exit 1; }
rm -rf "$work/theirs/.git" "$work/theirs/.github" "$work/theirs/AGENTS.md" "$work/theirs/CLAUDE.md"

# The tree is made with an index of its own: no checkout is needed for it.
tree="$(GIT_INDEX_FILE="$work/index" sh -c '
  git -C "$1" --work-tree="$2" add -A -f . && git -C "$1" write-tree' - "$root" "$work/theirs")"
if [[ "$tree" == "$(here rev-parse "$old^{tree}")" ]]; then
  echo "$tag is what the branch upstream holds already."
  exit
fi
new="$(here commit-tree "$tree" -p "$old" -m "BetterEffects ${tag#v} as published")"
here update-ref refs/heads/upstream "$new"
echo "upstream: ${old:0:9} -> ${new:0:9} ($(here diff --shortstat "$old" "$new"))"
echo "Next: git merge upstream   (then CLAUDE.md, \"Take in a newer BetterEffects release\")"
