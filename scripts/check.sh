#!/usr/bin/env bash
# Run every verification step; stop at the first failure.
#
#   scripts/check.sh [--skip-spec-examples]
#
# --skip-spec-examples leaves out the CommonMark/GFM spec print-back gate, for a
# run that can't fetch the specs. Without it that gate fails when it can't.
set -euo pipefail

spec_gate_args=()
for arg in "$@"; do
    case "$arg" in
        --skip-spec-examples) spec_gate_args=("$arg") ;;
        *) echo "usage: scripts/check.sh [--skip-spec-examples]" >&2; exit 2 ;;
    esac
done
cd "$(dirname "${BASH_SOURCE[0]}")/.."

# Optional site-local pre-flight hook (machine setup, not part of the repo).
LOCAL_PRECHECK="${OMEGA_LOCAL_PRECHECK:-${DEV_LOCAL_PRECHECK:-$HOME/.config/dev.local/check-pre.sh}}"
if [[ -f "$LOCAL_PRECHECK" ]]; then
    # shellcheck disable=SC1090
    source "$LOCAL_PRECHECK"
fi

step() { echo "==> $*"; "$@"; }

# What a push would publish, judged by a site-local audit if one is installed.
step scripts/egress-audit.sh
step cargo build --quiet
step cargo test --quiet
step cargo clippy --quiet --all-targets -- -D warnings
step cargo fmt --check
step cargo run --quiet -p omega-cli -- roundtrip identity
step python3 tools/rst_oracle.py --self-test
step python3 tools/spec_examples.py --self-test
# Every CommonMark and GFM spec example prints back, in all three flavors. The
# specs are fetched into third_party/specs/ (ignored by git) when missing.
# (The `${a[@]+...}` form is for macOS's bash 3.2, where an empty array is
# unset under `set -u`.)
step python3 tools/spec_examples.py gate ${spec_gate_args[@]+"${spec_gate_args[@]}"}
# The block view's page, driven in headless Chrome (skips itself without one).
if command -v node >/dev/null; then
    target="$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
    # The page's tests of locked blocks need a front end that fails on request,
    # so its binary is built with that feature on (it is off in a normal build).
    step cargo build --quiet -p omega-block-view --features test-failures
    step node tools/page_test.mjs "$target/debug/omega-block-view"
fi
if [[ ${#spec_gate_args[@]} -gt 0 ]]; then
    echo "==> checks passed, EXCEPT the spec print-back gate, which was SKIPPED (${spec_gate_args[0]})"
else
    echo "==> all checks passed"
fi
