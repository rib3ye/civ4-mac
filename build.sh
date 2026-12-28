#!/bin/bash
# Builds "Civilization IV.app" from the GOG Windows installer of Civilization IV: The Complete Edition.
#   ./build.sh            takes the installer files from the folder "gog"
#   ./build.sh <folder>   takes them from there
# Everything happens in this folder. It can be stopped and started again; finished steps are skipped.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"; IN="${1:-$HERE/gog}"; [ -f "$IN" ] && IN="$(dirname "$IN")"
IN="$(cd "$IN" 2>/dev/null && pwd)" || { echo "There is no folder $1"; exit 1; }; cd "$HERE"
say() { printf '\n\033[1m%s\033[0m\n' "$*"; }; die() { printf '\n%s\n' "$*" >&2; exit 1; }
LOG="$HERE/build.log"; : > "$LOG"; quiet() { "$@" >> "$LOG" 2>&1 || { tail -20 "$LOG" >&2; die "That did not work. The full output is in build.log."; }; }
APP="Civilization IV.app"; ORIG=game/original/game/Civ4; SDL=/opt/homebrew/opt/sdl3/lib/libSDL3.0.dylib

[ "$(uname -sm)" = "Darwin arm64" ] || die "This needs a Mac with Apple silicon (M1 or newer)."
xcode-select -p >/dev/null 2>&1 || die "Apple's command line tools are missing. Run this, then start again:  xcode-select --install"
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
NEED=""; command -v cargo >/dev/null || NEED="$NEED rust"; [ -f "$SDL" ] || NEED="$NEED sdl3"
if [ -n "$NEED" ]; then
  command -v brew >/dev/null || die "Homebrew is missing. Get it from https://brew.sh, then start again."
  printf 'This needs%s from Homebrew. Install now? [y/N] ' "$NEED"; read -r A || A=n
  case "$A" in y|Y|yes) brew install $NEED;; *) die "Nothing was installed. You can do it yourself:  brew install$NEED";; esac
fi

