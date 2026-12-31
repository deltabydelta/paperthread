#!/bin/bash
# Packs the extension for the Chrome Web Store: target/extension.zip. The key stays out, because the store has its own.
set -euo pipefail
cd "$(dirname "$0")/.."
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cp -R extension/. "$work/"
node -e '
  const { readFileSync, writeFileSync } = require("node:fs"), file = process.argv[1];
  const { key, ...rest } = JSON.parse(readFileSync(file, "utf8"));
  writeFileSync(file, `${JSON.stringify(rest, null, 2)}\n`);
' "$work/manifest.json"
mkdir -p target
rm -f target/extension.zip
out="$PWD/target/extension.zip"
(cd "$work" && zip -qrX "$out" . -x ".DS_Store" "*/.DS_Store")
unzip -l "$out"
