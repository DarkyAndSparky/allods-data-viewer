# Changelog

What changed between delivered builds. Facts only. One section per version, newest first.
Rule: every new build adds its section here before the archive is made (see [VERSIONING.md](VERSIONING.md)).

Entries for 0.1.14 to 0.1.44 were rebuilt from the delivery messages of the project chat (2026-11-19); where a message gave no detail the entry says so.

## 0.1.161

- Tools tab: texture import (PNG/DDS → `.bin`). `run-app.ps1/.sh` build the CLI next to the window.
- `bind-coverage` names layouts by the builds they read (`1.0-2.0.01`, …). 1.0.05, 1.0.06, 2.0.01 and 6.0 are measured; 2.0.01 uses the 1.x records.
- `third-party.mjs` keeps the dependency tables of `deps-table.mjs` in `docs/THIRD-PARTY.md`.
- Builds with an unknown or guessed version id: the record layout is chosen by what reads the database best. `adv bind-coverage` prints it (`record layout:`).
- Version ids of 1.0.05.41, 1.0.06.36, 2.0.01.10 and 6.0.03.35 are registered. Their record families are guesses until `bind-coverage` is run on them.
- New `adv tex import`: a `.png` or `.dds` back into `.(Texture).bin` and `.hi.bin`, with the mip levels of the original.
- Docs: `SUPPORTED-VERSIONS.md` and `formats/client-versions.md` filled from surveys of 40 clients.
- `survey-client`: reads only `pack.bin` (once), counts the per-map databases, and says "not resolved" instead of "100% (0/0)" coverage.
- The console of the Tools tab knows `adv census` (completion and help).
- New `adv census <folder>`: files by kind and type, `game.version`, `client.version` and `Version.pak` of a client.
- New `scripts/local/survey-client.ps1` (and `.sh`): surveys one client and writes `report.md` for the format docs.
- `adv db` commands that need a 64-bit database now read one that is already inflated (they said "database too short").
- Ships in a narrow window: saving and snapshots are in an Export menu and the view switches in the Scene section, so the 3D scene stays on screen.
- `import_ship.py` now supports Blender 5.0 and newer only.
- The Blender import script no longer fails at the sound strips on Blender 5.
- Ships: saving GLB, OBJ and the work-folder copy works again (the desktop command accepted only PNG).
- Sounds kept in memory are forgotten when a client is opened and are separate for each client of "Two clients".
- Extraction works on FAT32, exFAT and shares without hard links.
- An AVI export that fails no longer leaves a half-written file or destroys the file chosen to be replaced.
- Ships: a build that ends after another view was opened no longer takes over the 3D pane.
- Media and Office previews are translated; the narrow window keeps room for the preview; the ship scene lists fit the panel.

- Audio waveform now remains visible across the full duration; playback position is shown as a thin cursor instead of a solid gold played-area fill.
- PDF, Word, Excel and PowerPoint viewers support Ctrl + mouse-wheel zoom around the pointer. Office viewers also expose zoom controls and a reset-to-100% action.
- Fixed PNG/JPG zoom: the image's base max-width constraint no longer prevents enlarging it beyond the viewport. The natural image width is used once it has loaded.
- Image channel processing now uses the source MIME for pass-through JPEG/GIF/BMP images; generated game textures and decoded formats remain PNG. Added regression tests for MIME selection.
- Image viewer controls now show explicit channel/background labels and atlas-grid dimensions; checkerboard and dark backgrounds apply to the picture viewport itself.
- Guessed game textures always expose the Auto size/format reset, even when only one candidate is available.

- Standalone audio preview now mounts its native playback element before optional waveform decoding. Audio playback remains available if Web Audio analysis fails; the waveform is drawn in the seek timeline and follows the existing `adv.dockWave` preference.
- Standalone media read ceiling increased from 256 MiB to 512 MiB. This remains a bounded whole-file IPC transfer, not range/streaming playback.
- CRC verification now lists entries skipped by the archive reader; archive-directory enumeration errors are no longer silently ignored.
- Extract-all and pack refuse duplicate non-directory ZIP entry names rather than risking a manifest that aliases distinct records.
- Pack output safety resolves the nearest existing path ancestor before checking the client `data/Packs` restriction.
- The file information panel receives a larger top inset.


- Archive access now uses per-archive locks and a 12-entry LRU cache: unrelated .pak files can be processed concurrently, and idle archive handles are evicted instead of accumulating for the whole session.
- Pre-release hardening: every file export and generated report/screenshot checks all currently opened client sessions before writing. Existing files inside an opened client root and symbolic-link destinations are refused; new output files remain allowed. This protects loose files and .pak archives from accidental overwrite through Save As and HEX copy/range/edit actions.
- Tools operations now have exclusive ownership of the shared pause/cancel controls, so two jobs cannot reset or cancel each other's state. Unpack cancellation removes the incomplete output directory and reports unwritten entries; CRC verification observes cancellation between entries; pack cancellation is checked during archive copying and between 64 KiB recompression chunks. Pack output is built in a unique sibling temporary file and published atomically without replacing an existing target. The UI's Pack action no longer bypasses the explicit --i-know safeguard for writing into data/Packs; pack and round-trip paths are remembered between launches, and pause/resume state changes only after the backend confirms them.
- Viewer lifecycle: PDF workers and native audio/video elements are stopped when leaving, clearing or rebuilding a preview. Late media responses are ignored after navigation. PDF text search is capped at a 16 MiB in-memory index and oversized pages are refused before canvas allocation. Two clients now rejects stale navigation, search and file-preview responses, and registers its outside-click menu handler only once per host.
- PDF and Office controls are localized in Russian and English. Office Markdown is rendered as safe document structure (headings, paragraphs, lists, tables and code blocks) rather than raw preformatted text; very large rendered documents are capped. Document controls and Two clients use a narrower-window layout. High-contrast theme is restored on startup; the Tools badges and planned-items note no longer mislabel temporary round-trip work or promise commands for unimplemented editors.
- 3D viewer: Flat Shading now applies to loaded glTF materials as well as the fallback mesh; replacing the light marker releases its geometry and materials instead of retaining GPU resources.
- `.pak` entry extraction now streams through a bounded disk spool instead of materializing each entry as a `Vec`; inner zlib decoding is validated in two bounded passes, including the legacy stored-zlib CRC exception. Nested zlib expansion now observes `max_inflated_size` and `max_ratio`. Extracted files use exclusively-created unique sibling temporary files. Regression tests cover streaming raw/decoded reads, legacy zlib CRC handling, nested ratio rejection, mid-pack cancellation, protected output paths, symlink destinations, exclusive Tools runs and cancelled extraction cleanup.

- PDF preview in the main Viewer: page navigation, direct page number, zoom (0.5×–3×) and text search across the document. Rendering is local through PDF.js; the original PDF is read-only. This is a document preview, not a PDF editor.
- Microsoft Office preview: DOC, XLS and PPT (legacy binary formats) plus DOCX, XLSX and PPTX are parsed in the Rust core through `undoc`. The UI shows the parser's structured Markdown/text output, document metadata, section count and embedded-resource count. It is not a pixel-perfect Office renderer; formulas are not recalculated and embedded resources are not rendered inline. Real-file coverage of legacy client documents still needs a representative fixture corpus.
- Standalone audio/video playback in the main Viewer reads both loose filesystem files and decoded entries inside supported `.pak` archives through the active virtual-file session. The 256 MiB limit is checked before allocating/decoding the media buffer; oversized inputs return a readable error instead of being fully loaded first. Formats recognised: MP3, WAV, OGG/OGA, Opus, FLAC, M4A, AAC, WMA; MP4/M4V, MOV, WebM, AVI and MKV. Codec support depends on the installed WebView runtime; game sound banks and the dedicated OGV/Theora viewer keep their existing paths. Source files and archive contents are read-only.
- Office parsing moved to Rust: source files are read-only, input is capped at 128 MiB and rendered output at 32 MiB before Tauri IPC. ODT/ODS/ODP retain their existing basic reader and are not part of the new Rust Office parser.
- Toolchain and dependency refresh: Rust 1.101.0; Node 26; Vite 8.4.6; flate2 1.2.0; rusty_mp3 1.8.1; Tauri 2.13.1 / tauri-build 2.8.1 / dialog plugin 2.9.0; undoc 0.40.0; PDF.js 6.5.438. Full resolved dependency inventory is generated in `THIRD-PARTY.md`.
- Versioning guard: include `adv-proc` in Cargo.lock version updates so every first-party crate moves together with the workspace version.

## 0.1.160

- Header buttons by client: Ships (shown when the client has vessels) and Maps (placeholder for the planned map viewer); both open the main view. Ships view also got pause, loop, textures on/off, reset all, save as OBJ and copy to the work folder.
- Ships view (layout A): the ship is picked in the toolbar (filter and list), the 3D scene keeps the full height; save buttons of all previews are one compact row; "Copy folder path" moved to the info panel; arrow-up in the tree scrolls the focused row into view.
- Vessel components keep every attach action (`Component.also`): sails and engines name a slot rig and the model in two actions, the second used to overwrite the first. `adv vessel` prints and `--json` lists them (`also`), the ship export places each.
- Composite ships, redone after the test of 0.1.160: the view is laid out like the other previews (the list of ships, the scene with the viewer switches, and the right panel with the composition and the scene settings). The composition is shown like a sound bank: the equipment items grouped by class, each a spoiler with its check box, a button "Only this" and its parts with slots and models; the right panel also holds the scene settings: paint job, animation (the clips of the glTF, none by default so the ship stays assembled), effects on/off, bones. Effect models (`Solo/FX/…`) are named `fx:` in the scene and the viewer draws them with additive light and without depth (they were opaque white); `ModelViewer.clipNames/playClip/setEffects`.
- Videos can be saved as AVI (uncompressed 24-bit pictures and 16-bit PCM sound, BT.601 colours; `adv_core::avi`, `Session::video_avi`): a button "Save as AVI" in the video preview, "All videos as AVI" in the folder view, `adv export-all --mode avi`. AVI holds at most 4 GiB, so a long video is refused with a message.
- Composite ships are a view in the main area (Ctrl+Shift+V), not a floating window: the list of ships on the left, the 3D viewer of the model preview with its switches (wireframe, Z up, flat shading, view from, reset, snapshot, copy snapshot, save glTF), the paint job list, the equipment check boxes with "Only this" and the parts below. The viewer does not play the clips of an assembled ship (a death clip flew the parts apart) and frames the box of the model after the matrices are updated (the camera went off along a diagonal). Particle effects are not shown.
- The snapshot buttons of the 3D pane sit with the save buttons; a button "Copy folder path" is added to the actions of a file.
- "Show all" is offered from the first page of every long list; the "show more" and "show all" buttons stand on a row of their own; the Preview/HEX/Information bar is lower.
- Folder export also writes every model as glTF or OBJ (modes `glb`, `obj`) and every video as stored (`video`) into a new folder with the sub-folders repeated (`Session::export_folder`, buttons in the folder view). The CLI equivalent for textures is `adv tex convert-all`; models and videos are exported from the window or with `adv extract`.
- A check box "Bones" in the model toolbar draws the skeleton of the glTF model (`ModelViewer.setBones`); a model without a skeleton says so.
- The dock: the waveform has a row of its own under the controls (it was squeezed into the row), with a check box "Waveform" that is remembered.
- Parts and textures: a texture of a part whose sharp level is too large or unreadable now falls back to the normal level instead of leaving the part bare; several quick changes load one model each and only the last is shown; a choice that cannot be built keeps the model on show (with its textures) and reports the error instead of dropping to the plain mesh.
- `adv export-all <folder> <path> --mode raw|png|dds|glb|obj|video -o DIR`: the same as the export buttons of the folder view, from the console.
- The information panel got a section "Details" with what the preview knows: picture size and format, vertices and triangles, bones, frames and length, streams, entries, lines (`web/src/infofacts.ts`); it was only the name, the kind and the path.
- The 3D stage keeps at least 42% of the window height when the parts panel is open (it was squeezed to a strip by the toolbar and the list of parts); the list of parts is lower and its selects are narrower.
- Sounds and the sound of videos that were opened are kept in memory (up to 256 MiB, oldest out first), so playing them again does not wait for the archive (`web/src/ramcache.ts`).

## 0.1.159

- Composite ships in the window: "Composite ships" (Ctrl+Shift+V, also in the command palette): a list of the vessels of the opened Cloud Pirates client, the equipment items of the chosen ship as check boxes grouped by class (a button "Only this" swaps one item for the others of its class, for example another hull variant), a list of paint jobs (the visual states of the parts) and the ship assembled in 3D from the choices (`web/src/shipspanel.ts`; desktop commands `vessel_list`, `vessel_json`, `vessel_glb`). The 3D view frames the box of the assembled model (`ModelViewer.playGlb(…, fit)`). The desktop commands were not compiled in the build environment.
- `adv vessel --glb FILE` (the assembled ship as one binary glTF), `--item ITEM` (repeatable: assemble only these equipment items), `--paint STATE`, `--export DIR` (glTF, `manifest.json`, `import_ship.py` for Blender, `sounds/`, `fx/`), `--overwrite` (`adv_session::ship_export`, `Session::ship_assemble`). The export and the Blender script come from the work of another assistant on top of 0.1.158; a weapon attached to the root is added once per mount point of the hull, the parts hang under the slot bones of the hull.
- Scene builder (`adv_core::scene`): the skin reference and the closing brace of a node were written without a separator in two cases, which made the JSON of a scene with a skeleton invalid; fixed, the document is checked before it is written, a test parses it.
- Robustness: `adv geom uv` skips edges with coordinates far outside the picture and draws at most 200 000 000 pixels (a mesh with wild UVs could stall it); `adv watch --timeout` of any size no longer overflows the clock; `adv audio wave --rows` is capped at 200. A property test (`crates/core/tests/stress.rs`, 400 cases per parser, `PROPTEST_CASES` raises it) feeds random and damaged bytes to the archive, texture, geometry, database, sound and other parsers: 40 000 cases per parser found no panic.

## 0.1.158

- Cloud Pirates (1.1.4.11, 1.1.5.32, 1.1.7.7, 1.2.3.0) is a family of its own (`Family::CloudPirates`; the three database signatures are registered, one of them was listed as editor tools). Its `Geometry` record is 388 bytes with the node table at +184 and the elements at +220; `ModelElement` is 112 bytes with 16-byte `Lod` entries, the diffuse texture at +36, the material record at +44 and the material name at +68. The material records `SoloShipsCommonMaterialParams` (124 bytes) and `CommonMaterialParams` (76 bytes) are read (`adv_core::material::parse_material_params_cp`): bump, effect mask, environment reflection and specular, damage, damage mask, colour mask and shininess. `adv bind-coverage` for these clients: 1408 geometries / 4060 elements / 96.5 % (1.2.3.0), 1489 / 4193 / 96.6 % (1.1.4.11), 1770 / 4879 / 97.1 % (1.1.5.32), 1772 / 4886 / 98.1 % (1.1.7.7).
- Resource database as an object graph (`adv_core::dbgraph`): the fixes of a 32-bit database (tags 0 to 5, the NULL block, strings and arrays; the two type tags are 2 and 3, or 6 and 7 in some databases of the same client, read alike) read as pointers so that records that point at records can be walked: `Graph::find`, `obj`, `array`, `text`, `struct_name`, `extent`.
- `adv vessel <client-folder> [name] [--json]`: a ship of Cloud Pirates as its database assembles it: the equipment items (`VesselItem` with its class), their parts (`VesselComponent`), the slot of the parent model a part attaches to, the geometry of a part with its clips and mount points (name, position, rotation), the paint jobs (visual states and the `GeometryPreset` each one selects, with the textures per element), the effects its actions attach and the sounds it plays (FMOD event, project, `.bev`, banks, the slot) (`adv_core::vessel`, `adv_session::vessel`). 132 vessels in 1.1.4.11, 137 in 1.1.5.32, 152 in 1.1.7.7, 129 in 1.2.3.0; every vessel of the four clients reads without an error. The record layouts differ between the clients (`DefaultEquipment` at +80 in 1.1.4.11 and 1.2.3.0, at +96 in 1.1.5.32 and 1.1.7.7; the type tags 2 and 3 stored as 6 and 7 in some databases), so the reader finds the equipment by its type and reads both spellings of the tags.
- FMOD projects of format 0x00450000 (`.bev` of Cloud Pirates): the wave banks at the head of `LGCY` and the sound definitions with their wave paths, wave index and length (`adv bev` lists them; the index and length were checked against the streams of `ASS_Cannons.bsb`). `adv bev <FILE> --event <Group/Event>` names the definitions an event plays; the link from an event to its definitions is not decoded, so they are matched by name (distance 0 is the same name).
- `.(ParticleAnimation).bin` of Cloud Pirates (`adv_core::particles`): the cached particle tracks of an effect — emitters, particles and their five key channels — sampled per frame; `adv fx info <FILE> [--json]`. A composite glTF scene builder (`adv_core::scene`) puts parts under the bones of a hull and merges the clips of several models into one animation; the ship export built on it is the next step.
- Added (coverage): the version-id registry finishes the 32-bit coverage map — every measured build now reads at 98–100 %. The 2.0 id (`9CB2D0F2D5BE0A54`) moves from Client11 to the Client30 family: under the 112-byte element size 9 630 of its 9 995 `Geometry` records failed the element-array plausibility check (the "365 geometries / 99.2 %" of the old reports), and the reader now names the offending `bytes`/`elem` values in that error, which is what exposed it. 2.0.6.42/.65: 9 995 geometries / 66 995 elements / 99.7 %. New 32-bit ids read from the clients, all matching the Client11 record (verified on the pointer-fix offsets of `Aidenus.(Geometry)`): 1.0.00 `24205A780B458ABD`, 1.0.02 `C44EFE15657AACC3`, 1.0.03 `B034DC96B621D943` (shared by 1.0.03.19 and 1.0.03.26.2), 1.1.00 `74332D63CD4AF27D`. Coverage after: 1.0.00.0 — 3 867 / 99.8 %, 1.0.02.8 — 3 967 / 99.8 %, 1.0.03.x — 4 020 / 99.8 %, 1.1.00.3 — 5 185 / 99.8 %.

## 0.1.157

- Database search, CLI first: `adv db grep` finds text in the data image of a database and names the record (resource and struct type) each hit lies in (`adv_core::dbgrep`; text only, the record layouts are not decoded), `adv db summary` counts resources per struct type, `adv db list --struct NAME` keeps one type.
- Bookmarks of files and folders can carry a note (menu "Note on this bookmark…", shown in the bookmark list; kept in the browser storage of the app, at most 200 characters).
- Thumbnails: finished tiles of textures and models are kept in memory (up to 400, small ones only), so a folder seen before shows its pictures at once (`web/src/thumbcache.ts`).

## 0.1.156

- Textures: `adv tex convert --channel rgb|r|g|b|a` (PNG: opaque colour or one channel as grey); the picture view got an atlas grid (columns and rows boxes draw a grid over the picture, also with a channel chosen). The channel selector, mip levels (`--mip`) and backgrounds were there already.
- Models: `adv geom uv` draws the UV unwrap as a PNG (`adv_core::uvmap`). The wireframe switch was there already (the backlog row was out of date).
- Sound: `adv audio wave` (shape as text or JSON peaks, level, clipped samples; `adv_core::wavepeaks`) and a waveform in the player dock (click jumps to the place; `web/src/wavepeaks.ts`).

## 0.1.155

- GUI on top of `adv proc`: the window "Process memory" (Ctrl+Shift+M, also in the command palette): a filtered list of processes, then buttons Modules, Regions, Threads, Stack, Strings (with a text filter), Hex (address and size) and Dump to the work folder (all readable memory or one module, optionally as a minidump). Every button runs the matching `adv proc ...` command through the console engine, so the window can do nothing the command line cannot, and nothing is written into a process. When the system has no process reader the window shows the reason. No new desktop command (`web/src/procpanel.ts`, tests).
- `adv deps <FOLDER> <TEXTURE> --reverse [--under PATH] [--limit N]`: the models and parts that use a texture (`Session::texture_users`; text or json).
- `adv query` limits for models: `--min-vertices`, `--max-vertices`, `--min-triangles`, `--max-triangles` (counts shown in the output and in json); the "Find by properties" window got the vertex limits (desktop `query_files` takes `min_vertices`/`max_vertices`; the desktop code is not compiled in the sandbox).
- `adv watch <FOLDER> [--interval S] [--count N] [--timeout S] [--verify]`: reports added, changed and removed files, and with `--verify` reads every entry of an added or changed `.pak`; always ends by count or timeout.

## 0.1.153

- CLI first, read-only: `adv proc list | modules | regions | threads | read | dump | strings | stack` looks at the memory of a running process (the game client) to analyse data formats. New crate `adv-proc` (`crates/proc`): a process is opened for query and read only; nothing is written into it, injected, debugged or suspended. `dump` copies a module, an address range or all readable memory as raw bytes or as a minidump (system information, module list, memory ranges) for WinDbg, IDA, x64dbg or Ghidra; `strings` finds ASCII and UTF-16 text; `stack` lists the stack values that point into module code as `module+offset` (a scan, not an exact unwind). Nothing replaces an existing file without `--overwrite`; `--limit-mib` caps a copy.
- Windows part: `crates/proc/src/windows.rs` (the only file of the project with `unsafe`; the crate has `unsafe_code = "deny"` and the rest of the workspace still `forbid`): tool-help snapshots, `VirtualQueryEx`, `ReadProcessMemory`, stack limits from the thread environment block. New dependency `windows-sys` 0.101.0 (2026-11-30, MIT OR Apache-2.0), only for Windows targets. The Windows part was type-checked and linted on Linux, it has not been run on Windows. Linux part (through `/proc`, also for a Wine process) is tested against a child process.
- `docs/BACKLOG.md`: the process trace row is done for the CLI; the hex viewer button stays.

## 0.1.152

