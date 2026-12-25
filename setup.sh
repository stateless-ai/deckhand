#!/bin/bash
# Installs what Deckhand needs, builds it on this Mac and opens it.
#
#   ./setup.sh               install and open
#   ./setup.sh --no-install  only build, install nothing
#   ./setup.sh --uninstall   take Deckhand out again
#
# Safe to run again. Works with the old bash that comes with macOS.
set -euo pipefail

NAME=Deckhand
IDENTIFIER=app.deckhand.desktop
OLDEST_MACOS=14
BUILT=target/release/bundle/macos/$NAME.app
# Tests put stand-ins here.
BREW_PLACES=${DECKHAND_BREW_PLACES:-/opt/homebrew/bin /usr/local/bin}
APPLICATIONS=${DECKHAND_APPLICATIONS:-/Applications}

say() { printf '%s\n' "$*"; }

stop() {
  printf '\nStopped: %s\n' "$1" >&2
  shift
  if [ $# -gt 0 ]; then printf '%s\n' "$*" >&2; fi
  exit 1
}

has() { command -v "$1" >/dev/null 2>&1; }

# In front of the rest, for this script only.
use() { case ":$PATH:" in *":$1:"*) ;; *) PATH="$1:$PATH" ;; esac; }

find_brew() {
  has brew && return
  local place
  for place in $BREW_PLACES; do
    if [ -x "$place/brew" ]; then
      PATH="$PATH:$place"
      return
    fi
  done
  return 1
}

# Homebrew puts only rustup itself on the PATH, without the compiler.
find_rustup() {
  has rustup && has rustc && has cargo && return
  local place
  for place in "$HOME/.cargo/bin" "$(has brew && brew --prefix || true)/opt/rustup/bin"; do
    if [ -x "$place/rustup" ] && [ -x "$place/rustc" ]; then
      use "$place"
      return
    fi
  done
  return 1
}

find_claude() {
  has claude || [ -x "$HOME/.local/bin/claude" ] || [ -x "$HOME/.claude/local/claude" ]
}

# What the build tools ask for in their package.json.
node_fits() {
  has node && node -e '
    const [major, minor, patch] = process.versions.node.split(".").map(Number);
    const isAtLeast = (a, b) => minor > a || (minor === a && patch >= b);
    const fits = major >= 26 || (major === 24 && isAtLeast(15, 0)) || (major === 22 && isAtLeast(22, 2));
    process.exit(fits ? 0 : 1);' 2>/dev/null
}

# From version 10 on it fetches the version this repo names by itself.
pnpm_fits() {
  local version
  has pnpm && version=$(cd / && pnpm --version 2>/dev/null) && [ "${version%%.*}" -ge 10 ] 2>/dev/null
}

rust_fits() {
  local version
  version=$(rustc --version 2>/dev/null | sed -n 's/^rustc 1\.\([0-9]*\)\..*/\1/p')
  [ -n "$version" ] && [ "$version" -ge 94 ]
}

# install <name for people> <brew arguments>
install() {
  local title=$1
  shift
  if [ "$installs" = no ]; then
    stop "$title is missing." "Run ./setup.sh without --no-install, or: brew install $*"
  fi
  say "Installing $title"
  brew install "$@" || stop "$title could not be installed." "Homebrew says why above. Run ./setup.sh again afterwards."
}

check_mac() {
  [ "$(uname -s)" = Darwin ] || stop "$NAME is a Mac app and needs macOS."
  if [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" != 1 ]; then
    stop "$NAME needs a Mac with Apple silicon (M1 or newer)." "This Mac has an Intel processor."
  fi
  local version
  version=$(sw_vers -productVersion)
  if [ "${version%%.*}" -lt "$OLDEST_MACOS" ]; then
    stop "$NAME needs macOS $OLDEST_MACOS or newer. This Mac has $version."
  fi
  if [ "$(id -u)" -eq 0 ]; then
    stop "Run this without sudo. It asks for a password when it needs one."
  fi
}

get_homebrew() {
  find_brew && return
  if [ "$installs" = no ]; then return; fi
  say "Installing Homebrew. It asks for your Mac's password."
  local script
  script=$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh) ||
    stop "Homebrew could not be downloaded." "Check the internet connection, then run ./setup.sh again."
  /bin/bash -c "$script" || stop "Homebrew could not be installed." "It says why above. See also https://brew.sh"
  find_brew || stop "Homebrew is installed, but was not found." "Open a new terminal and run ./setup.sh again."
  # Without this, a new terminal does not find claude and the others.
  local profile
  case "${SHELL:-}" in
    */zsh) profile=$HOME/.zprofile ;;
    */bash) profile=$HOME/.bash_profile ;;
    *)
      say "Add Homebrew to your shell yourself, as it says above."
      return
      ;;
  esac
  local line
  line="eval \"\$($(command -v brew) shellenv)\""
  if ! grep -qsF "$line" "$profile"; then
    printf '\n%s\n' "$line" >>"$profile"
    say "Added Homebrew to ${profile/#$HOME/~}, so that new terminals find it"
  fi
}

get_apple_tools() {
  xcode-select -p >/dev/null 2>&1 && return
  if [ "$installs" = no ]; then
    stop "Apple's Command Line Tools are missing." "Install them with: xcode-select --install"
  fi
  xcode-select --install >/dev/null 2>&1 || true
  stop "Apple's Command Line Tools are missing." "A window offers to install them. When that is done, run ./setup.sh again."
}

