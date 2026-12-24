#!/bin/bash
# Looks for secrets and personal paths in every version of every file, in all
# commit messages, and in what is not committed yet.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
  echo "The history is not complete here, so it cannot be scanned." >&2
  exit 1
fi
scan() { gitleaks "$@" --config .gitleaks.toml --no-banner --redact --verbose; }
scan git --log-opts=--all .
git log --all --format=%B | scan stdin
# Only what git knows or would add: not SPEC.md and other private files.
git ls-files -z --cached --others --exclude-standard | while IFS= read -r -d '' file; do
  if [ -f "$file" ]; then printf '\n== %s\n' "$file"; cat "$file"; fi
done | scan stdin
