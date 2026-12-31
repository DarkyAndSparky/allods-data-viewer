# Roadmap

Live plan of Allods Data Viewer. Written 2026-12-05, last refreshed 2026-12-23 (the build that did a task is in [CHANGELOG.md](CHANGELOG.md)); replaces `ROADMAP.md` (short table),
`ROADMAP-DETAILED.md`, `SPEC-audit-and-modding.md`, `GAPS.md`, `FORMATS-PLAN.md` and `DECISIONS.md`
(now in [archive](archive/README.md), which says where each part went). What works today, per area:
[STATUS.md](STATUS.md). Why things were decided: [adr/README.md](adr/README.md).

Goal: one tool to browse, extract, convert and, into new archives, pack all data of the game client, and to do the
reverse without losing anything.

## 0. How to read this file

| Class | Meaning |
|---|---|
| **Done** | works, with evidence (code path, CHANGELOG version or format note) |
| **Partial** | works for some clients or formats; the gap is named |
| **Open** | not started, nothing blocks it |
| **Waits** | needs a sample, a tool or an owner decision (named) |
| **Out** | out of scope by decision |

Size: S up to a day, M several days, L a week or more. Nothing is `verified` until it ran on real files; `unchecked`
means the status came from an old document and was not rechecked against the code.

Principles that do not change: the unknown stays unknown (every statement about a format carries a status); game data
never enters the repository; originals are never modified (packing writes new files); no code is copied from projects
without a licence or with GPL or AGPL ([ADR-0001](adr/0001-license-clean-room.md)).

## 1. Reversibility (the rule for everything that follows)

Every conversion must have a way back. Three levels, written into each format note and checked by tests:

| Level | Meaning | Applies to |
|---|---|---|
| **L0** | unchanged data packs back to the same bytes | containers: `.pak` (raw copy of the compressed streams), sound banks, `.loc`, geometry containers |
| **L1** | decode then encode gives equal data | lossless data: PCM, uncompressed textures, PNG, text, glTF buffers |
| **L2** | lossy data: the original stream is kept, only what the user changed is replaced | Vorbis, CELT, MP3, IMA ADPCM, DXT, lossy WebP |

A full cycle (unpack, read, recode, pack) is bit-for-bit only for L0 and L1. For L2 the cycle is bit-for-bit when nothing in
the stream was edited.

## 2. Work queue

Order agreed with the maintainer on 2026-12-05: R, then A, I, D, then F. Q items run alongside. G (the Tools workbench) opened 2026-12-14; R-1 to R-4 and D-4 are done, G-0 to G-5 are done (see the track).

### R. Reversibility and packing (milestone M10)

| ID | Work | Size | Depends | Done when |
|---|---|---|---|---|
| R-1 | `adv extract-all` with a manifest (per entry: path, method, compressed size, CRC32, order, flags, dates, extra fields) | M | - | extracting a whole pak and reading the manifest back loses no field of the central directory. **Written in 0.1.109**; left: nothing — run on all clients 2026-12-15 (12 392/12 402 byte-identical) |
| R-2 | `adv pack` writes a new `.pak` from a folder and a manifest; unchanged entries are copied as raw compressed streams; never overwrites; refuses the client folder without `--i-know` | M | R-1 | the pak of every test client survives extract-all, pack, compare **byte for byte**, or the difference is explained in the format note. **Written in 0.1.111**; **run on the real paks 2026-12-15**: 12 392 of 12 402 paks of every client folder rebuild byte for byte (the ten exceptions are documented in STATUS section 5 and formats/pak.md) |
| R-3 | `adv verify-roundtrip` (the old C-04): runs R-1 and R-2 and compares | S | R-2 | exit code 0 for a clean cycle, 2 with the list of differing entries. **Written in 0.1.119** (was in the code but not marked here); the dirty and incomplete cycles have tests, and the difference report names the area of the first differing byte |
| R-4 | Round-trip tests per format (`proptest`) and a table of levels in STATUS | M | R-2 | each format in STATUS has a level and a test, or a stated reason for none. **Written in 0.1.119** (`crates/core/src/roundtrip.rs`: pak, WAV, PNG, DDS and GLB property round trips; the levels table is [STATUS.md](STATUS.md) section 5) |
| R-5 | Patch pack (only changed files) | S | R-2 | a pack with 3 changed files holds 3 files |
| R-6 | `.loc` writer for layout 1, then layout 2 from a template; TSV/JSON import (export exists: `adv loc dump`) | M+M | R-2 | dump, import, write gives a `.loc` the reader reads back with equal items |
| R-7 | Warnings and user protection for packing | S | R-2 | text and flags written in the CLI reference |

