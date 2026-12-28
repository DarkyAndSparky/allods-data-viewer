# Idea backlog

Ideas that are not in a sprint yet (the HEX mini-sprint is finished, see the 0.1.133-0.1.142 entries of [CHANGELOG.md](CHANGELOG.md)). Nothing here is promised:
an item moves to a sprint or the [ROADMAP.md](ROADMAP.md) when the owner picks it. Collected 2026-12-25/26.

## A. CLI

| Idea | Note |
|---|---|
| `adv deps`: the reverse direction (which models use a texture) and animations | open; `adv deps FOLDER MODEL` (parts and textures as text, JSON, DOT) is done in 0.1.149 |
| `adv watch <folder>`: watch a folder and rebuild or check on change | open |
| Batch mode: `adv batch plan.json`, many commands in one run | open |
| `adv search` by properties ("models over N vertices", "textures over 2048") | open |

Done: `adv manifest create/check` (0.1.135), `adv hex carve`, `adv hex template`, `adv diff --sums` (HEX sprint), Tab after `--entry` in the console (0.1.145).

## B. Ideas from game tooling

| Idea | Note |
|---|---|
| Asset diff between builds: added, removed, changed, with before/after previews of textures and models | open |
| Dependency graph in the interface: who refers to this resource | open; "what it refers to" is the Links section of the info panel for models (0.1.149) |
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
| Export: check the OGG output against another player | open; CLI `tex convert-all`, OGG for Vorbis banks, sound banks (WAV/MP3), models, textures and `.loc` (CSV) are done in 0.1.146 |
| Right info panel: it holds two save buttons and is empty otherwise, yet takes a column. Move the actions into a compact row of the preview and show the panel only when it has content (convert, copy to work folder, properties) | done in 0.1.147 and 0.1.148: collapsible sections, an Information tab, actions in a row above the preview |
| Every control whose label may not fit gets the full text as a tooltip, or a shorter label | rule since 0.1.142; check new controls |

## D. HEX leftovers (the mini-sprint is closed)

| Idea | Note |
|---|---|
| A template for the FSB5 header | `docs/formats/vorbis-fsb.md` does not tabulate the header yet; add the table, then the template and drop its line from `_coverage.json` |
| Templates for pages that gain a fixed layout later | the reason each page has none is its line in `crates/session/templates/_coverage.json` |
