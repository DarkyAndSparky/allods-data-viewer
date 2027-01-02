# Dependencies

Release dates and licences checked against the registries, and a decision for every library. The licence and date table that is generated from the real manifests is [THIRD-PARTY.md](THIRD-PARTY.md); this file is the decision log (why a package is in, out or waiting).

Initial audit: 2026-11-09. Rechecked direct dependencies and toolchain against the registries on 2026-12-31. Current manifest and lockfile versions are recorded below where they have changed; transitive packages are generated in THIRD-PARTY.md. Versions can go out of date: check again before adding or upgrading a dependency.

## Rule and process

1. A direct dependency or a development tool is taken only with a release of the current year (2026). The date is the publication date of the latest stable version in the registry, not a note from memory.
2. Before adding to `Cargo.toml` or `package.json` two facts are checked: the release date and the licence (compatible with MIT).
3. Transitive dependencies are the latest available; the rule does not apply to them.
4. If a needed package was not released in 2026, we do not take it without the owner's decision; we write the simple part ourselves (WAV, CSV, walking directories) or look for a replacement.
5. Pre-1.0 packages (`three`, `tauri-plugin-*`, `theora-rs`, `symphonia-*`) are pinned to an exact version: they break between minor releases.
6. Dependabot opens weekly update requests for cargo, npm and GitHub Actions.
7. The rule is enforced by `cargo deny` (`deny.toml`) for licences and sources; the release date is still checked by a person.

## Rust: passed the rule

| Package | Version (at the check) | Released | Licence | What for | Decision |
| --- | --- | --- | --- | --- | --- |
| `zip` | 9.10.1 | 2026-12-28 | MIT | reading and writing ZIP, that is `.pak` | **in the project** (0.1.1, `default-features = false`, `deflate-flate2`); writing is track R of the roadmap |
| `theora-rs` | 0.1.0 | 2026-10-08 | MPL-2.0 | Theora decoder in pure Rust (a port of libtheora 1.2.0), no dependencies; approved by the owner 2026-11-21; pinned `=0.1.0`; checked on `Intro.ogv` | **in the project** (0.1.63) |
| `rusty_mp3` | 1.8.1 (exact pin, 2026-12-31) | 2026-12-31 | Apache-2.0 | MP3 encoder in pure Rust (sound export), no dependencies, rust 1.85; approved by the owner 2026-11-21 | **in the project** (0.1.62) |
| `lzma-rust2` | 0.25.0 (now 0.27.0, 2026-12-20) | 2026-11-01 | Apache-2.0 | XZ and LZMA decompression, `default-features = false`, `std`, `xz`, `optimization` | **in the project** (0.1.73) |
| `sevenz-rust2` | 0.25.0 (now 0.30.0, 2026-12-22) | 2026-11-06 | Apache-2.0 | reading `.7z`, `default-features = false` (no AES, bzip2, ppmd) | **in the project** (0.1.73) |
| `flate2` | 1.2.0 | 2026-12-27 | MIT OR Apache-2.0 | the zlib layer and deflate | **in the project** (0.1.1) |
| `crc32fast` | 1.5.5 | see crates.io | MIT OR Apache-2.0 | CRC32 | planned (M1) |
| `png` | 0.18.1 | 2026-02-14 | MIT OR Apache-2.0 | PNG reading for `tex import` | used in core; PNG is still written by our own code |
| `sha2` | 0.11.3 | 2026-11-30 | MIT OR Apache-2.0 | SHA-256 for `adv hex sum` and `adv diff --sums` | **in the project** |
| `md-5` | 0.11.0 | 2026-03-27 | MIT OR Apache-2.0 | MD5 for `adv hex sum` | **in the project** |
| `windows-sys` | 0.101.0 | 2026-11-30 | MIT OR Apache-2.0 | system calls of `adv proc` (read a process: tool-help snapshots, `VirtualQueryEx`, `ReadProcessMemory`), Windows targets only, in the crate `adv-proc` and nowhere else; features `Win32_Foundation`, `Win32_System_Diagnostics_Debug`, `Win32_System_Diagnostics_ToolHelp`, `Win32_System_Memory`, `Win32_System_Threading`, `Wdk_System_Threading`; approved by the owner 2026-12-28 (the older 0.61.2 is from 2025 and fails the rule) | **in the project** (0.1.153) |
| `regex` | 1.13.2 | 2026-11-18 | MIT OR Apache-2.0 | regular expressions over bytes for HEX search (already in the lock file through Tauri) | **in the project** |
| `undoc` | 0.40.0 | 2026-12-29 | MIT | Pure-Rust DOC/DOCX, XLS/XLSX and PPT/PPTX parsing, including legacy binary files and Windows code pages; Rust 1.88 MSRV; raster/FFI/refine features disabled | **in the project** (`adv-core::office`) |
| `clap` | 4.6.10 | 2026-11-24 | MIT OR Apache-2.0 | argument parsing | **in the project** |
| `serde` | 1.0.230 | 2026-12-08 | MIT OR Apache-2.0 | serialisation between desktop commands and the UI | **in the project** |
| `serde_json` | 1.0.157 | 2026-12-07 | MIT OR Apache-2.0 | JSON, glTF | **in the project** (0.1.1, `loc dump --format json`; core tests since 0.1.119) |
| `rayon` | 1.12.0 | 2026-04-14 | MIT OR Apache-2.0 | parallel export | planned (not in the project: batch export is not written yet) |
| `indicatif` | 0.18.6 | 2026-07-01 | MIT | console progress | planned |
| `globset` | 0.4.21 | 2026-10-27 | Unlicense OR MIT | `--glob` patterns | planned |
| `thiserror` | 2.0.21 | 2026-09-23 | MIT OR Apache-2.0 | describing errors | optional; errors are written by hand now |
| `symphonia-bundle-mp3` and `symphonia-core` | 0.6.1 | 2026-08-13 | MPL-2.0 | MP3 decoder in pure Rust (music inside FSB4 to WAV); only these two crates, not the umbrella `symphonia`; dependencies: `lazy_static`, `log`; rust 1.85; approved by the owner 2026-11-28; pinned `=0.6.1` (pre-1.0); compared with `mpg123` on real music | **in the project** (0.1.89) |
| `symphonia` | 0.6.1 | 2026-08-13 | MPL-2.0 | decoding Vorbis | the rest of `symphonia` (Vorbis) is not used: our own Vorbis decoder is in the project (0.1.13) |
| `tauri` | 2.13.1 | 2026-12-12 | Apache-2.0 OR MIT | the application shell | **in the project** (0.1.3) |
| `tauri-build` | 2.8.1 | 2026-12-12 | Apache-2.0 OR MIT | building the shell | **in the project** |
| `tauri-plugin-dialog` | 2.9.0 | 2026-12-12 | Apache-2.0 OR MIT | native file and folder dialogs | **in the project** |

