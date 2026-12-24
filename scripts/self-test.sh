#!/bin/bash
# Opens the app in demo mode, with folders of its own, and looks whether the
# cards are in the window. Without an argument it builds a debug copy first.
set -euo pipefail
cd "$(dirname "$0")/.."

app=${1:-}
if [ -z "$app" ]; then
  # Not in target/release, where the app in use may be. The reporter is signed
  # here, because the compiler does that only on Apple silicon.
  pnpm tauri build --debug --bundles app --config '{
    "build": {
      "beforeBuildCommand": "",
      "beforeBundleCommand": "cargo build --locked -p deckhand-report && codesign --force --sign - target/debug/deckhand-report"
    },
    "bundle": { "macOS": { "files": { "MacOS/deckhand-report": "../target/debug/deckhand-report" } } }
  }'
  app=target/debug/bundle/macos/Deckhand.app
fi

codesign --verify --deep --strict "$app"
[ -x "$app/Contents/MacOS/deckhand-report" ] || { echo "The reporter is missing in the app." >&2; exit 1; }

# Short, because the path of a socket may only have about 100 characters.
folder=$(mktemp -d /tmp/deckhand-test.XXXXXX)
# The page does not draw while the display is off.
caffeinate -u -d -t 90 &
awake=$!
trap 'kill "$awake" 2>/dev/null || true; rm -rf "$folder"' EXIT
DECKHAND_SOCKET="$folder/s.sock" DECKHAND_CLAUDE_FOLDER="$folder/claude" \
  "$app/Contents/MacOS/deckhand" --self-test
