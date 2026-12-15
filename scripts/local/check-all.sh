#!/usr/bin/env bash
# Runs every check, one log per step, then summary.txt. A failed step does not stop the rest.
set -uo pipefail
export LC_ALL="${LC_ALL:-C.UTF-8}"
cd "$(dirname "$0")/../.." || exit 1
logs="$PWD/check-logs"
rm -rf "$logs" && mkdir -p "$logs"
failed=0
step() {
  local state=OK
  (cd "$2" && eval "$3") >"$logs/$1.log" 2>&1 || { state=FAIL; failed=$((failed + 1)); }
  printf '%s\t%s\t%s\n' "$state" "$1" "$3" | tee -a "$logs/summary.txt"
}
step "web-npm-ci" "web" "npm ci"
step "web-typecheck" "web" "npm run typecheck"
step "web-test" "web" "npm test"
step "web-build" "web" "npm run build"
step "cargo-fmt" "." "cargo fmt --all --check"
step "cargo-clippy" "." "cargo clippy --workspace --all-targets -- -D warnings"
step "test-core-session" "." "cargo test --locked -p adv-core -p adv-session"
step "test-cli" "." "cargo test --locked -p adv-cli"
step "test-tauri" "." "cargo test --locked --workspace --exclude adv-core --exclude adv-session --exclude adv-cli"
step "check-repo" "." "node scripts/ci/check-repo.mjs"
step "version-check" "." "node scripts/ci/version.mjs check"
step "cargo-fetch" "." "cargo fetch --locked"
step "third-party" "." "node scripts/ci/third-party.mjs check"
(cd "$logs" && command -v zip >/dev/null && zip -q check-logs.zip ./*.log summary.txt)
echo "Failed steps: $failed. Logs: $logs"
exit "$failed"
