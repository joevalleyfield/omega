#!/usr/bin/env bash
# The plug for a site-local audit of what a push would make public.
#
#   scripts/egress-audit.sh [--require] [TARGET]
#
# Runs $OMEGA_EGRESS_AUDIT (default ~/.config/omega/egress-audit) as
# `AUDIT BASE TARGET` with GIT_DIR set. BASE is origin's main, or empty when
# there is none; the audit covers the commits TARGET has and BASE doesn't.
# A non-zero exit refuses them. With no audit installed this does nothing,
# unless --require is given, when it fails.
set -euo pipefail

require=
if [[ "${1:-}" == --require ]]; then require=1; shift; fi
cd "$(dirname "${BASH_SOURCE[0]}")/.."

audit="${OMEGA_EGRESS_AUDIT:-$HOME/.config/omega/egress-audit}"
if [[ ! -x "$audit" ]]; then
    if [[ -n "$require" ]]; then
        echo "egress audit: none installed at $audit; refusing to publish" >&2
        exit 1
    fi
    echo "egress audit: none installed, skipped"
    exit 0
fi

if command -v jj >/dev/null && jj root >/dev/null 2>&1; then
    GIT_DIR="$(jj git root)"
    target="${1:-$(jj log --no-graph -r @ -T commit_id)}"
else
    GIT_DIR="$(git rev-parse --absolute-git-dir)"
    target="${1:-HEAD}"
fi
export GIT_DIR
base="$(git rev-parse --verify --quiet refs/remotes/origin/main || true)"
"$audit" "$base" "$target"
