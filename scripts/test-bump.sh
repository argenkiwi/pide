#!/usr/bin/env bash
# Tests scripts/bump.sh against a temporary copy of the manifests.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$here/.."
fail=0

check() { # level start expected
  local tmp; tmp=$(mktemp -d)
  cp "$repo/Cargo.toml" "$tmp/Cargo.toml"
  cp "$repo/Cargo.lock" "$tmp/Cargo.lock"
  perl -0pi -e "s/^version = \"[^\"]*\"/version = \"$2\"/m" "$tmp/Cargo.toml"
  perl -0pi -e "s/(^name = \"pide\"\nversion = )\"[^\"]*\"/\$1\"$2\"/m" "$tmp/Cargo.lock"
  local got; got=$("$here/bump.sh" "$1" "$tmp")
  local tv; tv=$(perl -ne 'if (/^version = "([^"]*)"/) { print $1; exit }' "$tmp/Cargo.toml")
  local lv; lv=$(perl -0ne 'print $1 if /^name = "pide"\nversion = "([^"]*)"/m' "$tmp/Cargo.lock")
  if [[ "$got" == "$3" && "$tv" == "$3" && "$lv" == "$3" ]]; then
    echo "ok   $1 $2 -> $3"
  else
    echo "FAIL $1 $2 -> got '$got' toml '$tv' lock '$lv', want $3"; fail=1
  fi
  rm -rf "$tmp"
}

check patch 1.2.3 1.2.4
check minor 1.2.3 1.3.0
check major 1.2.3 2.0.0
check major 0.1.0 1.0.0

if "$here/bump.sh" huge "$repo" >/dev/null 2>&1; then echo "FAIL bad level accepted"; fail=1; else echo "ok   bad level rejected"; fi
exit $fail
