# source this: short words for trying BAE on the Plasma bed (/home/user/tools/plasma/plasma.sh = $P).
# Before: STATE=<a folder of your own>, BAE=<your program>. Pictures go to $S.
export STATE=${STATE:-/home/user/tmp/plasma/main} BAE=${BAE:-/home/user/tmp/bae-release}
P=/home/user/tools/plasma/plasma.sh; F=/home/user/tmp/plasma/files; B=/home/tester/bed; D=/home/tester/Documents
S=${S:-$STATE/shots}; mkdir -p "$S"
# w [TITLE] [N]: the first N windows KWin knows, under a title
w() { echo "-- ${1:-}"; $P windows | sed 1d | grep -v '^\*' | cut -c1-140 | head -${2:-8}; }
# at TEXT DX DY: the place DX,DY from the corner of the window whose line holds TEXT
at() { $P windows | awk -v t="$1" -v dx="$2" -v dy="$3" 'index($0, t) {split($3,a,/[x+]/); print a[3]+dx, a[4]+dy; exit}'; }
# pl TEXT: size and place of that window, as 360x448+1560+276
pl() { $P windows | awk -v t="$1" 'index($0, t) {for (i=1; i<=NF; i++) if ($i ~ /^[0-9]+x[0-9]+\+/) print $i; exit}'; }
# s NAME: a picture;  v OUT NAME...: these pictures at half size, one under the other
s() { $P shot "$S/$1.png" >/dev/null; }
v() { local n=$1; shift; local all=(); for f in "$@"; do convert "$S/$f.png" -resize 50% "$S/_$f.png"; all+=("$S/_$f.png"); done; convert "${all[@]}" -append "$S/$n.png"; }
# slow X1 Y1 X2 Y2 STEPS: presses at the first place, goes to the second and holds there; then $P release
slow() { $P move $1 $2; sleep .2; $P press; for i in $(seq 1 $5); do $P move $(($1+($3-$1)*i/$5)) $(($2+($4-$2)*i/$5)); sleep .12; done; }
# dolph FOLDER: a new window of Dolphin with it, the ones before are closed
dolph() { $P sh bash -c 'for p in $(pgrep -x dolphin); do kill $p; done'; sleep .4; $P sh bash -c "nohup dolphin --new-window '$1' >/dev/null 2>&1 &"; sleep 2.6; }
# js CODE: a script in the running BAE (needs `$P put $F/* bed`);  items: what is in the project and in the open composition
js() { $P sh python3 $B/ask.py js "$1"; }
items() { js 'var r=[];for(var i=1;i<=app.project.numItems;i++)r.push(app.project.item(i).name);r.join(" | ")+" || layers: "+(function(){var c=app.project.activeItem,l=[];if(c&&c.numLayers)for(var i=1;i<=c.numLayers;i++)l.push(c.layer(i).name);return l.join(", ")})()' | sed 's/.*result":"\(.*\)"},"sub.*/\1/'; }
# leave: asks Plasma for the log-out, as the start menu does;  afterwards $P login
leave() { $P sh qdbus6 org.kde.Shutdown /Shutdown org.kde.Shutdown.logout; }