### A. Audio codecs

| ID | Work | Size | Depends | Done when |
|---|---|---|---|---|
| A-1 | `adv audio scan <folder>`: counts FSB codec modes over every bank of a client, as a table and `--json` | S | - | **Done in 0.1.119**: loose banks and banks inside archives; FSB4 is counted per sample mode with the bits this project has identified. Run over all 17 client folders on 2026-12-13; the table is [STATUS.md](STATUS.md) section 3 |
| A-2 | FSB5 PCM 8, 24, 32 bit and float (modes 1, 3, 4, 5) and MPEG (mode 11, reuses the FSB4 MP3 path) | S | - | **Out (2026-12-13)**: the scan found none of these modes in any client. Reopen when a client that has one appears |
| A-3 | Other modes (6 GC ADPCM, 8 VAG, 9 HE-VAG, 10 XMA, 13 ATRAC9, 14 XWMA): implement only those that the scan finds; the rest: detect, save raw, fall back to `vgmstream` | per mode | A-1 | **Out (2026-12-13)**: none of these modes is in any client; an unknown mode still gives an error that names the codec, and `--vgmstream` remains the way out |
| A-4 | Listening check of CELT (6 channels), IMA and PCM16 | S | - | the maintainer confirms by ear (waits: maintainer) |
| A-6 | FSB4 CELT (`0x08000000`): native decode of libcelt **0.6.1** and **0.11.0** (2026-12-22, see `formats/fsb4.md`) | L | done | the ~17 000 streams of 2.0 (2 959), 3.0 (3 205) and the banks of 4.0.2, 5.0, 7.0 decode with the built-in decoder. The built-in decoder handles both libcelt versions natively (0.6.1 ported from the float build: fixed-size packets with an 8-byte FMOD header, 0.6.1 range decoder, `fits_in32` pulse tables with `cwrsi2..5`, C=1 pulse cache); verified against vgmstream on all 127 CELT streams of 2.0 (37+90, waveform correlation above 0.8, most above 0.96 against a locally built vanilla libcelt 0.6.1). `--vgmstream` stays as a fallback. 0.6.1 is BSD; the port is licence-clean ([ADR-0001](adr/0001-license-clean-room.md)) |
| A-5 | Streams that show 8000 Hz / 0:00 / 2 ch (for example `GibberlingMale_deathFatalityEngineer_01`) | S | - | the cause is found in the sample header |

### I. Pictures

| ID | Work | Size | Depends | Done when |
|---|---|---|---|---|
| I-1 | Read and convert `.webp` (view, PNG export; encode for export). Library by ADR: `image-webp` (pure Rust) against a libwebp binding, with the licence and the "release of the current year" rule of ADR-0002. Lossy WebP is L2 | M | - | opens in the viewer; round trip of a lossless file is equal; a lossy file keeps its bytes when unchanged |
| I-2 | TGA and CUR decoders checked on real files (done with synthetic tests only) | S | samples | real files decode |

### D. CLI, parity and diagnostics

| ID | Work | Size | Depends | Done when |
|---|---|---|---|---|
| D-1 | Complete CLI reference: every command with purpose, input, output, flags, exit codes and an example | M | - | **Written in 0.1.102** (`CLI.md`, from running the program); left: a test that fails when `adv --help` and `CLI.md` disagree, and examples for `tex`, `geom`, `anim`, `blobs`, `db` on real data |
| D-2 | CLI against app parity table, kept in STATUS | S | D-1 | every capability is "both", "CLI only" or "app only" with a reason |
| D-3 | `adv doctor` and a diagnostics page: client folder, samples, external tools (with where to get them), versions; `--json`, exit codes | M | - | **Written in 0.1.121**: `adv doctor [PATH] [--json]` over `adv_session::doctor::run` (folder, paks+zip64, game.version, vgmstream; every problem names its fix; exit 2 on fail) and the "Diagnostics" panel of the Tools tab wired to the same function; samples check is not in yet |
| D-4 | Fix the rough edges listed at the end of `CLI.md` (a misleading error for `loc dump x.pak`, `info` exit code, `geom info` accepting any file, inconsistent handling of existing output, `audio list` showing the bank codec as a number only in the header) | S | D-1 | **Written in 0.1.119**: `loc dump` names the archive, `info` exits 2 in both modes when entries are skipped, `geom` rejects a `.loc` by its magic, every writer refuses an existing target without `--overwrite`, and `audio list` names the codec (for example `codec mode 15 (Vorbis)`). Each has a test; the rough-edge list is removed from `CLI.md` |