- CLI: `adv batch <PLAN.json> [--keep-going] [--dry-run]` runs many commands from one plan (variables `${NAME}`, stops at the first failing step); the console of the app runs it like any command (`crates/cli/src/batch.rs`, tests).
- `docs/BACKLOG.md`: the asset diff row is closed: `adv diff` / the Tools panel list added, removed and changed files, and the tree of differences of the "Two clients" tab opens the picked file in both columns (A and B), which is the before/after preview. New row: process trace for the HEX subsystem (needs the owner's decision, see below).

## 0.1.151

- CLI first: `adv query <FOLDER> [--under PATH] [--kind K] [--name GLOB] [--min-size N] [--max-size N] [--min-width N] [--max-width N] [--min-height N] [--max-height N] [--limit N] [--format text|json]` finds files by kind, name, size and texture size, also inside archives (`adv_session::query`, tests). Not possible yet: model vertex counts (the model preview does not report them).
- GUI on top: "Find by properties" (Ctrl+Shift+F) with the same limits; the search starts in the folder last chosen for search; a hit opens the file (desktop command `query_files`, not compiled in the build sandbox).
- Command palette (Ctrl+Shift+P): every action with its keys, narrowed by typing words or a key, Enter runs it; the keys are remappable like the others.
- The "Information" button has the size of the Preview and HEX buttons (it was missing from their style).
- Stack: the command-line parser is built on a thread with a 16 MiB stack, and the bodies of `query`, `deps` and `tex convert-all` are functions of their own. A test thread (2 MiB) was close to overflowing in the debug build (`manifest` test overflowed once `query` was added); now the CLI tests also pass with a 1 MiB test stack except `manifest`.
- `docs/BACKLOG.md`: the stale FSB5 template row is removed (the template exists since 0.1.146).

## 0.1.150

- Fix: `adv tex convert-all` called the command dispatcher once per texture; the dispatcher has a very large stack frame, so the second entry overflowed the stack of the CI runners (test `tex_all`, Windows and Ubuntu). The conversion of one texture is now a function of its own (`tex_convert`) used by both `tex convert` and `tex convert-all`; the test runs the real binary (big stack) like the other new tests.

## 0.1.149

- CLI first: `adv deps <FOLDER> <MODEL> [--format text|json|dot]` lists the parts of a model and the textures each uses (diffuse, bump, effect mask, environment reflection and specular) with the file found in the archives; exit 1 when a texture is not found. Code: `adv_session::deps` (`Session::model_deps`, formatters with a test).
- GUI on top: the info panel and the Information tab of a model have a "Links" section with the same list; a texture is a link that opens it, a missing one is marked (desktop command `model_deps`, not compiled in the build sandbox).
- Not done: the other direction (which models use a texture) and animations, which the data does not link; they stay in `docs/BACKLOG.md`.

## 0.1.148

- One work folder for the app, the console and `adv`: the app reads and writes the file `adv-work.txt` next to the program (new desktop commands `work_dir_get`, `work_dir_set`, core `adv_cli::set_saved_work_dir`). A folder saved by `adv work set` or `ADV_WORK_DIR` wins; a folder chosen earlier in Settings is written to the file when it has none.
- Info panel: the actions (save, copy to work folder, export) moved into a row above the preview; the panel keeps the title and the collapsible sections, so it is never an empty column.
- Folder export in the app also offers "All textures as DDS (with sub-folders)" (all levels, size from the database when known): `adv_core::preview::texture_dds`, `Session::texture_dds`, `export_folder` mode `dds`.
- `docs/ROADMAP.md` (M3) and the sound ADR line name OGG export.
- Not done: check of the OGG output against another player.

## 0.1.147

- Info panel (A): the right panel now has collapsible sections (File, Place, Size and checksums); the open state of each is remembered, and checksums are read only when that section is opened (same data as `adv hex sum`). New facts are added by adding a section in `web/src/infosections.ts`.
- Information tab (C): a third button next to Preview and HEX shows the same sections as a form over the preview (the preview below keeps its state).
- Folder export in the app: the folder view has "Export folder with sub-folders" (files as stored, also inside archives) and "All textures as PNG (with sub-folders)". Files go to a new folder `<name>_raw` / `<name>_png` in the work folder (or a picked one); nothing is replaced. The same work on the command line: `adv extract` with `--filter` for files as stored and `adv tex convert-all` for pictures and DDS.
- Session: `Session::export_folder` (tests), desktop command `export_folder` (not compiled in the build sandbox).
- Not done: check of the OGG output against another player (no Vorbis bank was at hand).

## 0.1.146

- Work folder (0.1.141 test report): Settings has a "Work folder" (a path, Choose, Clear; stored per user). Every "Save ... as" dialog, the HEX editor's "Save copy" and the carved pieces open in it, and the info panel got "Copy to work folder" (`Session::copy_out`, command `copy_to_folder`: the file as stored, a numbered name `Name_2.ext` when it exists, never replaced).
- Sound banks: "Save all streams as WAV" and "... as MP3" write one file per stream into a new folder `<bank>_wav` / `<bank>_mp3` inside the work folder (or a folder you pick); the bank is parsed once; stream names are made safe for Windows and Linux, taken names get `_2`, `_3`; a stream that cannot be converted is reported while the others are still written (`Session::export_bank`, command `export_bank`).
- `.loc` files: "Save as CSV" (`id,key,text`, quoted, with a BOM for Excel); `export_text` accepts `csv`.
- CLI first: new `adv work [show|set|default|clear]` keeps a work folder for the command line and the console (`ADV_WORK_DIR`, else the path in `adv-work.txt` next to the program, else `adv-output` next to it). `adv audio export` and `adv tex convert-all` write there when `-o` is missing.
- New `adv tex convert-all <FOLDER>`: every `*(Texture).bin` to PNG or DDS, sub-folders repeated, failures reported and skipped.
- Ogg output: `adv audio export --format ogg` and the "Save all streams as OGG" button put the original Vorbis packets of FSB5 banks into an Ogg container (`oggwrite.rs`, no re-encoding). Not yet compared with another player.
- FSB5 header template `fsb5` and the header table in `docs/formats/vorbis-fsb.md`. The other CLI pieces already existed: `adv fs cp` (copy), `adv extract --raw` (entry as stored), `adv loc dump --format csv --bom`.
- Not done: the right info panel layout (waits for the owner; mockups in the delivery notes), buttons in the app for `convert-all` and whole-archive-folder export (`docs/BACKLOG.md` C).

## 0.1.145

- HEX editor (0.1.144 backlog): a copy may now **insert and delete** bytes as well as replace them. The "Edit" tab got "Insert before selection" (appends when nothing is selected) and "Delete selection"; the table shows the edited file (a piece table, `previews/hex-pieces.ts`; the original is read in windows and never copied), new bytes are coloured, and every change is listed and can be taken back. Each change uses the offsets the earlier ones left. Rust: `hexedit::Op`, `write_ops` (replace-only lists still take the in-place path), `result_size`, `parse_delete`, `Session::save_ops`; Tauri command `hex_save_ops`; CLI `adv hex patch FILE [--set OFFSET=HEX]... [--insert OFFSET=HEX]... [--delete OFFSET:COUNT]...` (all deletes, then all inserts, then all sets). The rule "an edit never changes the size" is gone from the docs.
- HEX templates: 12 more built in, each tied to its `docs/formats` page and suggested by magic bytes, inflated content or value ranges: `pak-zip-entry` (ZIP local header of a `.pak`), `loc-32`, `loc-64-current`, `loc-64-older`, `texture-list-tdb2`, `fsb4`, `bev-fev1`, `pack-db-bits32`, `pack-db-v2` and, without a match rule (Map tab library only), `collision-mesh`, `common-material`, `skeletal-animation-record`, `terrain-dump`. `_coverage.json` now gives the reason for every page that has no template.
- Console: Tab after `--entry`, `--entry-a`, `--entry-b` completes the entry names of the `.pak` or `.zip` named earlier in the line (`complete_entry`).
- Tree: folders that were open are opened again after a restart (per opened root, at most 300; opening them does not move the search scope).
- HEX compare: the side-by-side panel now also appears for two files of the open folder (bookmarks and the tree menu), not only in "Two clients".
- Docs: `scripts/ci/deps-table.mjs --check` fails when a direct dependency has no row in `docs/DEPENDENCIES.md` (rows added for `sha2`, `md-5`, `regex`, `jsdom`, `playwright`); `STATUS.md` states the FSB5 mode coverage as the scan found it; the Tools tab note says the listed commands already work in the console.

## 0.1.144

- Console (0.1.143 test report): the shell words `ls` / `dir`, `cd`, `pwd`, `mkdir` / `md`, `mv` / `move` / `ren` / `rename`, `cp` / `copy` work on Windows and Linux (`/y`, `-f` = `--overwrite`; bare names are taken from the `cd` folder). They run the new `adv fs ls|mkdir|mv|cp` (never deletes, never replaces without `--overwrite`; documented in `docs/CLI.md`); `ls ?`, Tab and the hint line explain them.
- Keys (0.1.143 test report): the help row is named "Keyboard shortcuts (this window)" (F1, ?); new remappable action "Open the settings" (default Ctrl+,).
- HEX marks: eight colours per mark; marks are stored by path **and size** (`path#size`; an older entry saved by path alone is still read) and exported as version 2.
- HEX Map: every template field has its own colour in the grid and in the field list.
- HEX Analysis: "Find embedded files" lists files found by signature (`Session::hex_carve`, first 16 MiB, commands `hex_carve`) with jump and "Save piece..." (`hex_save_range`, new file only through the save dialog, never over the original; `write_slice`).
- Not yet: insert/delete in the editor, templates for the other format pages (`docs/BACKLOG.md` D).

## 0.1.143

- Docs: the HEX mini-sprint is finished and `docs/SPRINT-HEX.md` is removed. Its leftovers (mark colours and size keys, field colours, more templates, a carve button in the Analysis tab, insert and delete in the editor) moved to `docs/BACKLOG.md`, section D; its rules (the interface never computes what `hexlab` computes, every command in `CLI.md` and the console help, bounded reads, thin Tauri commands) moved to `docs/HEX-VIEWER.md`.

## 0.1.142

- HEX editing of a copy (stage 8): the "Edit" tab replaces the selected bytes with typed hexadecimal bytes, lists the changes, undoes them (the grid shows the edited bytes and marks them) and "Save copy..." writes `Name_chg.ext` where the save dialog says. The original is never opened for writing; an edit never changes the size; the copy is written under a temporary name and renamed; the original path is refused as a destination. Rust: `adv_session::hexedit` (`write_copy`, `Session::save_copy`, `parse_set`, `copy_name`), Tauri command `hex_save_copy`. CLI: `adv hex patch FILE --set OFFSET=HEX [-o COPY] [--entry NAME] [--overwrite]`.
- Folder compare by checksums (stage 9): `adv diff --sums A B [--all-files]` (size first, then SHA-256; `adv_session::manifest::compare_folders`) and the button "Compare packs by checksum" in the compare window (`adv_session::compare::sums_diff`, command `compare_sums`, up to 4 GiB hashed per click).
- Layout (0.1.141 test report): the hotkey rows of Settings show the action and its keys on one line and the buttons on the next; one scroll bar style everywhere (visible track and thumb, no arrow buttons, no white square where two bars meet); the HEX side tabs wrap to several rows and carry their name as a tooltip; the sound bank buttons are no longer cut ("Save WAV...", "Save MP3...") and carry a tooltip; the Map tab list is called "Templates" with the long name as its tooltip.
- `docs/BACKLOG.md`: work folder, per-type export and the info panel (owner's notes).

## 0.1.141

- Layout (from the 0.1.140 test report): the Bitmap tab puts each control name above its control so nothing is cut at the panel width, has an "Expand" button that opens a big window (zoom 1x/2x/4x/8x or fit to the window), and the picture's scroll area is shorter. Scroll bars of dialogs, the side panels and the byte grid have no arrow buttons and keep a margin from the rounded corners. The Map tab and the other side panels no longer scroll sideways (selects, text areas and buttons shrink to the panel).
- Templates: every `crates/session/templates/*.json` is registered by `build.rs`; no list to edit. A template may carry `"doc"` (its page in `docs/formats`) and `"match"` rules: `names`, `magic` (+`offset`), `inflated`, `fit` (the template covers the data exactly) and `check` (field value ranges). `hextemplate::suggest` returns the templates that fit a resource; the Map tab shows them as buttons ("Fits this file"), and `adv hex template` without `-t` and `--builtin` uses the best one. The test `built_in_templates_cover_the_format_docs` fails when a page in `docs/formats` has neither a template nor a line in `templates/_coverage.json`.
- HEX compare: the compare window of "Two clients" shows two binary files side by side in the HEX grid with the differing bytes coloured, and first/previous/next difference buttons. The differing runs are found in Rust (`adv_session::compare::hex_diff`, command `hex_diff`): reads in 64 KiB windows, up to 16 MiB per call, runs merged across windows, the length difference counted as a last run.

## 0.1.140

- HEX workbench: "Bitmap" tab draws the bytes of the page on screen as a picture (grayscale, RGB, BGR, RGBA, BGRA; width up to 4096 px, bytes to skip, zoom 1x/2x/4x, at most 4 Mi pixels). It follows page changes; nothing is read beyond the page already loaded.

## 0.1.139

- Fixed (0.1.138 CI, Windows): every `adv` command, even `--version`, died with a stack overflow of the main thread (1 MiB on Windows) in the debug test build. The binary now runs the command line on a worker thread with a 32 MiB stack.
- HEX search: "Regular expression (bytes)" mode with an ignore-case switch (`regex` 1.13.2, byte mode, linear time, compiled size capped at 1 MiB); a page examines up to 64 MiB in 1 MiB steps, matches are listed with their length. Tauri command `search_regex`.
- CLI: `adv hex find --regex [-i]`; new `adv hex carve` cuts files found by signature out of a window (PNG, ZIP, RIFF by their own length, JPEG at the first `FFD9`, others up to the next signature or `--piece-max`), lists without `-o`, writes `NNNN_OFFSET.ext` with `-o DIR`. `adv_core::hexsearch`.
- Data templates: built-in templates for documented formats (`blobs`, `geometry`, `texture`, `game-version`, `example`; `crates/session/templates`), a "Templates of known formats" list in the Map tab and `adv hex template --builtin NAME`. A zlib resource is laid out after inflating (the Map tab then draws nothing in the grid, because the offsets are inside the inflated data). Template language: `"count": "rest"` and `"peek": true`.
- `regex` is a new direct dependency of `adv-core` and `adv-session` (it was already in the lock file through Tauri).

## 0.1.138

- HEX data templates (sprint stage 4): a JSON template of named fields (`u8`..`u64`, `i8`..`i64`, `f32`, `f64`, `bytes`, `string`, counted `array`, `struct`, lengths, counts and offsets taken from earlier fields, little or big endian) is laid over the start of a resource by `adv_session::hextemplate` (limits: 4000 fields, 8 levels, first 4 MiB).
- HEX: new "Map" tab: paste or edit a template (an example is one button away), Apply lists the fields with offset, size and value, a click jumps to the field, the fields are drawn in the grid together with the marks; the template text is remembered per file. Tauri command `hex_template`.
- CLI: `adv hex template <FILE> -t TEMPLATE.json [--json]` (the same code; exit 1 when the data ends before the template does).

## 0.1.137

- Fixed (0.1.136): the desktop build failed because `HexRangeDto` lacked `Debug` and `PartialEq`.
- HEX analysis, "Structure": for a resource stored as zlib, or already inflated, that is an Allods geometry (vertex, index and skeleton blocks) or a texture container (mip chunks), the blocks of the inflated data are listed with the prefix "Inflated:" or "Chunks:". Their offsets are inside the inflated data, not the stored bytes. `adv_core::hexstruct::allods_markers`.
- HEX: new "Sums" tab: MD5, SHA-256, CRC-32 and Adler-32 of the whole file, the selection or the page (a loose file is streamed), a copy button per sum and a field for a published sum that says which sum it matches.
- Compare window: a "Checksums of both files" button shows the four sums of both files and whether they are byte for byte the same.
- Tools, diagnostics: an optional checksum manifest field (the same check as `adv doctor --manifest`).
- HEX "Marks" tab (sprint stage 3): name and comment on the selected byte range, shown in the grid, listed per file, kept in the interface storage on this computer, exported and imported as JSON text.
- New `docs/BACKLOG.md` keeps the ideas that are not in a sprint.

## 0.1.136

- Fixed (0.1.131 regression): small `.bin` resources inside paks (textures, models, `GameCenterInfo.bin`, `DataPacksInfo.bin`) opened as "Binary file" because the quick answer for large unknown files also caught them. It now applies only above 8 MiB, and never to the two `Version.pak` files.
- Every file opens in Preview first, binary ones included; HEX opens only on request.
- SVG: Source and Picture really switch between the picture and the source text (a CSS rule kept the hidden picture visible), and Ctrl + wheel zooms and drags the picture.
- HEX analysis: new "Structure" list read from the header (PE headers and sections, ICO/CUR directory and images, PNG and RIFF chunks, BMP, DDS, zlib), each entry jumps to its offset. New module `adv_core::hexstruct`.
- Backend for checksums of a window (`Session::hex_sums`, Tauri command `hex_sums`); the panel itself follows.

## 0.1.135

- Fixed (CI): clippy `chunks_exact_to_as_chunks` in `hexlab` (newer Rust); the header words use `as_chunks`.
- Fixed (HEX): in "Viewer only" mode the HEX workspace was an empty pane, because the rule that hides everything but pictures in that mode also hid it (this was the cause of "the HEX button does nothing" on 0.1.132). The rule now keeps the workspace; `scripts/ci/zen-rule.test.mjs` guards it.
- Fixed (HEX layout): the side tabs shrink to fit instead of being cut off ("Analysis"); Preview and HEX have the same width; buttons, selects and fields of the toolbar have the same height.
- Changed (HEX, Analysis): the header is recognised in more detail: PE executables (EXE/DLL, CPU), RIFF subtypes (WAV, WebP, AVI), icons and cursors with the image count, BMP, TIFF, MP3, FLAC, Matroska, MP4, RAR, Zstandard, BZip2, XML, SVG, HTML, scripts, plain text and the Allods `.bsb` wrapper (size prefix + FSB5). A JPEG start inside other data is reported only when a real first segment follows (audio data no longer shows "JPEG image"). Short chance strings of binary data (audio read as UTF-16) are dropped.
- Added (HEX, Analysis): "What the viewer recognised": the kind the viewer assigns and, parsed with its own readers, the facts of an Allods model (vertices, triangles, stride, skeleton block), texture (DDS size, mip levels and format, or the `.bin` container), skeletal animation (frames, fps, tracks), FMOD sound bank (streams, version, first stream) and resource database. Resources over 16 MiB are judged by name and first bytes only.
- Added (text previews): a find field above every text (text files, `game.version`, the source of an SVG): matches are highlighted, Enter / Shift+Enter step through them, Escape clears. Ctrl+F goes to this field while a text is on screen, otherwise to the file search as before.
- Added (CLI): `adv manifest create <DIR> -o FILE` and `adv manifest check <DIR> FILE` (size and SHA-256 of every file; exit 1 on a difference); `adv doctor --manifest FILE` adds a `manifest` check; `adv hex sum --compare OTHER` compares all checksums of two files. A loose file is always streamed.
- Plan: SPRINT-HEX.md (removed in 0.1.143) stage 2 is Partial (CLI and diagnostics done; the checksums panel in HEX and the checksums in the compare window follow).
- Not verified: `adv-desktop` (cannot be built in the development environment), the look and the Ctrl+F in the real window. Checked in Chromium: the workspace in viewer-only mode, the side tabs and the toolbar.

## 0.1.134

- Changed (HEX, Analysis tab): the analysis (signature, entropy, byte classes, entropy per KiB, strings, markers inside the sample, header words, frequent bytes) is now computed only in Rust (`adv_core::hexlab::analyze`, `Session::analyze_binary`, Tauri command `hex_analysis`); the interface only draws the result. The TypeScript copy of the analysis was removed. The interface still computes, for drawing, the colour class of a byte and the inspector values of the selected bytes.
- Added (plan): SPRINT-HEX.md (removed in 0.1.143, its leftovers are in BACKLOG.md), the mini-sprint of nine stages (checksums in the interface and the manifest, marks, templates, regular expressions and carving, byte bitmap, HEX compare, editing a copy, folder compare by checksums).
- Not verified: the `hex_analysis` command in `adv-desktop` (it cannot be built in the development environment; the code it calls has tests).

## 0.1.133

- Added (CLI): `adv hex` works on bytes of a loose file or an archive entry (`--entry`, `--offset`, `--length`): `dump`, `find` (hex with `??` wildcards or text in ASCII/UTF-8/UTF-16), `strings`, `entropy`, `histogram`, `sigs`, `inspect`, `sum` (CRC-32, Adler-32, MD5, SHA-256; a loose file is streamed in 1 MiB pieces, so whole packs and client files of any size can be checked), `extract`, `diff`. `--json` output has `"schema": 1`. The analysis lives in `adv-core` (`hexlab`), documented in docs/CLI.md and listed in the console help.
- Changed (HEX workspace): rebuilt. One toolbar row (page navigation, page size, offset, bytes per row 8/16/24/32, colours, copy as hex/text/C array/dump, reload); the offset column sits next to the bytes; bytes are coloured by class (zero, whitespace, printable, control, high); mouse and keyboard selection of a range (Shift+arrows, Ctrl+A, Ctrl+C); side tabs Inspector (little- and big-endian side by side), Search and Analysis (byte classes, entropy per KiB with jump, signatures, strings). Rows are still drawn only while visible; one read is at most 64 KiB; the Analysis tab reads its 64 KiB only when opened.
- Changed (preview switch): "Preview | HEX" instead of the single HEX button. If the workspace cannot start or a read fails, the error is shown in the pane with a Retry button instead of an empty area.
- Added (keys): the action "Switch between the preview and the HEX view", default `H`, remappable in the settings.
- Added (dependencies): `sha2` 0.11.3 (published 2026-11-30) and `md-5` 0.11.0 (published 2026-03-27), both MIT OR Apache-2.0, used only by `adv hex sum`.
- Not verified: the desktop build (`adv-desktop`) and the look in the real window; the HEX button report on 0.1.132 could not be reproduced here.

## 0.1.132

- Added (keys): the keys of 14 actions (search, path box, open folder, quick open, Two clients, previous/next file, reload, play, mute, interface bigger/smaller/normal, help) can be changed in the settings ("Keyboard shortcuts"): Set (press the new keys), Add (up to three per action), Default, Reset all keys. A key that is reserved (arrows, Esc, F11, Alt+arrows, Enter, Tab, Backspace) or used by another action is refused with a message naming the action. The choice is kept in `adv.keys`.
- Changed (help window, F1): it lists the keys as they are now, built from the same table as the key handling; keys that cannot be changed are listed after them.
- Added (context menus): a right click, the Menu key or Shift+F10 opens a menu in the Overview tree, folder lists and tiles and the Two clients lists: open, copy path, save as…, bookmark and compare marks (Overview), "Show in the other client" (Two clients). Up/Down move in the menu, Esc closes it.
- Changed (header): the path box is shown on the Overview tab only; Ctrl+L from another tab goes back to Overview and focuses it.
- Added (Two clients): the roots, folders, chosen files, filters and views of both columns are kept for the next start; the clients are opened again, and a column whose folder is gone starts empty. (The active tab was already remembered.)
- Added (compare window): "previous / next difference" buttons and F3 / Shift+F3 step through the changed blocks of a text diff (wrapping around), show "Difference n of m", scroll to the block and load the next page of rows when it is not drawn yet.
- Fixed: expanding a heading (`<details>`) raised `TypeError ... 'lang'` because the translator was passed unbound (0.1.131).
- Tests: key combinations, remapping, clashes and damaged storage, the live help, remapped keys at work, the settings section, context menus (mouse and keyboard), the path box per tab, difference navigation (buttons, F3, paging), saved and restored state of Two clients.
- Not verified: the desktop shell (`adv-desktop`) is not built in the test environment; the look of the menus, the keys section and the highlighted difference in the real window; saving from the menu in the desktop app.

## 0.1.131

- Fixed: the overlay in the compare window: the two pictures share one cell and the second is stretched onto the first, so the same file from two clients lines up (before, the first one kept its own size and the second was fitted to the window).
- Fixed: the sound player: the seek bar is drawn by the page (play/pause, position, seek bar, volume) and always reaches the end when a sound has finished; the built-in bar of the web view stopped short of its thumb.
- Changed (lists): "Show all" is offered after two clicks on "Show more" (was three).
- Changed (settings): no HiDPI button (the screen size and density are not known to a page; the size is chosen by hand from the list, `Ctrl +/-` as before); the option "All rows" is short, its warning is in the hint.
- Fixed: dialogs no longer get scroll bars when they fit: at a zoom above 100% their size in viewport units was multiplied by the zoom (they now divide by it), and the sideways scroll bar is off.
- Added (Tools console): `?` as in a router CLI: pressing `?` explains what is typed (usage and examples of a command, or the commands that continue a part of one) and keeps the line; `<command> ?`, `help <command>` and `man <command>` do the same, `help`, `man` and `?` alone list all usages. Tab completes commands, the words of two-word commands, options (`--...`) and known paths (recent folders, the working folder, paths typed before) and, when nothing else fits, the folders and archives on disk (the completion of the path box).
- Added (Overview): an event bank (`.bev`) in the tree opens like a folder and lists its banks, categories, wave files and names.
- Changed (UI): every heading that opens and closes (the Tools sections, the console, the error log, notes) looks like a button with an arrow and says on hover whether a click shows or hides it.
- Tests: overlay layout (checked in Chromium on a 2000x1500 and a 1000x750 picture), dock seek bar at the end, help and completion tables, disk completion of the console, the parts of a `.bev` in the tree, the `?` and `man` keys of the console, tooltips of headings.
- Not verified: the desktop shell (`adv-desktop`) is not built in the test environment; the look of the dock, the buttons-headings and the dialogs at 200% in the real window.

## 0.1.130

- Changed (dependencies): `lzma-rust2` 0.26 → 0.27, `sevenz-rust2` 0.28 → 0.30, `rusty_mp3` 1.4.0 → 1.7.1 (exact pin kept); `cargo update` of the lock file (security and patch releases of the transitive crates); `three` and `@types/three` 0.187 → 0.188, `vite` 8.4.5, `i18next` 27.2.16. `npm audit`: 0 vulnerabilities. The "Components and licences" list and `docs/THIRD-PARTY.md` are regenerated (the About window showed old versions).
- Changed (Two clients tab): thumbnail tiles carry the same colours as list rows (differs, only here, only there); the active mini tab is bold gold text, its outline shows only on hover or keyboard focus.
- Changed: "Up" puts the focus on the folder or file that was just left (Overview and Two clients); from the file view of a column it returns to the hierarchy with the file marked.
- Added (Two clients tab): the file view of a column shows what the Overview shows for sound banks (list of streams with play and save), event banks (`.bev`), `.loc`, SVG and animations, videos (the player) and models (a still picture, no viewer controls); it reads from the column's own client.
- Added (Overview): a sound bank (`.fsb`, `.bsb`) in the tree opens like a folder: the twisty (or Right/Left arrow) shows its streams, a click on a stream plays it.
- Changed (Tools): the tool "Diagnostics" inside the section "Diagnostics" is now "Check a client folder"; the error log shows its entry count in the heading.
- Changed (Tools): the console is a terminal: a tall resizable area with the history above and the prompt line at its bottom, `cd` / `pwd` keep a working folder (shown in the prompt; relative paths in a command are taken from it; the folder is text only, the engine checks it when the command runs).
- Changed (settings): the interface size is a list (50% to 300%, the current size shown) with a "HiDPI / large screen" button that picks a size from the screen width; `Ctrl +/-` step through the same sizes.
- Added (lists): paging can be turned off ("All rows"); after three clicks on "Show more" a list also offers "Show all".
- Fixed: the Russian placeholder of the console lost the backslashes of the example path; the stored page size was read as 0 when nothing was stored (guarded now that 0 means "all").
- Tests: streams of a bank in the tree, working folder resolution, "show all" and unpaged lists, zoom list and HiDPI size, sound-bank peek, Up focus.
- Not verified: the desktop shell (`adv-desktop`) is not built in the test environment; window look (gold tab, tiles, terminal), the zoom list and the HiDPI size on a real 4K screen or projector, video/sound playback inside the Two clients tab.

## 0.1.129

- Added: the settings window (⚙ in the top bar, next to the key list): language, theme, interface size, rows per page in lists (100, 300, 1000, 3000; lists drawn afterwards use it), the buttons that forget remembered data, and the full reset. The "Settings" block of the Tools tab is gone.
- Changed (Two clients tab): the "Thumbnails" switch belongs to its own column (it switched both before); the switches of both columns, "Follow" and "Highlight differences" are remembered between runs; the active mini tab (Hierarchy/File) has a filled background, an outline and bold text.
- Changed: the key list (F1) no longer holds the "Reset settings" button; the reset is in the settings window.
- Fixed (Two clients tab): opening another folder or archive in a column drops the search results of the old one.
- Tests: separate thumbnails switches, the settings window.
- Not verified: the window on Windows.

## 0.1.128

- Added (A-6, sound): native decoding of FSB4 CELT streams with libcelt **0.6.1** — the codec of roughly a third of the sound of Allods 2.0 and 3.0 (about 6 600 streams). The port of the float build of libcelt-0.6.1 lives in `adv-core/src/celt/{mode061,decoder061,cwrs061,rangedec061}.rs`: runtime mode tables for 44100 Hz / 512-sample frames, the 0.6.1 range decoder (raw bits go through the arithmetic decoder, unlike the 0.11/opus one), Laplace energy decoding, `fits_in32` pulse tables with the recursive split and the dedicated `cwrsi2..5` small-band enumerations, stereo mid/side reconstruction with intensity steering, transient handling and the de-emphasis output stage. FSB4 framing facts are in `formats/fsb4.md`: one fixed-size packet per 512 samples (`data_len / frames`), each wrapped in an 8-byte FMOD header (`17 C3 0D F3` + LE `u32` payload length).
- Changed: `adv audio export` no longer needs `--vgmstream` for 2.0 and 3.0 banks; the flag stays as a fallback. `fsb4` streams with extradata `0x80000009` decode natively.
- Verified: all 37 streams of 2.0 `Chargen.bsb` (mono and stereo) and 90 streams of `Interface.bsb` decode to full length; against the vgmstream decode the waveform correlation is above 0.8 for every stream (most 0.96+, measured against a locally built vanilla libcelt 0.6.1). New tests: the mode tables of 44100/512, a forward/backward MDCT pairing check, and garbage packets decode without panics.
- Fixed: the `roundtrip` property test failed on a saved regression case (0.1.127 hotfix): the extra-field generator could pick id `0x6375` (Info-ZIP Unicode Comment) and `0x5455` (extended timestamp), which the `zip` crate validates strictly, so the generated archive did not open. The generator now skips zip64 (`0x0001`), both Unicode ids, the timestamp block and the already-excluded high range.
- Changed: `adv db info` prints a summary for 32-bit databases too (clients 1.x–11, Cloud Pirates: layout, named resources, data image size), and `load_db` falls back to raw bytes when a database file is stored already inflated (client 1.0.04.22 stores `Bin/pack.bin` without the zlib layer; found during the client campaign, 120 286 named resources read).
- Fixed (sound, client campaign): MPEG streams whose data begins with a leading non-MPEG prefix (a VBR/LAME header; found on 1.1.04.28 music banks, where the prefix grows per stream up to ~180 bytes) were reported as "other codec" and refused by `audio export`. The MPEG detector now finds the first frame within the first 256 bytes of the stream data (the two-frame check stays), so such streams decode like the rest. All 22 music streams of `SFX_Music.pak` and 31 streams of `SFX_AmbientsOutdoor.pak` (client 1.1.04.28) now decode.
- Added: `adv bind-coverage <client-folder>` — texture-binding coverage of a client: counts the model elements of the resource database whose diffuse texture file exists in the client's archives, prints the percentage and missing samples (32-bit database clients; 1.0/1.1/2.0 measured 99.2–99.9 % during the client campaign). The session exposes the same numbers as `Session::bind_coverage`.
- Added: research command `adv db dump-record <pack.bin> <name-substring> [--bytes N]` — dumps a database record by name substring: record head bytes and every pointer fix landing inside, with the resource names the values resolve to (built during the client campaign; used to confirm that 1.1/2.0 boss models carry their texture bindings in `VisualItem` chains, not in `Geometry.modelElements`).
- Changed (model export, client campaign): the textured GLB export carries the effect textures of model elements as the glTF emissive layer (`emissiveTexture` + `emissiveFactor`) — the `*FX` glow masks (e.g. `HadaganFemaleHairFX04`) now render on top of the diffuse in viewers, the way the game draws them. The parts panel of the model viewer has an "FX overlay" switch (on by default). The `CommonMaterialParams` record of the 1.1 family is decoded (`+36` envSpecular, `+44` envReflection, `+52` effectMask over the 24-byte object header); the 7.0 parser stays for the 7.0 family.
- Added (client campaign): a third element-layout family — clients 2.0–4.0.x grow the 1.1 `ModelElement` to 128 bytes (`linkedElements` list, `modelElements` still at +180). The version table now maps 2.0/3.0/4.0.02 to it and registers 5.0.02 (`6093DA9A3AD3AF36`). Texture-binding coverage after the fix: 4.0.2.42 — 14 754 geometries / 104 471 texture references, 99.8 % (was 0 readable).
- Fixed (textures): the sharp-texture lookup now also tries the `<X>.HiRes.pak` sidecars that clients 4.0–18.0 use for hi-res data (the old lookup knew only 7.0-style `X.h.pak`).
- Docs (2026-12-23 pass): STATUS, ROADMAP, ARCHITECTURE, CLI, SECURITY-AND-QUALITY, the interface guide and the notes in `docs/formats/` brought up to date; test counts re-counted; the Two clients tab and `adv diff` recorded; the formats notes lost build numbers and local paths and got a "Working on a client generation" table; `README.md` and `README.ru.md` no longer carry a version, status or milestones (they link STATUS, ROADMAP and CHANGELOG) and the install text lives only in `docs/guide/install*.md`; `TOOLS-STUDY.md` moved to `docs/reference/tools-study.md`, `CLIENTS.md` to `docs/archive/`; `scripts/ci/version.mjs check` now fails when README, README.ru, STATUS or ROADMAP mention the current version. No code changed.
- Not verified by ear (owner check welcome): the pitch-prediction frames of 3.0 banks and the stereo intensity of 2.0 `ClassSelect*` were compared numerically, not listened to.

- Added (coverage): a fourth record family, **Client50** — the `Geometry` head of client 5.0 drops one 8-byte field, so `modelElements` sits at +172 instead of +180 (read off the pointer-fix offsets of a real record: the 3.0-family fixes at 180/204/224 sit at 172/196/216; the 128-byte `ModelElement` entries are unchanged). `version.rs` maps 5.0.02 (`6093DA9A3AD3AF36`) to the new family; `adv bind-coverage` on 5.0.2.55 went from 0 to **18 042 geometries / 122 806 elements / 99.8 %**. Three more 32-bit version ids were read from the clients and registered as the Client30 family: 2.0.04 `30FBAB7BFB87798C`, 3.0.02 `945D9BAEBFC555E6`, 3.0.05 `142C33C48A1D1EB6`. Coverage after: 2.0.4.49 — 9 265 geometries / 99.7 %, 3.0.2.33 — 12 454 / 99.8 %, 3.0.5.36 — 13 349 / 99.8 %, 3.0.00.89 — 11 844 / 98.0 %. The only builds without readable geometries are now the earliest 1.0 (1.0.00.0–1.0.03.26.2).
- Docs: full pass over `formats/*` — every format note is rewritten facts-first: no dates and no research-log narrative, unclear things stay as plain open questions. `bin-db.md` restructured into the two database generations (32-bit Bits32 clients 1.0–11 vs 64-bit V2 clients 15.0+) with a side-by-side table (headers, chunk sets, metadata directories, name tables, fix entry sizes) and the per-build `Texture` object layouts; the 32-bit-era element families (Client11 112 B / Client30 128 B / V7_0 120 B) moved into `model-binding.md`. New knowledge base `formats/client-versions.md` — a per-build inventory of all 35 known client builds (19 folders): game.version strings, where `Bin/pack.bin` lives per generation (`Bin.pak` → `BaseLoc*.pak`/`System.0.pak` → `BaseLocall.pak`), DB sizes and version ids, sound census (ark/bank/stream per build), the hi-res pak history (none before 4.0; 7.0.0.73 EN ships without them, which is the 41.9 % coverage), the three geometry families with per-build coverage after the Client30 fix, and the regression sample sets in `adv-output/run-clients-2026-12/samples/`. Re-measured with 0.1.128: 3.0.0.39 opens with the Client30 family — 11 825 geometries / 99.8 % (the raw campaign reports predate the fix).

## 0.1.127

### Added/changed after the second review of the Two-clients tab
- Two clients tab: compact top (menus "Actions" and "Options"), columns on the full height, mini tabs Hierarchy/File per client, search per client (with "only in this folder", deeper search up to 20 000 hits).
- Comparison window: short title with two lines `A:` / `B:`, window 96vw x 92vh, text shown side by side (or as one list), unchanged lines folded, images side by side by default, zoom 25-400.
- Text compare uses a Myers line diff with no 2000-line cut; a notice is shown when the preview itself is cut.
- Text search: at least 3 characters, "search deeper" up to 20 000 hits, note that files over 2 MB are not searched.
- Batch export: no file limit, never drops files silently, continues after a failed file, renames case-insensitive name clashes, reports the result.
- Content check works in portions (offset).
- Not verified: `adv-desktop` commands (`search`/`search_text` `limit`, compare commands) were not compiled here; window rendering on Windows/Linux; timing on real clients.
- Report can be saved as a CSV file (new desktop command `save_text`, only `.csv`/`.txt`, absolute path); copying stays.
- Model thumbnails in the tile view of the columns (textures and models; folders and archives keep their icon).
- Content check follows files moved between `Name.pak` and `Name_N.pak` (grouped digests, real part chosen at read time).
- Tests: mini tabs, per-client search, menu closing, parts moved between archives.
- Not verified: `save_text` and the `adv-desktop` commands (not compiled here); model thumbnails need WebGL (not run in tests).
- Known failing: `adv-core` test `roundtrip::pack_replaces_entries_and_keeps_every_other_field` fails here with "Unicode extra field is too small" (zip 9.9.0, replays a saved proptest case); core was not changed in this build.

- Changed (paging everywhere): every list that grows with game data is now shown a page at a time (300 rows, then "Show more (N left)"): the tree, the folder view (list and tiles; thumbnails of a later page start when it is added), the streams of a sound bank, the columns of "Two clients", the tree of differences, the content check lists, the search results of "Two clients" and the report of "Compare two clients" in Tools. The name search asks for up to 5000 hits (was 300) and keeps its own pages of 200. The content check goes on in portions of 2000 files ("Check the next files"), the search of "Two clients" can go deeper in steps up to 20 000 hits per client, the tree of differences holds up to a million files (was 300 000). The rule is in `.claude/rules/web.md` and `paging-rule.test.ts` fails when one of the output points stops using `paging.ts`.
- Added: window tests of the "Two clients" tab and of a big folder against the in-memory backend (marks, ghost rows, filter, tree with pages, content check in portions, 1000-file folder).
- Not paged yet: the text search (300 hits), the model parts and texture lists (short), the line diff of the compare window (2000 lines at most), `batch export` (5000 files at most).

- Fixed: in "Two clients" the counts of a folder that contains split archives (`Name_N.pak`) were not joined, so such a folder could show false differences; they are joined now (regression test added).

- Changed: the "Two clients" tab no longer depends on the "Overview" tab: both columns have their own path box, folder/file buttons and Open, and their own sessions (`c` and `d` in the desktop shell; the main window keeps `a`). `compare_dir`, `compare_tree` and `compare_content` take the two session names. The tab's panels scroll when the window is small.

- Added ("Two clients" tab): parts `Name_N.pak` are compared as one archive (as in `adv diff`), so files moved into a `_1` part no longer show as removed; "Tree of differences" (every differing file of the shown folder or the whole client, folders with counts, ↗ shows the folder in both columns); "Check the contents" (reads the files that differ by size/checksum and tells really different bytes from archives that only store the same bytes differently, at most 3000 files); "Copy the report (CSV)"; a name search in both clients at once; a "Thumbnails" switch per column (pictures of textures, loaded when they scroll into view). Core: `adv_session::compare::{archive_base, diff_paths, content_diff}` + `Session::digest_with` (6 tests); desktop commands `compare_tree`, `compare_content`.
- Changed: the report is copied to the clipboard (a file save would need a new write command); model thumbnails are not made in the columns.
- Not verified: the three new desktop commands, the tree and tiles in a window, and the time of a whole-client tree (two real clients).

- Added: differences inside the "Two clients" tab. When both columns show the same folder (the "Follow" switch keeps them together), every name is marked: identical, differs (+added −removed ~changed files), only here, and names that exist in the other client only appear as dimmed rows. Each column has a filter (everything / only what differs / only in this client / only in the other / only identical) and a statistics line (counts of names and files). Core: `adv_session::compare` (`Session::digest`, `compare_dir`, 3 tests); desktop command `compare_dir`. Compared by size and the CRC32 an archive stores, loose files by size; parts `Name_N.pak` are not joined here (unlike `adv diff`).
- Not verified: `compare_dir` in `adv-desktop` and the marks in a window; the time of a root-level comparison of two real clients.

- Added: tab "Two clients" (Ctrl+B): client A (main window) and client B (opened in its own session) side by side; each column browses folders and packs and previews text/pictures; "Find A's file in B", "Find B's file in A", an optional "Follow" mode, and "Compare the chosen files" (text diff, overlay/difference for pictures, across clients).
- Changed: every session command of the desktop shell takes an optional `side` (`"b"` is the second client, anything else the first); sessions are kept per side. The first client behaves as before.
- Not verified: the desktop crate (`adv-desktop`) cannot be built in the sandbox, so the Rust change of `commands.rs` was only formatted, not compiled or run; the tab itself was not run in a window.

- Added: Tools tab, Archives section: "Compare two clients" panel (runs `adv diff`, shows changed archives, archives only in A/B, optional files inside, filter, copy report; folder pickers). Parser `parseDiff` covered by unit tests; window behaviour not verified.

### Added
- `adv diff <A> <B> [--paths] [--limit N]`: compares two client folders or two `.pak` files by the catalogues of their archives (path, size, stored CRC32; nothing is inflated). Reports archives only in A, only in B and the changed ones with `+`/`-`/`~` counts; `--paths` lists the files. Described in `docs/CLI.md`. In the app it can be run from the Tools tab console (`diff A B`).
- `adv diff` treats `Name.pak` with `Name_1.pak`, `Name_2.pak` ... as one archive (found on real clients 1.1.00.41 and 1.1.04.28, where the update moved thousands of files into `_1` parts and a per-file comparison reported them as removed); `--per-archive` gives the old per-file comparison.
- Core: `adv_core::pakdiff::diff_entries` (the comparison itself, with tests); the CLI only walks the folders and prints.

### Changed
- Pictures: zoom is on Ctrl + wheel again (the plain wheel scrolls); dragging still moves the picture. (0.1.126 had put zoom on the plain wheel.)
- Video: the plain `←` / `→` keys seek 10 seconds back / forward while a video is on show (not inside text fields; when the focus is on the file tree the arrows move in the tree, `←` goes up one folder).
- Tools tab: every path box has buttons that open the system file dialog (Folder..., File..., Save as... for a new archive), so paths no longer have to be typed.
- Every notice ("Copied: ...", "Saved: ...", cleared settings, batch export, copy picture) has a close button and hides itself after 8 seconds; the error banner has a close button too. A test fails when code writes into the notice box directly.
- `check-tracked` is skipped (with a message) instead of crashing when the folder is not a git repository, for example an unpacked archive.

### Tests
- `notice-rule`, path box buttons (web, 134 tests in total).
- `pakdiff` (3 tests in the core), `client_diff` (4 end-to-end tests of the CLI: two client folders, two single paks, `--limit`, identical input, a missing folder).

### Not verified
- `adv diff` was not run on the maintainer's real client folders (thousands of archives): the speed and the memory on them are unknown. It reads only the archive directories.
- The two-pane window for working in two clients at once is not written yet; it needs changes in `crates/desktop`, which cannot be compiled in the environment of the assistant.

## 0.1.126

### Added
- Pictures: Ctrl + wheel zooms around the pointer and a drag moves the picture.
- Compare two files: right-click a file, "Mark for comparison", then right-click another file, "Compare with ...". The mark keeps the content and the name of the source, so it survives opening another folder or another client version (one file can be marked at a time; the mark is lost when the app closes). Text and binary dumps get a line diff (added / removed lines, up to 2000 lines per side); two pictures get an overlay with a slider and a "show the difference" mode, or a side-by-side view with one zoom and linked scrolling. Other pairs say they cannot be compared.

### Tests
- `compare.test.ts`: line diff, long-text refusal, marked file, zoom steps and the wheel handler (web, 128 tests in total).

### Not verified
- Not run in the real window: the wheel / drag feel and the compare window (jsdom only). Binary files are compared by the hex dump the preview gives, not by all bytes.
- Dragging a folder or archive onto the window was already supported (since an earlier version); nothing changed there.

## 0.1.125

### Added
- `Ctrl+P` quick open: a window that searches every file, folder and pack name; Enter or a click opens the hit.
- `[` and `]` open the previous / next file of the current folder.
- Doctor: a plain-words note under a `warn`/`fail` check (vgmstream, packs, game version, folder) and a tooltip on the status word.
- Model view: "Copy picture" puts the current picture on the clipboard; the chosen "View from" side is remembered for the next model.
- Shift+click on a breadcrumb copies that path.
- Media keys of the system (play/pause, stop, previous, next, seek) control the sound in the dock and the video player through the Media Session API. Previous/next go to the neighbouring stream of the sound bank, then to the neighbouring sound (or video) file of the folder and keep playing.
- `M` mutes / unmutes; `Shift+←` / `Shift+→` seek 10 seconds back / forward; both work for sound and video. The volume and mute state are remembered as before.

### Tests
- `stepping`, `doctor-hints`, `snapshot-copy`, `quick-open`, `mediakeys` (web, 122 tests in total).

### Not verified
- The real keyboard media keys were not pressed: Windows / WebView2 must deliver them to the page; only the handlers are tested (with a fake `mediaSession`). Hardware volume keys are handled by Windows itself and are not intercepted.
- Copying the picture to the clipboard and the quick-open window were not run in the real app window (checked in jsdom only).
- "Export the picture with the scene" was not added: the saved screenshot already contains the scene.

## 0.1.124

### Verified
- Linux build: `build-linux-docker.ps1` ran on the maintainer's Windows machine (Docker in WSL2; Rust 1.100.1, Node 26.12.0, WebKitGTK 2.50.6, release build 1m48s) and produced `adv`, `allods-data-viewer` and a `.tar.gz`. The first attempt failed on a `503` from deb.debian.org; the Dockerfile now retries downloads and the second run succeeded. The delivered `adv` is an x86-64 ELF; `adv --version` prints `adv 0.1.124` and `adv version-diff --help` works.

### Added
- Scene option "Show the light source": a small sun and a line to the model show where the light comes from.

### Fixed
- The fold buttons of the left and right panels sit on the same height (middle of the window edge).
- The bottom bar has the same height folded and open (it differed by 6 px).
- "Show the header" is a small tab at the top centre instead of a large corner button.
- Search finds folders and packs by name too (a hit ending in `/` opens that folder); the "Show" filter hides them as before.
- A folder that only looks empty because the "Show" filter hides its files now says so instead of "This folder is empty".
- Switching the interface language keeps the open search, file or folder.
- Notices have a close button, hide themselves after 8 seconds, and say what was cleared.
- The header can be hidden from any tab; a corner button brings it back (also on the Tools tab).
- The left panel's fold button uses the same style as the right one; tiles show a gold keyboard focus outline.
- CodeQL: removed a backtracking-prone regex in `contract.test.ts` and a no-op `replace` in `deps-table.mjs`.
- "Hide the header" did nothing: the header's `display: flex` overrode the `hidden` attribute. Fixed in CSS.
- `game.version` of client 1.1 (`ver4`, versions 1.1.00.41 and 1.1.02.0) showed garbled text: its file records carry a
  4 byte checksum, not two 16 byte values, so the manifest was rejected and raw bytes were shown. The reader now
  handles it (new test). A `game.version` whose manifest cannot be read now shows its version line and a notice
  instead of raw bytes (the supplied `ver3` sample was damaged: its bytes were replaced by U+FFFD).
- The console test read `docs/CLI.md` with `?raw` from outside `web/`; Vite could refuse it ("Denied ID"). `web/vite.config.js`
  now allows the parent folder.

### Added
- Sound and video: Space plays and pauses (the in-window video, else the sound dock); volume and mute are remembered
  (`adv.volume`, `adv.muted`).
- Error log in Tools > Diagnostics: the errors shown in this run (newest 100) with "Copy for bug report" (version,
  user agent, time, code, detail) and Clear.
- Pictures: channel selector (all, colour only, red, green, blue, alpha as grey) and background (checkerboard, dark,
  light); the picture file is not changed.
- Bookmarks: a star next to the path buttons marks the current folder or file, a list jumps to a place (up to 50, kept
  in `adv.bookmarks`).
- Right-click menu on every entry of a folder (Open, Copy path, Add/Remove bookmark).
- Search: the last 15 searches that found something are offered in the search field (`adv.searchHistory`), and the
  matching part of a file name is highlighted in the result list. (The type filter and sort already existed.)
- Viewer-only mode (button `▣` next to the panel buttons, file view): hides the controls under a model, a picture or a
  video (video keeps Space for play/pause), so the viewing area is as large as possible; `Esc` brings everything back.
- A fold button on the info panel itself (like the one of the left panel).
- The zoom of a picture is kept for the session while paging through pictures.
- Models: "View from" (front, back, left, right, top, bottom), flat shading, and the size of the bounding box.
- Folder view: "Save all files..." writes every file of the folder (not subfolders, up to 5 000) byte for byte to a
  chosen folder, one after another; a second click cancels. Existing files with the same name are overwritten, so after the folder is chosen the
  button asks to click again to confirm (it falls back after 10 seconds).

- `adv version-diff <A> <B>`: compares two `game.version` files (two client versions) and lists the files added,
  removed and changed (`adv_core::gamever::diff`, unit test; documented in `docs/CLI.md`).
- `scripts/local/build-linux.sh`: a Linux release build (checks the tools and the WebKitGTK libraries first, `--check` only checks), result and log in `dist-linux/`.
- `scripts/local/build-linux-docker.ps1` / `.sh` and `scripts/docker/`: the same Linux release build inside a Docker container (Debian 12,
  Rust 1.100, Node 26, WebKitGTK 4.1), so it can be run from Windows; sources are copied in read-only, caches live in Docker volumes.
- Tools > Settings: interface size, and "forget" buttons for recent paths, search history, bookmarks and console history.
- The console button becomes "Stop waiting" while a command runs: the page stops waiting, but the command itself cannot be
  interrupted (it may finish in the background; its output is dropped).

### Tests
- Rust: `ver4` preview as a listing and the "unreadable manifest shows the header, not raw bytes" case (`adv-session`); `adv version-diff`
  end to end on synthetic files, and its errors for a missing and a damaged file (`adv-cli`).
- Guards against "described or used, but not declared": every command of `docs/CLI.md` must run with `--help` and every command of the
  binary must be in the doc (`adv-cli`); every `invoke("...")` of the page must be in `generate_handler!` of the desktop shell; every
  window call of `layout.ts` must have its permission in `capabilities/default.json` (the cause of the unclosable window in 0.1.123).
- Web: "Stop waiting" in the console, the batch export run (safe names, count, stop on the first error), the Space key.

### Not verified
- Linux window: the Docker build produced `allods-data-viewer`, but it was not started on any Linux system; only the build is confirmed.
- `build-linux.sh`: its tool check ran here (it reported the missing GTK libraries); the build itself could not (no GTK dev packages).
- Model views, flat shading and the batch export: not tried in a window (WebGL and native dialogs).
- Viewer-only mode, the info panel button and the header fix: CSS and state unit-tested, not seen in a window.
- Search history list and highlight: logic unit-tested, not tried in a window.
- Bookmarks and the right-click menu: logic unit-tested, the menu itself not tried in a window.
- Channel view uses `createImageBitmap`/canvas: only the pixel function is unit-tested, not the browser path.
- Verified: `npm run typecheck`, `npm test` (108 passed), `npm run build`, `check-repo`, `check-cli-docs`, `version check`.
- Rust: `cargo fmt --check` (all crates), `clippy -D warnings` and `cargo test` for `adv-core`, `adv-session` and `adv-cli` passed on
  Rust 1.97 (the pinned 1.100 cannot be installed here); `adv-desktop` was not compiled here. The first 0.1.124 upload failed CI
  (a missing `Command::VersionDiff` variant and unformatted code); both are fixed.
- `adv version-diff` ran on two real `ver4` files; the Settings panel, "Stop waiting" and the other new UI were not tried in a window.

## 0.1.123

### Fixed
- The window could not be closed (X button, taskbar "close"). The close handler ends with
  `window.destroy()`, which needs the `core:window:allow-destroy` permission; `core:default` does
  not include it. `allow-close` and `allow-destroy` are added to `capabilities/default.json`, and
  the handler that remembers the window size is bounded to 500 ms so it can never hold the close.

### Changed
- The `adv` console of the Tools tab (new `console.ts`): a scrolling transcript instead of one replaced report
  (the command, the output, the errors in a separate colour, the exit code), history on Up/Down (kept in
  `tool.history`, 50 commands), Tab completion of command names, `help`, `clear`, `Ctrl+L`, Clear and Copy buttons,
  quoted arguments (paths with spaces used to be split), output cut at 200 000 characters, the input stays locked
  while a command runs. A test checks that the command list covers every heading of `docs/CLI.md`. It is still
  `adv` only, not a shell; a running command cannot be cancelled (the engine runs it in one call).
- Pictures, videos and 3D models fill the whole preview area: the picture fits without scrolling, the video uses the
  free height, the stage is as tall as the window allows; the size line, size choice, zoom and reset share one row;
  the model info is a line next to the controls under the stage (the long note is its tooltip).
- The info panel on the right has no scrollbars (long names wrap). The header and the path row are less tall.
- Header: the logo and title are gone (the window title bar and About keep them); Open, Folder,
  File, Clear and About are pictogram buttons with the full text as tooltip; language is `RU`/`EN`
  and theme is a symbol, both with full names on hover; the header no longer scrolls the page.
  Tabs are found by `data-tab` and the header buttons by `data-act`, not by their text.
- Russian tab name "Просмотр" is now "Обзор"; "Инструменты" is kept.
- The path row now starts with back, forward and up buttons (Explorer-like), a file-tree toggle, an
  info-panel toggle (file view) and the focus button ⛶, which hides both side panels. The ⛶ button
  left the header. The state of both panels is saved (`adv.sideCollapsed`, `adv.infoHidden.<kind>`) and
  every control of it (splitter arrow, duplicate toggle, focus) stays in sync.
- Model view: the settings (wireframe, Z up, textures, parts, animation) sit under the model.
- Tools tab: sections Archives, Diagnostics and Planned; each tool shows a "read-only" or "writes
  files" badge; planned tools are plain rows with a "planned" chip instead of disabled buttons.
- The translation tables moved from `i18n.ts` to `i18n-en.ts` and `i18n-ru.ts`.
- The file-length limit goes from 580 to 500 lines. Docs updated to match the code: ARCHITECTURE (window, tabs, header, panels, pause flag), ROADMAP (G-0, Q-5), STATUS, SECURITY (capabilities), docs/README.

### Added
- Keyboard shortcuts: `Ctrl+F` or `/` (search), `Ctrl+L` (path box), `Ctrl+O` (open a folder), `F5` (open the last
  path again), `Esc` (bring back the hidden panels and header), `F1` or `?` (a help window listing the keys), and a
  header button for it.
- "Copy the path" button (`⧉`) in the path row: copies the path of the folder or file on screen.
- The path box offers the last ten opened folders and archives (a native drop-down list, `adv.recent`).
- The app opens the data opened last time at start and returns to the folder or file that was shown (`adv.place`).
- Interface zoom: `Ctrl +`, `Ctrl -`, `Ctrl 0` (70 to 160 %, remembered in `adv.zoom`).
- "Reset settings" in the help window (asks twice; forgets theme, language, panels, zoom, scene, recent paths).
- Tests for recent paths, zoom and the help window.
- Tests for the saved scene settings (defaults, unreadable storage, out-of-range values).
- "Screenshot…" in the model view: saves the picture on screen (background, grid, axes included) as a PNG; new
  `save_screenshot` command (absolute path, PNG signature and size are checked).
- A "hide the header" button in the path row (separate from the focus button; the header stays reachable because the
  button lives in the row that is always shown with a file or folder).
- The info panel's shown/hidden state is remembered per kind of file (`adv.infoHidden.<kind>`: model, texture, text,
  video, folder, ...). A `.loc` opened from a text-search hit shows the table at that entry even when the "Folders"
  mode was last used.
- `.loc` files with keys can be browsed as folders (the keys are paths): a "Folders" mode next to the table, with a
  path row and a filter that works inside the current folder; new `loc_folder` command (`Session::loc_folder`) with a
  unit test. Opening a folder focuses its first entry only when no field is being typed in.
- Folder view keys: arrows move between entries (Right enters a folder, Left goes up), `Alt+Left`/`Alt+Right` go back and
  forward, `Alt+Up` or `Backspace` go up; the first entry is focused after a folder opens.
- 3D scene settings: brightness -100..+300 %, a movable light (strength, left/right, up/down), axes (off, at the model,
  corner compass), grid (off, horizontal, vertical, both) with a position and a size slider for each grid.
- `docs/guide/interface.md`: a short guide to the window (header, viewer, tools).
- "Reset all" for the object viewer: camera, wireframe, Z up, texture, parts, animation, loop and
  scene settings for models; size guess, zoom and scroll for pictures.
- Scene settings for models: background (dark, gray, light, black), light strength, axes, grid,
  auto-rotate; saved in `adv.scene`.

### Not verified
- Rust was not compiled (the sandbox has no Rust 1.100 toolchain): `cargo fmt`, `clippy` and
  `cargo test` were not run. The window-close fix and all UI changes were not run on Windows.
- Verified: `npm run typecheck`, `npm test` (78 passed), `npm run build`, `check-repo`, `check-cli-docs`.
- The new Rust code (`Session::loc_folder`, the `loc_folder` command, the capability change) was not compiled here;
  CI covers `cargo fmt`, `clippy` and `cargo test`.

## 0.1.122

### Fixed
- 0.1.121's "Not verified" note on the new layout and the header's fullscreen button was right to
  be cautious: both shipped broken once actually run.
- The language select (`<select class="lang">` in the header) and the theme select got the exact
  same CSS class, so `relanguage()`'s `querySelector("select.lang")` always read the theme
  select's value instead; picking a language did nothing (it just re-read the theme and fell back
  to English). The theme select now has its own class, and the language change handler passes the
  chosen language straight to `relanguage()` instead of re-deriving it from the DOM.
