# Decisions

Decision log of the project. Full records for the first three are the ADR files in this folder; the rest are one line
each, with the date or version and where the rule lives now. Older numbers (D-001 to D-018 of `archive/DECISIONS.md`)
are in the last column.

| ID | Decision | Since | Where | Old id |
|---|---|---|---|---|
| DL-01 | MIT licence; no code from projects without a licence or with GPL or AGPL (clean-room); formats are described in our own words | 2026-11 | [ADR-0001](0001-license-clean-room.md), [../REFERENCES.md](../REFERENCES.md) | D-001 |
| DL-02 | Dependencies and tools only from the current calendar year's releases; dates checked in the registry | 2026-11 | [ADR-0002](0002-dependency-year-policy.md), [../DEPENDENCIES.md](../DEPENDENCIES.md) | D-002 |
| DL-03 | Name "Allods Data Viewer", an unofficial fan project; "Allods" is another party's trademark | 2026-11 | [ADR-0003](0003-name-and-trademark.md) | D-003 |
| DL-04 | Rust core, CLI `adv`, TypeScript, Vite and Three.js interface, Tauri 2.12 stable shell (not Tauri 3 alpha); the Tauri layer stays thin | 2026-11-14 | [../ARCHITECTURE.md](../ARCHITECTURE.md) | D-004, D-015 |
| DL-05 | Rust 1.100, edition 2024 | 2026-11-26 | `rust-toolchain.toml` | D-005, D-018 |
| DL-06 | No game data in the repository; samples live outside (`ADV_SAMPLES`) | 2026-11 | `scripts/ci/check-repo.mjs`, [../../CLAUDE.md](../../CLAUDE.md) | D-006 |
| DL-07 | Video is Ogg (`.ogv`) and is handled as Ogg; no "video import" task | 2026-11 | [../formats/media.md](../formats/media.md) | D-007 |
| DL-08 | Sound: own Vorbis decoder (0.1.13, checked against vgmstream); `--vgmstream` stays as a fallback; MP3 export 320 kbps CBR with `rusty_mp3` (0.1.62); OGG export of FSB5 Vorbis banks by re-wrapping the original packets, no encoder (0.1.146) | 2026-11-14 | [../formats/vorbis-fsb.md](../formats/vorbis-fsb.md), [../DEPENDENCIES.md](../DEPENDENCIES.md) | D-008, D-014 |
| DL-09 | Work with AI agents: inspect, contract, plan, authorize, execute, verify, review, report; risk classes R0 to R4; labels VERIFIED and NOT VERIFIED; command guard with tests | 2026-11 | [../engineering/WORKFLOW.md](../engineering/WORKFLOW.md), `scripts/dev/guard.mjs` | D-009 |
| DL-10 | Security: `SECURITY.md`, `cargo deny`, `cargo audit`, `npm audit`, CODEOWNERS, PR and issue templates | 2026-11 | `.github/`, `deny.toml` | D-010 |
| DL-11 | A full IDE (RustRover, Rider, Visual Studio); VS Code is not suggested | 2026-11 | [../../CLAUDE.md](../../CLAUDE.md) | D-011 |
| DL-12 | The maintainer builds and tests on Windows; anything not run there is reported as not verified | 2026-11 | [../../CLAUDE.md](../../CLAUDE.md) | D-012 |
| DL-13 | A good library is preferred to our own code (i18next, three.js, symphonia) | 2026-11-14 | [../DEPENDENCIES.md](../DEPENDENCIES.md) | D-016 (first) |
| DL-14 | Version `0.1.X`: only the third number changes; the owner changes the second | 2026-11 | [../VERSIONING.md](../VERSIONING.md) | D-015 (second) |
| DL-15 | Node.js 26 or newer | 2026-11 | `.nvmrc`, `engines`, CI | D-016 (second) |
| DL-16 | GitHub Actions on tags (checkout v7, setup-node v7, codeql v4, gitleaks v3); pinning by SHA is open (roadmap Q-8) | 2026-11-10 | `.github/workflows/` | D-017 |
| DL-17 | Deliveries are full source archives of the tracked files | 2026-11 | [../../CLAUDE.md](../../CLAUDE.md) | D-013 |
| DL-18 | No FBX export for now: GLB and a Blender add-on first | 2026-11-26 | [../ROADMAP.md](../ROADMAP.md) section 7 | |
| DL-19 | No MP4 video (it would re-encode) | 2026-11-21 | [../ROADMAP.md](../ROADMAP.md) section 7 | |
| DL-20 | Client 18.0 layouts are deferred | 2026-11-26 | roadmap F-7 | |
| DL-21 | A model complex must be exportable as one `.glb`; texture variants per model; a Blender add-on | 2026-11-28 | roadmap F-3 | |
| DL-22 | Documents are English everywhere; a Russian translation comes later | 2026-12-05 | [../ROADMAP.md](../ROADMAP.md) Q-10 | |
| DL-23 | Scripts are in `scripts/ci`, `scripts/dev`, `scripts/local`; every script the maintainer runs has a `.sh` twin; no `tools/` folder until there is a mini application | 2026-12-05 | roadmap Q-1 | |
| DL-24 | Reversibility levels L0, L1, L2 are the rule for every format | 2026-12-05 | [../ROADMAP.md](../ROADMAP.md) section 1 | |
| DL-25 | WebP reading and conversion is in scope | 2026-12-05 | roadmap I-1 | |
| DL-26 | One live roadmap and one status file; old plans go to `docs/archive` | 2026-12-05 | [../archive/README.md](../archive/README.md) | |
| DL-27 | Work order: R (packing), A (codecs), I (pictures), D (CLI), F (formats); `app.ts` is split as a ratchet | 2026-12-05 | roadmap section 2 | |

## Questions of the old log

Answered long ago: Q-01 (text first: `.loc`), Q-02 (clients), Q-03 (path collisions: default was the later pak by name; not rechecked in the code), Q-04 (CSV with a comma; the
CLI has `--format csv|tsv|json` instead of `--delimiter`), Q-10 (samples), Q-11 (repository `DarkyAndSparky/allods-data-viewer`).
Still open: Q-05 (default: `adv pack` does not write into the client folder; only with `--i-know`), Q-06 (`adv diff`: ideas),
Q-07 (an operation journal: default none, the manifest is enough), Q-08 (logo made with an AI generator: keep the
"unofficial fan project" note), Q-09 (Windows signing: default none). They are in roadmap sections 2 and 6.
