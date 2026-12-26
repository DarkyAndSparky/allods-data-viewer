# Mini-sprint: HEX workbench, checksums, byte tools

Started 2026-12-25 (after 0.1.133). Owner's decisions: the analysis lives **only in Rust** (`adv-core::hexlab`), the
interface asks it through Tauri commands and does not re-implement it; JSON is used for templates (no YAML
dependency); `sha2` and `md-5` are approved (see [CHANGELOG.md](CHANGELOG.md), 0.1.133). Ideas come from reading
rehex (GPLv2: ideas only, no code), HexWalk and hexhog; the originals are never modified.

One stage = one delivered build (patch). Status values as in [ROADMAP.md](ROADMAP.md): **Done**, **Partial**, **Open**.
Stages run one after another; a stage is Done only with the checks of [SECURITY-AND-QUALITY.md](SECURITY-AND-QUALITY.md)
and its result in the CHANGELOG.

| # | Stage | Content | Size | Status |
|---|---|---|---|---|
| 1 | One analysis, in Rust | Tauri commands `hex_analysis`, `hex_sums` over `hexlab`; the Analysis tab renders their result; the TypeScript analysis (`analyzeBinarySample`, entropy, strings, signatures) is removed; TS keeps only formatting, parsing of input and, for drawing, the colour class of a byte and the inspector values | M | Done (0.1.134; the command is not built in the sandbox) |
| 2 | Checksums everywhere | Checksums panel in HEX (selection or whole file, MD5/SHA-256/CRC-32); checksums of both sides in the compare window; `adv hex sum --compare A B`; `adv manifest create/check` (path, size, SHA-256; exit 1 on a mismatch); pack checksums in `adv doctor` and in the diagnostics | M | Done (0.1.135: CLI, `doctor --manifest`; 0.1.137: Sums tab in HEX, checksums in the compare window, manifest field in the Tools diagnostics; the desktop commands are not built in the sandbox) |
| 3 | Marks | Bookmarks, comments and coloured highlighted ranges per file (kept in the interface storage, keyed by path and size), shown in the grid and in a list; export/import as JSON | M | Partial (0.1.137: named ranges with a comment, highlighted in the grid, list, JSON export/import; open: several colours, keying by size) |
| 4 | Templates | JSON templates with named fields (`u8..u64`, `i*`, `f32/f64`, `bytes[n]`, `string[n]`, arrays, offsets from a field); Rust parser `adv_session::hextemplate` (JSON needs `serde_json`, which `adv-core` does not use); `adv hex template <FILE> <TEMPLATE.json>`; "Data map" panel with coloured fields | L | Partial (0.1.138: JSON templates with scalars, strings, bytes, counted arrays and records, `adv hex template`, the Map tab with grid highlighting; 0.1.139: built-in templates `blobs`, `geometry`, `texture`, `game-version`, zlib resources laid out after inflating, `peek` and `count: "rest"`; open: colours per field) |
| 5 | Search and carving | Regular expressions over bytes (Rust `regex` is already a transitive dependency: check before adding); `adv hex carve` (cut every block found by signature into files, with a size rule per signature); carve button in the Analysis tab | M | Partial (0.1.139: regex mode in the HEX search with a case switch, `adv hex find --regex`, `adv hex carve` with exact lengths for PNG/ZIP/RIFF/JPEG; `regex` 1.13.2 added as a direct dependency (published 2026-11-18, MIT OR Apache-2.0, already in the lock file); open: the carve button in the Analysis tab) |
| 6 | Bitmap | "Bytes as an image" view (width, grayscale/RGB/RGBA, offset), drawn from a bounded page | S | Done (0.1.140: "Bitmap" tab, grayscale/RGB/BGR/RGBA/BGRA, width, skip bytes, zoom 1-4x; drawn in the browser from the page on screen, at most 4 Mi pixels) |
| 7 | HEX compare | Two files side by side in the HEX grid with the differing ranges coloured and next/previous difference; the runs come from Rust (`hex_diff`, `adv_session::compare::hex_diff`) | M | Done (0.1.141: in the compare window of "Two clients" for binary files; first/previous/next difference, pages of 2 KiB, up to 16 MiB compared per request) |
| 8 | Editing a copy | Mini editor: the original is never changed; a copy is saved as `Name_chg`; changes are listed and can be undone; write goes through a new Rust command | L | Open |
| 9 | Folder compare by checksums | `adv diff --sums A B` and the compare window show only the packs whose checksum differs | S | Open |

## Rules for these stages

- The interface never computes what `hexlab` computes; a new analysis is written in Rust first, with a CLI command,
  then shown in the interface.
- Every new command is documented in [CLI.md](CLI.md) and listed in the console help.
- `adv-desktop` cannot be built in the development sandbox: Tauri commands are kept thin (arguments in, DTO out) and the
  logic stays in `adv-core`/`adv-session`, where it has tests. Each build says so in its report.
- Reads stay bounded: at most 64 KiB per request to the interface; whole-file work (sums, carve, template over a large
  file) streams.

## Out of scope

Editing in place, scripting languages, plugin loading, network access.