- The Tools tab's scaffold list of not-yet-wired commands filtered out only `toolDoctor`, so the
  four tools that 0.1.121 wired up for real (Unpack, Verify, Pack, Round trip) each showed twice:
  once as the working panel, once more as a disabled look-alike row underneath it. Clicking the
  disabled row did nothing, which read as "half the buttons don't work." The four wired keys are
  now excluded from the scaffold too.
- `tool_pause`/`tool_resume` were wired into the Tools panels and into `AppState`
  (`tool_paused`), but the Tauri commands were never implemented or registered — the Pause button
  called an unknown command and did nothing. Both commands are added and registered; Unpack
  (`tool_extract_all`) is also switched from `Cancel::from_flag` (cancel only) to `from_flags`, so
  it can be paused like the other three tools.
- `state.tool_cancel` and `state.tool_paused` are shared `AtomicBool`s across every Tools run and
  were never reset before a run started. Cancelling one operation left every later run on any tool
  instantly "cancelled" from its first entry; pausing one and not resuming it left the next run
  silently stuck waiting on a pause nobody asked for. All four `tool_*` commands now reset both
  flags before building their `Cancel`.
- `onToolProgress` called `listen("tool-progress", …)` again every time a job panel was built —
  on every full re-render (a language change, closing the folder) — and never released the
  previous subscription, so native listeners piled up; worse, none of them filtered by tool, so an
  open Verify panel's progress bar also moved on Unpack's events and vice versa. The event is now
  subscribed once per `Api` and routed by the tool id (`unpack`/`verify`/`pack`/`roundtrip`), with
  a later registration for the same id replacing the earlier handler instead of adding another one.
