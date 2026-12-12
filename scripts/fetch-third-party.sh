#!/usr/bin/env bash
# Fetch source-level dependency candidates into third_party/ (git-ignored) at
# pinned revisions, for reading and spikes. Not a build input: crates that a
# spike or crate actually uses go in Cargo.toml instead.
#
# Pins and reasons live in docs/dependencies.md; keep the two in sync.
# Idempotent: an existing checkout at the pinned commit is left alone.
#
# Usage: scripts/fetch-third-party.sh [name ...]   (default: all)

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEST="$ROOT/third_party"

# name | git URL | full commit SHA (tag in comment)
GIT_SOURCES=(
  "panache|https://github.com/jolars/panache|dbf4d6d6f3d0404762b65af4eb2782d2ec6f1c51"                       # v3.15.0 (panache-parser 0.32.0)
  "tree-sitter-markdown|https://github.com/tree-sitter-grammars/tree-sitter-markdown|f969cd3ae3f9fbd4e43205431d0ae286014c05b5"  # v0.5.3
  "tree-sitter-rst|https://github.com/stsewd/tree-sitter-rst|a60f1070b824cb8bb8409b4b6d7da0d07997c30e"       # master, 2026-06-09 (v0.2.0 is from 2025-02)
)

# name | sdist URL | SHA-256
SDIST_SOURCES=(
  "docutils|https://files.pythonhosted.org/packages/aa/ff/f2b6db8d41a56842f480de6ee43f5112f5b40981d99327d3733731b1c376/docutils-0.23.1.tar.gz|8a83ac8810e41228b6f20e96a183abd2460a1757f78e2603e3d4b31fe7d29622"
)

wanted() {
  [[ ${#SELECTED[@]} -eq 0 || " ${SELECTED[*]} " == *" $1 "* ]]
}

fetch_git() {
  local name="$1" url="$2" commit="$3" dir="$DEST/$1"
  if [[ -d "$dir/.git" ]] && [[ "$(git -C "$dir" rev-parse HEAD)" == "$commit" ]]; then
    echo "ok       $name @ ${commit:0:12}"
    return
  fi
  rm -rf "$dir"
  mkdir -p "$dir"
  git -C "$dir" init -q
  git -C "$dir" remote add origin "$url"
  git -C "$dir" fetch -q --depth 1 origin "$commit"
  git -C "$dir" -c advice.detachedHead=false checkout -q FETCH_HEAD
  echo "fetched  $name @ ${commit:0:12}"
}

fetch_sdist() {
  local name="$1" url="$2" sha="$3" dir="$DEST/$1"
  local stamp="$dir/.sdist-sha256"
  if [[ -f "$stamp" ]] && [[ "$(cat "$stamp")" == "$sha" ]]; then
    echo "ok       $name (sdist ${sha:0:12})"
    return
  fi
  local tmp
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' RETURN
  curl -sSfL "$url" -o "$tmp/sdist.tar.gz"
  echo "$sha  $tmp/sdist.tar.gz" | shasum -a 256 -c - >/dev/null
  rm -rf "$dir"
  mkdir -p "$dir"
  tar -xzf "$tmp/sdist.tar.gz" -C "$dir" --strip-components 1
  echo "$sha" > "$stamp"
  echo "fetched  $name (sdist ${sha:0:12})"
}

SELECTED=("$@")
mkdir -p "$DEST"

for entry in "${GIT_SOURCES[@]}"; do
  IFS='|' read -r name url commit <<<"$entry"
  if wanted "$name"; then fetch_git "$name" "$url" "$commit"; fi
done

for entry in "${SDIST_SOURCES[@]}"; do
  IFS='|' read -r name url sha <<<"$entry"
  if wanted "$name"; then fetch_sdist "$name" "$url" "$sha"; fi
done
