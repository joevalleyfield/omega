#!/usr/bin/env bash
# Run every verification step; stop at the first failure.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

step() { echo "==> $*"; "$@"; }

step cargo build --quiet
step cargo test --quiet
step cargo clippy --quiet --all-targets -- -D warnings
step cargo fmt --check
step cargo run --quiet -p omega-cli -- roundtrip identity
step python3 tools/rst_oracle.py --self-test
echo "==> all checks passed"