- The header's "⛶" button called `window.setFullscreen()` (real, OS-level fullscreen) right next
  to the view/tools tabs, where its icon reads as "expand the content area." On at least one
  platform going OS-fullscreen made the header itself disappear with no gain in viewing area,
  which is not what the button promises. It now folds the file tree instead (the same toggle the
  splitter's own fold arrow drives), maximizing the view pane while the header stays exactly where
  it is; the button is disabled on the Tools tab, which has no tree to fold. `F11` still asks the
  OS for real fullscreen.
- `docs/THIRD-PARTY.md` was stale against the lock files (`deps-table` reported this in CI);
  regenerated with `scripts/ci/deps-table.mjs`.

## 0.1.121

### Added
- The round-trip campaign on the real packs is complete (R-1, R-2, R-3): every `data/Packs` folder of the clients of STATUS section 2 went through `adv verify-roundtrip`. 12 392 of 12 402 paks rebuild byte for byte, 6.9 GB of client 7.0 included; the ten exceptions are documented classes (zip64, the server directory tail of 3.0, one broken end record in `Editor`), see STATUS section 5.
- `scripts/ci/check-cli-docs.mjs`, the drift test of D-1: every command of `enum Command` must have its section header in docs/CLI.md, or `check-repo` fails (a negative test with a renamed header is in the session log).
- ShellCheck findings of the first CI run fixed: the entry `cd` of every `scripts/local/*.sh` gains `|| exit 1` (SC2164); until shellcheck runs locally, the workflow fails only on errors (`-S error`), not on style warnings.
- Patterns from a second pass over Duplicati, DAS-Forge and Aquilum: `scripts/ci/check-tracked.mjs` fails when a source file exists on disk but is ignored by `.gitignore` or untracked (the guard against the lost-file incidents; wired into `check-repo`), a ShellCheck workflow for the `.sh` scripts (Duplicati), and a fourth colour theme "High contrast" (black on white, WCAG AAA; DAS-Forge). The i18n key parity and plural-form tests were already in place.
- The rest of the pattern backlog from Duplicati and DAS-Forge: **pause/resume** beside cancel for the long Tools operations (the engines block between entries while paused; Pause/Resume buttons in the panels), `scripts/ci/deps-table.mjs` — the generated dependency tables in docs/THIRD-PARTY.md from the real lock files, checked in `check-repo` (Q-3), and a **Stale** workflow that labels inactive issues and pull requests after 30/60 days.
- The **adv console** in the Tools tab (G-13, the Duplicati/DAS-Forge pattern): a command line that runs `adv <args>` in-process through the new `adv-cli` library (`run_args` with captured writers — the binary and the console call the same dispatcher). The report, the exit code and the stderr are listed under the input; one line per run, Enter runs it. The `adv-cli` crate gained `src/lib.rs`; the binary stays a thin wrapper (G-13).
- The first two wired Tools: **Unpack a .pak** (a whole archive with its manifest, the engine of `adv extract-all`) and **Verify CRCs** (every entry of every archive under a path, the engine of `adv verify`). Both run through the new `adv_session::tools` engine with per-entry progress (a bar and the entry name), a Cancel button that stops between entries, and the report lines listed under the panel; the inputs are remembered (Q-7, W-1, W-4; the pattern is Duplicati's pause/cancel of long jobs).
- `adv doctor [PATH] [--json]` and the "Diagnostics" tool of the Tools tab (D-3, the pattern is DAS-Forge's `runDoctor`): one list of checks (`adv_session::doctor::run`) that both faces call. The checks name their fix: the folder opens, the `.pak` archives are found (with a warning for zip64), `game.version` is readable, `vgmstream-cli` is available (`ADV_VGMSTREAM` or PATH). Exit 2 when a check fails; warnings only inform.
- Colour themes (the DAS-Forge rule: the person's own choice wins over the system): every colour of `style.css` now goes through a variable, and the light palette follows the system preference automatically; a select in the header pins Dark or Light, and the choice survives restarts.
- `web/scripts/a11y.mjs`: accessibility checks of the built UI in dark, light and system themes with Playwright — `html lang`, named buttons, contrast 4.5:1, the 24 px header targets and the visible focus ring (the pattern is DAS-Forge's `client-a11y.mjs`). Run by hand: `npm run build && node scripts/a11y.mjs`.
- End-to-end tests of the window against an in-memory backend (`app.e2e.test.ts` with `mock-backend.ts` and the `jsdom` dev dependency; the pattern comes from Duplicati's page tests): the real `App` mounts, opens the mock folder, and the tests click through the tree, the texture preview with its info panel, the search, the sound bank streams, the diagnostics panel and the tab switching. 63 web tests now.
- CI (patterns taken from Duplicati and DAS-Forge): Rust tests run with `--locked` so `Cargo.lock` cannot drift; the `version.mjs check` step runs on every push; `docs/**`-only changes skip CI; a concurrency group cancels superseded pull-request runs.
- `node scripts/ci/version.mjs release`: the release gate — versions agree **and** the newest CHANGELOG section is the current version and not marked "(unreleased)". The archive procedure (docs/VERSIONING.md) runs it before packing; the every-push CI keeps `check`.
- Issue templates for bugs and feature requests beside the existing format-question one, with blank issues disabled (Q-4).

### Fixed
- Map paks of client 4.0.2 (and their HiRes variants) read again: their entries are stored (method 0) with the payload being a zlib stream, and the directory CRC refers to the inflated content, not the stored bytes, so every standard zip reader (and `adv verify` up to 0.1.120) reported all of their entries as checksum errors — on one client 789 paks of 1 491 failed. `adv-core::pak::read` now falls back to the inflated bytes and accepts the entry when their CRC agrees (`formats/pak.md` documents the quirk; regression test with a synthetic archive); `pack` keeps such entries byte for byte, so the whole client round-trips (1 490 of 1 490 paks).

## 0.1.120

### Added
- Tabs in the header: "Viewer" (the previous window) and "Tools" (a scaffold for the future workbench: unpack, pack, round trip, converters, the `game.version` editor and diagnostics; every entry names the `adv` command it will wrap, the plan is roadmap track G). The chosen tab is remembered.
- Fullscreen: the window opens maximized and remembers its size and position across runs; `F11` or the header button toggles the real fullscreen.

### Changed
- `web/src/app.ts` (1 818 lines, roadmap Q-5) is split into 15 modules (`ctx`, `state`, `saveas`, `layout`, `search`, `tree`, `folder`, `tools`, `previews/{index,model,loc,image,audio,video}`); `app.ts` keeps only the state and the wiring. A ratchet test in `invariants.test.ts` forbids any file in `web/src` to grow past 540 lines, and the limit only moves down. No behavior change intended.

### Not verified
- The new layout and the fullscreen are not run in the desktop window yet; run `scripts/local/run-app` before using.

## 0.1.119

### Added
- Round-trip property tests per format (R-4): `proptest` in core proves that `pack` writes an unchanged archive byte for byte and that replaced entries read back with every other directory field kept, that the WAV, PNG and DDS writers give back what went in, and that a GLB carries its position, UV and index buffers unchanged. STATUS.md gained the reversibility levels table (section 5) that names a level and a test, or the reason for none, for every format.
- `adv verify-roundtrip` explains a differing result: the report names the area of the first differing byte (an entry with its name, or the central directory or end record that `pack` writes anew), lists the entries whose content had to be rewritten, and says when no entry content differs (the difference is structural). The command is documented in CLI.md with its exit codes.
- Every command that writes a file refuses an existing target unless `--overwrite` is given (was: only `extract` and `bev --unpack` cared): `loc dump -o`, `tex convert`, `geom glb`, `geom obj` now answer `... already exists; pass --overwrite` (exit 1), and `audio export` keeps the existing target files and reports them (`Decoded N stream(s), M existing kept ...`).

### Fixed
- `adv verify-roundtrip` prints where the work files are kept also when a step fails hard (previously the pointer was printed only on the compare paths). A crashed run no longer blocks the next one through a stale temporary folder (the temporary folder is named like the `--keep` folder now). The reported byte offset is the first differing byte even when the two files also differ in length.
- `adv loc dump x.pak` without `--entry` now says `this is a .pak archive; pass --entry <name>` instead of an unreadable `limit exceeded` message.
- `adv info` exits 2 also in text mode when entries were skipped (previously 0; `--json` already exited 2).
- `adv geom info` (and `geom glb`, `geom obj`) refuse a `.loc` file by its magic instead of answering with a guessed vertex stride.
- `adv audio list` names the codec of the bank, for example `codec mode 15 (Vorbis)` (FSB4 headers store sample flags, so there the number stays).

## 0.1.118

### Added
- Model view: a "Parts and textures" panel. It lists the parts the database knows for the model, lets you switch each part on or off, choose a texture for each part from the textures beside the model, and turn the sharp (hi-res) levels on or off.

### Not verified
- The panel and the two new desktop commands were not run: the desktop crate cannot be built where this was written. The session part has tests (`preview_with`). Run `scripts/local/check-all` before using it.

## 0.1.117

Documentation.

### Added
- `SUPPORTED-VERSIONS.md`: passports of the maintainer's clients (versions, file and pak counts); 17.0 is build 17.0.01.85.

## 0.1.116

### Fixed
- Textures of a client that has only `Mini` packs (`Characters.Mini.pak`, `Items.Mini.pak`, as the maintainer's 7.0) were never found, so models "From the database" stayed blank. A Mini pak is now indexed unless a pak without `Mini` stands beside it.

### Not verified
- Not run in the viewer. The hi level of a Mini pak is in the same pak (`X.(Texture).hi.bin`), as the sample files show.

## 0.1.115

Documentation.

### Added
- `REFERENCES.md`, `TOOLS-STUDY.md`: the exporter module by module, `var_dump`; ROADMAP F-12 and F-13.

## 0.1.114

### Added
- `adv db visual-item`: what a worn item hides and which textures it paints over the body (7.0). First step of character assembly.

### Not verified
- Compared only with `.xdb` of version 4.0.4.42 (9993 items: 99.7 % same texture patch, 95 % same hidden elements).

## 0.1.113

### Changed
- A textured model "From the database" (view and `.glb`) shows one variant of each part (`hair_0`, `face_0`, ...) instead of all at once. The rule uses element names, not the game's dressing data; turn textures off to see every part.

### Fixed
- A texture whose `.hi.bin` cannot be combined with it now shows the picture of the plain file instead of nothing.

### Not verified
- Reported: model textures "From the database" are blank for a 7.0 character. Whether this change cures it is unknown; the real files were not available.

## 0.1.112

### Fixed
- `THIRD-PARTY.md` and `third-party.json` regenerated: they still listed the versions from before the dependency update of 0.1.103.
- `check-all` runs `cargo fetch` before the third-party check, which reads package data offline for every platform.

## 0.1.111

### Fixed
- Preview of 7.0 textures did not find the sharp level: it is `X.(Texture).hi.bin` and lives in `<pack>.h.pak`.

### Added
- `REFERENCES.md`: the references supplied on 2026-12-11.
- `adv pack`: a new `.pak` from an `extract-all` folder and the original archive (roadmap R-2).
- `scripts/local/check-all` writes a log per step, `summary.txt` and a zip, and no longer stops at the first failure.

### Not verified
- `pack` ran only on synthetic archives. `check-all.ps1` not run on Windows PowerShell 5.1.

## 0.1.110

Documentation (roadmap Q-10).

### Changed
- The tools audit is now English and condensed: `reference/tools-audit.md`. The Russian `PORTING-PLAN.md` moved unchanged to `archive/`.
- F-10 notes that the 1.1 offsets in use were checked on real textures on 2026-11-26.

## 0.1.109

### Added
- `adv extract-all`: a whole `.pak` with a manifest of its directory (roadmap R-1).
- `check-repo` reports broken relative links in Markdown files (part of Q-3).

### Changed
- `STATUS.md` and `ROADMAP.md` updated.

### Not verified
- `extract-all` ran only on synthetic archives. Not built with Rust 1.100. Web tests not run.

## 0.1.108

Documentation.

### Changed
- ROADMAP (F-1, F-10, F-11), STATUS and `formats/bin-db.md` record the findings of 2026-12-10.

## 0.1.107

### Fixed
- `adv db geometry` skipped 190 records of 7.0 where one element has a LOD list with a size but no pointer. They are now printed, with `"lods": null` for that element.

### Not verified
- No `.xdb` of an affected model was available, so what the game means by such a list is unknown. Not built with Rust 1.100.

## 0.1.106

### Added
- `adv db geometry`: boxes, joints, model elements, LODs and diffuse texture names of the 7.0 `Geometry` records as JSON.

### Not verified
- Not built with Rust 1.100. Other fields of the record are not exported.

## 0.1.105

### Added
- `adv db texture`: the `Texture` records of a 7.0 database as JSON (first step of F-1). File references are printed as pack and file indices; their names are not resolved.

### Not verified
- Not built with Rust 1.100. Values compared with `.xdb` on one texture in the tests.

## 0.1.104

### Fixed
- Texture sizes of the 7.0 database were wrong or missing: the guessed layouts did not match its 108 byte record. The layout is now chosen by the version id.

### Not verified
- Not built with Rust 1.100 (tests of `adv-core` ran with 1.97). Not checked in the desktop or web viewer.

## 0.1.103

Dependencies and documentation.

### Fixed
- `serde_json` 1.0.157 (advisories reported by `cargo deny`); yanked `serde` crates and `pin-project-lite` updated; stale ignore of RUSTSEC-2024-0370 removed from `deny.toml`.

### Added
- `REFERENCES.md` and `TOOLS-STUDY.md`: the p0pmann fork of AllodsOnlineEditorTools (17.0.01.49 layouts) and allods-unpacker14.0.01.77.
- `SUPPORTED-VERSIONS.md`: database version ids of the maintainer's clients.

### Not verified
- The project was not compiled or tested. The two reference tools were not built or run.

## 0.1.102

Documentation only.

### Added
- **`docs/CLI.md`: the reference of the `adv` command line**: rules for all commands (reads only, streams, exit codes, compressed input, `--json`, patterns), then every command with its purpose, input, output, options, exit codes and an example, and a list of rough edges found while writing it. It replaces `CLI-AND-APP.md`, which mixed commands that exist with proposals that were never built (it is in `archive/`; the wanted proposals are roadmap items).
- Roadmap: D-1 is written except the drift test; **D-4** (fix the rough edges) added.

### Verified
- The commands of the sections Archives, Localization, Sound and `bev` were run with the release build of 0.1.101 on a synthetic pak and `.loc` built for the purpose, a real `Bank.bsb` of client 5.0 and a real `.bev`: the outputs, the exit codes (`extract` twice gives 0 then 2; `verify`; a missing file gives 1) and the behaviour of existing output are what the document says. Corrections made after running: `list --sort size` puts the largest first; `verify` and `search` read subfolders, `db find` does not.
- All links resolve; the checks of the repository pass.

### Not verified
- `tex`, `geom glb`, `geom obj`, `anim`, `blobs` and the `db` commands were not run on real data (no sample here): their descriptions come from the help text and the source; only their error path was run.
- The five rough edges are observations of the current build, not yet fixed.

## 0.1.101

Documentation, one script change.

### Changed
- **Translated to English** (it was Russian): `formats/archives.md`, `svg.md`, `vorbis-fsb.md`, `texture-heuristics.md`, the Russian parts of `geometry-bin.md` and `bin-db.md`, `VERSIONING.md`, `DEPENDENCIES.md`, `SECURITY-AND-QUALITY.md`. Where a statement could be checked against the code it was corrected during the translation (stated in the file): the real `Limits`, the real CSP, the test counts, which dependencies are in the project and their current versions, `ffmpeg` is used only to make test videos, `rayon` and `proptest` are not in the project.
- **Guides in `docs/guide/`**: `install.md` (the English half of the old root `INSTALL.md`), `install.ru.md` (its Russian half, kept as a translation), `verify-a-build.md` (the old `BUILD-WINDOWS.md` without the parts that repeat `install.md` and `scripts/README.md`, plus the database search and the file list of `COLLECT-SAMPLES.md`), `samples.md` (the old `SAMPLES_REQUEST.md`). The four old files are removed; the references are fixed. `docs/COLLECT-SAMPLES.md` referred to the old name `pakscope`.
- `CORE-DESIGN.md` is in `docs/archive/`; the rules that the code follows are in `ARCHITECTURE.md` ("Core rules"); the old text proposed things that were never built (a `Cancelled` error, `rayon`, long path prefixes).
- `VERSIONING.md` no longer carries a second list of versions (it repeated this file).
- **`docs/README.md`**: a map of the documentation (kind of each document, and the exceptions to "English only").
- `scripts/ci/version.mjs` no longer stamps the version into a heading of the build guide (that heading is gone); the version tests pass.

### Verified
- All markdown links resolve; no Cyrillic is left outside `archive/`, the two translations, `PORTING-PLAN.md`, `CLI-AND-APP.md`, `CHANGELOG.md` and the interface strings, except literal data: the game folder name `Аллоды Онлайн` and a search word in the command examples, and the sample text in `server-version.md`; the 45 tests of the Node scripts and the checks of the repository pass. Found while checking: `scripts/README.md` gave `node --test scripts/ci/`, which fails on Node 22; it now gives the quoted glob (`"scripts/ci/*.test.mjs"`). CI runs the guard, `check-repo` and `version` tests but not `third-party.test.mjs` (roadmap Q-8).

### Not verified
- The translations were not read by a second person. `PORTING-PLAN.md` and `CLI-AND-APP.md` are still Russian (see roadmap Q-10 and D-1).
- The PowerShell commands in `verify-a-build.md` and `samples.md` were carried over, not run.

## 0.1.100

Documentation only.

### Changed
- `docs/REFERENCES.md`: `SarnautCore/tools` confirmed by the maintainer as the project of the table; its four crates are listed. The converter `ao-godot-converter` is not in it (checked: the crates are `sarnaut-assets`, `sarnaut-extract`, `sarnaut-pack`, `sarnaut-quest-census`); the client README names no converter and no link, so the row stays "link needed".

### Verified
- The file list and the README of `SarnautCore/tools` and the README of `SarnautCore/client` were read (repositories cloned without file contents).

### Not verified
- That `SarnautCore/client` is the project meant by the older text (licence and description match: AGPL-3.0, Godot 4.7.2 and C#).

## 0.1.99

Documentation only.

### Changed
- **`docs/REFERENCES.md` rewritten**: one table of GitHub repositories with the link, the licence read from the repository, the date of the last commit, what the project gives and the class of use (A: MIT, Apache or ISC; B: GPL or AGPL; C: no licence; D: not used; E: the maintainer's own data sets). The old file was a list of dated additions; nothing from it was dropped (the notes on SarnautCore, the permission notes for AODataViewer and AOTextureViewer, the xoreos-tools and glTF entries are kept). New: `vgmstream` and `allods-data-viewer` rows, the table "link still needed" (ao-tools, AOTextureViewer, AllodsV4_Developer, `ao-godot-converter`) and the list of the maintainer's archives (from the screenshot of the "AO SOFT" folder).
- Corrections found while checking the links: `enoly/allods-resource-exporter` has more than one commit (last 2026-11-28, was "one commit of 2026-11-23"); `paulus-allods/AllodsOnlineDatabaseUnpacker` last commit is 2020-04-09; `SarnautCore/ao-godot-converter` does not exist at that address.

### Verified
- Fourteen repositories were read without file contents (existence, licence file text, last commit date, top level files): the licences of the table are the ones found there. The GitHub API refused (rate limit), so no project descriptions were taken from it.
- All links in the file resolve; `check-repo` and the other checks pass.

### Not verified
- That `SarnautCore/tools` and `SarnautCore/client` are the very projects the older text meant (the licences and descriptions match: Apache-2.0 Rust tools, AGPL Godot client); the maintainer to confirm.
- The licence of vgmstream is taken from `NOTICE` (ISC); the GitHub licence detector reports no match.

## 0.1.98

Scripts and their documentation; no source code of the program changed (one comment line in `vorbis_setups.rs` names the new script path).

### Changed
- **Scripts in three folders**: `scripts/ci/` (`check-repo`, `version`, `third-party`, their tests, `third-party-purpose.json`), `scripts/dev/` (`guard`, `gen-vorbis-setups`) and `scripts/local/` (what the maintainer runs: `check-all`, `run-app`, `samples-test`, `collect-client-info`, `collect-samples`; each as `.ps1` and `.sh`). The folder `tools/` is gone (it held one script). The folder is `local`, not `windows` as agreed in the discussion, because it holds the Windows scripts and their Linux and macOS twins.
- Paths fixed inside the scripts (repository root is now two folders up; messages and generated text name the new paths) and everywhere they are mentioned: CI (`security.yml`), `.claude/settings.json` and the release-check skill, `CLAUDE.md`, `CONTRIBUTING.md`, `README`s, `INSTALL.md`, `BUILD-WINDOWS`, `CORE-DESIGN`, `SECURITY-AND-QUALITY`, `WORKFLOW`, `VERSIONING`, the decision log, `NOTICE`. History (`CHANGELOG`, `archive/`) keeps the old names.
- The `.sh` scripts are marked executable, so `./scripts/local/run-app.sh` works as the documents say.

### Added
- `scripts/local/collect-samples.sh`: the twin of `collect-samples.ps1` (it was the only script without one). Needs `bash`, `unzip`, `zip`, `od`, `awk`. Same output: `report.txt`, `index/<pak>.csv`, `headers.txt`, `samples/`, `adv-samples.zip`.
- `scripts/README.md`: what every script does, how to run it on Windows and on Linux, and the rule for the three folders.

### Verified
- The 45 tests of the Node scripts pass from their new places; `check-repo`, `version check` and `third-party check` pass (`docs/THIRD-PARTY.md` regenerated: it quotes the script path); `.claude/settings.json` is valid JSON; `bash -n` on all five `.sh`; the PowerShell files keep their byte order mark and line endings.
- `collect-samples.sh` on a synthetic game folder with two packs, a broken pack, loose files, entry names with a space and with `[1]`, and a file above the size limit: report, index, headers and samples are right, the large file is skipped, no arguments prints the help and exits 2, a missing folder exits 1.

### Not verified
- The PowerShell scripts were not run (no PowerShell here); the change in them is the path to the repository root and the paths of the commands. Please run `.\scripts\local\check-all.ps1` once on Windows.
- `collect-samples.sh` was not run on a real client, only on the synthetic one; `check-all.sh`, `run-app.sh`, `samples-test.sh` and `collect-client-info.sh` changed only in the path to the root and were not run.

## 0.1.97

Documentation, plus the regenerated third-party files; no source code changed. Version 0.1.96 of the repository on GitHub is the base.

### Changed
- **One roadmap and one status file.** New `docs/ROADMAP.md` (live plan: work queue by track, milestones M0 to M13, porting stages P0 to P9, ideas, what waits for the owner, what is out of scope) and `docs/STATUS.md` (per area: what works, gaps, reversibility level; the clients the maintainer has; the FSB5 codec modes; CLI against app). Every item of the old plans has a class and the evidence; items marked `unchecked` were not rechecked against the code.
- **Archive.** `ROADMAP-DETAILED`, `SPEC-audit-and-modding`, `GAPS`, `FORMATS-PLAN`, `DECISIONS`, `SAMPLES-ANALYSIS` moved to `docs/archive/` with `archive/README.md`, which says where the content of each went. Links and references fixed.
- **Decision log** `docs/adr/README.md`: the decisions in force (DL-01 to DL-27) with their old ids, the new ones of 2026-12-05 (English documents; `scripts/ci`, `dev`, `windows`; reversibility levels L0 to L2; WebP in scope), and the questions of the old log.
- `PORTING-PLAN.md` has a banner: the tool audit stays as reference, its stages are superseded by the roadmap. `CLAUDE.md`, `WORKFLOW.md`, `DEPENDENCIES.md`, `SUPPORTED-VERSIONS.md`, `CLI-AND-APP.md` and the `plan` skill point to the new files.

### Fixed
- `docs/THIRD-PARTY.md` and `web/src/third-party.json` were out of date after the merged Dependabot updates (`third-party check` failed on the GitHub state of 0.1.96); regenerated (`@tauri-apps/api` 2.13.0, `i18next` 27.2.10, `clap` 4.6.10, `lzma-rust2` 0.26.0, `rusty_mp3` 1.2.2, `sevenz-rust2` 0.27.0, and others).

### Verified
- All markdown links resolve (a script over the tracked and new files).
- The GitHub state of 0.1.96 with the Dependabot updates (new `zip`, `sevenz-rust2`, `lzma-rust2`, `rusty_mp3`, `clap`) was built and tested here on Linux with Rust 1.100: `fmt`, `clippy --workspace -D warnings`, `cargo test --workspace` (287 core, 41 session, 2 desktop and the rest), web `typecheck`, 55 tests and build, `check-repo`, `third-party check`, `version check`.

### Not verified
- The statuses marked `unchecked` in the roadmap and in STATUS (cache design, streaming extract, criteria of milestones M6 to M11, the client rows).
- The Windows build and the window (not run here); the code is unchanged except for the generated third-party files.

## 0.1.96

### Added
- **Event groups and events of `.bev` (`FEV1` version `0x3D0000`)**, taken from a build of the same project made in a parallel chat (it numbered its version 0.1.93; nothing else of that build was needed) and put together with the table below: the tree of groups with their user properties and, for every event, its name, category, id and fixed part (volume, pitch, priority, maximum playbacks, mode word, minimum and maximum distance, number of layers). The end of an event is found by its last item, a word 1 followed by the name of a category. New: `Fev1::groups`, `events_read`, `structured`, `EventGroup`, `FevEvent`, `EventDetails`, `Bev::events` and the field `events` of `Preview::Bev` (also in the desktop copy and the web part); `adv bev` prints `Events` and `adv bev --json` has `events` with the numbers. Version `0x390000` (`Voice.bev`) gives names and categories, no numbers. Its tests are in the suite.

### Changed
- `docs/formats/fev1.md` holds both descriptions: the events (fixed part, the rule for the end of an event) and the table of sound definitions; `docs/GAPS.md` has the six bugs of 2026-12-02 with what was done for each; `docs/VERSIONING.md` lists 0.1.93 to 0.1.95.

### Verified
- By the maintainer on Windows, the 0.1.93 build of this project: client 5.0 music reads (all streams), client 1.0 reads and shows (`game.version` as a listing, the status bar version).
- Events of `.bev`, here, on the four files of this session: the tree is read to its end, 10, 28, 38 and 652 events (`AmbientsIndoor`, `AmbientsOutdoor`, `Music`, `Voice`), the same numbers as a separate scan for event headers gave for the first three; the fixed part is read for all 10, 28 and 38 events of the version `0x3D` files with sane values (priority 128, distances 1.0 and 10 000). In the other chat it was checked on `Placeholder.bev`, `CharactersFoley.bev` (1 007 events) and `Voice.bev`; those files were not at hand here, the numbers are quoted from its notes.
- Event and sound definition: by name (`/<group path>/<event>`) only 7 of the 10 events of `AmbientsIndoor`, none of `AmbientsOutdoor` and `Music` and half of `Voice` meet their definition; the rest is in the layers.
- Whole workspace on Linux with Rust 1.100.0: `fmt`, `clippy -D warnings`, all tests, web `typecheck`, tests and build, `check-repo`, `third-party check`, `version check`.

### Not verified
- That the end of an event found by its category marker is right for every event (a search, not a length field; a category name inside an event would end it early).
- The two lists of a `.bev` in the window (events, sound definitions): type check and tests only.

## 0.1.95

### Added
- **Sound definitions of `.bev` (`FEV1`)**: the table of playlists that events play is read (`Fev1::sound_defs`, `SoundDef`, `PlaylistEntry`, `WaveEntry`): name, mode number, and per entry the wave file, its bank, the index in the bank and the length in milliseconds, or a pause. The app shows them under "Sound definitions" in the preview of a `.bev` (a new field `sounds` of `Preview::Bev`); `adv bev` prints them and `adv bev --json` has `soundDefs`.
- Tests: the table (waves, a pause, modes), a cut table, an unknown entry type, a name without a slash, a table that is not at the end of the file, huge counts; the listing lines.

### Changed
- **`client.version` fields**: `ClientFile::size` is now `packed_size` and `hash` is `md5`, with what they are (see Verified); the app's listing has three columns (`path`, packed size, MD5). `docs/formats/game-version.md`, `SUPPORTED-VERSIONS.md`, the format index and `ROADMAP.md` say "files of the client", not "paks": the list also holds `Mods\*.dll`, `Profiles\*.cfg`, mod `.txt` files and the profiles. (The 0.1.93 entry below says "paks": that was wrong.)

### Verified
- `client.version`: the 16 bytes of a record are the **MD5 of the file** (17 of 17 files of the maintainer's client 5.0 that the list names), and the `u64` is the **length of the file packed with zlib level 6** (12 of 12 files tried; a few bytes off at level 9). The 29 header bytes still match no hash, CRC or length of the available data.
- `.bev` sound definitions parse to the end of four files (`AmbientsIndoor`, `AmbientsOutdoor`, `Music`, `Voice`): 13, 76, 39 and 652 definitions with 38, 103, 68 and 1 957 waves (and 11, 0, 1, 84 pauses); the length is milliseconds (33 waves of `Music.bev` against the durations of a `Music_Zone.fsb`, within 30 ms).
- Release build of the CLI reads all four files; the workspace checks are in the list of the next entry.

### Not verified
- The new list in the window (type check and tests only); the meaning of the mode numbers 1 to 3 and of the pause entries; that the bank index is the stream position (the `Music_Zone.fsb` available is from another client, and only partly extracted); the group tree and the events, the layers and parameters of `.bev` (only observed on three events, see `fev1.md`); the clients the four `.bev` files come from were not named.

## 0.1.94

### Added
- **Game server version**: opening a server folder (`Allods_Server`, client 1.1 server) showed "version unknown". `server/Version.txt` is read and the status bar says `Server data: 1.1.02.0 (r168362, 2010-06-03)` (`Данные сервера: ...`). The folder that holds the server, the server folder and the folder with `Version.txt` all work; a `.rev` file keeps the priority; a `Version.txt` without a `Server Version` line is ignored. New: `Session::server_version`, `BuildInfo::server`, `gameStatusKey` in the web part. Format note: `docs/formats/server-version.md`.
- Tests: the file with CRLF and cp1251 bytes, the places it is searched in (also the one too deep), a `Version.txt` that is not a server's, binary and too big files, `.rev` priority; the status bar key and both texts.

### Checked, nothing changed
- **Decoding speed after 0.1.93** (the maintainer felt it slower): the same release build of `adv-core`, 0.1.92 against 0.1.93, one stereo CELT stream of 5:21 decodes in 1.63 s and 1.46 s, all Vorbis streams of `Naira` (55) in 183 ms and 183 ms. The 6-channel stream of 5:21 (not decodable before 0.1.93) takes 4.6 s: three decoders and a 170 MB WAV. The first Play of a stream decodes it whole.

### Not verified
- The status bar in the window (checked by the type check and tests only); servers other than 1.1.02.0.

## 0.1.93

### Added
- **FSB5 IMA ADPCM (codec 7)** is decoded: client 5.0 sound banks (`AirElemental`, `Naira`, `WormUnderground`, `MountHorseMechanic`) played with the error "the IMA ADPCM codec is not supported yet". The block layout is the one of FSB4 (`fsb4::decode_ima` is reused).
- **FSB5 PCM 16-bit (codec 2)** is decoded (`Bank.bsb` of client 5.0).
- **CELT with more than two channels**: 6-channel adaptive music (`Conquer_adaptive` in `Music_StartZones.fsb`, the streams of `Music_Ingame.fsb`) failed with "celt: only mono and stereo are supported". Channels are coded as stereo pairs, a frame is one packet per pair.
- **`Profiles/client.version` of client 5.0** is read and shown as a list of paks with sizes (`adv_core::gamever::parse_client_version`); it was shown as binary text noise.
- **`game.version` `ver3` (client 1.0)** is read (version `1.0.02.8`, 4 directories, 160 files): the status bar shows the version and the file shows as a listing. `ManifestFile::hashes` is now a `Vec<u8>` (32 bytes in `ver5`, 4 in `ver3`).
- Tests: PCM16 and IMA in FSB5 (also short data, half block), the refusal of another codec by name, CELT layout and 6 channels (also a last frame without all its packets), shared-data FSB4 bank and its failure path, `ver3` (also cut files), `client.version` (also damaged), the two previews in the session.

### Fixed
- **Client 1.0 `Placeholder/Bank.bsb` opened as hex**: three FSB4 headers each claim all the data of the bank, the reader refused the second one ("data of stream 1 runs past end of file"). A stream that does not fit after the previous one now shares the data from the start of the data area (when it fits there); a stream longer than all the data is still an error.

### Docs
- First pass of the doc refresh (A-08), facts checked against the code, the changelog and the files of this session: `README.md` and `README.ru.md` (version, milestones, the layout table now lists `session`, `desktop`, `scripts`, `tools`), `ARCHITECTURE.md` (the two missing crates, Tauri 2, tests on real files), `ROADMAP.md` (status date and version, rows M3 and M8, the stale encoding item, block A), `GAPS.md` (G-10, G-15), `SUPPORTED-VERSIONS.md` (new section for clients 1.0.02 and 5.0.02.55.4), `formats/README.md` (new rows, the `.bev` row was outside the table), `media.md` (a note on the codecs seen since), `CLI-AND-APP.md` (new section 0 with every command of `adv`, made from its help; the old tables stay as proposals and the section names what is not implemented). The text of `adv audio export` in the help now names all four decoders.
- Not touched (not checked yet): `FORMATS-PLAN.md`, `CORE-DESIGN.md`, `ROADMAP-DETAILED.md`, `PORTING-PLAN.md`, `SPEC-audit-and-modding.md`, `SECURITY-AND-QUALITY.md`, `TOOLS-STUDY.md`, `INSTALL.md`, `docs/formats/*` other than the ones above.

### Verified
- IMA against Vorbis: the same sounds exist in client 5.0 (IMA) and 7.0 (Vorbis). Correlation of the decoded streams: `AirElemental` 0.957 to 0.998 (mono), `Naira` 0.962 to 0.993 (stereo, both channels), same lengths up to the last 64 frame block.
- 6-channel CELT: the third pair of `Conquer_adaptive` correlates 0.98 with the stereo stream `Conquer_high` of the same bank (equal level); all 14 streams of `Music_StartZones.fsb` and 11 of `Music_Ingame.fsb` decode (release build, 13.5 s for the first bank).
- `game.version` (1.0.02) and `client.version` (5.0.02.55.4) parse to the last byte (160 files in 4 directories; 1 735 paks, 8 662 262 248 bytes).
- `Bank.bsb` of 1.0.02 gives three streams of 2028 samples, `Bank.bsb` of 5.0 one stream of 2028 samples.
- Whole workspace on Linux with Rust 1.100.0: `cargo fmt --check`, `clippy --workspace --all-targets -D warnings` (including `adv-desktop`, after `npm run build` of the web part), `cargo test` of `adv-core` (280), `adv-session` (37), `adv-cli` and `adv-desktop` (2); web: `typecheck` and 53 tests; `check-repo` ok.

### Not verified
- Listening: nothing was played; IMA and CELT were checked by correlation only. The channel order of the 6-channel output (pair 1 left and right, pair 2, pair 3) against 5.1.
- `Music_Zone.fsb`: the uploaded split archive is damaged (about 66 MB of 165 MB could be extracted); its header lists 59 streams, the 6-channel stream was not decoded.
- The shared-data rule for the placeholder bank is a guess from one file; how FMOD reads those headers is not known. The 29 header bytes of `client.version` and the 16 bytes per record are not interpreted.
- The Windows build and the window itself (not run here); the web part only by type check, unit tests and a build.

## 0.1.92

### Added
- **The client version is recognised from `Version.pak`** when there is no `game.version` (status bar "Game data: ..."): new module `adv-core::clientid`, table made from the six samples sent by the maintainer (Allods Online 7.0, 11.0, 17.0, 18.0, Cloud Pirates 1.5, 1.7). Recognition is by the `GameCenterInfo` number and the pak count (a patch with a few paks more or less is accepted); unknown numbers are shown as numbers, never guessed. `Session::version_pak_info`.
- `GameCenterInfo.bin` and `DataPacksInfo.bin` are shown as **text** in the viewer: the first as it is, the second as a table (a header line with the pak and file counts, then name, file count and size of every pak). Before, both were shown as binary hex (the second is a text list of 27 to 35 MB).
- Tests: `clientid` (number, all samples, patch tolerance, no guessing, the 7.0 stub), the two previews, `game_version` in a client folder inside the opened folder and the `Version.pak` fallback (known, unknown, 7.0 stub, none).

### Fixed
- **"Game data: version unknown" when the opened folder holds the client folder** (as in `allods 1.1/Allods Online/Profiles/game.version`): the search went only up from the opened folder. It now also looks one level down.

### Verified
- All six `Version.pak` samples: the status bar gives `Allods Online 7.0`, `11.0`, `17.0`, `18.0`, `Cloud Pirates 1.5` and `1.7`; `packsinfo::parse` reads the five lists (935, 711, 719, 93 and 222 paks; every declared file count equals the lines listed). The 35 MB list is read and counted in 0.18 to 0.32 s in a release build.
- Whole workspace including `adv-desktop`: `clippy -D warnings`, `fmt`, all tests.

### Not verified
- That a patch of the same version keeps the same `GameCenterInfo` number (one sample per version); what the numbers mean.
- `game.version` of client 1.1 (tag `ver4`): not available here; the reader accepts any tag, whether the layout is the same is not known.
- The Windows build and the window.

## 0.1.91

### Fixed
- **0.1.90 did not build** (`adv-desktop`: `error[E0027]: pattern does not mention fields banks, categories, waves`). 0.1.90 added the lists `banks`, `categories` and `waves` to `Preview::Bev` in the core, and the desktop crate, which has its own copy of that type (`PreviewDto::Bev`) and the conversion from it, was not updated. My mistake: I searched the core, the session and the CLI for users of `Preview::Bev` but not the desktop crate, and the desktop crate could not be compiled in my sandbox. The two places are fixed (`crates/desktop/src/commands.rs`).

### Changed
- **Process:** the sandbox now has the Linux GUI libraries (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`), so the whole workspace is checked before a delivery: `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo test` for every crate, including `adv-desktop`. Until 0.1.90 `adv-desktop` was never compiled by me.

### Verified
- `cargo check -p adv-desktop` finishes (3 min 28 s from scratch on Linux), `clippy -D warnings` is clean for the whole workspace, `fmt` clean; 322 tests of `adv-core`, `adv-cli`, `adv-session` and 2 of `adv-desktop` pass; 53 web tests pass.

### Not verified
- The Windows build itself (the failure came from Windows; the same code now type-checks on Linux), and the window.

## 0.1.90

### Added
- **`.bev` of client 1.1 (FMOD event project `FEV1`)**: new module `adv-core::fev1`, new command `adv bev FILE [--json] [--unpack OUT]`, and the viewer shows them (project, format version, wave banks, categories, names, wave files). Large `.bev` files are zlib streams of the project; "unpacking" is the inflate (`--unpack`, never overwrites). Read exactly: project name, wave banks (with the 8 byte id of version `0x3D`), category tree. **Not decoded**: event groups, events, parameters, sound definitions. They are listed as an *outline* of names in file order, with the wave file names separately. Version `0x39` (`Voice.bev`) is read too. See `docs/formats/fev1.md`.
- Tests: `fev1` (project, banks, categories and tail names; old version without bank id and zlib; a broken file keeps the project and the names; other data and truncation never panic), `adv bev` (JSON, unpack, no overwrite).

### Fixed
- **Stereo IMA ADPCM** (client 1.1 interface sounds, `Interface.bsb`): the channels were read as two blocks one after another; the real layout is the Microsoft one (headers of both channels first, then rounds of 4 bytes per channel). Checked by how well the blocks of one channel follow each other: 83 to 85 % with the right layout, 22 to 25 % with the old one. The decoder gives the same samples as an independent Python decoder on 4 streams.
- **Short sounds showed `0:00`**: footsteps and clicks last 0.1 to 0.5 s. Under ten seconds the duration now has hundredths (`0:00.30`). The footstep banks themselves were decoded correctly (mono PCM 16 bit, all 24 streams, none silent).

### Changed
- `docs/formats/fsb4.md` (stereo IMA), `docs/formats/README.md`, `docs/REFERENCES.md` (xoreos-tools format reference, the PDF named glTF 2.1 is 2.0.1), `docs/SUPPORTED-VERSIONS.md`.
- `Preview::Bev` has the new lists `banks`, `categories`, `waves`; `adv-cli` has `flate2` as a test dependency (already in the project).

### Verified
- `Placeholder.bev`, `CharactersFoley.bev` (34 banks, 6 categories, 2 235 names, 3 125 wave files) and `Voice.bev` (version `0x39`, 40 banks): all read; the unpacked file of `CharactersFoley.bev` is byte-identical to a Python zlib inflate.
- The four banks sent on 2026-11-29: `SmallMud`, `SmallWood`, `SmiallWater` (24 PCM streams) and `Interface` (60 streams, mono and stereo IMA) decode without an error and none is silent.
- Rust and web tests pass, `clippy -D warnings` and `fmt` clean (rustc 1.100.0, Linux).

### Not verified
- The layout of events, layers, parameters, sound definitions of `FEV1` version `0x3D` (the reader does not claim it); which name is an event and which a group.
- That `.bev` of other `SFX_*` archives (`Music.bev`, `World.bev`, `Weapon.bev`) read the same way: only the three files above were read; they have the same header and version.
- The stereo channel order of left and right (which of the two is left); the app window and the Windows build.

## 0.1.89

### Added
- **Save WAV for the MP3 music of FSB4 banks.** New dependency (approved by the maintainer 2026-11-28): `symphonia-core` and `symphonia-bundle-mp3` 0.6.1, pinned (MPL-2.0, published 2026-08-13; only these two crates, not the whole `symphonia`; they bring `lazy_static` and `log`). New module `adv-core::mp3dec`. **Play** and **Save MP3** are unchanged: they give the stream as stored.
- Tests: a 1 kHz stereo tone through the encoder of this crate and back (the energy at 1 kHz is over 200 times the energy at 5 kHz in both channels, the length is exact, the WAV has the right size), and a header with a wrong sample count cannot make the output grow.

### Changed
- `docs/DEPENDENCIES.md`, `scripts/third-party-purpose.json`, `docs/THIRD-PARTY.md` and `web/src/third-party.json` (regenerated: the list also corrects older versions).

### Verified
- `Music_Astral.fsb`, streams 2 and 3: our WAV has the same length as the one from `mpg123` (3 398 400 and 4 081 536 frames), the same rate and channels, offset 0, difference RMS 0.70 and 0.71 against signal RMS 7 739 and 8 800 (81 dB below the signal). About 0.1 s per stream.
- Rust and web tests pass, `clippy -D warnings` and `fmt` clean (rustc 1.100.0, Linux).

### Not verified
- `cargo deny` (not installed in the sandbox): the licence MPL-2.0 is already on the allow list of `deny.toml`.
- Windows build and the app window; MPEG-2 and MPEG-2.5 streams inside banks (none seen; the decoder supports them).
- Still open from 0.1.88: the FSB4 `.bev` (`FEV1`) reader, stereo IMA ADPCM channel order, models that have several textures (for example the brown and the white bear), the "two pairs of legs" variants.

## 0.1.88

### Fixed
- **Models of client 1.1 were still white in the Windows app after 0.1.87.** The model file was right (the exported glTF has its pictures; the first texture is a real skin atlas), the viewer lost them: three.js 0.187 loads embedded pictures with `fetch()` on a `blob:` address in Chromium (WebView2), the app's content security policy allowed `blob:` only for images and media, not for `connect-src`, and the glTF loader quietly gives a plain white material when a picture fails. `connect-src` now allows `blob:`. If the pictures still cannot be loaded, the viewer now reports it ("the pictures could not be loaded into the viewer") instead of showing a white model.
- **Sounds in FSB4 banks with IMA ADPCM were rough** ("as if read wrongly"): every block of 64 samples left out its first sample and used one nibble too many. Fixed (see `docs/formats/fsb4.md`).
- **Music banks of client 1.1** (`Music_Astral.fsb`, `Music_Zone.fsb`, mode `0x10002240`) gave "FSB4 stream mode 0x10002240 cannot be decoded here". These streams are MP3 frames. They are recognised now: **Play** plays them, **Save MP3** saves the stream as it is stored (no re-encode, no loss). **Save WAV** for such a stream says that the stream is MP3 inside the bank and to save it as MP3.

### Added
- `fsb4::is_mpeg`, `fsb4::mpeg_frames`, `Bank::mpeg`, `preview::audio_play`, `Session::audio_play`; the front end picks the MIME type of the sound from its first bytes (`web/src/audiomime.ts`). `web/src/gltfcheck.ts` (count of textured materials, lost textures).
- Tests: IMA block starts with its header and uses 63 nibbles; MPEG recognition, joining frames without padding, a mode with the MPEG bit but other data, truncated data; `soundMime`; `texturedMaterialCount`, `texturesLost`.

### Verified
- `World_ZE1_3D.bsb`: the jump at block joins is 0.98 to 1.05 of the jump elsewhere with the new rule (1.69 to 2.14 with the old one).
- `Music_Astral.fsb`: all 6 streams give a clean MP3 (frames x 1152 equals the sample count), `mpg123 -t` decodes all of them without a message.
- Client 1.1: the exported textured glTF of `ElfFemale` has 20 real pictures and 20 texture references (checked in the sandbox, not in the app window).
- Rust and web tests pass, `clippy -D warnings` and `fmt` clean (rustc 1.100.0, Linux).

### Not verified
- **The pictures on the Windows screen after the `connect-src` change**: the cause was found by reading the three.js source and the app's policy and by checking the model file, but the app window itself could not be run here. If the models are still white, the message from the viewer now says so.
- Playback of the MP3 streams in the app window (the bytes are valid; the dock plays them as `audio/mpeg`).
- **Save WAV of MP3-in-bank streams** (needs an MP3 decoder; `symphonia`, MPL-2.0, is a candidate in `docs/DEPENDENCIES.md`: waiting for the maintainer's approval).
- Stereo IMA ADPCM channel order; the FSB4 `.bev` (`FEV1`) reader (not written yet).
- "Two pairs of legs" on `ElfFemale`: not investigated. Probable cause: the geometry holds several variants (legs, hair, hands) that the game shows one at a time (`hiddenGeosets` of the visual item) and the viewer draws all of them.

## 0.1.87

### Fixed
- **Models of client 1.1 were painted white when "textures" was ticked** (bug found by the maintainer in 0.1.85 on the Windows build). Two causes, both found on the real client 1.1.00.41:
  - The texture was looked up only in the archive of the model, but client 1.1 keeps many textures in other archives (the default Elf skin `ElfFemaleSkin00` is in `BaseLoceng.pak`, the model in `Characters.pak`). Now the texture is looked up by name in all archives of the opened folder: the model's own archive first, then the Russian and English base archives, then the rest by name. `HiRes` and `Mini` archives are skipped. When a single archive was opened, only that archive is searched.
  - The names from the database are lower case, the names in the 1.1 archives keep their spelling (`Characters/Elf_female/ElfFemaleFaceLower00.(Texture).bin`), and the lookup was case sensitive. Now it ignores case.
- The error text for a missing resource database no longer says that only client 7.0 is supported.

### Added
- Tests: texture found in another archive and in any letter case, own archive first, language order, unknown name keeps the old path, lookup stays inside a single opened archive.

### Verified
- Client 1.1.00.41, all 5 032 `(Geometry).bin` files of the 62 archives that hold models, through `Session::glb_textured` with the whole `Packs` folder open: **before** the fix all 301 models of `Characters`, `Creatures` and `Kania.Client` were white (0 images); **after** the fix 5 029 of 5 032 give a GLB, 4 875 of them with at least one texture (22 099 embedded images), 154 without any texture found, 3 errors. `ElfFemale`: 20 images, 20 texture references (was 0).
- The 3 errors are models that have no record in `Bin/pack.bin` (`Spells/FX/Mobs/Mushroom.Death` and two more). The 78 map databases hold no `Geometry` records, so a model cannot be described there.
- 310 tests of `adv-core`, `adv-cli` and `adv-session` pass, `clippy -D warnings` and `fmt` clean (rustc 1.100.0, Linux).

### Not verified
- The pictures on the screen: the check counts the images and references in the exported file, it does not show the model. The Windows build and the app window (the maintainer's "error" when ticking the box could not be reproduced except for the 3 models above; the exact message and the model path would help).
- Why 154 models get no texture (`World_Races_Pirates` 20 of 27, `Spells` 87, `World_Races_Kania` 15): not analysed; the textures may be in archives this client release does not have, or the elements may have no diffuse texture.
- 32-bit index buffers (`vb32`) in the textured export, material tracks in the viewer.

## 0.1.86

### Changed
- Animated glTF export binds clip tracks to the bones of the model **by name**. `Clip` has a new field `names` (the bone name of every track; empty when the clip has no usable name table). Bones without a track keep their bind pose, tracks without a bone are dropped, a repeated name animates the bone once, and no matching bone is an error. A clip without names keeps the old rule (one track per bone, skeleton order). Before, a clip with another bone count was rejected and a clip with the same bones in another order was bound to the wrong bones.
- `docs/formats/skeletal-animation.md` (section on binding), `docs/SUPPORTED-VERSIONS.md`, `docs/PORTING-PLAN.md`.

### Added
- Tests: clip with fewer bones, clip in another order, unknown and repeated names, no match, clip without names (by-number rule kept).

### Verified
- Client 1.1.00.41, all 5 776 clips of `Characters.pak` and `Creatures.pak` against the skeleton names of the geometry in their folder: identical names and order 4 233; same set, other order 36; fewer bones in skeleton order 1 491; one clip with a name not in the skeleton. So 1 527 clips (26 %) cannot be bound by number.
- End to end with the geometry of the folder: 5 716 of 5 761 clips give an animated GLB, 444 294 of 452 531 skeleton bones animated in those files.
- 308 tests of `adv-core`, `adv-cli` and `adv-session` pass, `clippy -D warnings` and `fmt` clean (rustc 1.100.0, Linux).

### Not verified
- The look of the animated models in a viewer; playback of material tracks in the viewer (still only the reader and `adv anim`).
- Known limit, not new: 45 clips of `Creatures/EvilEyeBoss` (9) and `Creatures/GolemJunes` (36) give no animated GLB because 2 bones of each model have a mirrored (reflection) local rotation, which the GLB writer rejects.
- Windows build.

## 0.1.85

### Added
- `animation::bone_names`: the names of the bone tracks of a clip. `animation::material_tracks`: the material tracks (transparency as the amount removed, U and V texture shift as fractions of a turn), one sample per frame; unflagged channels are 0.
- `adv anim <clip> [--json]`: frame rate, frames, bone names and the material tracks of a clip.
- Tests: names (read, wrong count, no table), material tracks (all channels, one channel, no tracks, bad flags, wrong size, float payload), truncated clips never panic, `adv anim` text, JSON and error exit.

### Changed
- `docs/formats/skeletal-animation.md`, `docs/SUPPORTED-VERSIONS.md`, `docs/PORTING-PLAN.md`: client 1.1.00.41 animation facts.

### Verified
- Client 1.1.00.41: all 5 776 clips of `Characters.pak` and `Creatures.pak` decode (336 449 frames, 453 266 bone tracks) and have a name for every bone track; 289 of them (68 424 poses) agree with the Python exporter (largest difference 2.3e-6 for positions, quaternion `|dot|` at least 0.9999992); 32 clips have material tracks (111 tracks), 57 samples of 6 clips agree with the exporter (3.7e-7).
- 304 tests of `adv-core`, `adv-cli` and `adv-session` pass, `clippy -D warnings` and `fmt` clean (rustc 1.100.0, Linux).

### Not verified
- That track `i` is bone `i` of the model's skeleton on client 1.1; playback of material tracks in the viewer (not implemented yet, only the reader); the `nameOrder` array; Windows build.

## 0.1.84

### Changed
- Rust toolchain 1.100 instead of 1.99: `rust-toolchain.toml`, `rust-version` in `Cargo.toml`, README (both languages), INSTALL, BUILD-WINDOWS, CLAUDE, CORE-DESIGN. No code changes. Decision D-018.

### Verified
- On rustc 1.100.0 (Linux sandbox, conda-forge build): `cargo fmt --check` and `cargo clippy --locked -D warnings` clean, 298 tests of `adv-core`, `adv-cli`, `adv-session` pass.

### Not verified
- A build on Windows with the toolchain that rustup downloads for `1.100` (first run needs the network); the desktop crate (`adv-desktop`) on any platform from this sandbox.

## 0.1.83

### Added
- Core module `version`: a table of known resource-database signatures (client 1.1.00.41, 1.1.02.0, 1.1.04.44, 3.0, 4.0.02, 7.0.00, Cloud Pirates 1.7.7, 14.0.00.21, 14.0.01.71, 17.0.01.55) and `identify`, which reads the signature of a database (zlib or plain) from its first bytes in both the 32-bit and the 64-bit layout. Rows from the EditorTools table are marked as not checked on our files.
- Model elements of client 1.1: `binding::ElementLayout` (`V7_0`, `CLIENT_1_1`), `read_geometry_with`, `all_geometries_with`. The app picks the layout from the signature of `pack.bin`; unknown signatures keep the 7.0 layout, so 7.0 behaves as before. Client 1.1 models now get their texture per element (diffuse only; `material.params` is not read).
- `adv db find` also finds databases of the 32-bit layout and prints the client name as a fifth column (`unknown` for a signature not in the table).
- `docs/PORTING-PLAN.md`: audit of the community tools (resource exporter, EditorTools, DatabaseUnpacker, blender-import, AODataViewer, AOUIEditor, AllodsV4_Developer) and a plan to port their functions.
- Tests: signature registry (consistency, zlib and plain, unknown, 64-bit, rejects), client 1.1 element layout (own field order, truncated image, bad sizes, layout by family), `adv db find` on a 32-bit database.

### Changed
- `docs/SUPPORTED-VERSIONS.md`, `docs/formats/model-binding.md`, `docs/formats/bin-db.md`: client 1.1.00.41 facts (see below), REFERENCES entry for the MIT resource exporter, FBX export put in the backlog.

### Verified
- On the client release 1.1.00.41 (Bin.pak): all 79 databases carry the signature `2419FD3C1B6C738A` (`adv db find` printed 79 rows); 5 189 Geometry records, 5 186 with elements, 39 585 elements, 38 675 with a diffuse texture, identical to an independent Python reader; for `ElfFemale` the ranges and textures of elements 0, 19 and 23 are identical.
- The `vb32` flag of `Geometry` lies at +60 (32 of 5 189 records, 30 of them with more than 65 535 vertices); the byte at +329 that the Python exporter tests is 0 everywhere.
- 1 834 of 2 280 `.bin` textures match their `Texture` record (DXT1 633, DXT5 1 201).
- 298 tests pass in `adv-core`, `adv-cli` and `adv-session` on Linux (rustc 1.100, the project pins 1.99); `cargo clippy -D warnings` and `cargo fmt` are clean. This includes the dependabot updates merged from `main` (clap 4.6.9, tauri 2.12.7, rusty_mp3 1.2.0, i18next 27.2.3, vitest 5.1.1).

### Not verified
- The textured 1.1 models in the real window on Windows; the desktop crate (`adv-desktop`) was not compiled here (no WebKit libraries).
- 32-bit index buffers (`vb32`) in the geometry reader; `material.params` of 1.1; the 446 textures whose records are probably in `Maps_*.bin`; texture type 3 of client 1.1 (79 records, probably RGBA as in the 7.0 layout).
- Signatures taken from the EditorTools table were not compared with files of those clients.

## 0.1.82

### Fixed
- Texture size guess (no database): a wide picture is preferred over a tall one with the same short side, and equal-size candidates are decoded and scored by the luminance step across 4x4 block edges. On 14 108 textures of client 1.1 the size is right in 98 % of cases (30 % before).
- Database pak choice: the pak is taken only when it holds `Bin/pack.bin` itself (a localisation pak with other files in `Bin/` was picked first and hid the database).
- Model textures: parts without a picture get the plain model colour instead of the glTF default white.
- Client 1.1 `Texture` record (width +52, height +56, mips +60, type +32) is read; the 7.0 layout is still tried first.

### Added
- "Texture" list next to "Apply textures": textures from the model folder and the sibling `Textures` folder (up to 300). A chosen texture covers every element; without a database entry the whole mesh gets it. Interface texts `texPick`, `texAuto` in Russian and English.
- Tests: 1.1 texture layout (and a rejected implausible mip count), orientation by content, flat data keeps the default, plain colour for untextured parts, database pak needs `Bin/pack.bin`.

### Not verified
- The texture list and the white-model fix in the real window on Windows; the cause of "texture not found" on the maintainer's 7.0 client (his exact error text is not known). Model elements of client 1.1 are not bound (record layout differs).

## 0.1.81

### Added
- Folder view has a "List / Thumbnails" switch (remembered between runs). In the thumbnail view every texture and model gets a small picture: textures from the decoded image, models as a front-view still drawn by one shared offscreen renderer. Pictures load when a tile scrolls into view, two at a time; leaving the folder drops the queue and frees the pictures. Models above 3 000 000 indices and models where WebGL is unavailable show "No preview". Folders and other files show a symbol.
- Interface texts `viewList`, `viewThumbs`, `thumbNone` in Russian and English. Web test for the job queue (limit and order, clearing).

### Not verified
- The look and speed of the tile view in the real window on Windows (large folders, models with many parts); the web build and tests pass, the desktop app was not compiled here.

## 0.1.80

### Added
- `adv db sound <pack.bin> [--filter]`: lists the `FMODProject` records (event file and banks) and the `CharacterSoundVariation` records (default project and FMOD event paths with the stored number) of a 32-bit database. The file may be zlib compressed or already inflated.
- Core module `soundbind` (`all_characters`, `all_projects`) with bounds-checked reads and 4 tests (success, missing fixes, truncated image and bad sizes, pointers outside the image).
- `docs/formats/sound-binding.md`: layouts of `CharacterSoundVariation` and `FMODProject`, the link from `VisCharacterTemplate`, and who points at sound projects (draft).

### Verified
- On the `pack.bin` of client 1.1.00.41: 11 character records and 14 projects are read; the events of `ElfMale` use the `Voice` project and their names occur in `SFX/Voice/Voice.bev`.

### Not verified
- Creature sounds (played by effect records), the meaning of the stored number and of the second array, 7.0 and 18.0 databases, display in the window.

## 0.1.79

### Fixed
- Kind lists (the filter row at the bottom of the side panel) showed only the first 1000 files with no way to see the rest. The list now holds up to 200 000 files and is shown in pages of 200 with Previous/Next buttons and a "from-to of total (page X of Y)" counter.
- The resource database is also looked for in `Bin*.pak` and `System*.pak` (not Mini/HiRes), not only in `BaseLoc*.pak`, so "Apply textures" works for clients that keep `Bin/pack.bin` there. Test `base_pak_also_finds_bin_pak_and_skips_packs_without_a_database`.

### Not verified
- The paging in the real window on Windows; loading a list of tens of thousands of files was not timed.
- That the maintainer's 7.0 client keeps its database in one of these paks.

## 0.1.78

### Fixed
- "Apply textures" failed for unpacked 7.0 data: the model had to sit inside a pak and the database in a `BaseLoc*.pak` under the opened folder. Now a model is matched to the database by the longest tail of its path, so it can be a loose file or in any pak, and a loose `Bin/pack.bin` below the opened folder is used when there is no `BaseLoc*.pak`.
- The error of the switch now names the cause: no database found (open the client folder), or the model is not in the database.

### Not verified
- On Windows in the real window. Checked on Linux with a folder of paks, a folder of loose files plus `Bin/pack.bin`, and a folder without the database (error text).

## 0.1.77

### Added
- `binding::ElementBinding::params`: per-element `CommonMaterialParams` (bump, effect mask, environment reflection, environment specular texture names, shininess, specular intensity) read through the element's `params` pointer; test `element_params_are_read_through_their_pointers`.
- Statistics of the 7.0 pack in `docs/formats/model-binding.md`.

### Not verified
- The new fields are not used by the viewer or the glTF export (no standard glTF slot for them).

## 0.1.76

### Fixed
- `adv db info` and the database reader open the current 18.0 `pack.bin` (build 1148): the file-name table is absent there and the struct names sit in directory slot 1. The old order is tried first; the new one is accepted only when every entry is a `struct NDb::` name.

### Added
- Test `build_1148_has_structs_in_table_one_and_no_names`.

### Not verified
- Names of resources of 18.0 are still unknown, so models of 18.0 get no textures (the root names are expected in `System/index.bin`, not seen yet).

## 0.1.75

### Added
- `adv-core::binding`: element ranges (LOD 0) and `diffuseTexture` of every Geometry record of a 7.0 `pack.bin`, read through the pointer-fix table.
- `Geometry::to_glb_textured`, `preview::mesh_glb_textured`: glTF split into one primitive per element with a PNG base colour texture per material; the BIN chunk is padded to 4 bytes.
- `Session::glb_textured` (textures are looked up next to the model, in the same archive), desktop command `get_textured_glb`.
- Model view: "Apply textures" switch, works together with the animation clips; wireframe also applies to textured models.
- `docs/formats/model-binding.md`.

### Changed
- Merged the maintainer's changes from GitHub `main` up to `ee395ee` (CELT bands, FSB4, texture reader, stale-answer guards in the web UI, cookie 0.18.3, url 2.5.9, README and format notes).

### Not verified
- `adv-desktop` (not compiled here), the switch in the real window on Windows.
- Models of client 18.0 (no binding yet), effect textures from other folders.

## 0.1.74

### Added
- Model view: a list of animation clips of the model (files `.(SkeletalAnimation).bin` in its folder and in an `Animations` folder next to it), a pause/play button and a "Loop" checkbox (on by default). The model is shown skinned and plays the chosen clip; "No animation" returns the static mesh. Texts in ru and en.
- `Session::clips_of`, `Session::glb_animated`, `adv_core::preview::mesh_glb_animated`; app commands `get_clips`, `get_animated_glb`.
- Tests: world pose of a scaled bone matrix, a clip that is not a clip, clips next to a model.

### Changed
- Merged GitHub `main` (pull requests 3, 4, 5, 6): `fixes.rs`, `material.rs`, `declared_stride`, formats notes `pack-bin-object-image.md`, `pack-fixes.md`, `common-material.md`, `INSTALL.md`; vite 8.3.8, zip 9.7.3.
- `crates/desktop/icons/icon.icns` recompressed without loss (2 070 377 to 1 946 628 bytes) to fit the repository size limit.
- Added `CONTRIBUTORS.md` and a Contributors section in both READMEs.
- `docs/formats/geometry-bin.md` regrouped: scaled bones next to the bind pose, the database record notes under one heading with links to the new format notes.

### Fixed
- Models of client 18.0 (bone matrices with a uniform scale 1.2): the skeleton pose is inverted with the scale and the `.glb` nodes carry the scale ratio, so clips of `Mirianna` are accepted. Models of 7.0 give the same pose (the numbers in the `.glb` differ in the seventh digit).

### Known
- Checked: `.glb` of ArchdemonMage (7.0) and Mirianna (18.0) with clips load and play in a headless Chromium (the mesh stays whole and the time runs); not checked in the app (`adv-desktop` is not built here) and no side-by-side look at the motion against the game.
- Bone `Twist_L` of Mirianna has a different scale (0.815) and its rest translation differs from the clip.
- Bones with a non-uniform scale are not handled.

## 0.1.73

### Added
- Archives `.7z`, `.xz`, `.tar.xz`, `.txz` open as folders (`adv_core::archive`: `Kind::SevenZ`, `TarXz`, `Xz`, `SevenZArchive`).
- Dependencies `lzma-rust2` 0.25.0 (2026-11-01, Apache-2.0) and `sevenz-rust2` 0.25.0 (2026-11-06, Apache-2.0), both pure Rust, `default-features = false`; dev features `encoder`/`compress` for the tests.
- Tests: names of the kinds, `.tar.xz` and `.xz`, every cut and a damaged byte of an xz stream, inflate cap, `.7z` listing and reading, unsafe path skipped, every cut and every damaged byte of a `.7z` (no panic).
- `docs/THIRD-PARTY.md`, `docs/DEPENDENCIES.md` and the list in the app got the two components.

### Known
- Not checked on real `.7z`/`.xz` files, only on synthetic ones; not checked in the app.
- `.7z` with AES, bzip2, ppmd, zstd or brotli is not read (the features are off). A solid `.7z` is decoded from the start of its block for every file.
- `.tar.bz2` and `.rar` are not supported: no suitable crate (bzip2 0.6.1 is from 2025; `unrar` wraps non-free UnRAR code).

## 0.1.72

### Added
- `.bev` files (FMOD Designer `FEV ` projects, zlib) are previewed: format version, project name, languages, chunk sizes, plain names and event/wave paths from the string table (`adv_core::bev`, preview kind `bev`). The labels come from the interface language files (ru and en). The event data (`LGCY`, `EPRP`, `OBCT`) is listed by size and not decoded.
- Tests: project, languages and strings (plain and zlib), data without a container, every cut of the file and of the zlib stream, a damaged string table (count too large, offset outside, huge count), a chunk past the end, random damage (2000 files), inflate cap; preview of a `.bev` container and of junk named `.bev`.
- `docs/formats/fsb4.md`: `.bev` layout.

### Known
- Checked on `VoiceDialogs03.bev` (916 strings) in the core; not checked in the app. Which event plays which sound bank is not decoded.
- FSB4 codecs other than IMA ADPCM and raw PCM are still not supported: the only FSB4 sample is the Cloud Pirates bank (IMA, all 119 streams decode), so another codec cannot be checked.

## 0.1.71

### Added
- Archives `.tar`, `.tar.gz`, `.tgz` and `.gz` open like folders in the viewer (`adv_core::archive::Archive`, no new dependency; `flate2` was already used). TAR: header checksum, octal and base-256 sizes, GNU long names, pax `path` and `size`, ustar `prefix`; directories, links and other types are skipped with a reason; unsafe paths (`..`, absolute), duplicates, over-limit entries and cut-off data are skipped with a reason; a damaged header after the first ends the listing and keeps earlier entries; a damaged first header is an error. GZ: inflated into memory with the output cap and the ratio guard; a tar inside is detected by the `ustar` signature, otherwise the file is one entry named without `.gz`.
- Tests: list and read, empty tar, `.tar.gz`/`.tgz`/`.gz`, single gz, long names, pax, prefix, unsafe/duplicate/link entries, size limit, base-256 sizes, truncated tar, corrupted headers, gzip bomb and damage, every cut and random damage without panic, kinds by file name; session: a folder with `.tar`, `.tgz` and `.gz` is browsed and read.
- `docs/formats/archives.md`.

### Changed
- The session opens any archive through `Archive` (ZIP/`.pak` behaviour is unchanged). Error text for a file that is not a folder or an archive lists the supported extensions.
- `flate2` added to the dev-dependencies of `adv-session` (workspace version, tests only).

### Known
- `adv` (command line) still opens only `.pak`/`.zip`; `.7z`, `.rar`, `.tar.bz2`, `.tar.xz` need new dependencies and an owner decision.
- Not checked in the app on Windows.

## 0.1.70

### Changed
- Replaces the page-side SVG detection of 0.1.69 (removed): the file is sanitised first, the page only draws the clean copy.

### Added
- `.svg` files are sanitised in the core before they are shown (`adv_core::svg::sanitize`, no new dependency): a small XML reader, then a new document is written from allow-lists of elements (shapes, text, gradients, patterns, clip/mask, markers, filters and their primitives, `use`, `image`), attributes and values. Removed: scripts, `foreignObject`, animation (`animate`, `set`), `style` elements, `a`, `iframe` and any other element not on the list (with its content); event handlers and other attributes not on the list; links other than `#fragment` (and inline `data:image/png|jpeg|gif|webp;base64` on `image`); `url(...)` that does not point at a `#fragment`, `javascript:`, `expression(`, `@import`, backslashes in values. Files with a DOCTYPE subset or entities (other than the five XML ones and numeric ones), mismatched tags, a root other than `svg`, nesting over 128, over 200000 elements or over 4 MiB are refused and shown as text. The namespace is rewritten on the root.
- Preview kind `svg` (clean copy, original text, number and names of removed items). The page draws the clean copy as an `<img>` (second layer: scripts and outside links do not run in an image either). Buttons Picture / Source; a line tells what was removed or that nothing had to be. Texts in ru and en.
- Tests (core): clean file, namespace, scripts and handlers, foreign content, animation and style elements, links, `url()` values, unknown and prefixed attributes, comments/PI/DOCTYPE, CDATA and escaping, entities and entity bombs, malformed files, limits, repeated names, UTF-16, every cut and random damage of a sample without panic, nothing active in the output; preview of a dirty SVG and of a broken SVG (shown as text).

### Known
- Not checked in a browser here (type check and tests only); `adv-desktop` mapping of the new preview kind is not compiled here.
- SVG export of scenes (M13) is separate.

## 0.1.69

### Added
- `.svg` files are drawn as pictures (an `<img>` from a blob, so scripts and outside links do not run); buttons Picture / Source switch to the text; an SVG the browser cannot draw falls back to the source with a note. Only whole files qualify (the first element is `<svg`, after prolog, comments and doctype); files cut at 256 KiB stay text. Texts in ru and en.
- Tests: SVG detection (plain, with prolog/comment/doctype/BOM, other extension, cut file, non-svg root).

### Known
- Not checked in a browser here (only type check and unit tests); SVG export of scenes (M13) is separate.

## 0.1.68

### Added
- About dialog: "Components and licenses" list (name, version, licence, purpose in the interface language, link). Data in `web/src/third-party.json`.
- `scripts/third-party.mjs generate|check`: builds the list from `cargo metadata` and `web/node_modules` (direct runtime dependencies, `@tauri-apps/api` as bundled), plus code ported into the repository (libcelt); writes `docs/THIRD-PARTY.md` with all 420 Rust packages of the build. `check` fails when the files are out of date, a direct dependency has no ru/en purpose in `scripts/third-party-purpose.json`, or a licence is not on the allowed list (an OR expression passes when one alternative is allowed). Added to `check-all.sh` and `check-all.ps1`.
- Tests: licence expressions (`scripts/third-party.test.mjs`); the dialog lists components in both languages, escapes names, links only `https`; every component has ru and en text.

## 0.1.67

### Added
- FSB5 mode 12 (CELT, FMOD CELT 0.11): decoder in `adv_core::celt` (port of libcelt 0.11, float build without the post-filter): range decoder, Laplace, PVQ/CWRS, pulse cache and band allocation, band shape decoding with stereo split and folding, anti-collapse, inverse MDCT, de-emphasis. Used by `Voice_*.bsb` of 18.0 clients and `Ambience_*.fsb`; works in the viewer, `adv audio export` (WAV and MP3).
- FMOD packet framing (`0xf30dc317`, size, packet) and frame size detection from the packet count.
- Tests: zero packet gives a full frame, mono frame, truncated packet, unsupported layouts, damaged packets of several modes do not panic; framed stream, header length wins over whole frames, frame size from packet count, cut-off or unframed stream is an error.
- NOTICE entry for the Xiph BSD code.

### Changed
- Error for FSB5 mode 12 no longer says "not supported"; other unsupported codecs keep the codec name in the error.

### Known
- Checked against the C reference on one Voice stream (max difference 1 LSB) and by decoding 477 streams of 6 Voice banks without errors; `Ambience_*.fsb` were not available for the check; not compared by ear with the game.
- Packets with the post-filter flag are rejected as corrupted (not seen in samples).

## 0.1.66

### Added
- Sound of `.ogv` videos: the Vorbis track of the Ogg file is decoded in the core (`adv_core::video::ogg_audio`, block sizes taken from the identification header, so any standard libvorbis stream works), sent to the page as WAV (`video_audio` call and command) and played next to the picture; while it plays it is the clock of the picture (frames follow `currentTime`), after its end the wall clock continues. A video without sound plays as before.
- Loop checkbox for the video player and for the bottom sound player.
- Tests: tiny synthetic video with a 440 Hz mono track (ffmpeg, kept as hex): rate, channels, length, frequency; no track in a silent video; truncated and corrupted files do not panic.

### Changed
- Video layout: the picture is scaled to the free height of the window (aspect kept), controls are under it, the video line (size, rate, length, frames) is under the controls.
- All file views: the file name is a smaller bold line, the save buttons are a bar under the data that stays at the bottom of the view.
- Starting a video pauses the bottom sound player and clears the old error message.

### Fixed
- Changing the language added another title, sound control and close button to the bottom player each time (it was filled again without being cleared).

### Known
- Not verified: sound sync on Windows (checked in Chromium without sound, with a stub for the app calls), `adv-desktop` compile.
- Video export to MKV, settings page, SVG, archive and office viewers, CELT are still open.

## 0.1.65

### Fixed
- FSB5 channel layout: bits 5..6 of the sample mode word are read as a field (0 = mono, 1 = stereo, 2 = 6 channels, 3 = 8 channels). Music banks of 18.0 clients store adaptive and some other tracks as 6-channel Vorbis; they were read as mono and decoded as noise (`Siege_warfare_adaptive`, `NihazAdaptive`, `JungleAdaptive`, `IllusionWorldAdaptive`, `Conquer_adaptive`, `ASS_Battle01`). Checked on the maintainer's samples: smooth output, no clipping.
- Video player: a negative frame index could be requested after Play (`invalid args 'start' ... integer '-1'`); the playback clock now never goes below its start.

### Changed
- WAV with more than two channels is written with the WAVE_FORMAT_EXTENSIBLE header and a speaker mask (6 channels: 5.1, 8 channels: 7.1).
- MP3 export of sounds with 3 to 16 channels mixes them down to stereo (5.1/7.1 by the usual layout without the low-frequency channel; other counts: even channels left, odd right); documented as a lossy step. A channel count from a chunk of type 1 (for example 10) is used as is.

### Known
- FSB5 mode 12 (CELT): `Ambience_TP.fsb`, `Ambience_ForestSpring.fsb`, `Voice_*.bsb` of 18.0 clients are still not decoded. A reference decoder of the old CELT bitstream (libcelt 0.11, from the Xiph history) decodes the voice streams, so a port is possible.
- The sound of `.ogv` videos is not played yet; no LOOP option; the video layout does not fit the window yet (reported by the maintainer, planned).
- `NoSOUND` streams are 0.06 s of silence at 8000 Hz (valid, not damaged).
- Not verified: `adv-desktop` compile; playback of 6-channel WAV in the Windows window.

## 0.1.64

### Fixed
- FSB5 data offset: bit 6 of the sample mode word no longer counts as part of the offset (offset is bits 7..33 in units of 32 bytes). Mono music banks with that bit set (`Music_ASS.fsb`, `Music_Astral_hangar.fsb`) read their first packet 16 bytes late and decoded to a few hundred samples while reporting success; they now decode to full length, as do all 90 streams of `Music_Zone.fsb`.
- A Vorbis stream that ends before 98% of its declared length is now an error instead of a short successful file.
- WAV and MP3 buttons of a sound-bank stream propose the stream name as the file name (was the bank name for every stream).

### Changed
- Sound banks: Play, Save WAV and Save MP3 have a fixed width (long labels are cut), long stream names are cut with the full name in a tooltip.
- One sound player is pinned to the bottom of the window, above the status bar (title of the playing stream, spinner while decoding, close button); playing continues while browsing other files.
- Error text for unsupported FSB5 codecs names the codec (for example "CELT (FSB5 mode 12)").

### Known
- FSB5 mode 12 (CELT), used by the `Voice_*.bsb` banks of 18.0 clients, is not decoded (documented in `docs/formats/vorbis-fsb.md`).
- Not verified: `adv-desktop` compile; the bottom player in the Windows window (checked in Chromium with a stub).

## 0.1.63

### Added
- In-window video playback for `.ogv` (Theora): canvas player with Play/Pause, a position slider and a time label; frames are decoded in the app and converted on the page. New core module `adv_core::video` (Ogg packet reader with limits, Theora decoding, planar YCbCr frames), session calls `video_open` and `video_frames`, commands of the same names in `adv-desktop`.
- Dependency `theora-rs` 0.1.0 (MPL-2.0, released 2026-10-08, no runtime dependencies), approved by the maintainer; NOTICE updated.
- Activity indicators: a bar at the top of the window appears when an app call stays pending for more than 0.3 s; a spinner shows while the player loads frames.
- Tests: tiny synthetic Theora video (made with ffmpeg from its test pattern, kept as hex in `video_fixture.rs`): geometry and frame count, rewind, truncated and corrupted files (no panics), oversize picture refused; web tests for the YCbCr to RGB conversion.
- Strings `videoPlay`, `videoPause`, `videoBuffering`, `videoPosition`, `videoFailed` (ru, en); `videoNote` now says playback is available in the app only.

### Not verified
- `adv-desktop` (`video_open`, `video_frames`) was not compiled here; playback inside the Windows window; behaviour on long or 4K videos. The player was checked in Chromium with synthetic frames; the decoder on the real `Intro.ogv` (73 frames, one frame viewed).

## 0.1.62

### Added
- MP3 export of sounds: `adv audio export --format mp3` (default `wav`), "Save MP3" button next to each stream in the app, `Session::audio_mp3`, `save_as` format `mp3`. Highest constant bitrate for the sample rate (320 kbps for 32/44.1/48 kHz, 160 kbps for MPEG-2 rates). Rates MP3 cannot carry and more than two channels are refused with a message. `--format mp3` is not available with `--vgmstream`.
- Dependency `rusty_mp3` 1.1.0 (Apache-2.0, released 2026-11-19, no runtime dependencies), approved by the maintainer.
- Tests: stereo tone round trip (length, rate, signal-to-noise), mono MPEG-2 rate, refused rate/channels/empty sound, 10-sample sound. Real streams: signal-to-noise 34.5 to 51.5 dB (see `docs/formats/mp3-export.md`).
- Strings `saveMp3`, `filterMp3` (ru, en).

### Not verified
- `adv-desktop` (`save_as` with `mp3`) was not compiled here; no listening test; Windows run.

## 0.1.61

### Added
- FSB4 sound banks (Cloud Pirates `.bsb`/`.fsb`): list, player and WAV export (`adv audio list/export`, the app). Codecs: IMA ADPCM (mono verified on a real bank, all 119 streams decode) and raw PCM 8/16-bit (draft). Other codecs fail with their mode value. Tests: synthetic success (step rule, length cut, stereo order, PCM), refused codec, truncated and corrupted banks, damaged step index.
- README.md and README.ru.md: the install and build guide (Windows and Linux) moved in from the maintainer's INSTALL.md; paths use `%USERPROFILE%\Downloads\BUILDS` and `<version>`; the developer section is now "Develop and test".
- `docs/formats/fsb4.md`, with a note on `.bev` (zlib, FMOD Designer `FEV FMT` project; not parsed yet).

### Changed
- `adv audio list` prints the bank kind (FSB4 or FSB5).
- Not verified: stereo block order, raw PCM, in-app playback of an FSB4 stream on Windows.

## 0.1.60

### Changed
- Model viewer: the start and "reset view" camera distance is computed from the bounding sphere and the field of view for both the height and the width of the window, so a model fits a narrow window too (before, a fixed multiple of the radius was used). The layout is measured before the first camera placement.
- Not verified: no WebGL check on a real model in this session.

## 0.1.59

### Added
- Folder view: Back and Forward buttons walk through the folders opened in this view (history of up to 100 entries; opening a new folder after going back drops the forward entries). Strings in Russian and English.

## 0.1.58

### Added
- Plain `.zip` files (mods, add-ons) are browsed like `.pak` archives: they open as folders in the tree and the folder view, take part in the name and text search, can be opened directly (Open file dialog accepts `.zip`) and complete in the path box. Test: a `.ZIP` with a nested folder (listing, reading, completion, opening directly, a text file is refused).

### Not verified
- Only simple, single-file ZIPs written by the test helper; split sets (`.z01`, `.z02`) and encrypted or ZIP64 archives were not tried. Windows and the Tauri window not checked.

## 0.1.57

### Added
- Explorer-like folder view: double-click a folder in the tree to list it in the main area, with clickable path crumbs (data root and every folder), an "Up one level" button, folders that open in place and files that open in the viewer. The list follows the type filter, sort order and the Mods/addons filter. A file view shows the crumbs of its folder above the title; clicking a crumb opens that folder. Strings in Russian and English.

### Not verified
- Checked in Chromium against a stubbed bridge (open folder, enter subfolder, open file, crumb, up); Windows and the Tauri window not checked. No back/forward history yet.

## 0.1.56

### Added
- Filter "Hide Mods and addons folders" (Russian and English, remembered): folders named `Mods` or `addons` (any case) disappear from the tree, and files under such folders from the name search, the text search and the type lists. A name like `Modsy` is not hidden. Off by default. Tests: `isJunkName`, `isJunkPath`.

### Not verified
- Checked in Chromium against a stubbed bridge (tree, search); Windows and the Tauri window not checked.
- Not done: Explorer-like folder navigation (address bar crumbs, back/up) from the same backlog item.

## 0.1.55

### Changed
- `game.version` is also looked up two folders above the opened folder (and in their `Profiles`), so opening `data/Packs` finds `client/Profiles/game.version`. Checked with a real Cloud Pirates 1.5 `game.version` (version `1.5.32`, head `ver5`) placed as `client/Profiles/game.version`, opened as `client`, `client/data`: the version is read; the `Packs` case is covered by a synthetic test.

### Not verified
- Desktop build (`adv-desktop`) and Windows; the status line text itself was not looked at in the window.

## 0.1.54

### Added
- TGA pictures (`.tga`) open as images: colour-mapped, true colour and gray, plain or run-length encoded, 8/15/16/24/32 bits, any origin (bottom or top, left or right). Alpha is used only when the descriptor declares attribute bits. Tests: bottom-left and top-left origin, 32-bit alpha rule, RLE, palette, gray, 16-bit, and damaged input (cut off, wrong type, zero and huge size, palette index out of range, cut-off RLE run).
- Windows cursors (`.cur`) open as images (same container as `.ico`; the hot spot is ignored).

### Not verified
- Both decoders were tested on synthetic files only, no real game files; Windows visual check not done.

## 0.1.53

### Added
- Export of text files and `.loc` files as `.txt`, `.html` or `.xml` (three buttons in the file view, Russian and English). Text is decoded first (UTF-8, UTF-16 with a mark, else Windows-1251). `.loc`: `.txt` has one `key<TAB>text` line per item, `.xml` has `<item id key>` elements. HTML and XML are escaped and characters XML cannot carry are dropped. Core: `Session::export_text` with a test (escaping, `.loc`, unknown format, missing file, damaged `.loc`); the `save_as` command accepts `txt`, `html` and `xml`.

### Not verified
- Desktop build (`adv-desktop`): the `save_as` change was edited without compiling the desktop crate; the save dialog was not run (buttons checked in Chromium against a stubbed bridge).

## 0.1.52

### Added
- Search can be limited to a folder: the folder last clicked in the tree becomes the scope, and the checkbox "Only in: <folder>" (Russian and English) limits both the name search and the text search to it. Core: `Session::search_in` and `Session::search_text_in` (a test covers a pak and a subfolder); the desktop commands `search` and `search_text` take an optional `scope`.

### Not verified
- Desktop build (`adv-desktop`): the changed `search` and `search_text` commands were edited without compiling the desktop crate. The UI was checked in Chromium against a stubbed bridge (the checkbox, the label, and `scope` reaching the command).

## 0.1.51

### Added
- Esc on a focused file row (tree or search results) clears the selection: highlight removed, preview closed, back to the hint.

### Not verified
- Desktop build (`adv-desktop`) and Windows; checked in Chromium against a stubbed bridge only.
- Already in place and now confirmed in Chromium: the search box and filters stay pinned at the top of the side panel while the list scrolls (sticky header).

## 0.1.50

### Added
- Tab completion in the path box: Tab fills the common start of the matching folders and `.pak` files and lists the candidates under the box (click picks one, Esc or Enter closes). Core: `adv_session::complete_path` (ASCII case-insensitive, at most 50 results) with a test; desktop command `complete_path`; web helper `commonPrefix` with a test.
- Image view: "Reset view" button (fit to the window, scrolled to the top left); the image is centered.

### Not verified
- Desktop build (`adv-desktop`): the new `complete_path` command was written without compiling the desktop crate. Windows paths with drive letters were tested in Chromium against a stubbed bridge only; the Rust function was tested with `/` paths on Linux.
- Still open: auto fit/center for model and video views.

## 0.1.49

### Added
- Keyboard navigation in the file tree: Up/Down move between visible rows, Home/End jump to the first/last row, Right opens a folder (or enters it when open), Left closes it (or goes to the parent folder). Folders carry `aria-expanded`.
- The bottom status bar can be folded to a thin strip and unfolded (button at its left, state remembered; strings in Russian and English).

### Changed
- The tree is more compact: indent per level 1.1 rem to 0.6 rem, rows without vertical padding.

### Not verified
- Desktop build (`adv-desktop`) and Windows. The tree and the status bar were checked in Chromium against a stubbed desktop bridge (keys, fold, screenshots), not inside the Tauri window.
- Not done from the same list: Tab completion in the path field (needs a new desktop command), "default view" button and auto fit for image/model/video.

## 0.1.48

### Changed
- `game.version` for the status line is now looked up in the opened folder, its `Profiles` folder, the parent folder and the parent's `Profiles` folder (names case-insensitive), so opening `data` or the client root both show the game version; before, only `Profiles/game.version` directly under the opened folder was read.

### Not verified
- Desktop build (`adv-desktop`) and Windows visual checks.

## 0.1.47

### Fixed
- Models `Ship4_Hull`, `ElfFemale`, `ElfFemale_CutScene` and `HadaganFemale` (client 2.0) now open: the vertex stride guess prefers the candidate (24, 28, 32 or 36) with finite positions; before, a smaller stride that also divided the block was taken and the file was rejected for non-finite positions. Regression test added.

### Docs
- `formats/geometry-bin.md`: the stride rule and the four verified models.

### Not verified
- Desktop build (`adv-desktop`), Windows visual checks; the models were checked as parsed data (finite positions, indices inside the vertex block), not rendered.

## 0.1.46

### Added
- `game.version` opens in the viewer as a listing: the version line `<version> (<tag>)`, then each directory with its files and sizes. A damaged file still opens as before.

### Changed
- Text without a byte order mark is decoded as UTF-8 when valid, else as Windows-1251 (old Russian client files such as `readme.info` no longer show as garbage).

### Docs
- `REFERENCES.md`: six repositories from the maintainer with license status; `formats/bin-db.md`: V2 table order cross-checked with EditorTools, notes on the 1.1 server `System/index.bin` (resource name index, ~194 000 paths); note that the client has no `System/index.bin`: it is not found in 1.1 (`index.srv`, 6 bytes) or 18.0.7 `System.Mini.pak`.

### Not verified
- Desktop build (`adv-desktop`) and Windows visual checks; `game.version` listing tested on synthetic data only.

## 0.1.45

### Added
- `adv-core::db32`: reader for the 32-bit resource database layout (Cloud Pirates 1.5 `Bin/pack.bin`, client 10.0 `Bin/pack.bin` and `Bin/Maps_*.bin`). Names with checksum verification, struct names, `Texture` records in two layouts (100 and 104 bytes), `texture_sizes()`.
- `adv-core::db::Database::texture_sizes()` for the 64-bit V2 layout.
- The session finds `BaseLoc*.pak` (Russian first, then English, HiRes and Mini skipped), reads `Bin/pack.bin` and `Bin/Maps_<map>.bin` once on the first texture preview and uses the texture size from it as the default; a missing or damaged database is ignored.
- Texture pixel formats RGB565, RGBA4444, BGRA8888 and L8 in the size list (each entry shows its format); `preview_sized` in `adv-core`.
- Splat maps (file name contains `SplatMap`) default to square RGB565.
- Documentation: `docs/SPEC-audit-and-modding.md`, roadmap status column and spec blocks in `ROADMAP.md`, section 13 in `ROADMAP-DETAILED.md`, notes on the Cloud Pirates and 10.0 databases in `formats/bin-db.md`, this file.

### Changed
- `formats/bin-db.md`: notes on client 17.0 `pack.bin` (4081 named resources, ids elsewhere).
- `formats/bin-db.md`: notes on client 18.0 `pack.rus.bin`/`pack.eng_eu.bin` (numeric ids, no names).
- `ROADMAP.md`: maintainer feedback backlog itemised (done/open).
- `Preview::Image` carries `labels` (pixel format per size candidate); the desktop DTO and the size selector show them.
- `.hi.bin` mip records (levels 1 and 0) documented as verified on 15 HiRes packs of client 18.0.

### Fixed
- Default size candidate no longer shifts when duplicate candidates are removed.
- `db::probe_layout`: the session classifies a resource database from its first 48 inflated bytes before inflating it; the client 18.0 `pack.bin` (720 MB inflated, layout not supported) is skipped instead of being inflated and failing.

### Not verified
- Windows build of `adv-desktop` (`commands.rs` changed without a local build) and the visual check of the new size list.
- 64-bit database path: the real 18.0 `pack.bin` does NOT parse (different 64-bit revision, see `formats/bin-db.md`); the session skips it (layout probe) and keeps guessing texture sizes. Probe checked on real files: 18.0 `Unsupported`, 10.0 and Cloud Pirates `Bits32`; the V2 branch (client 17.0) is covered by a synthetic test only.

## 0.1.44

### Added
- Texture size candidates: Ctrl+click on the size line cycles through them; an `Auto` button restores the guess.

## 0.1.43

### Added
- `adv-core::gamever`: parser of `game.version` (`ver5` manifest: directories, files, sizes, hash pairs).
- `adv-core::packsinfo`: parser of `Version/DataPacksInfo.bin` (packs and files with index, size, attribute, stamp). Neither is shown in the app or the CLI yet.
- Documentation: `formats/game-version.md`, `formats/data-packs-info.md`, `formats/ndb-pdb-layouts.md`, `docs/CLIENTS.md` (client matrix), Cloud Pirates master database section in `formats/bin-db.md`.

## 0.1.42

### Added
- `adv-core::picture`: ICO, DIB and DDS (DXT1/3/5, 24/32-bit) decoders; PNG, JPEG, GIF, BMP size reading.
- Picture preview for `.ico`, `.dds`, `.gif`, `.png`, `.jpg`, `.bmp`; text preview sniffing for unknown files and extra text extensions (`log md yml yaml toml bat ps1 sh xaml rev version ver`); backup suffixes (`.bak .old .orig .tmp`) are ignored when classifying.
- Zoom for pictures: Ctrl+wheel and a slider with a "fit" option.
- Scripts `scripts/check-all`, `run-app`, `samples-test`, `collect-client-info` (`.ps1` with UTF-8 BOM and CRLF, `.sh`); `docs/BUILD-WINDOWS.md` updated with a quick path.

### Fixed
- Four clippy 1.99 errors (`chunks_exact`) in `geometry.rs` and `preview.rs`.

## 0.1.41
- Tests on real packs (read from `ADV_SAMPLES`, skipped without it).
- Notes on community tools (`TOOLS-STUDY.md`) and a draft of the map chunk format (`formats/map-chunk.md`).
- Windows: the build compiled and the window started (maintainer's log); clippy 1.99 findings fixed in 0.1.42.

## 0.1.40
- Rebuild for the Windows run of the `.loc` table, text-search jump, status bar revision and language switch; Windows build and run instructions in `docs/BUILD-WINDOWS.md`.

## 0.1.39
- `.loc` files open as a table of entries (number, key, text) with a filter.
- A click on a text-search result opens the `.loc` at that entry.
- Session: cache of the parsed `.loc` and paged results.

## 0.1.38
- Search inside texts: option "search inside texts" in the window; works on UTF-16 text files (`TextRus.pak`, 82 062 files) and on `.loc` layouts 1 and 2.
- Web tests: 38.

## 0.1.37
- `adv geom glb --anim`: `.glb` export with animation.
- Fixed: the first 0.1.37 archive had `tracing-core` altered in `Cargo.lock` by a `sed` replacement; the archive was rebuilt. Version changes go through `scripts/version.mjs` since then.

## 0.1.36
- `adv_core::animation::decode`: positions, scales and rotation quaternions per bone and frame; all 32 clips of three samples decode.
- Build revision from `.rev` in the status bar.
- Notes on collision data.

## 0.1.35
- Documentation: animation channel rules (mask, position and scale pairs, angles) in `formats/skeletal-animation.md`; PDB type dumps.

## 0.1.34
- Documentation brought in line with the code (no code change).

## 0.1.33
- `.ogv` files show frame size, frame rate, frame count and length in the window.

## 0.1.32
- Documentation: animation structure (no code change).

## 0.1.31
- Bone rest pose decoded; glTF export contains the skeleton and vertex weights.

## 0.1.30
- Skeleton and vertex weights are read from the geometry file.

## 0.1.29
- Window fixes; per-item details not recorded.

## 0.1.28
- Three window audit items, including a large "Open folder" button in the empty state and labels for the filters.

## 0.1.27
- Documentation: parent index per bone found in the skeleton (no code change).

## 0.1.26
- Game data version from `Profiles/game.version` shown in the status bar ("Data: 17.0.4.2.78"); the program version is labelled separately.

## 0.1.25
- Status bar with counters and a filter by file type.

## 0.1.24
- The file list can be resized and collapsed.

## 0.1.23
- Documentation: facts from community converters added to `REFERENCES.md`.

## 0.1.22
- Animation clip header decoded in part (30 frames per second, frame count, bone count); the window shows frames, rate, duration and bones; filter "Animations".

## 0.1.21
- `adv geom glb`: binary glTF 2.0.

## 0.1.20
- File type taken from the name (`Name.(Geometry).bin`, `.(Texture).bin`, `.(SkeletalAnimation).bin`), so filters need no file reads.
- Geometry tail identified as a skeleton (draft in `formats/geometry-bin.md`).

## 0.1.18 to 0.1.19
- Filters by type and sorting; folder picker and "Save as..." through `tauri-plugin-dialog`.
- Strict CSP and window capabilities limited to open and save dialogs (0.1.15 to 0.1.19); virtual paths checked in `adv-session`.

## 0.1.17
- Search by file name across the data folder and inside all `.pak` files.

## 0.1.16
- 3D model viewer (solid and wireframe, Z-up toggle, view reset).
- Interface translation moved to `i18next` with Russian plural rules; Russian and English keys checked by a test.

## 0.1.15
- `adv-session` crate (one tree for folders and `.pak`, reading, preview, audio decoding).
- Tauri 2.12 window: file tree, text preview, texture preview with size choice, audio, Russian/English switch, folder drag and drop.
- `cargo deny` exception for `proc-macro-error` (comes from gtk-rs on Linux).

## 0.1.14
- `adv tree` and the `browse` module (directory tree from `.pak` files, file type detection).

## 0.1.13
- `adv audio export` with a built-in Vorbis decoder (FSB5).

## 0.1.12
- `adv db find`: find resource databases inside packs.

## 0.1.11
- `adv tex convert` guesses size and format without `.xdb` (`--index`, `--tdb`).
- `adv geom info` and `adv geom obj`.

## 0.1.10
- `adv tex convert --db <pack.bin> [--db-id]`: size and format from the database.

## 0.1.9
- `adv db textures`: type, size and mip count of `Texture` objects.

## 0.1.8
- `adv db list` shows the object type; the closed pipeline cannot panic.

## 0.1.7
- Resource database: `adv db info`, `list`, `packs`.

## 0.1.6
- Textures: size and format from the neighbouring `.xdb`; `--crop`.

## 0.1.5
- Audio: `adv audio list` and `adv audio export` (WAV).

## 0.1.4
- Fixes after the first Windows build: clippy 1.99 lint in `loc.rs`; `check-repo` works without `.git`.

## 0.1.3
- Textures: `adv tex info` and `adv tex convert` (DXT1/3/5 to PNG and DDS).

## 0.1.2
- `adv verify`; `--json` for `info` and `list`.

## 0.1.1
- Reading `.pak` and `.loc`; commands `info`, `list`, `extract`, `loc dump`, `search`; CodeQL, gitleaks, Actions v7.
