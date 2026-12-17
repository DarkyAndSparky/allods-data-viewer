# Verify a new build on your machine

For the project owner. Everything is done in PowerShell (Windows) or a shell (Linux). The tools are installed as in
[install.md](install.md); the scripts are described in [../../scripts/README.md](../../scripts/README.md). Unpack the
archive to `%USERPROFILE%\Downloads\BUILDS\allods-data-viewer-<version>` and build and run there; put results next to it, in
`%USERPROFILE%\Downloads\BUILDS`, not into the repository. `C:\DEVELOP\allods-data-viewer` is only for pushing to GitHub.

Requirements: Rust 1.100 (installed by `rust-toolchain.toml`), Node.js 26 or newer (`.nvmrc`, `engines` in `web/package.json`).

## 1. One script

```powershell
.\scripts\local\check-all.ps1          # Linux: ./scripts/local/check-all.sh
```

It runs, in order: web install, typecheck, tests, build; `cargo fmt --check`, `clippy -D warnings`, `cargo test`; the three
`scripts/ci` checks. If a step fails, the script stops and says which one: send the last lines of the output. If
PowerShell refuses to run scripts, run once `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`, or start it with
`powershell -ExecutionPolicy Bypass -File .\scripts\local\check-all.ps1`.

## 2. The same steps by hand

```powershell
cd $env:USERPROFILE\Downloads\BUILDS\allods-data-viewer-<version>
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p adv-cli                   # prints: Allods Data Viewer <version> (core <version>)
cd web; npm ci; npm run typecheck; npm test; npm run build; cd ..
node scripts/ci/check-repo.mjs         # must print: check-repo: ok
node --test scripts/dev/guard.test.mjs scripts/ci/check-repo.test.mjs
```

The first run downloads Rust 1.100 and the dependencies (a few minutes). If `npm ci` complains about the Node version, Node
is not 26.

## 3. The app window

Needs Node 26, the C++ Build Tools and WebView2 (normally present in Windows 10 and 11). Linux needs the system packages
`webkit2gtk-4.1` (see [install.md](install.md)).

```powershell
.\scripts\local\run-app.ps1            # Linux: ./scripts/local/run-app.sh
```

or by hand: `cd web; npm ci; npm run build; cd ..; cargo run --release -p adv-desktop`. The first Tauri build takes a few
minutes. In the window enter the path `C:\AstrumPlay\Аллоды Онлайн\data` (or drag a folder or a `.pak` into the window) and
click **Open**: the tree is on the left, the preview on the right (text, pictures with zoom, textures with a choice of
size, a player for sounds). The language (`RU`/`EN`) is switched at the top right; the buttons of the header are pictograms with the text on hover (see [interface.md](interface.md)). If something does not work, send a screenshot and
the text of the "Details" block.

## 4. Try the CLI on your packs

The paths are examples; use your own. Game files must not go into the repository.

```powershell
$p = "C:\AstrumPlay\Аллоды Онлайн\data\Packs"
$b = "$env:USERPROFILE\Downloads\BUILDS"
cargo run -p adv-cli -- info "$p\Texts_x64.pak"
cargo run -p adv-cli -- list "$p\Texts_x64.pak" --long
cargo run -p adv-cli -- extract "$p\Texts_x64.pak" -o "$b\adv-out"
cargo run -p adv-cli -- loc dump "$b\adv-out\Bin\pack.rus.loc" --format csv --bom -o "$b\rus.csv"
cargo run -p adv-cli -- search $p "Камень" --limit 5
cargo run -p adv-cli -- audio list C:\path\Voice_Kvator_Phrases_3_rus.fsb
cargo run -p adv-cli -- audio export C:\path\Voice_Kvator_Phrases_3_rus.fsb -o "$b\adv-wav"
```

Exit code 2 means "part of the work was skipped or the files already existed", not a failure. Keep `adv-out` outside the
repository. Sound is decoded inside the program; no external program is needed.

### Tests on real files

These tests read real packs and check that every entry reads with a correct CRC, every `.loc` parses, geometry indices lie
inside the vertex buffer and every animation decodes. Without `ADV_SAMPLES` they do nothing, and nothing is copied out of
the folder (the script `scripts/local/samples-test` does the same).

```powershell
$env:ADV_SAMPLES = "C:\AstrumPlay\Аллоды Онлайн\data\Packs"
cargo test -p adv-core --test samples -- --nocapture
```

The folder is searched with its subfolders; only `.pak` files are needed. If a test fails, send the last lines.

### Resource databases: find them and send them

Resource databases (`pack.bin` and similar) lie inside paks, not in all of them and under different names. `adv db find`
walks the paks and finds them by signature (it reads only; walking 711 paks takes several minutes):

```powershell
cd $env:USERPROFILE\Downloads\BUILDS
$adv = "<path to the repository>\target\release\adv.exe"      # or target\debug\adv.exe
& $adv db find "C:\AstrumPlay\Аллоды Онлайн\data\Packs" -o .\dbs > .\dbs-list.txt
Compress-Archive -Path .\dbs,.\dbs-list.txt -DestinationPath .\dbs.zip -Force
```

You get `dbs-list.txt` (one line per database: pak, entry, size, signature, the client), the folder `dbs\<pak>\<file>` with copies
and `dbs.zip` with both. If `dbs.zip` is too big (the main `pack.bin` is hundreds of megabytes unpacked), send
`dbs-list.txt` and a few smaller files first.

### A list of the client's files (no copies)

```powershell
$d = "C:\AstrumPlay\Аллоды Онлайн\data"
Get-ChildItem -Path $d -Recurse -File | Where-Object { $_.Extension -in ".bin",".pak",".rev",".version" -and $_.FullName -notmatch "\\Cache\\|\\Mods\\" } | Select-Object @{n="path";e={$_.FullName.Substring($d.Length)}}, Length | Sort-Object path | Format-Table -AutoSize -Wrap | Out-String -Width 400 | Set-Content "$env:USERPROFILE\Downloads\BUILDS\data-list.txt" -Encoding UTF8
```

## 5. What to send back

The text of the output of every step, red lines above all. If everything is green, "all passed" and the output of
`rustc --version` and `node --version` are enough.

## 6. When something is wrong

| Symptom | What to do |
|---|---|
| `link.exe not found` | the MSVC Build Tools are not installed (install.md, step 2) |
| `rustc 1.9x is not supported` | an old Rust: `rustup update`, repeat inside the project folder |
| `npm ci` complains about engines | install Node 26 and open a new window |
| One test fails | send the output; do not edit the test |
