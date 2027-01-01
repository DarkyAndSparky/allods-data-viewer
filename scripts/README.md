# Scripts

Three folders. The rule: `ci` runs in CI and before a pull request; `dev` is for people and tools that work on the
code; `local` is what the maintainer runs on a machine, each with a Windows (`.ps1`) and a Linux/macOS (`.sh`)
twin. There is no `tools/` folder: it is reserved for stand-alone mini applications, and there are none.

Run everything from the repository root. Node scripts need Node.js 26 or newer.

## `ci/`

| Script | What it does | Run |
|---|---|---|
| `check-repo.mjs` | fails when a tracked file looks like game data, a font or a secret, or is larger than 2 MB | `node scripts/ci/check-repo.mjs` |
| `version.mjs` | `get`, `check`, `set X.Y.Z`: reads or writes the version in every file that repeats it; `check` fails on a mismatch | `node scripts/ci/version.mjs check` |
| `third-party.mjs` | `generate` writes `docs/THIRD-PARTY.md` and `web/src/third-party.json` from the Rust and npm dependencies; `check` fails when they are out of date or a direct dependency has no purpose in `third-party-purpose.json` | `node scripts/ci/third-party.mjs check` |
| `*.test.mjs` | tests of the three scripts above | `node --test "scripts/ci/*.test.mjs"` |

## `dev/`

| Script | What it does | Run |
|---|---|---|
| `guard.mjs` | pre-execution guard for the shell commands of the AI agent (a Claude Code hook in `.claude/settings.json`): exit code 2 blocks dangerous commands (recursive delete, force push, pipe into a shell, reading secret files). A safety net, not a sandbox | called by the agent; test: `node --test scripts/dev/guard.test.mjs` |
| `gen-vorbis-setups.py` | one-off generator: builds `crates/core/data/vorbis_setups.bin.z` from `vorbis_codebooks_fsb.h` of vgmstream (ISC licence, see `NOTICE`) | `python3 scripts/dev/gen-vorbis-setups.py <header> <output>` |

## `local/`

Each script exists as `name.ps1` (Windows PowerShell 5.1 or 7) and `name.sh` (bash). Usage text is at the top of each file.

| Script | What it does | Windows | Linux, macOS |
|---|---|---|---|
| `check-all` | every check of `CLAUDE.md` in order: web install, typecheck, tests, build; `fmt`, `clippy`, `cargo test`; the three `ci` checks | `.\scripts\local\check-all.ps1` | `./scripts/local/check-all.sh` |
| `build-linux` | Linux only: checks the tools and system libraries (`--check` does only that), builds the release window and CLI, and packs them with `build-info.txt` into `dist-linux/` (log in `dist-linux/build.log`) | - | `./scripts/local/build-linux.sh` |
| `build-linux-docker` | the same Linux release build, but inside Docker, so it works from Windows (Docker Desktop in Linux-containers mode) or any system without the Linux libraries; your working copy is mounted read-only and copied in, caches live in Docker volumes; `scripts/docker/linux-build.Dockerfile` is the tools image (Rust, Node, WebKitGTK on Debian 12) | `.\scripts\local\build-linux-docker.ps1` | `./scripts/local/build-linux-docker.sh` |
| `run-app` | builds the web part and starts the desktop window | `.\scripts\local\run-app.ps1` | `./scripts/local/run-app.sh` |
| `samples-test` | runs `cargo test -p adv-core --test samples` on real packs (`ADV_SAMPLES` is set to the folder; the packs stay outside the repository) | `.\scripts\local\samples-test.ps1 -Packs "C:\...\data\Packs"` | `./scripts/local/samples-test.sh /path/to/Packs` |
| `collect-client-info` | a client's file list and the small version files, for the notes on client versions | `.\scripts\local\collect-client-info.ps1 -Client "C:\..." -Name current` | `./scripts/local/collect-client-info.sh /path/to/client current` |
| `survey-client` | a full survey of one client (versions, file and type counts, sound banks, databases, binding coverage) as `report.md` for the format docs; needs `adv` (`cargo build --release -p adv-cli`), may lie next to `adv.exe` | `.\scripts\local\survey-client.ps1 -Client "C:\..."` | `./scripts/local/survey-client.sh /path/to/client` |
| `collect-samples` | a private report about the `.pak` files (entry lists, extension statistics, first bytes, small samples) and one zip; nothing is uploaded and the report must never be committed | `.\scripts\local\collect-samples.ps1 -GameDir "C:\..."` | `./scripts/local/collect-samples.sh /path/to/client` (needs `unzip`, `zip`, `od`, `awk`) |

If PowerShell refuses to run scripts, run once: `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`.
