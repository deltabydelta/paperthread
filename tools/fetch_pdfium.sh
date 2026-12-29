#!/bin/bash
# Gets the PDF engine (PDFium) for one system into third_party/pdfium/<target>/, and refuses any file whose checksum differs.
# Usage: tools/fetch_pdfium.sh [rust target]      (default: this computer)
set -euo pipefail
cd "$(dirname "$0")/.."
release="chromium/8230"
target="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
case "$target" in
  aarch64-apple-darwin)      file=pdfium-mac-arm64   lib=lib/libpdfium.dylib sum=ff40366e606f1e8fc60a1bc263794f386ec6ce0c891f714d87f2e7c38e324110 ;;
  x86_64-apple-darwin)       file=pdfium-mac-x64     lib=lib/libpdfium.dylib sum=2904d29403216a75542c0aa4e3a93854962f46d1ec5cbbc1dac4dd5a4c817a0d ;;
  x86_64-unknown-linux-gnu)  file=pdfium-linux-x64   lib=lib/libpdfium.so    sum=c6574db9540041abed514ec5ab51a764a281b9c36bee764b81397ac39ead63a8 ;;
  aarch64-unknown-linux-gnu) file=pdfium-linux-arm64 lib=lib/libpdfium.so    sum=2aa7b6864f8640a3d529ccbb9658c57c43a95eb311e0e6eafcf663dd44ae5842 ;;
  x86_64-pc-windows-msvc)    file=pdfium-win-x64     lib=bin/pdfium.dll      sum=87e9e231c61305fb571cd18e2fa19f9d95a2f3604bd2214a82153da9bfaebdfa ;;
  *) echo "No PDFium build is listed for $target" >&2; exit 1 ;;
esac
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
curl -fsSL "https://github.com/bblanchon/pdfium-binaries/releases/download/${release/\//%2F}/$file.tgz" -o "$work/pdfium.tgz"
got="$( (sha256sum "$work/pdfium.tgz" 2>/dev/null || shasum -a 256 "$work/pdfium.tgz") | cut -d' ' -f1)"
[ "$got" = "$sum" ] || { echo "Checksum of $file differs: $got" >&2; exit 1; }
mkdir -p "$work/out" "third_party/pdfium/$target"
tar -xzf "$work/pdfium.tgz" -C "$work/out"
cp "$work/out/$lib" "third_party/pdfium/$target/"
cp "$work/out/LICENSE" third_party/pdfium/LICENSE
echo "PDFium $release is in third_party/pdfium/$target"
