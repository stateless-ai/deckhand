#!/bin/bash
# Builds one app for Apple silicon and Intel, and packs it into release/ as a
# DMG with its checksum.
set -euo pipefail
cd "$(dirname "$0")/.."

both="aarch64-apple-darwin x86_64-apple-darwin"
# shellcheck disable=SC2086 # Two words on purpose.
rustup target add $both
for target in $both; do
  cargo build --release --locked -p deckhand-report --target "$target"
done
mkdir -p target/universal release
lipo -create -output target/universal/deckhand-report \
  target/aarch64-apple-darwin/release/deckhand-report \
  target/x86_64-apple-darwin/release/deckhand-report
# The compiler signs only the part for Apple silicon.
codesign --force --sign - target/universal/deckhand-report

# With CI set, Tauri does not arrange the window of the DMG with Finder.
CI=true pnpm tauri build --target universal-apple-darwin --bundles app,dmg --config '{
  "build": { "beforeBundleCommand": "" },
  "bundle": { "macOS": { "files": { "MacOS/deckhand-report": "../target/universal/deckhand-report" } } }
}'

version=$(node -p 'require("./package.json").version')
bundle=target/universal-apple-darwin/release/bundle
for program in deckhand deckhand-report; do
  archs=$(lipo -archs "$bundle/macos/Deckhand.app/Contents/MacOS/$program")
  case "$archs" in
    "x86_64 arm64" | "arm64 x86_64") ;;
    *) echo "$program is only for: $archs" >&2; exit 1 ;;
  esac
done
rm -f release/*
cp "$bundle"/dmg/*.dmg "release/Deckhand-$version.dmg"
cd release
shasum -a 256 "Deckhand-$version.dmg" >"Deckhand-$version.dmg.sha256"
cat "Deckhand-$version.dmg.sha256"