say "1/5  Unpacking the game"
if [ ! -f game/unpacked ]; then
  [ "$(df -g . | awk 'NR==2 {print $4}')" -ge 15 ] || die "This needs 15 GB of free space."
  BIN="$(find "$IN" -maxdepth 1 -iname 'setup*civ*.bin' | sort | head -1)"; EXE="$(find "$IN" -maxdepth 1 -iname 'setup*civ*.exe' | sort | head -1)"
  [ -n "$BIN$EXE" ] || die "No GOG installer in $IN. It should hold the setup_civilization4_complete .exe and .bin files."
  rm -rf game/new; mkdir -p game/new
  if [ -n "$BIN" ] && [ "$(head -c 4 "$BIN")" = 'Rar!' ]; then quiet /usr/bin/tar xf "$BIN" -C game/new game/Civ4 DirectXpackage
  else
    [ -n "$EXE" ] || die "The .exe that belongs to the installer is missing in $IN."
    command -v innoextract >/dev/null || die "This version of the installer needs one more tool. Run this, then start again:  brew install innoextract"
    quiet innoextract --gog --silent -d game/new "$EXE"
  fi
  # wherever this installer keeps them
  BTS="$(find game/new -iname Civ4BeyondSword.exe | head -1)"; DX="$(find game/new -iname 'directx*redist.exe' | head -1)"
  [ -n "$BTS" ] || die "Beyond the Sword is not in this installer. The Complete Edition is needed."
  [ -n "$DX" ] || die "The DirectX package that comes with the game is not in this installer."
  rm -rf game/dx game/original; mkdir -p game/dx "$(dirname "$ORIG")"
  quiet /usr/bin/tar xf "$DX" -C game/dx APR2007_d3dx9_33_x86.cab OCT2006_d3dx9_31_x86.cab
  for c in game/dx/*.cab; do quiet /usr/bin/tar xf "$c" -C game/dx 'd3dx9_3?.dll'; rm "$c"; done
  mv "$(dirname "$(dirname "$BTS")")" "$ORIG"; rm -rf game/new
  shasum -a 256 -c docs/files.sha256 >> "$LOG" 2>&1 || { grep -v ': OK$' "$LOG" | tail -5 >&2; rm -rf game/original game/dx; die "This is another version of the game than the one this tool was made for (Beyond the Sword 3.19, GOG installer 2.0.0.4)."; }
  touch game/unpacked
fi

say "2/5  Adding the new buttons and icons"
[ -x gen/venv/bin/python ] || { mkdir -p gen; quiet python3 -m venv gen/venv; quiet gen/venv/bin/pip install --disable-pip-version-check numpy; }
rm -rf game/run; cp -cR "$ORIG" game/run 2>/dev/null || { rm -rf game/run; cp -R "$ORIG" game/run; }; chmod -R u+w game/run
quiet gen/venv/bin/python tools/buttons.py game/run
quiet gen/venv/bin/python tools/textsize.py game/run
# the redrawn pictures; without them the game's own ones are enlarged
[ -f gen/art ] || echo "Fetching the redrawn pictures (440 MB, only once)"
if ! tools/art.sh "$ORIG" >> "$LOG" 2>&1; then
  echo "The redrawn pictures could not be fetched, see build.log. Going on with the game's own; run this again later to get them."
  [ -f gen/icons.png ] || quiet gen/venv/bin/python tools/icons.py "$ORIG/Assets/Art/Interface/Symbols/Vertical_Symbols.dds" gen/icons.png
  [ gen/small.bin -nt tools/larger.py ] && [ gen/buttons.bin -nt tools/larger.py ] || quiet gen/venv/bin/python tools/larger.py "$ORIG" gen
fi

say "3/5  Translating the Windows program to Rust"
quiet cargo build --release --locked -p recomp -p shaders
quiet ./target/release/gen
quiet ./target/release/shaders "$ORIG" docs/shaders.txt gen/shaders.txt
[ -f gen/Cargo.lock ] || cp docs/gen.lock gen/Cargo.lock

say "4/5  Compiling it for this Mac (the long part)"
(cd gen && RUST_MIN_STACK=268435456 quiet cargo build --release --locked -p civ4)

say "5/5  Putting the app together"
A="gen/new/$APP"; C="$A/Contents"; rm -rf gen/new; mkdir -p "$C/MacOS" "$C/Frameworks" "$C/Resources/gen"
cp gen/target/release/civ4 "$C/MacOS/Civ4"; cp -L "$SDL" "$C/Frameworks/"; chmod u+w "$C/Frameworks/libSDL3.0.dylib"
install_name_tool -change "$SDL" @executable_path/../Frameworks/libSDL3.0.dylib "$C/MacOS/Civ4" 2>> "$LOG"
install_name_tool -id @executable_path/../Frameworks/libSDL3.0.dylib "$C/Frameworks/libSDL3.0.dylib" 2>> "$LOG"
cp gen/manifest.tsv gen/shaders.txt gen/small.bin gen/buttons.bin "$C/Resources/gen/"; for f in ground skins; do [ ! -f gen/$f.bin ] || cp gen/$f.bin "$C/Resources/gen/"; done; cp -R gen/images "$C/Resources/gen/images"; mv game/run "$C/Resources/Civ4"
I=gen/icon.iconset; rm -rf $I; mkdir -p $I; quiet sips -s format png "$ORIG/Beyond the Sword/Assets/res/Civ4BtS.ico" --out $I/src.png
for s in 16 32 128 256 512; do quiet sips -z $s $s $I/src.png --out $I/icon_${s}x$s.png; quiet sips -z $((s*2)) $((s*2)) $I/src.png --out $I/icon_${s}x$s@2x.png; done
rm $I/src.png; quiet iconutil -c icns $I -o "$C/Resources/icon.icns"; cp tools/Info.plist "$C/Info.plist"
xattr -cr "$A" 2>/dev/null || true; quiet codesign -s - -f "$C/Frameworks/libSDL3.0.dylib"; quiet codesign -s - -f "$A"; quiet codesign --verify "$A"
if [ -e "$APP" ]; then pgrep -f "$HERE/$APP/Contents/MacOS/Civ4" >/dev/null && die "The game is running. Quit it and start again."; rm -rf "$APP"; fi
mv "$A" "$APP"; rm -rf gen/new
say "Done: $HERE/$APP"
echo "Drag it into Applications. The folders game, gen and target are only needed for building and can be deleted."