get_build_tools() {
  if ! node_fits; then
    install Node node
    use "$(brew --prefix node)/bin"
    node_fits || stop "Node is too old, even after installing it." "Run: brew upgrade node"
  fi
  if ! pnpm_fits; then
    install pnpm pnpm
    use "$(brew --prefix pnpm)/bin"
    pnpm_fits || stop "pnpm is too old, even after installing it." "Run: brew upgrade pnpm"
  fi
  if ! find_rustup; then
    install Rust rustup
    find_rustup || stop "Rust is installed, but was not found." "Open a new terminal and run ./setup.sh again."
  fi
  # Installing one that is there would update it.
  if ! rustup toolchain list 2>/dev/null | grep -q '^stable'; then
    if [ "$installs" = no ]; then stop "Rust has no compiler yet." "Run: rustup toolchain install stable"; fi
    say "Installing the Rust compiler"
    rustup toolchain install stable --profile minimal || stop "The Rust compiler could not be installed."
  fi
  rust_fits || stop "Rust is too old for $NAME." "Run: rustup update stable"
}

# What agents need. Only the user knows which of it they want.
get_used_tools() {
  find_claude || offer "Claude Code" "a coding agent" --cask claude-code
  has codex || offer Codex "a coding agent" --cask codex
  has tmux || offer tmux "to run agents in the cards" tmux
  has gh || offer gh "for pull requests and issues" gh
}

offer() {
  local title=$1 use=$2 answer=
  shift 2
  # Nobody can answer without a terminal.
  if [ ! -t 0 ] && [ -z "${DECKHAND_ANSWERS:-}" ]; then
    say "$title is not installed ($use). To add it: brew install $*"
    return
  fi
  read -r -p "$title is not installed ($use). Install it? [y/N] " answer || true
  case "$answer" in
    y | Y | yes | Yes) install "$title" "$@" ;;
  esac
}

# Companies and careful people hold new packages back. That is theirs to decide,
# so this never works around it.
BLOCKED="If it says that a package is too new, blocked or forbidden, your Mac or your company holds it back.
Then use the DMG, which needs no packages: https://github.com/stateless-ai/deckhand/releases
Otherwise check the internet connection and run ./setup.sh again."

build() {
  say "Building $NAME. The first time takes a few minutes."
  pnpm install --frozen-lockfile || stop "The packages could not be installed. The reason is above." "$BLOCKED"
  pnpm tauri build --bundles app || stop "$NAME could not be built. The reason is above." "$BLOCKED"
  [ -d "$BUILT" ] || stop "The build ended without an app."
}

# Every open copy that was installed or built, but no other app.
open_copies() { pgrep -U "$(id -u)" -f "/$NAME\.app/Contents/MacOS/deckhand( |\$)" || true; }

close_open() {
  local copies
  copies=$(open_copies)
  [ -n "$copies" ] || return 0
  say "Closing the open $NAME. Its agents go on running."
  # shellcheck disable=SC2086 # One number per word.
  kill $copies 2>/dev/null || true
  local tries=50
  while [ -n "$(open_copies)" ]; do
    tries=$((tries - 1))
    [ "$tries" -gt 0 ] || stop "$NAME is still open." "Quit it, then run ./setup.sh again."
    sleep 0.2
  done
}

is_ours() {
  [ "$(/usr/bin/defaults read "$1/Contents/Info" CFBundleIdentifier 2>/dev/null)" = "$IDENTIFIER" ]
}

put_in_applications() {
  local folder=$APPLICATIONS
  if [ ! -w "$folder" ]; then
    folder=$HOME/Applications
    mkdir -p "$folder"
  fi
  installed=$folder/$NAME.app
  if [ -e "$installed" ] && ! is_ours "$installed"; then
    stop "There is another app called $NAME in $folder." "Rename or remove it, then run ./setup.sh again."
  fi
  close_open
  # Complete before the old one goes.
  local new=$folder/.$NAME-new.app
  rm -rf "$new"
  ditto "$BUILT" "$new" || stop "$NAME could not be copied to $folder."
  rm -rf "$installed"
  mv "$new" "$installed"
}

uninstall() {
  local app
  for app in "$APPLICATIONS/$NAME.app" "$HOME/Applications/$NAME.app" "$PWD/$BUILT"; do
    if [ -d "$app" ] && is_ours "$app"; then
      # The app does it, with the same care as when it was connected.
      exec "$app/Contents/MacOS/deckhand" --uninstall "$@"
    fi
  done
  stop "$NAME is not installed." "If parts of it are left, build it with ./setup.sh --no-install and run this again."
}

main() {
  installs=yes
  case "${1:-}" in
    '') ;;
    --no-install) installs=no ;;
    --uninstall)
      shift
      uninstall "$@"
      ;;
    -h | --help)
      sed -n '2,8s/^# \{0,1\}//p' setup.sh
      exit 0
      ;;
    *) stop "Unknown option: $1" "See ./setup.sh --help" ;;
  esac

  check_mac
  get_homebrew
  get_apple_tools
  get_build_tools
  if [ "$installs" = no ]; then
    build
    say "Done: $BUILT"
    exit 0
  fi
  find_brew || stop "Homebrew is missing." "See https://brew.sh"
  get_used_tools
  build
  put_in_applications
  open "$installed" || stop "$NAME could not be opened." "Open it from $installed"
  say "Done. $NAME is in ${installed%/*} and open."
}

cd "$(dirname "$0")"
# At the end, so that a half downloaded script does nothing.
main "$@"
