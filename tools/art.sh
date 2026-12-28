#!/bin/bash
# The redrawn pictures: buttons, map icons, ground, roads, trees, buildings, units. They were redrawn after the game's own art, so they are not in this repo and not under its license. They are a locked
# download beside it, and what unlocks it is worked out from the game's own picture files: without a copy of the game nobody can open it.
#   tools/art.sh <game folder>         fetches and opens them into gen/ (nothing to do if they are there already)
#   tools/art.sh pack <game folder> <folder with the pictures> <file>     how the download was made
set -euo pipefail; cd "$(dirname "$0")/.."; NAME=art-1; FILES="buttons.bin small.bin ground.bin skins.bin icons.png"
URL="${CIV4_ART:-https://github.com/rib3ye/civ4-mac/releases/download/$NAME/$NAME.pack}"
key() { { printf '%s' "civ4-mac $NAME "; cat "$1"/Assets/Assets{0,1,2,3}.fpk; } | shasum -a 256 | cut -c1-64; }
IV=00000000000000000000000000000000 # every pack has its own name and with it its own key
if [ "$1" = pack ]; then K="$(key "$2")"; tar cf - -C "$3" $FILES | xz -T8 -6 | /usr/bin/openssl enc -aes-256-ctr -K "$K" -iv $IV > "$4"; exit; fi
[ "$(cat gen/art 2>/dev/null)" = "$NAME" ] && exit 0
mkdir -p gen; P="gen/$NAME.pack"; ok() { shasum -a 256 -c docs/art.sha256 >/dev/null 2>&1; }
ok || { curl -fL --retry 3 -C - -o "$P" "$URL" || { rm -f "$P"; curl -fL --retry 3 -o "$P" "$URL"; }; }
ok || { rm -f "$P"; echo "The download is damaged."; exit 1; }
rm -rf gen/art.new; mkdir gen/art.new; /usr/bin/openssl enc -d -aes-256-ctr -K "$(key "$1")" -iv $IV -in "$P" | /usr/bin/tar xJf - -C gen/art.new
for f in $FILES; do mv -f "gen/art.new/$f" gen/; done; rm -rf gen/art.new "$P"; echo "$NAME" > gen/art