### F. Formats and databases (milestones M6 to M9, M11)

| ID | Work | Class | Note |
|---|---|---|---|
| F-1 | Resource database export to JSON/XML (porting stage P3) | Partial | 7.0 `Texture` and `Geometry` to JSON (0.1.105 to 0.1.107); other types, other versions and XML open |
| F-12 | Character assembly (7.0): parts by the hidden lists, body texture from `TexturePatch`; replaces the first-variant rule | Open | `VisualItem` is read (0.1.114); `VisCharacterTemplate` is not; method in reference/tools-study.md |
| F-13 | Clip per state: `VisObjectTemplate` states to `SkeletalAnimation` script ids | Open | method in reference/tools-study.md (1.1 offsets) |
| F-10 | 1.1 texture size: the reader uses `+52`/`+56`, which the PDB names `realWidth`/`realHeight` (`width` is `+28`, `height` `+68`) | Waits | `+52`/`+56` matched 1834 real `.bin` textures on 1.1.00.41; check whether the two pairs ever differ (`Check-Texture11.ps1`) |
| F-11 | Find the hi-res file in the `.h.pak` beside the pack | Partial | preview does it since 0.1.111; check on the 7.0 client; export not checked |
| F-2 | Material tracks (UV scroll, transparency) into glTF (P2) | Open | decoded since 0.1.85 (`adv anim`), not exported |
| F-3 | One `.glb` for a whole model complex (textures, skeleton, animations, FX, sounds); a Blender add-on; texture variants per model | Open, **required** | maintainer requirement of 2026-11-28; plan in [reference/tools-audit.md](reference/tools-audit.md), section 6 |
| F-4 | Models `Ship4_Hull`, `ElfFemale` do not read | Open | investigate |
| F-5 | Collisions, particles, terrain, map scene (P4), maps viewer (M12), scene export PNG/SVG (M13) | Waits | map samples |
| F-6 | UI layer: widgets, atlases (P7) | Open | AOUIEditor is the reference |
| F-7 | Client 18.0 layouts (P8) | Waits | deferred by the owner on 2026-11-26 |
| F-8 | Database write (P9) | Open | only after F-1 and R-2; the old spec put it out of scope |
| F-9 | Pose semantics of animations | Open | listed as open in `formats/skeletal-animation.md` |

### E. FMOD events (`.bev`)

| ID | Work | Size | Done when |
|---|---|---|---|
| E-1 | Layers and parameters of an event (observed on three events, see `formats/fev1.md`) | L | an event's layers read; the end of an event is found without the category search |
| E-2 | Link event to sound definition (by name works for 7 of 10 events of one file) | M | all events of the four sample files have their playlist |
| E-3 | Play buttons for the waves of a sound definition in the app | S | a playlist entry plays from its bank |


### G. GUI parity and the Tools workbench (the two-tab window)

Ordered by the owner (2026-12-14): the Viewer tab is the old window, the Tools tab is the workbench. The engine of
every tool lives in `adv-session/src/tools.rs`, so the CLI command and the GUI panel call the same code (D-2).

| ID | Work | Size | Done when |
|---|---|---|---|
| G-0 | The two-tab window, fullscreen (maximize + remember, F11), the info panel, the module split of `app.ts` with the size ratchet | M | **Written in 0.1.120**; header pictograms, navigation row, panel toggles, "Reset all" and scene settings in 0.1.123 (not yet run on Windows) |
| G-1 | "Diagnostics" panel (`doctor`) | S | **Written in 0.1.121** |
| G-2 | "Unpack a .pak" panel (R-1 engine, progress, cancel) | S | **Written in 0.1.121** |
| G-3 | "Verify CRCs" panel (W-4 engine, progress, cancel) | S | **Written in 0.1.121** |
| G-4 | "Pack" panel (R-2 engine) | S | **Written in 0.1.121** |
| G-5 | "Verify round trip" panel (R-3 engine) | S | **Written in 0.1.121** |
| G-15 | The Two clients tab: two clients side by side, marks of differences, filters, tree of differences, content check in portions, CSV report (copy and save), thumbnails of textures and models, search per column, comparison window for two files (text side by side, images side by side or overlay) | L | **Written in 0.1.127**; the `adv-desktop` commands were not compiled by the author, window behaviour on Windows waits for the maintainer |
| G-6 | Patch pack in the GUI (R-5) | S | three changed files produce a pack with three files |
| G-7 | Texture converter in bulk (W-5) | M | a folder of textures to PNG in one run |
| G-8 | Audio export and scan in bulk (W-6) | M | a folder of banks to WAV, the scan table |
| G-9 | Model export in bulk (W-7) | M | GLB/OBJ of many models in one run |
| G-10 | Localization dump/import in the GUI (W-8, needs R-6) | M+M | dump, import, write give a `.loc` the reader reads back |
| G-11 | Resource database browser (W-9, needs F-1) | M | browse and export JSON |
| G-12 | `game.version` editor (W-10) | L | the first writer: a new file, L1-reversible, schema-driven forms, round-trip test |
| G-13 | Console of `adv` commands in the Tools tab (the Duplicati/DAS-Forge pattern) | M | the CLI dispatcher runs captured; needs the `adv-cli` writers refactor |
| G-14 | Progress and cancel for the viewer operations (search, census) | M | a long search shows a bar and stops |


