#!/usr/bin/env bash
# Builds the Linux release inside Docker (works from Linux, macOS or WSL; Windows: build-linux-docker.ps1).
# Usage: ./scripts/local/build-linux-docker.sh [--rebuild-image]
# Output: dist-linux/ (window binary, adv CLI, build-info.txt, a .tar.gz, build.log).
# Your working copy is mounted read-only and copied inside the container, so nothing in it is touched
# (no node_modules or target from your own system leaks into the Linux build). Cargo downloads and
# compiled objects are kept in Docker volumes, so the second run is much faster.
set -euo pipefail
cd "$(dirname "$0")/../.." || exit 1
root="$PWD"
image="adv-linux-build"
command -v docker >/dev/null 2>&1 || { echo "Docker is not installed or not on PATH."; exit 2; }
docker info >/dev/null 2>&1 || { echo "Docker is installed but not running. Start Docker Desktop (or the daemon) and try again."; exit 2; }

if [ "${1:-}" = "--rebuild-image" ] || ! docker image inspect "$image" >/dev/null 2>&1; then
  printf '=== docker: build the tools image (first time only, a few minutes) ===\n'
  docker build -t "$image" -f scripts/docker/linux-build.Dockerfile scripts/docker
fi

mkdir -p "$root/dist-linux"
printf '=== docker: build the release (the first run takes 10 to 20 minutes) ===\n'
docker run --rm \
  -v "$root:/src:ro" \
  -v "$root/dist-linux:/out" \
  -v adv-cargo-registry:/usr/local/cargo/registry \
  -v adv-cargo-git:/usr/local/cargo/git \
  -v adv-linux-target:/target \
  -e CARGO_TARGET_DIR=/target \
  "$image" bash -c "tr -d '\\r' </src/scripts/docker/build-in-container.sh >/tmp/b.sh && bash /tmp/b.sh"
printf '\nDone. Files are in %s\n' "$root/dist-linux"
