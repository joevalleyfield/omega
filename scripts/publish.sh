#!/usr/bin/env bash
# Publish the last commit (@-) as origin's main, after the checks and the
# egress audit. Push Ω this way (AGENTS.md, "Publishing"); nothing stops a
# plain `jj git push`, which skips both.
#
#   scripts/publish.sh [--dry-run]
set -euo pipefail

dry_run=
case "${1:-}" in
    "") ;;
    --dry-run) dry_run=1 ;;
    *) echo "usage: scripts/publish.sh [--dry-run]" >&2; exit 2 ;;
esac
cd "$(dirname "${BASH_SOURCE[0]}")/.."

at() { jj log --no-graph -r "$1" -T commit_id; }
if [[ "$(jj log --no-graph -r @ -T empty)" != true ]]; then
    echo "publish: commit or set aside the working copy first" >&2
    exit 1
fi
target="$(at @-)"
jj git fetch --remote origin
scripts/egress-audit.sh --require "$target"
scripts/check.sh
if [[ "$(at @-)" != "$target" || "$(jj log --no-graph -r @ -T empty)" != true ]]; then
    echo "publish: the repository changed while checking; run again" >&2
    exit 1
fi
if [[ -n "$dry_run" ]]; then
    echo "publish: dry run, ${target:0:12} would be pushed"
    exit 0
fi
jj bookmark set main -r "$target"
jj git push --remote origin --bookmark main
