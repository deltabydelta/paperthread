#!/bin/bash
# Gets the two dictionaries, refuses any file whose checksum differs, and packs them into third_party/dictionary/words.zip.
# English: Open English WordNet 2026. Chinese: ECDICT. 78 MB to fetch, once. It needs Python.
set -euo pipefail
cd "$(dirname "$0")/.."
work="$(mktemp -d)"
trap 'rm -r "$work"' EXIT
get() { # name, address, checksum
  curl -fsSL "$2" -o "$work/$1"
  [ "$( (sha256sum "$work/$1" 2>/dev/null || shasum -a 256 "$work/$1") | cut -d' ' -f1)" = "$3" ] || { echo "Checksum of $1 differs" >&2; exit 1; }
}
get ecdict.csv https://raw.githubusercontent.com/skywind3000/ECDICT/39cfb9672c0906b63569e0453c2e6abfb9ab182a/ecdict.csv \
  d1ecbdf9ee2b920afb6f430ca6b6bb9f559588cf0dff86e04bd255f9390843cc
get wordnet.zip https://github.com/globalwordnet/english-wordnet/releases/download/2026-edition/english-wordnet-2026-json.zip \
  126d271824ccfb57a991bbdfdf4d73b2662bda54b461a010b1aed83eb2a04597
mkdir -p third_party/dictionary
python tools/pack_dictionary.py "$work/wordnet.zip" "$work/ecdict.csv" third_party/dictionary/words.zip
