# Builds the Linux release inside Docker, from Windows. Usage: .\scripts\local\build-linux-docker.ps1 [-RebuildImage]
# Output: dist-linux\ (the window binary, the adv CLI, build-info.txt, a .tar.gz and build.log).
# Needs Docker Desktop (Linux containers mode). Your working copy is mounted read-only and copied inside the
# container, so your Windows node_modules and target folders are never touched or mixed into the Linux build.
# Cargo downloads and compiled objects live in Docker volumes, so the second run is much faster.
param([switch]$RebuildImage)
$ErrorActionPreference = "Stop"
# Russian locale: console and files in UTF-8 (this file is UTF-8 with BOM).
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location -LiteralPath $root
$image = "adv-linux-build"

if (-not (Get-Command docker -ErrorAction SilentlyContinue)) {
    Write-Host "Docker не найден в PATH. Установите Docker Desktop." -ForegroundColor Red; exit 2
}
# Native programs write progress to stderr; with "Stop" PowerShell 5.1 would turn that into an error.
$ErrorActionPreference = "Continue"
$null = docker info 2>&1
if ($LASTEXITCODE -ne 0) {
    Write-Host "Docker установлен, но не запущен. Запустите Docker Desktop и повторите." -ForegroundColor Red; exit 2
}
$null = docker image inspect $image 2>&1
$haveImage = ($LASTEXITCODE -eq 0)
if ($RebuildImage -or -not $haveImage) {
    Write-Host ""; Write-Host "=== docker: образ с инструментами (только в первый раз, несколько минут) ===" -ForegroundColor Cyan
    docker build -t $image -f scripts/docker/linux-build.Dockerfile scripts/docker
    if ($LASTEXITCODE -ne 0) { Write-Host "ОШИБКА на шаге: docker build" -ForegroundColor Red; exit $LASTEXITCODE }
}

New-Item -ItemType Directory -Force -Path (Join-Path $root "dist-linux") | Out-Null
Write-Host ""; Write-Host "=== docker: сборка релиза (первый раз 10-20 минут) ===" -ForegroundColor Cyan
docker run --rm `
    -v "${root}:/src:ro" `
    -v "${root}\dist-linux:/out" `
    -v adv-cargo-registry:/usr/local/cargo/registry `
    -v adv-cargo-git:/usr/local/cargo/git `
    -v adv-linux-target:/target `
    -e CARGO_TARGET_DIR=/target `
    $image bash -c "tr -d '\r' </src/scripts/docker/build-in-container.sh >/tmp/b.sh && bash /tmp/b.sh"
if ($LASTEXITCODE -ne 0) {
    Write-Host "ОШИБКА: сборка не удалась. Пришлите файл dist-linux\build.log" -ForegroundColor Red; exit $LASTEXITCODE
}
Write-Host ""; Write-Host "Готово. Файлы: $root\dist-linux" -ForegroundColor Green
