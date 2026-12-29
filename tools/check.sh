#!/bin/bash
# Everything that has to pass before a commit: form, warnings, rules, the program, the map, the pages in a browser
# and, on a Mac, in WebKit.
# Usage: tools/check.sh [folder for pictures of the pages]
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || PATH="$(rustup run stable rustc --print sysroot)/bin:$PATH"
cargo fmt --check
cargo clippy --quiet --all-targets -- --deny warnings
cargo test --quiet
node --test --test-reporter=dot tools/layout.test.mjs
node tools/pages.mjs "$@"
if [ "$(uname)" = Darwin ]; then node tools/webkit.mjs; fi
echo "All checks passed."
