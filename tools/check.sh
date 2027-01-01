#!/bin/bash
# Everything that has to pass before a commit: form, warnings, rules, the program, the map, the gaps between the lines and, on a
# Mac, the pages in WebKit, which is the engine of the app. No browser is started. That is what tools/check_browser.sh does.
# Usage: tools/check.sh [folder for pictures of the pages]
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || PATH="$(rustup run stable rustc --print sysroot)/bin:$PATH"
cargo fmt --check
cargo clippy --quiet --all-targets -- --deny warnings
cargo test --quiet
node --test --test-reporter=dot tools/*.test.mjs
if [ "$(uname)" = Darwin ]; then node tools/webkit.mjs "$@"; fi
echo "All checks passed."
