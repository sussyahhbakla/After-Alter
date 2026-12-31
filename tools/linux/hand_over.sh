#!/usr/bin/env bash
# Puts a finished package on the owner's download page, the branch `download` of this private repository:
#   tools/linux/hand_over.sh FOLDER NOTES
#     FOLDER  where tools/linux/package.sh put the package, its SHA256SUMS and its .debug file
#     NOTES   a file with what is new, in plain words for the owner (Markdown)
# Options:
#   --dry  makes the commit, says what is in it, and pushes nothing
#
# (GitHub's own page for releases would be the usual place. A session of Claude in the cloud may not make one:
# "Creating, editing, or deleting releases is not permitted for this session type".)
#
# The branch has no history in common with the program's. Its page has the link and the exact command, so nobody has
# to choose among files. The package before this one stays on it, for the case that the new one makes trouble; older ones
# are in the branch's history. `for-claude/` has the .debug files, which a crash report of that very version is read with:
#   cat for-claude/<version>.debug.zst.* | zstd -d --long=27 > <version>.debug
set -euo pipefail

fail() { printf 'hand_over.sh: %s\n' "$*" >&2 && exit 1; }
dry=''
[[ ${1:-} == --dry ]] && dry=1 && shift
[[ $# == 2 && -d $1 && -s $2 ]] || { sed -n '2,/^[^#]/s/^# \{0,1\}//p' "$0"; exit 2; }
folder="$(realpath "$1")" notes="$(realpath "$2")"
cd "$(dirname "${BASH_SOURCE[0]}")/../.."

packages=("$folder"/bettereffects-cachyos-*-x86_64.pkg.tar.zst)
[[ ${#packages[@]} == 1 && -f ${packages[0]} ]] || fail "there has to be exactly one package in $folder"
package="${packages[0]}" name="$(basename "${packages[0]}")"
version="${name#bettereffects-cachyos-}" && version="${version%-*-x86_64.pkg.tar.zst}"
(cd "$folder" && sha256sum --quiet --check SHA256SUMS) || fail 'a file is not as package.sh left it'
symbols="$folder/bettereffects-cachyos-$version.debug"
[[ -f $symbols ]] || fail "crash reports of this version could not be read: there is no $symbols"
# (GitHub takes no file above 100 MB.)
size=$(stat -c %s "$package")
((size < 100000000)) || fail "$name has $((size / 1000000)) MB, and GitHub takes no file above 100"
sum="$(sha256sum "$package" | cut -d' ' -f1)"

page="$(git remote get-url origin | sed -e 's/\.git$//' -e 's|^git@github.com:|https://github.com/|')"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
export GIT_INDEX_FILE="$work/index"
put() { git update-index --add --cacheinfo "100644,$(git hash-object -w "$1"),$2"; }

parent=()
if git fetch -q origin '+refs/heads/download:refs/remotes/origin/download' 2>"$work/said"; then
  parent=(-p "$(git rev-parse refs/remotes/origin/download)")
  git read-tree refs/remotes/origin/download
elif ! grep -q "couldn't find remote ref" "$work/said"; then
  cat "$work/said" >&2 && fail 'it is not known what is on the download page'
fi

# The newest of those that are there stays: it is the one before this.
before="$(git ls-files 'bettereffects-cachyos-*.pkg.tar.zst' | grep -vxF "$name" | sort -V | tail -1 || true)"
git ls-files 'bettereffects-cachyos-*.pkg.tar.zst' | while read -r file; do
  [[ $file == "$before" ]] || git update-index --force-remove "$file"
done
put "$package" "$name"

zstd -q -19 -T0 --long=27 "$symbols" -o "$work/symbols"
split -b "${HAND_OVER_PART:-90M}" "$work/symbols" "$work/part."
git ls-files "for-claude/$version.debug.zst.*" | while read -r file; do git update-index --force-remove "$file"; done
for part in "$work"/part.*; do put "$part" "for-claude/$version.debug.zst.${part##*.}"; done

{
  cat <<END
# BetterEffects for CachyOS

**[Download version $version]($page/raw/download/$name)** ($((size / 1000000)) MB)

Then install it. In a terminal:

\`\`\`bash
sudo pacman -U ~/Downloads/$name
\`\`\`

If it cannot download something, bring the system up to date with \`sudo pacman -Syu\` and try again.
A newer version goes over the old one: your projects, settings and presets stay.

Start **BetterEffects** from the application menu. \`F1\` opens the manual.

END
  cat "$notes"
  cat <<END

---

The file's SHA-256: \`$sum\`. The folder \`for-claude\` is not for you: with it Claude can read a crash report.
END
  [[ -z $before ]] || echo "If this version makes trouble, install [the one before]($page/raw/download/$before) in the same way."
} >"$work/README.md"
put "$work/README.md" README.md

commit="$(git commit-tree "$(git write-tree)" "${parent[@]}" <<END
Version $version

Made from $(git rev-parse HEAD).${HAND_OVER_SIGNED:+

$HAND_OVER_SIGNED}
END
)"
git ls-tree -r -l "$commit" | awk '{printf "%9.1f MB  %s\n", $4 / 1000000, $5}'
if [[ -n $dry ]]; then
  echo "not pushed: $commit"
  exit
fi
git push origin "$commit:refs/heads/download"
echo "The owner's page: $page/tree/download"
