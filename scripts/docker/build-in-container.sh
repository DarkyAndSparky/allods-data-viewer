#!/usr/bin/env bash
# Runs INSIDE the build container (started by scripts/local/build-linux-docker.ps1 / .sh).
# /src is the read-only working copy, /out is dist-linux of the working copy, /work is a scratch copy.
set -euo pipefail
tar -C /src \
  --exclude=./node_modules --exclude=./web/node_modules --exclude=./web/dist \
  --exclude=./target --exclude=./dist-linux --exclude=./.git \
  -cf - . | tar -C /work -xf -
cd /work
find scripts -name '*.sh' -exec sed -i 's/\r$//' {} +
status=0
bash scripts/local/build-linux.sh || status=$?
# copy whatever was produced (the log too), even when the build failed
cp -a dist-linux/. /out/ 2>/dev/null || true
exit "$status"
