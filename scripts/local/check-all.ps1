# Runs every check, one log per step, then summary.txt and a zip of the logs.
# Usage: .\scripts\local\check-all.ps1   (a failed step does not stop the rest)
$ErrorActionPreference = "Continue"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location -LiteralPath $root
$logs = Join-Path $root "check-logs"
if (Test-Path -LiteralPath $logs) { Remove-Item -LiteralPath $logs -Recurse -Force }
$null = New-Item -ItemType Directory -Path $logs
$summary = New-Object Collections.Generic.List[string]
$script:failed = 0
function Step($name, $dir, $command) {
    Write-Host "=== $name ===" -ForegroundColor Cyan
    $log = Join-Path $logs "$name.log"
    Push-Location (Join-Path $root $dir)
    # cmd does the redirection: PowerShell 5.1 would turn stderr lines into errors
    cmd /c "$command > ""$log"" 2>&1"
    $code = $LASTEXITCODE
    Pop-Location
    $state = "OK"
    if ($code -ne 0) { $state = "FAIL ($code)"; $script:failed++ }
    $summary.Add("$state`t$name`t$command")
    Write-Host $state
}
Step "web-npm-ci" "web" "npm ci"
Step "web-typecheck" "web" "npm run typecheck"
Step "web-test" "web" "npm test"
Step "web-build" "web" "npm run build"
Step "cargo-fmt" "." "cargo fmt --all --check"
Step "cargo-clippy" "." "cargo clippy --workspace --all-targets -- -D warnings"
Step "test-core-session" "." "cargo test --locked -p adv-core -p adv-session"
Step "test-cli" "." "cargo test --locked -p adv-cli"
Step "test-tauri" "." "cargo test --locked --workspace --exclude adv-core --exclude adv-session --exclude adv-cli"
Step "check-repo" "." "node scripts/ci/check-repo.mjs"
Step "version-check" "." "node scripts/ci/version.mjs check"
Step "cargo-fetch" "." "cargo fetch --locked"
Step "third-party" "." "node scripts/ci/third-party.mjs check"
[IO.File]::WriteAllLines((Join-Path $logs "summary.txt"), $summary)
Compress-Archive -Path (Join-Path $logs "*") -DestinationPath (Join-Path $logs "check-logs.zip")
Write-Host ""
$summary
Write-Host "Failed steps: $script:failed. Logs: $logs"
exit $script:failed