## Rust: for development only

Direct runtime versions are taken from the workspace manifests and Cargo.lock. In particular, the Rust core now uses `undoc` 0.40.0 for Microsoft Office parsing; the desktop shell uses `serde` 1.0.230 and `tauri-plugin-dialog` 2.9.0.

| Package | Version | Released | Licence | What for |
| --- | --- | --- | --- | --- |
| `insta` | 1.49.0 | 2026-10-03 | Apache-2.0 | snapshots of CLI output (not in the project yet) |
| `proptest` | 1.12.0 | 2026-10-10 | MIT OR Apache-2.0 | property checks, round-trip tests of R-4 (**in the project**, dev-dependency of core since 0.1.119) |
| `criterion` | 0.8.2 | 2026-02-04 | Apache-2.0 OR MIT | speed measurements (not in the project yet) |
| `tempfile` | 3.27.0 | 2026-03-11 | MIT OR Apache-2.0 | temporary folders in tests (**in the project**) |
| `assert_cmd` | 2.2.2 | 2026-05-11 | MIT OR Apache-2.0 | tests of the built `adv` |

Tools (checked separately): `cargo-deny` 0.20.2 (2026-07-09), `cargo-audit` 0.22.2 (2026-06-05), `cargo-fuzz` 0.13.2 (2026-06-09), `cargo-cyclonedx` 0.5.10 (2026-11-06).

## Rust: checked and rejected

