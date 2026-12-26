# Idea backlog

Ideas that are not in a sprint yet (the HEX stages live in [SPRINT-HEX.md](SPRINT-HEX.md)). Nothing here is promised:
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

## C. HEX further

All of it is in [SPRINT-HEX.md](SPRINT-HEX.md): templates, marks, compare, regex search, bytes as a picture, editing
a copy.
