#!/bin/bash
# Gets the speech model (Whisper large v3 turbo, made smaller) and the silence detector (Silero) into third_party/whisper,
# and refuses any file whose checksum differs. 575 MB, once.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p third_party/whisper
get() { # name, address, checksum
  local file="third_party/whisper/$1"
  sum() { (sha256sum "$1" 2>/dev/null || shasum -a 256 "$1") | cut -d' ' -f1; }
  if [ ! -f "$file" ] || [ "$(sum "$file")" != "$3" ]; then
    curl -fsSL "$2" -o "$file.part"
    [ "$(sum "$file.part")" = "$3" ] || { echo "Checksum of $1 differs" >&2; exit 1; }
    mv "$file.part" "$file"
  fi
  echo "$file is there"
}
get whisper.bin https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin \
  394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2
get silence.bin https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin \
  2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987