### Q. Quality, process, repository

| ID | Work | Size | Note |
|---|---|---|---|
| Q-1 | Scripts: `scripts/ci`, `scripts/dev`, `scripts/local` (named `local`, not `windows`, because it holds the `.ps1` scripts and their `.sh` twins); no `tools/` (mini applications only, none today) | S | **Done in 0.1.98**; the only script without a twin was `collect-samples`, now `scripts/local/collect-samples.sh` |
| Q-2 | One check script for the maintainer's machine: runs the checks, one log per step, `summary.txt`, everything zipped for the chat (model: `release-check.ps1` of das-forge-core) | S | with a `.sh` twin. **Written in 0.1.111** (`scripts/local/check-all`) |
| Q-3 | Docs governance: tiers (guide, formats, internal, archive, adr), version markers stamped by `version.mjs`, generated dependency table, a docs-against-code check, links check in `check-repo` | M | link check done in 0.1.109; left: version markers, dependency table, docs against code; fixes stale status lines and the `DEPENDENCIES`/`THIRD-PARTY` duplicate |
| Q-4 | Repository hygiene: `CODE_OF_CONDUCT`, `SUPPORT`, issue templates (bug, feature), release workflow with SBOM, signing decision | S | issue templates: bug and feature written 2026-12-14 (0.1.121) beside `format-question`, with `config.yml` (blank issues off); release workflow with SBOM and the signing decision are open |
| Q-5 | Split `web/src/app.ts` (old A-10) as a ratchet: a maximum number of lines per file that only goes down | M | the file grew from 1 040 to 1 818 lines (2026-12-12); now 499, the limit is 500 (the translation tables moved to `i18n-en.ts` and `i18n-ru.ts`) |
| Q-6 | Fuzz targets for the readers (old A-07) | M | no `fuzz/` folder |
| Q-7 | Cancel long operations and report skipped files (old A-02) | M | **Written in 0.1.121** for the Tools operations: `adv_session::tools` engines take a progress callback and a `Cancel` flag, the Tauri commands emit `tool-progress` events and expose `tool_cancel`; cancel for the viewer operations (search, census) is still open |
| Q-11 | Accessibility and themes of the web UI: every colour goes through a CSS variable, the light palette follows the system, a header select pins the theme; `web/scripts/a11y.mjs` checks `html lang`, named controls, contrast 4.5:1, 24 px targets and the focus ring in dark, light and forced themes (2026-12-15, 0.1.121, the pattern is DAS-Forge `client-a11y.mjs`) | S | **Written in 0.1.121**; run it by hand after UI changes (`npm run build && node scripts/a11y.mjs`); a run in CI needs Playwright browsers on the runner |
| Q-8 | Pin GitHub Actions by SHA; Windows job for the web part (old A-09); run `third-party.test.mjs` in CI (it runs only the guard, `check-repo` and `version` tests now) | S | Rust matrix already has Windows; CI gained `--locked` tests, the `version.mjs check` step, `paths-ignore` for docs and a concurrency group (2026-12-14, 0.1.121) |
| Q-9 | Check the pack cache (lock per pak, LRU, panic recovery; old A-01) and streaming extract (old A-04) | S | Per-pak locking and bounded LRU are implemented; streaming decoded archive entries remains open |
| Q-10 | Translate the Russian documents to English; Russian translation of the guide later | L | **Done in 0.1.110** (the tools audit was condensed into `reference/tools-audit.md`). Kept in Russian on purpose: `archive/` (frozen), `README.ru.md` and `guide/install.ru.md` (translations) |

## 3. Milestones M0 to M13

