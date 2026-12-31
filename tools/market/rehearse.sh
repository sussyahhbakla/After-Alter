#!/bin/bash
# rehearse.sh <bae> <xtask>: all of `cargo xtask market --publish` with a remote, an author and a key made for it: what is
# listed, what is refused and why. Nothing leaves this computer, and nobody's key or settings are touched.
set -euo pipefail
bae=$(realpath "$1"); xtask=$(realpath "$2"); repo=$(git rev-parse --show-toplevel)
w=$(mktemp -d); trap 'rm -rf "$w"' EXIT
export HOME=$w/home; mkdir -p "$HOME" "$w/bin" "$w/net"
git config --global user.name test; git config --global user.email test@example.com; git config --global init.defaultBranch dev
# (The author's files come from here, not from github.com.)
cat > "$w/bin/curl" <<'C'
#!/bin/bash
out=; url=; while [ $# -gt 0 ]; do case $1 in --output) out=$2; shift;; https://*) url=$1;; esac; shift; done
f=$NET/${url#https://github.com/}; [ -f "$f" ] || { echo "no $url" >&2; exit 22; }; cp "$f" "$out"
C
# (No pull request is made: what would be is written down.)
cat > "$w/bin/gh" <<'G'
#!/bin/bash
echo "gh $*" >> "$NET/gh.log"; while [ $# -gt 0 ]; do [ "$1" = --body-file ] && cat "$2" >> "$NET/gh.log"; shift; done; echo "https://example.com/pr"
G
chmod +x "$w/bin/"*; export PATH=$w/bin:$PATH NET=$w/net
plug() { # version, script?, name
  local d=$w/plug-$1; mkdir -p "$d"; printf '{}' > "$d/soft.baepreset"; echo MIT > "$d/LICENSE"; cp "$repo/plugins/market/halftone/images/cover.jpg" "$d/" 2>/dev/null || cp "$(find "$repo/plugins/market" -name '*.jpg' | head -1)" "$d/cover.jpg"
  { printf 'schema_version = 1\n[plugin]\nid = "com.example.soft"\nversion = "%s"\napi = "1.0"\nname = "%s"\ndescription = "Softens, %s."\nauthors = ["Someone"]\nlicense = "MIT"\n[market]\ncategory = "motion"\ncover = "cover.jpg"\nrepository = "https://github.com/someone/soft"\n[[preset]]\nid = "soft"\nname = "Soft"\nfile = "soft.baepreset"\n' "$1" "${3:-Soft}" "$1"
    [ -z "${2:-}" ] || printf '[script]\nentry = "main.js"\n[permissions]\nproject = "write"\n[[automation]]\nid = "go"\nname = "Go"\nentry = "go"\n'; } > "$d/bae-plugin.toml"
  [ -z "${2:-}" ] || echo 'export function go() {}' > "$d/main.js"
  mkdir -p "$w/net/someone/soft/releases/download/v$1"; BAE_HOME=$w/author "$bae" plugin pack "$d" --out "$w/net/someone/soft/releases/download/v$1" > /dev/null; }
enter() { # version, folder market: as the author and as GitHub's job do
  local u=https://github.com/someone/soft/releases/download/v$1/com.example.soft-$1.baeplugin
  BAE_HOME=$w/author "$bae" plugin release-entry "$w/net/someone/soft/releases/download/v$1/com.example.soft-$1.baeplugin" --url "$u" --market "$2" > /dev/null; }
"$xtask" update-key --key "$w/key" > "$w/public" 2>/dev/null; export BAE_MARKET_KEY; BAE_MARKET_KEY=$(cat "$w/public")
git init -q --bare "$w/origin.git"; git clone -q "$w/origin.git" "$w/clone" 2>/dev/null; cd "$w/clone"
mkdir market; cp -r "$repo/market/entries" "$repo/market/packages" "$repo/market/pictures" market/
plug 1.0.0; enter 1.0.0 market; git add -A; git commit -q -m dev; git push -q origin HEAD:dev
publish() { echo "--- $1"; "$xtask" market --publish --bae "$bae" --key "$w/key" "${@:2}" 2>&1 | sed "s#$w#.#g" || true; }
listed() { git fetch -q origin market-catalog; git show FETCH_HEAD:catalog.signed | tail -1 | python3 -c 'import json,sys; c=json.load(sys.stdin); p=[p for p in c["plugins"] if p["id"]=="com.example.soft"][0]; print("  number",c["number"],"plug-ins",len(c["plugins"]),"soft",[(v["version"],v["review"]) for v in p["versions"]],p["summary"]["en"])'; }
publish "only looking" --look; git ls-remote --heads origin market-catalog | wc -l | sed 's/ *//;s/^/  branches market-catalog: /'
publish "the first time"; listed
publish "nothing new"
job() { # what the hourly job pushes: 1.1.0 found, by `$1` changed
  rm -rf "$w/served"; git fetch -q origin market-catalog; git worktree prune; git worktree add -q --detach "$w/served" FETCH_HEAD; ( cd "$w/served"; mkdir -p "$w/t/market"; rm -rf "$w/t/market"; mkdir -p "$w/t/market/entries"; cp entries/com.example.soft.json "$w/t/market/entries/"; enter "$1" "$w/t/market"; cp "$w/t/market/pictures/"* pictures/
    python3 - "$w/t/market/entries/com.example.soft.json" "$1" "${2:-}" <<'P'
import json,sys
e=json.load(open(sys.argv[1])); v=[v for v in e["versions"] if v["version"]==sys.argv[2]][0]; v["review"]="machine"
if sys.argv[3]: exec(sys.argv[3])
json.dump(e,open("entries/com.example.soft.json","w"),ensure_ascii=False,indent=2)
P
    [ -z "${3:-}" ] || { python3 -c 'import json,sys; e=json.load(open(sys.argv[1])); v=[v for v in e["versions"] if v["version"]==sys.argv[2]][0]; json.dump({"com.example.soft":v},open("waiting.json","w"))' entries/com.example.soft.json "$1"; git checkout -q -- entries; }
    git add -A; git commit -q -m job; git push -q origin HEAD:market-catalog ); }
plug 1.1.0; job 1.1.0; publish "a new version, found by the job"; listed
plug 1.2.0; job 1.2.0 'v["fingerprint"]="0"*64'; publish "the job lies about the files"; listed
job 1.2.0; echo changed >> "$w/net/someone/soft/releases/download/v1.2.0/com.example.soft-1.2.0.baeplugin"; publish "the author changed the file since"; listed
plug 1.3.0 script; job 1.3.0; publish "it carries a script (and nobody asks for 1.2.0 any more)"; listed
job 1.3.0 "" waiting; publish "a script waits for a person"; sed 's/^/  | /' "$w/net/gh.log"; git ls-remote --heads origin | sed 's/^[0-9a-f]*/  branch/'
publish "asked only once"; grep -c '^gh' "$w/net/gh.log" | sed 's/^/  gh was called: /'
plug 1.4.0 "" "After Effects"; job 1.4.0; publish "another name"; listed
rm -rf "$w/served"; git worktree prune; git fetch -q origin market-catalog; git worktree add -q --detach "$w/served" FETCH_HEAD; ( cd "$w/served"; echo x >> catalog.signed; git commit -q -am other; git push -q origin HEAD:market-catalog ); plug 1.5.0; publish "somebody else's catalog"
