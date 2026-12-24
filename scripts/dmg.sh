#!/bin/bash
# Builds the app for Apple silicon, packs it into release/ as a DMG with its
# checksum, and opens the app on it once to see that it works.
set -euo pipefail
cd "$(dirname "$0")/.."

# With CI set, Tauri does not arrange the window of the DMG with Finder.
CI=true pnpm tauri build --bundles app,dmg

version=$(node -p 'require("./package.json").version')
mkdir -p release
rm -f release/*
cp target/release/bundle/dmg/Deckhand_"$version"_*.dmg "release/Deckhand-$version.dmg"

disk=$(mktemp -d /tmp/deckhand-dmg.XXXXXX)
hdiutil attach "release/Deckhand-$version.dmg" -nobrowse -readonly -mountpoint "$disk" >/dev/null
trap 'hdiutil detach "$disk" >/dev/null; rmdir "$disk"' EXIT
scripts/self-test.sh "$disk/Deckhand.app"

cd release
shasum -a 256 "Deckhand-$version.dmg" >"Deckhand-$version.dmg.sha256"
cat "Deckhand-$version.dmg.sha256"
