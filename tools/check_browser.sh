#!/bin/bash
# The checks that start Chrome without a window. They are for a large change of the pages, on a computer where you may do this.
# Security software of an employer can take them for an attack. tools/allowed.mjs says when they are refused.
# Usage: BROWSER_TESTS=yes tools/check_browser.sh [folder for pictures of the pages]
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || PATH="$(rustup run stable rustc --print sysroot)/bin:$PATH"
cargo build --quiet
for one in pages papers steady; do node "tools/$one.mjs" "$@"; done
echo "All checks in a browser passed."