| ID | Result | Class | Evidence, gap, and what "done" meant |
|---|---|---|---|
| M0 | Skeleton, tests, CI, licence | **Done** | CI on Linux and Windows (Rust) |
| M1 | `.pak` and both `.loc` layouts; `list`, `extract`, `search`, `loc dump`, `verify` | **Done** | the three old `.loc` files give 21 693, 150 587 and 301 590 items; extract gives the CRC32 of the archive |
| M2 | Textures to DDS and PNG | **Partial** | DXT1/3/5 done; raw 16/32 bit and L8 selectable; ICO, DDS, PNG, JPEG, GIF, BMP, TGA and CUR viewing. Gap: formats of unknown type, WebP (I-1) |
| M3 | Sound banks: list, play, WAV, MP3 and OGG (Vorbis banks, no re-encoding) export | **Partial** | every FSB5 bank of every client is in a mode we decode (Vorbis, CELT, IMA, PCM16; scan of 2026-12-13); FSB4 IMA, PCM, MP3, CELT 0.11.0. FSB4 CELT 0.6.1 of 2.0 and 3.0 decodes natively (A-6). Gap: A-4 (by ear), A-5 |
| M4 | Video `.ogv` | **Partial** | header, extract, in-window playback (0.1.63). MKV remux later; no MP4 (would re-encode) |
| M5 | Desktop app | **Done** | Windows build used by the maintainer since 0.1.3; visual checks of the newest UI wait for the maintainer |
| M6 | Resource databases to JSON/XML | **Partial** | 64-bit V2 and 32-bit readers; `adv db`; no export (F-1); no Geometry/Material object image for 18.0 |
| M7 | Models to glTF | **Done** | OBJ and GLB (0.1.74, 0.1.75); F-4 |
| M8 | Materials | **Partial** | 7.0 binding (0.1.75); 1.1 per element (0.1.87); 18.0 and other fields open |
| M9 | 3D viewer with textures | **Partial** | works; checked headless only |
| M10 | Write a new `.pak` | **Open** | = track R |
| M11 | Skeletons and animations | **Partial** | decoder, glTF, player (0.1.74); F-9 |
| M12 | Maps and locations viewer (top-down chunks, global map, zoom and pan) | **Waits** | `Maps_*.bin` are databases of the `pack.bin` family; terrain unknown |
| M13 | Scene render export (PNG, SVG for the Atlas of Allods) | **Open** | after M12 |

## 4. Porting stages P0 to P9 (from the tools audit)

| Stage | Content | Class |
|---|---|---|
| P0 | Registry of client signatures | **Done** (0.1.83) |
| P1 | 1.1 database and element binding | **Partial** (0.1.83, 0.1.87) |
| P2 | Full 1.1 model, material tracks in glTF | **Partial** (F-2) |
| P3 | Structures of all versions, JSON/XML export, dependency graph | **Open** (F-1) |
| P4 | Collisions, particles, terrain, map scene | **Waits** (F-5) |
| P5 | Writing: pak, texture import, `.loc` | **Open** (track R) |
| P6 | Bundle and Blender add-on | **Open** (F-3) |
| P7 | UI layer | **Open** (F-6) |
| P8 | Client 18.0 | **Waits** (F-7) |
| P9 | Database write | **Open** (F-8) |

## 5. Ideas (no commitment)

Full-text search across all files and localization keys; hex view; compare two client versions (done: `adv diff` and the Two clients tab, 0.1.127); localization
browser with Russian and English side by side; plugins for new formats; browser build of the core (WebAssembly);
office/PDF viewers (npm packages, owner approval); Lua decompile (after the Atlas); `.rar` and `.tar.bz2` (no suitable crate);
object card (geometry, animations, textures, sounds in one view); match replicas with characters and quests.

## 6. Waits for the owner

| What | For |
|---|---|

| Ear check of CELT, IMA, PCM16 | A-4 |
| Samples: maps; 18.0 database objects; `Geometry` and `SkeletalAnimation` of more clients | F-5, F-7 |
| Real TGA and CUR files | I-2 |
| Decision: Windows signing certificate (default: no signing, a warning in the README) | Q-4 |
| Approval of any new dependency (WebP library, office/PDF viewers) | I-1 |
| Visual check of the newest UI on Windows | M5, M9, M11 |

## 7. Out of scope

Changing game files in place (packing always writes new files); redistributing game assets; anything that circumvents the
game's protections (for example the tool that injects code into the client, `AllodsV4_Developer`); FBX export (decision
2026-11-26: GLB and a Blender add-on first); MP4 video (decision 2026-11-21).

Replacing files in a game client can break the game updater or its terms of service.
