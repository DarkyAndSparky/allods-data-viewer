<p align="center"><img src="docs/assets/logo.png" alt="Allods Data Viewer" width="320"></p>

# Allods Data Viewer

Open source viewer, extractor and converter for the resources of the Allods Online game client:
archives, localization, textures, audio, video, PDF, Office documents and models.

> Early development. What works: [docs/STATUS.md](docs/STATUS.md). Plan: [docs/ROADMAP.md](docs/ROADMAP.md). What changed: [docs/CHANGELOG.md](docs/CHANGELOG.md). Supported client versions: [docs/SUPPORTED-VERSIONS.md](docs/SUPPORTED-VERSIONS.md).
> Русская версия: [README.ru.md](README.ru.md).

## Goals

- Read the game's archives and resources without modifying them.
- Command line tool for listing, searching and extracting files.
- Convert textures to PNG and models to glTF.
- Desktop app (Tauri) with a file tree and a 3D preview, the same UI also runs in a browser.
- Work on Windows and Linux.

## Layout

| Path | What it is |
|---|---|
| `crates/core` | Rust library with the format readers, no UI |
| `crates/cli` | the `adv` command line tool |
| `crates/session` | virtual file system over a game folder and its `.pak` files, used by the app |
| `crates/desktop` | the desktop app (Tauri 2), a thin shell over `session`; no format code |
| `web/` | TypeScript UI (Vite, Three.js), shown in the Tauri window |
| `scripts/` | `ci/` repository checks, version and licence tools; `dev/` developer helpers; `local/` scripts you run on your machine (`.ps1` for Windows, `.sh` twins): checks, run the app, tests on real packs, client reports |
| `docs/` | map in `docs/README.md`: roadmap, status, guides (install, verify a build, samples), format notes, decisions, references, change log |

## Install and build

Step-by-step guides for people without programming experience (Windows with PowerShell, Linux with the system packages,
troubleshooting): [docs/guide/install.md](docs/guide/install.md) in English and
[docs/guide/install.ru.md](docs/guide/install.ru.md) in Russian. The short version, once Rust 1.101.0 (pinned by
`rust-toolchain.toml`), Node.js 26 or newer and, on Windows, the Microsoft C++ Build Tools (on Linux the WebKitGTK 4.1 packages) are installed:

```
bash ./scripts/local/run-app.sh        # Linux; on Windows: scripts\local\run-app.ps1
```

The script runs `npm ci`, builds the web interface and starts the window. How to check a build you made:
[docs/guide/verify-a-build.md](docs/guide/verify-a-build.md). How to use the window: [docs/guide/interface.md](docs/guide/interface.md).

## Develop and test

Requirements: [Rust](https://rustup.rs) (stable, 1.101.0 or newer) and [Node.js](https://nodejs.org) 26 or newer (LTS).
On Windows Rust also needs the Microsoft C++ Build Tools.

```
cargo test --workspace
cargo run -p adv-cli

cd web
npm install
npm test
npm run build
```

## Contributors

See [CONTRIBUTORS.md](CONTRIBUTORS.md). Contributions are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Legal

Allods Data Viewer is an independent project. It is not affiliated with the game's developers
or publishers. The repository contains no game assets and never will, test data is
generated in the tests. Game and company names belong to their respective owners.

The file format notes come from our own analysis of samples and from the projects listed in
[docs/REFERENCES.md](docs/REFERENCES.md). No code is copied from projects whose license forbids it, see
[CONTRIBUTING.md](CONTRIBUTING.md). "Allods Online" is a trademark of its owners; the name is used only to say which game the tool works with.

Licensed under the [MIT License](LICENSE).
