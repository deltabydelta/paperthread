#!/bin/bash
# Builds the Mac app and tries the packed program, because the signature brings rules that a normal build does not have.
# Usage: tools/release_mac.sh [a PDF for the trial] [--install]
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$(rustup run stable rustc --print sysroot)/bin:$PWD/target/tools/bin:$PATH"
# Without this the programs would carry the folder names of this computer in their messages.
export RUSTFLAGS="--remap-path-prefix=$HOME=/home --remap-path-prefix=$HOME/.cargo/registry/src=/crates --remap-path-prefix=$PWD=/paperthread"
export CFLAGS="-ffile-prefix-map=$HOME=/home" CXXFLAGS="-ffile-prefix-map=$HOME=/home"
[ -x target/tools/bin/cargo-tauri ] || cargo install tauri-cli --version "^2" --locked --root target/tools
(cd crates/app && cargo tauri build --bundles app)
app=target/release/bundle/macos/Paperthread.app
codesign --verify --deep --strict "$app"
heard="$("$app/Contents/MacOS/paperthread" hear crates/app/tests/sound/jfk.wav)"
grep -qi "ask not what your country can do for you" <<< "$heard" || { echo "Speech does not work: $heard" >&2; exit 1; }
echo "The packed program can write down speech"
cmp third_party/dictionary/words.zip "$app/Contents/Resources/dictionary/words.zip"
found="$("$app/Contents/MacOS/paperthread" define tubes)"
grep -q "管" <<< "$found" || { echo "The dictionary does not work: $found" >&2; exit 1; }
echo "The packed program can explain a word"
if [ -f "${1:-}" ]; then
  trial="$(mktemp -d)"
  "$app/Contents/MacOS/paperthread" --library "$trial" open "$1" --no-window
  "$app/Contents/MacOS/paperthread" --library "$trial" open crates/core/tests/files/note.docx --no-window
  echo "The packed program can read a PDF and a Word file. The trial is in $trial"
  shift
fi
tools/pack_dmg.sh "$app" target/Paperthread.dmg
if [ "${1:-}" = --install ]; then
  # Only one copy may stay: macOS opens any other one it finds, and then one reads in an old version.
  if pgrep -qf "^/Applications/Paperthread.app/Contents/MacOS/paperthread"; then
    echo "Paperthread is open. Close it first, then run this again with --install" >&2
    exit 1
  fi
  old="$(mktemp -d)"
  [ ! -d /Applications/Paperthread.app ] || mv /Applications/Paperthread.app "$old/old"
  mv "$app" /Applications/Paperthread.app
  rm -r "$old"
  mkdir -p "$HOME/.local/bin"
  ln -sf /Applications/Paperthread.app/Contents/MacOS/paperthread "$HOME/.local/bin/paperthread"
  echo "Installed in /Applications, with the command paperthread in ~/.local/bin"
fi
