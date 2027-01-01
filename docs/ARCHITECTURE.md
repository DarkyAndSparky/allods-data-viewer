# Architecture

```
  crates/cli (adv)      crates/desktop (Tauri 2)  <->  web/ (TypeScript, Vite, Three.js)
        |                        |
        |                 crates/session   virtual tree over a folder and its .pak files
        |                        |
        +-----------+------------+
                    v
              crates/core        format readers, no UI, no policy
```

| Crate | Role |
|---|---|
| `adv-core` | readers of all formats and the limits they obey; no UI, no file system layout |
| `adv-session` | one tree over real folders and `.pak` archives (a `.pak` behaves like a folder), previews, the game version lookup, `doctor` (D-3) and the long-operation engines of the Tools tab (`tools.rs`: extract-all, pack, verify, round trip — progress callback and a `Cancel` flag belong to the engine) |
| `adv-desktop` | Tauri 2 commands over the session; contains no format code. Long Tools operations emit `tool-progress` events and stop or pause on the shared `tool_cancel` and `tool_paused` flags (`tool_pause`, `tool_resume`, `tool_cancel` commands) |
| `adv-cli` | the `adv` command line tool over the core |

## The window

Besides the game formats the window previews PDF (`previews/pdf.ts`), Office documents (`previews/office.ts`, parsed in Rust by
`core/src/office.rs`) and ordinary media (`previews/media.ts`); `previews/lifecycle.ts` stops them when the view changes.
`ramcache.ts` keeps opened sounds in memory until a client is opened. `shipspanel.ts` is the composite ships workspace.

The web UI (vanilla TypeScript, no framework) builds three tabs: **Viewer** ("Обзор" in Russian) — the file tree, search,
previews of every kind, the sound dock and the status bar —, **Tools** ("Инструменты"), the workbench, and **Two clients** ("Два клиента"), in three
sections: Archives (Unpack a `.pak`, Verify CRCs, Pack, Verify round trip; each panel is badged "read-only" or "writes
files"), Diagnostics (`doctor` and an `adv` console) and Planned (plain rows that name the `adv` command each future tool
will wrap). The header holds the tabs, the path box and pictogram buttons (open, folder, file, clear, About; the full
text is the tooltip), a theme select and an `RU`/`EN` language select; it has no logo (the window title and About have it).
The viewer pane is three columns (tree / preview / info panel with the export buttons). The path row above a preview
starts with back, forward and up buttons, then toggles for the tree, the info panel and focus mode (hides both); their
state is kept in `adv.sideCollapsed`, `adv.infoHidden.<kind>` (per kind of file) and `adv.headerHidden`; the `▔` button hides the header. A model preview shows the stage first and the controls under
it: wireframe, Z up, texture, parts, animation, "Reset all", and a "Scene" panel (background, brightness, a movable light, axes or a corner compass, horizontal/vertical grids,
auto-rotate; `adv.scene`). "Screenshot…" saves the 3D view as PNG (`save_screenshot`). Pictures, videos and models fill the preview area. `.loc` files with keys can be browsed as
folders (`loc_folder` command; the table mode uses `loc_page`). In a folder the arrow keys and `Alt`+arrows navigate. `console.ts` is the `adv` console of the Tools tab. `bookmarks.ts` (bookmarks, right-click menu), `search-history.ts`, `errlog.ts` (error log), `settings.ts`, `media.ts` (remembered volume), `batch-export.ts` and `previews/channels.ts` are small modules of the same kind; `adv_core::gamever` reads `game.version` `ver3`, `ver4`, `ver5` and compares two (`diff`). `shortcuts.ts` holds the global keys, the key help, the interface zoom (`adv.zoom`), the recent paths (`adv.recent`) and the reopening of the last place (`adv.place`) at start. The window opens maximized, remembers its size, closes through the `core:window:allow-destroy`
permission, and `F11` toggles the real fullscreen.
The **Two clients** tab (`clients.ts`, `clients-tools.ts`, `difftree.ts`) is a third tab with two columns, each over a session of its own: `AppState` keeps a session per side (`a` for the Viewer, `c` and `d` for the columns), and every session command takes an optional `side`. The comparison lives in `adv-session/src/compare.rs` (digests by size and stored CRC, `Name_N.pak` grouped as one archive, content check by bytes) and is also used by `adv diff`. Every list that grows with game data is shown a page at a time through `paging.ts`; a guard test (`paging-rule.test.ts`) fails when a listed file stops using it.
`web/src/app.ts` is a thin coordinator over the modules (`ctx`, `layout`, `search`, `tree`, `folder`, `previews/*`,
`saveas`, `tools`, `tools-jobs`); the translation tables live in `i18n-en.ts` and `i18n-ru.ts`; a ratchet test caps the size of every web file. The end-to-end tests
(`app.e2e.test.ts`) drive the real `App` against the in-memory backend of `mock-backend.ts`.

## Principles

- **`core` knows nothing about UI or the file system layout.** Readers take a byte
  source (anything that is `Read + Seek`) and return plain data. This keeps them
  testable and reusable in the CLI, in the desktop app and in the browser.
- **Read only.** Nothing in the project writes to game files.
- **Errors are values.** Readers return `Result`, they never panic on bad input.
  Broken files are reported and skipped, the rest keeps working.
- **No unsafe code** (`unsafe_code = "forbid"` for the whole workspace).
- **Tests use synthetic data** built in code. Tests on real files (`crates/core/tests/samples.rs`) run only when `ADV_SAMPLES` points to a folder; nothing from it is copied into the repository.

## Core rules

Rules that the code follows today (checked against it on 2026-12-06). The older design sketch of the core is in [archive/CORE-DESIGN.md](archive/CORE-DESIGN.md) (Russian).

- **Errors.** Five kinds, each with a message that says what and where: `Io` (a file cannot be read or written), `Format` (the file is damaged or does not match the description), `Unsupported` (a known format or version that is not supported, for example an unknown database version), `Crc` (a checksum does not match), `Limit` (a size or nesting limit was exceeded). A panic on any input is a bug. The exit codes of the CLI are described in the CLI reference.
- **Paths.** `VPath` keeps the path as it is in the archive and rejects `.`, `..` and absolute paths when it is built, so extraction cannot write outside the target folder. Names that Windows forbids are renamed on extraction and the report says so.
- **The zlib layer of `.pak`.** An entry whose first two bytes are `0x78` and one of `0x01`, `0x5E`, `0x9C`, `0xDA` has a second zlib layer and is inflated by default; an entry that starts like zlib but does not inflate is treated as plain data.
- **Limits.** `Limits` caps the size of an entry, the inflated size, the compression ratio, the number of entries and the length of a path; formats that are read whole (a database, a `.loc`) are read into memory under these caps, large media is read on demand.
- **Versioning.** The JSON output of the CLI has a `schema` field (now 1); fields are not removed within one number.
- **Long operations.** The engines of `adv-session/src/tools.rs` take a progress callback and a `Cancel` flag; the CLI
  commands and the Tools-tab commands call the same functions (Duplicati's pattern: pause/cancel belongs to the engine).
- **Not implemented, only proposed in the old design:** a progress and cancel interface for the viewer operations
  (search, census; the Tools operations have it since 0.1.121), parallel batch export, long-path prefix handling for Windows, case-insensitive duplicate reporting on extraction.

## Stack

| Layer | Choice |
|---|---|
| Core and CLI | Rust (stable, edition 2024) |
| UI | TypeScript, Vite, Three.js |
| Desktop shell | Tauri 2 |
| Tests | `cargo test`, Vitest |
| CI | GitHub Actions on Linux and Windows |