| Package | Last release | Why rejected | What replaces it |
| --- | --- | --- | --- |
| `lewton` | 2021-01-20 | no releases in 2026 | our own Vorbis decoder (`crates/core/src/vorbis.rs`) |
| `walkdir` | 2024-03-01 | no releases in 2026 | walking directories with `std::fs`, 20 to 30 lines |
| `hound` | 2023-09-25 | no releases in 2026 | our own WAV writer: a 44 byte header and PCM |
| `csv` | 2025-10-17 | no releases in 2026 | our own CSV writer (the rules of RFC 4180 are simple) |
| `ogg` | 2025-01-12 | no releases in 2026 | not needed if OGG is exported from a bank without parsing the container |
| `tracing` | 2025-12-18 | no releases in 2026 | plain output to `stderr` is enough for now |
| `memmap2` | 0.9.12, 2026-10-21 | passes the rule, but not needed | reading through `Read + Seek`, without memory mapping |
| `image` | 0.25.10, 2026-03-10 | passes the rule, but heavy | `png` is enough, the DXT decoder is our own (the WebP library is a separate decision, roadmap I-1) |

If the owner decides that `walkdir`, `hound` or another rejected package is needed after all, that is his decision and an entry in `docs/adr/README.md`, not our default.

## npm

| Package | Version (at the check) | Released | Licence | What for |
| --- | --- | --- | --- | --- |
| `vite` | 8.4.6 | 2026-12-25 | MIT | building the interface (in the project) |
| `vitest` | 5.1.2 | — | MIT | interface tests (in the project) |
| `typescript` | 7.1.2 | — | Apache-2.0 | types (in the project) |
| `jsdom` | 31.3.0 | not recorded here (check the registry) | MIT | DOM for the interface tests that start with `// @vitest-environment jsdom` | **in the project** (development only) |
| `playwright` | 1.66.1 | not recorded here (check the registry) | Apache-2.0 | browser screenshots of the interface for the owner's checks (development only) | **in the project** (development only) |
| `three` | 0.188.0 | 2026-12-21 | MIT | the 3D view (in the project) |
| `@types/three` | 0.188.0 | 2026-12-21 | MIT | types for Three.js (in the project) |
| `@tauri-apps/api` | 2.13.0 | — | Apache-2.0 OR MIT | calling the core from the interface (in the project) |
| `@tauri-apps/cli` | 2.13.1 | — | Apache-2.0 OR MIT | building the application (in the project) |
| `i18next` | 27.2.17 | — | MIT | translations of the interface (in the project) |
| `@tauri-apps/plugin-dialog` | 2.9.0 | — | Apache-2.0 OR MIT | the file dialog (in the project) |
| `pdfjs-dist` | 6.5.438 | 2026-11-01 | Apache-2.0 | local PDF rendering, page navigation and text search (in the project) |
| `@playwright/test` | 1.65.0 | 2026-11-05 | Apache-2.0 | screen checks by snapshots (not in the project yet) |

The npm preview dependencies include `pdfjs-dist` 6.5.438 (PDF rendering); Vite is 8.4.6, Vitest 5.1.2, TypeScript 7.1.2, Three.js and `@types/three` 0.188.0, Playwright 1.66.1, and jsdom 31.3.0.

## External programs (not build dependencies)

| Program | What for | Condition |
| --- | --- | --- |
| `vgmstream-cli` | the reference decoder behind `adv audio export --vgmstream` | optional; found through the flag or `ADV_VGMSTREAM` |
| `lame` | MP3 export | no longer needed: the MP3 encoder `rusty_mp3` is built in (0.1.62); LAME is LGPL and would not be bundled into the MIT build |
| `ffmpeg` | video transcoding, a fallback for MP3 | not used at run time; it was used once to make the synthetic Theora test videos of `video_fixture.rs` |
| ImHex | parsing formats by hand with `.hexpat` templates | development only |

## What is not checked

- CI uses Node 26; the 2026-12-31 CI run resolved Node 26.15.x. `engines` and `.nvmrc` ask for 26 or newer.
- Rust 1.101.0 is pinned in `rust-toolchain.toml` (2026-12-31); CI checks both Linux and Windows.
- Licences were read from registry metadata; the texts of the licences were not opened.
- The versions of GitHub Actions in `ci.yml` are `actions/checkout@v7` and `actions/setup-node@v7` (read from the file, 2026-12-06); they were not compared with the registry.
