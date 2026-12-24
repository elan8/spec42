#!/usr/bin/env bash
# Fail when a Linux binary needs a newer glibc than the supported floor.
# Usage: check-glibc-floor.sh <binary> <max-version>   e.g. target/release/spec42 2.35
set -euo pipefail

if [[ "$#" != 2 ]]; then
  echo "Usage: $0 <binary> <max-glibc-version>" >&2
  exit 2
fi
binary="$1"
floor="$2"

highest="$(objdump -T "$binary" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/^GLIBC_//' | sort -V | uniq | tail -n 1)"
if [[ -z "$highest" ]]; then
  echo "No versioned glibc symbols found in $binary; is it a dynamically linked Linux binary?" >&2
  exit 2
fi
echo "$binary needs glibc $highest at most (supported floor: $floor)"
if [[ "$(printf '%s\n%s\n' "$floor" "$highest" | sort -V | tail -n 1)" != "$floor" ]]; then
  echo "error: $binary needs glibc $highest, newer than the supported floor $floor." >&2
  echo "Build on an older image so the binary runs on Ubuntu 22.04 and Debian 12." >&2
  exit 1
fi
