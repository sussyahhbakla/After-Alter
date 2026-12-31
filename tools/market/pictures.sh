#!/bin/bash
# Pictures of the plug-in market's panel, drawn without a window (docs/spec/ui-shell.md): a catalog
# of what is in plugins/market, signed with a key made for it, served on this computer.
#   tools/market/pictures.sh <bae> <folder for the pictures>
# <bae> has to be compiled with BAE_MARKET_CATALOG=http://127.0.0.1:8137/catalog.signed and
# BAE_MARKET_KEY, the public half of $MARKET_KEY_FILE (`cargo xtask update-key --key <file>`).
set -e
bae=$(realpath "$1"); mkdir -p "$2"; out=$(realpath "$2"); here=$(mktemp -d)
export BAE_HOME=$here/home
mkdir -p "$here/market"
for plugin in plugins/market/*/; do
  "$bae" plugin pack "$plugin" --out "$here" > /dev/null
done
for package in "$here"/*.baeplugin; do
  "$bae" plugin release-entry "$package" --market "$here/market"
done
BAE_MARKET_KEY=$BAE_MARKET_KEY cargo xtask market --dir "$here/market" --key "$MARKET_KEY_FILE"
(cd "$here/market" && exec python3 -m http.server --bind 127.0.0.1 8137 > "$here/server.log" 2>&1) &
server=$!; trap 'kill $server' EXIT; sleep 1
"$bae" plugin search
cp -r "$here/market" "$out/market"
later=$(printf '|%.0s' $(seq 150)) # (The catalog and its pictures are there by then.)
soon=$(printf '|%.0s' $(seq 25))
picture() { # name, size, language, where to click, one after the other
  local clicks=$later name=$1 size=$2 language=$3
  shift 3
  for at in "$@"; do clicks="$clicks$at,down|$at,up$soon"; done
  BAE_LANG=$language BAE_SMOKE_SIZE=$size BAE_SMOKE_PANELS=plugin_market@$size BAE_SMOKE_SCALE=${SCALE:-2} \
    BAE_SMOKE_POINTER=$clicks BAE_SMOKE_SCREENSHOT=$out/$name.bmp \
    "$bae" --headless --smoke-test 300 > "$out/$name.txt" 2>&1 || cat "$out/$name.txt"
}
installed=90,50 tools=90,275 first_card=300,150 first_button=426,229 third_card=896,132
picture found 1060x720 zh-CN
for id in halftone crt-screen duotone entrances stagger; do
  "$bae" plugin install org.bae.$id > /dev/null || [ $? = 3 ]
done
"$bae" plugin disable org.bae.duotone
# One of them is an older version than the market has.
older=$BAE_HOME/plugins/org.bae.crt-screen
mv "$older/1.0.0" "$older/0.9.0"
perl -pi -e 's/1\.0\.0/0.9.0/' "$older/installed.json" "$older/0.9.0/bae-plugin.toml"
picture found-installed 1060x720 zh-CN
picture one 1060x720 zh-CN $third_card
picture installed 1060x720 zh-CN $installed
picture tools 1060x720 zh-CN $tools
picture script 1060x720 zh-CN $tools $first_card
picture ask 1060x720 zh-CN $tools $first_button
picture found-en 1060x720 en
picture narrow 620x720 zh-CN
tail -5 "$here/server.log"
