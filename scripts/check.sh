#!/usr/bin/env bash
# Run every verification step; stop at the first failure.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

# Optional site-local pre-flight hook (machine setup, not part of the repo).
LOCAL_PRECHECK="${OMEGA_LOCAL_PRECHECK:-${DEV_LOCAL_PRECHECK:-$HOME/.config/dev.local/check-pre.sh}}"
if [[ -f "$LOCAL_PRECHECK" ]]; then
    # shellcheck disable=SC1090
    source "$LOCAL_PRECHECK"
fi

step() { echo "==> $*"; "$@"; }

step cargo build --quiet
step cargo test --quiet
step cargo clippy --quiet --all-targets -- -D warnings
step cargo fmt --check
step cargo run --quiet -p omega-cli -- roundtrip identity
step python3 tools/rst_oracle.py --self-test
step python3 tools/spec_examples.py --self-test
# The block view's page, driven in headless Chrome (skips itself without one).
if command -v node >/dev/null; then
    target="$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
    # The page's tests of locked blocks need a front end that fails on request,
    # so its binary is built with that feature on (it is off in a normal build).
    step cargo build --quiet -p omega-block-view --features test-failures
    step node tools/page_test.mjs "$target/debug/omega-block-view"
fi
echo "==> all checks passed"
