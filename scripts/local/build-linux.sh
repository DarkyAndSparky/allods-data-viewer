#!/usr/bin/env bash
# Builds a release of the app and the CLI on Linux and packs them into dist-linux/.
# Usage: ./scripts/local/build-linux.sh [--check]
#   --check   only check that the tools and system libraries are there; build nothing.
# Output: dist-linux/allods-data-viewer (window), dist-linux/adv (CLI), dist-linux/build-info.txt
#         and dist-linux/allods-data-viewer-<version>-linux-<arch>.tar.gz with the same files.
# The full log of the build is written to dist-linux/build.log: send it if something fails.
set -uo pipefail
export LC_ALL="${LC_ALL:-C.UTF-8}"
cd "$(dirname "$0")/../.." || exit 1
root="$PWD"
out="$root/dist-linux"

missing=0
need() { # need <command> <hint>
  if command -v "$1" >/dev/null 2>&1; then
    printf '  ok       %-12s %s\n' "$1" "$("$1" --version 2>&1 | head -n1)"
  else
    printf '  MISSING  %-12s %s\n' "$1" "$2"
    missing=$((missing + 1))
  fi
}
need_pkg() { # need_pkg <pkg-config name> <hint>
  if pkg-config --exists "$1" 2>/dev/null; then
    printf '  ok       %-16s %s\n' "$1" "$(pkg-config --modversion "$1")"
  else
    printf '  MISSING  %-16s %s\n' "$1" "$2"
    missing=$((missing + 1))
  fi
}

printf '=== checking the tools ===\n'
need node "install Node.js 26 or newer (https://nodejs.org)"
need npm "comes with Node.js"
need cargo "install Rust with rustup (https://rustup.rs)"
need rustc "install Rust with rustup (https://rustup.rs)"
need cc "install a C compiler: sudo apt install build-essential"
need pkg-config "sudo apt install pkg-config"
if command -v pkg-config >/dev/null 2>&1; then
  need_pkg webkit2gtk-4.1 "sudo apt install libwebkit2gtk-4.1-dev   (Fedora: webkit2gtk4.1-devel, Arch: webkit2gtk-4.1)"
  need_pkg gtk+-3.0 "sudo apt install libgtk-3-dev"
  need_pkg openssl "sudo apt install libssl-dev"
  need_pkg librsvg-2.0 "sudo apt install librsvg2-dev"
fi
if [ "$missing" -ne 0 ]; then
  printf '\n%s missing. Full list of packages: docs/guide/install.md, section L2.\n' "$missing"
  exit 2
fi
[ "${1:-}" = "--check" ] && { printf '\nAll set.\n'; exit 0; }

mkdir -p "$out"
log="$out/build.log"
: >"$log"
step() { # step <name> <command...>
  local name="$1"
  shift
  printf '\n=== %s ===\n' "$name"
  printf '\n=== %s ===\n' "$name" >>"$log"
  if ! "$@" >>"$log" 2>&1; then
    printf 'FAILED: %s. The last lines of the log:\n\n' "$name"
    tail -n 30 "$log"
    printf '\nFull log: %s\n' "$log"
    exit 1
  fi
  printf 'ok\n'
}

step "web: npm ci" bash -c 'cd web && npm ci'
step "web: build" bash -c 'cd web && npm run build'
step "cargo: release build (the first run takes several minutes)" cargo build --release --locked -p adv-desktop -p adv-cli

version="$(node scripts/ci/version.mjs get 2>/dev/null || echo unknown)"
arch="$(uname -m)"
target="${CARGO_TARGET_DIR:-$root/target}/release"
for bin in allods-data-viewer adv; do
  if [ ! -x "$target/$bin" ]; then
    printf 'FAILED: %s was not built (looked in %s)\n' "$bin" "$target"
    exit 1
  fi
  cp -f "$target/$bin" "$out/$bin"
done
{
  printf 'Allods Data Viewer %s (%s)\n' "$version" "$arch"
  printf 'built: %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  printf 'rustc: %s\n' "$(rustc --version)"
  printf 'node:  %s\n' "$(node --version)"
  printf 'webkit2gtk-4.1: %s\n' "$(pkg-config --modversion webkit2gtk-4.1)"
  printf 'system: %s\n' "$(uname -srm)"
} >"$out/build-info.txt"
archive="allods-data-viewer-$version-linux-$arch.tar.gz"
(cd "$out" && tar -czf "$archive" allods-data-viewer adv build-info.txt)

printf '\nDone. Files in %s:\n' "$out"
ls -lh "$out" | sed 's/^/  /'
printf '\nRun the window:  %s/allods-data-viewer\nRun the CLI:     %s/adv --help\n' "$out" "$out"
