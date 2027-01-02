# Idea backlog

Ideas that are not in a sprint yet (the HEX mini-sprint is finished, see the 0.1.133-0.1.142 entries of [CHANGELOG.md](CHANGELOG.md)). Nothing here is promised:
an item moves to a sprint or the [ROADMAP.md](ROADMAP.md) when the owner picks it. Collected 2026-12-25/26.

## A. CLI

| Idea | Note |
|---|---|
| `adv deps`: animations (which clips a model uses) | open; the model→textures direction is done in 0.1.149 and the reverse (`--reverse`, which models use a texture) in 0.1.155 |
| `adv watch`: rebuild on change | `adv watch` reports changes and verifies changed `.pak` files since 0.1.155; open: running a command on change (needs a safe way to start `adv` itself) |
| Batch mode: `adv batch plan.json`, many commands in one run | done in 0.1.152 |
| `adv search` by properties | `adv query` (kind, name, size, texture size, model vertices and triangles) and the "Find by properties" window are done (0.1.151, 0.1.155); open: search by database content |

Done: `adv manifest create/check` (0.1.135), `adv hex carve`, `adv hex template`, `adv diff --sums` (HEX sprint), Tab after `--entry` in the console (0.1.145).

## B. Ideas from game tooling

| Idea | Note |
|---|---|
| Asset diff between builds: added, removed, changed, with before/after previews of textures and models | done: `adv diff`, the Tools panel and the tree of differences of the "Two clients" tab, which opens the picked file in both columns |
| Dependency graph in the interface: who refers to this resource | open; "what it refers to" is the Links section of the info panel for models (0.1.149) |
| Atlas and texture channel viewer: R, G, B, A separately, mip levels, atlas grid | done: channel selector (earlier), `tex convert --mip/--channel`, atlas grid (0.1.156); open: a mip-level picker in the picture view (needs a desktop command) |
| Models: wireframe, UV unwrap, skeleton bones, highlight of the chosen animation | wireframe done earlier; `adv geom uv` since 0.1.156; bones can be shown in the 3D pane; open: UV view in the 3D pane, highlight of the clip |
| Audio: waveform, loop points, spectrum | waveform in the dock and `adv audio wave` since 0.1.156; open: loop points (not read from the banks yet), spectrum |
| Thumbnail cache so folder tiles open instantly | done in memory in 0.1.157 (400 small pictures per session); open: a cache on disk between sessions |
| Command palette (Ctrl+Shift+P) with every action and its key | done in 0.1.151 |
| Bookmarks and notes on files and byte ranges, kept next to the client | byte ranges: stage 3 of the HEX sprint (0.1.137); files: bookmarks with notes in 0.1.157; open: keeping them in a file next to the client instead of the app storage |
| Search by content: values in database tables, identifiers | `adv db grep` (text in the data image, with the record it lies in) since 0.1.157; open: numeric values (needs decoded record layouts) and a window for it |
| Database (`db`) structure as a filterable table with links between records | `adv db summary` and `adv db list --struct` since 0.1.157; open: the table window and links between records |

## C. Work folder, export and the info panel (from the 0.1.141 test report)

| Idea | Note |
|---|---|
| Export: check the OGG output against another player | open; CLI `tex convert-all`, OGG for Vorbis banks, sound banks (WAV/MP3), models, textures and `.loc` (CSV) are done in 0.1.146 |
| Right info panel: it holds two save buttons and is empty otherwise, yet takes a column. Move the actions into a compact row of the preview and show the panel only when it has content (convert, copy to work folder, properties) | done in 0.1.147 and 0.1.148: collapsible sections, an Information tab, actions in a row above the preview |
| Every control whose label may not fit gets the full text as a tooltip, or a shorter label | rule since 0.1.142; check new controls |

## D. HEX leftovers (the mini-sprint is closed)

| Idea | Note |
|---|---|
| Templates for pages that gain a fixed layout later | the reason each page has none is its line in `crates/session/templates/_coverage.json` |

## E. Far away

| Idea | Note |
|---|---|
| Process memory: open a process region inside the hex viewer itself (now the window prints a hex dump as text), live refresh | the CLI is `adv proc` (0.1.153) and the window is Ctrl+Shift+M (0.1.154); the Windows part still has to be run on a real client |

## Composite ships (Cloud Pirates)

| Idea | Note |
|---|---|
| Complex-model viewers | the header has a Ships button (only for a client with vessels) and a Maps placeholder; to come: the map viewer, a dressing room (try on costume parts), other composite models |
| Ships in the window | done in 0.1.159: list, equipment choice, paint job, 3D assembly; saving GLB and OBJ, clip choice and playback are in the window; open: a view of the slots and mount points as markers |
| Cannons at the mount points | the hull points (`CannonLeftDown01…`) come from a class rule; the database names them only by class, the game logic is not decoded |
| Sounds of a ship | 3 sounds of `Ship6` are not matched to a wave yet |

## F. Formats and database (2027-01-02)

| Idea | Note |
|---|---|
| Texture import: `.png` / `.dds` back into `.(Texture).bin` | done in 0.1.161 (`adv tex import`, Tools tab); open: a check in the game |
| V2 x86 database (15.0, 16.0) | reading done in 0.1.161; open: Texture records are not found and their x86 layout is not verified, needs a real `pack.bin` from `BaseLoc*_x86.pak` |
| Struct descriptions of 4.0, 7.0, 14.0 from AllodsOnlineEditorTools | field names instead of guessed offsets |
| Export to JDB/XDB and moving resources between versions | large separate feature, later |
| Layout inference: match resources by path between two builds and propose field offsets | the reference is the lowest known build of the line (1.0, 1.1, 2.0, …) |
