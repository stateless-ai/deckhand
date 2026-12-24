#!/bin/bash
# scripts/tmux.sh <folder>: builds tmux for the checks on GitHub. Homebrew has
# no ready-made one for the Macs there, and compiles for a quarter of an hour.
set -euo pipefail
mkdir -p "$1"
to=$(cd "$1" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"

# get <address> <checksum>, the same as in Homebrew
get() {
  curl -fsSL --retry 3 -o source.tar.gz "$1"
  echo "$2  source.tar.gz" | shasum -a 256 -c - >/dev/null
  tar xzf source.tar.gz
}
jobs=$(sysctl -n hw.ncpu)

get https://github.com/libevent/libevent/releases/download/release-2.1.13-stable/libevent-2.1.13-stable.tar.gz \
  f7e9383b8c0baa81b687e5b5eecc01beefaf1b19b64151d95ed61647fe7a315c
(
  cd libevent-* &&
  ./configure --quiet --prefix="$work/event" --disable-shared --disable-openssl \
    --disable-samples --disable-libevent-regress &&
    make -s -j"$jobs" install
) >log.txt 2>&1 || { tail -40 log.txt; exit 1; }

get https://github.com/tmux/tmux/releases/download/3.8a/tmux-3.8a.tar.gz \
  fabf29af2d69e2760f3d07aed912f281907290a25ec4459e31e4b8cff154d0c9
(
  # The rest comes with macOS.
  cd tmux-* &&
  ./configure --quiet --prefix="$to" --disable-utf8proc --disable-jemalloc \
    LIBEVENT_CORE_CFLAGS="-I$work/event/include" LIBEVENT_CORE_LIBS="-L$work/event/lib -levent_core" \
    LIBEVENT_CFLAGS="-I$work/event/include" LIBEVENT_LIBS="-L$work/event/lib -levent" &&
    make -s -j"$jobs" install
) >log.txt 2>&1 || { tail -40 log.txt; exit 1; }
"$to/bin/tmux" -V
