# Idea backlog

Ideas that are not in a sprint yet (the HEX mini-sprint is finished, see the 0.1.133-0.1.142 entries of [CHANGELOG.md](CHANGELOG.md)). Nothing here is promised:
an item moves to a sprint or the [ROADMAP.md](ROADMAP.md) when the owner picks it. Collected 2026-12-25/26.

## A. CLI

| Idea | Note |
|---|---|
| Compare two folders or clients by hashes, listing only the changed packs | stage 9 of the HEX sprint (`adv diff --sums`) |
| `adv hex carve` | stage 5 of the HEX sprint |
| `adv hex template` | stage 4 of the HEX sprint |
| `adv deps <resource>`: dependency graph (model, textures, animations) as text, JSON and DOT | open |
| `adv watch <folder>`: watch a folder and rebuild or check on change | open |
| Batch mode: `adv batch plan.json`, many commands in one run | open |
| `adv search` by properties ("models over N vertices", "textures over 2048") | open |
| Tab completion of paths for files inside packs, not only folders and archives | open (also in the console) |

Done: `adv manifest create/check` (0.1.135).

## B. Ideas from game tooling

| Idea | Note |
|---|---|
| Asset diff between builds: added, removed, changed, with before/after previews of textures and models | open |
| Dependency graph in the interface: who refers to this resource and what it refers to | open (needs `adv deps`) |
| Atlas and texture channel viewer: R, G, B, A separately, mip levels, atlas grid | open |
| Models: wireframe, UV unwrap, skeleton bones, highlight of the chosen animation | open |
| Audio: waveform, loop points, spectrum | open |
| Thumbnail cache so folder tiles open instantly | open |
| Command palette (Ctrl+Shift+P) with every action and its key | open |
| Bookmarks and notes on files and byte ranges, kept next to the client | byte ranges: stage 3 of the HEX sprint (0.1.137); files: open |
| Search by content: values in database tables, identifiers | open |
| Database (`db`) structure as a filterable table with links between records | open |

## C. Work folder, export and the info panel (from the 0.1.141 test report)

| Idea | Note |
|---|---|
| A **work folder** chosen in Settings: copies of files for conversion and modification live there, so original clients and packs are never touched; "copy to the work folder" and "save the edited copy here" actions | open; "Save copy" of the HEX editor (0.1.142) asks for a path for now |
| Per-type export instead of one raw "Save file as...": sound bank to every stream as WAV/OGG, texture to PNG/DDS, model to glb/obj, text tables to CSV, whole archive folder at once | open; today `.bsb` is saved as it is |
| Right info panel: it holds two save buttons and is empty otherwise, yet takes a column. Move the actions into a compact row of the preview and show the panel only when it has content (convert, copy to work folder, properties) | open, decision of the owner |
| Every control whose label may not fit gets the full text as a tooltip, or a shorter label | rule since 0.1.142; check new controls |

## D. HEX leftovers (the mini-sprint is closed)

| Idea | Note |
|---|---|
| Several colours for marks, and marks keyed by path **and size** (so a replaced file does not show stale marks) | was stage 3 |
| A colour per template field in the Map tab | was stage 4 |
| Templates for the other pages of `docs/formats` (listed in `crates/session/templates/_coverage.json`) | was stage 4; each page needs its own byte layout |
| A carve button in the Analysis tab (CLI `adv hex carve` exists) | was stage 5 |
| Insert and delete in the HEX editor (edits keep the size now) | needs offsets to be recomputed; open |
