# The window: a short guide

What each part of the app does. Every label exists in Russian and English; the language select at the top right
(`RU` / `EN`) switches both at once and the choice is remembered.

## Header

| Control | What it does |
|---|---|
| **Viewer** / **Tools** / **Two clients** tabs | the viewer (tree, previews), the tools workbench, or two clients side by side with the differences marked; the chosen tab is remembered |
| path box | type or paste a folder or `.pak`; `Tab` completes the path, `Enter` opens it |
| `↵` `📁` `📦` `✕` | open the typed path, pick a folder, pick a `.pak`, close the opened data (hover for the full text) |
| theme select | system, dark, light or high contrast (symbols; hover for the names) |
| `RU` / `EN` | interface language |
| `ℹ` | About: version, licence, third-party components |

The header has no logo: the window title bar and About show it. `F11` toggles real fullscreen.

## Keyboard

| Keys | What it does |
|---|---|
| `Ctrl+F` or `/` | search by name |
| `Ctrl+L` | the path box (it also offers the last ten paths) |
| `Ctrl+O` | open a folder |
| `Ctrl+P` | quick open: search every name |
| `Ctrl+B` | the "Two clients" tab: browse two clients side by side, compare their files |
| `Ctrl+Shift+F` | Find by properties: filter files by kind, name, size, texture dimensions and model vertex count |
| `Ctrl+Shift+P` | command palette: search actions and their shortcuts, then run the selected action |
| `Ctrl+Shift+M` | Process memory: inspect a running process without writing to it |
| `Ctrl+Shift+V` | Composite ships: assemble a vessel from its equipment and paint choices |
| `[` `]` | previous / next file in the folder |
| `M` | mute / unmute |
| `Ctrl` + wheel on a picture | zoom around the pointer; drag to move |
| `←` `→` | seek a video 10 s back / forward |
| `Shift+←` `Shift+→` | seek 10 s back / forward (sound and video) |
| media keys | play/pause, stop, previous, next |
| `F5` | open the last path again |
| arrows, `Alt+←`/`Alt+→`, `Alt+↑` or `Backspace` | move, back/forward, one level up |
| `▣` button | viewer only: hide the controls under the model, picture or video |
| right-click on an entry | menu: open, copy path, bookmark |
| `Space` | play / pause the video, or the sound in the dock |
| `Esc` | show the hidden panels and the header again |
| `F11` | fullscreen |
| `Ctrl +`, `Ctrl -`, `Ctrl 0` | interface bigger, smaller, normal |
| ⚙ in the top bar | the settings window: language, theme, interface size, rows per page in lists, buttons that forget the recent paths, search history, bookmarks and console history, and the full reset |
| `F1` or `?` | the key list; the full reset is in the settings window (⚙) |

At start the app opens the data opened last time and returns to the folder or file that was shown.
The `⧉` button in the path row copies the path on screen.

## Viewer

- **Path row** above every preview: back, forward and up (like Explorer), then four toggles: the file tree, the info
  panel (file view only, remembered per kind of file), the header `▔` and focus mode `⛶`, which hides both side panels so the preview gets the whole window. The state
  of the panels is remembered. The splitter between tree and preview can also be dragged (or double-clicked to fold).
- **Keyboard** in a folder: arrows move between entries (`→` enters a folder, `←` goes up), `Enter` opens, `Alt+←` and
  `Alt+→` go back and forward, `Alt+↑` or `Backspace` go up.
- **Localization files (`.loc`)** with keys have two modes: a table with a filter, and "Folders", where the keys are
  browsed as a path hierarchy; the filter works inside the current folder.
- **Screenshot…** (models) saves what you see as a PNG file.
- **Pictures, videos and models** fill the preview area; a picture fits the window until you zoom.
- **Models** show the stage first. The controls sit under it: wireframe, Z up, camera reset, **Reset all** (camera,
  wireframe, Z up, texture, parts, animation, loop and scene back to the defaults), texture, parts, animation clip, pause
  and loop. The **Scene** panel sets the background (dark, gray, light, black), brightness (-100 to +300 %), the light
  source (strength and direction), axes (off, at the model, or a compass in the corner), the grid (horizontal, vertical
  or both, each with a position and a size slider) and auto-rotate; it is remembered.
- **Viewer only** (`▣`, file view): hides the controls under a model, a picture or a video; `Esc` brings everything
  back. The info panel has its own fold button at its edge.
- **Models** also have "View from" (front, back, left, right, top, bottom), flat shading and the size of the model.
- **Bookmarks**: the star marks the current place, the list next to it jumps to a bookmark (up to 50). Right-click on an
  entry: open, copy path, bookmark. In a folder, **Save all files...** writes the files of that folder to a chosen folder (the button asks for a second click to confirm, because files with the same names are replaced).
- **Sound and video**: game sound banks keep their dedicated stream player; ordinary audio files use the embedded WebView audio controls. Ordinary video files use the embedded video controls; codec/container support depends on the installed WebView runtime. The volume is remembered. The standalone media reader has a 256 MiB input limit; see [standalone-media.md](../standalone-media.md).
- **PDF files** open in the document preview: Previous/Next, page number, zoom out/in (0.5× to 3×), and text search. Search scans the document's page text and jumps to the next page containing the phrase. The preview does not edit or annotate PDFs; see [pdf-preview.md](../pdf-preview.md).
- **Office files** open in the document preview: DOC/DOCX, XLS/XLSX and PPT/PPTX. The Rust reader extracts structured text/Markdown and metadata; it does not reproduce exact Microsoft Office page layout, recalculate formulas or render embedded resources inline. ODT/ODS/ODP keep the basic reader; see [office-preview.md](../office-preview.md).
- **Search** remembers the last 15 searches and highlights the match in the names.
- **Pictures** have a size choice (for textures whose size is guessed), zoom (also `Ctrl` + wheel, kept while you page through pictures), a channel view (all, colour only, R, G, B, alpha),
  a background (checkerboard, dark, light) and **Reset all**.
- **HEX** opens the full, read-only Binary Workbench, not a compressed side panel: paged byte view, text/regex search, checksums, marks, structure hints, bitmap view and a first-4-KiB binary comparison. It does not edit or patch the source. See [HEX-VIEWER.md](../HEX-VIEWER.md).

## Special workspaces

- **Ships** appears for clients that contain vessels. Choose a ship from the filtered list; the 3D scene keeps its working height. Controls include pause, loop, textures on/off, reset all, save as OBJ and copy to the work folder.
- **Composite ships** (`Ctrl+Shift+V`) is a workspace in the main area, not a floating window. Select a vessel, toggle equipment grouped by class, use **Only this** to swap one class, choose paint jobs, inspect parts and attachment slots, and adjust the shared scene controls. The 3D pane supports wireframe, Z up, flat shading, camera views, reset, snapshots and glTF export. Animation is off by default so the assembled ship stays together; bones and effects have separate switches.
- **Process memory** (`Ctrl+Shift+M`) lists processes and exposes Modules, Regions, Threads, Stack, Strings, Hex and Dump. It reads process memory only; it does not inject, write, suspend or debug the target. Dumps go to the work folder.
- **Find by properties** (`Ctrl+Shift+F`) searches by file kind, name, size, texture width/height and model vertex limits. A result opens in the Viewer.
- **Command palette** (`Ctrl+Shift+P`) searches available actions and shortcuts; Enter runs the selected action.

## Tools

- **Archives**: Unpack a `.pak`, Verify CRCs, Pack a folder, Verify the round trip. A badge says whether a tool only reads
  ("Read-only") or writes files ("Writes files"). Long runs show progress and can be paused or cancelled.
- **Diagnostics**: the same checks as `adv doctor`, and a console that runs any `adv` command (not a shell). It keeps a
  transcript, remembers the last 50 commands (Up/Down), completes command names with `Tab`, knows `help` and `clear`,
  and takes quoted paths with spaces.
- **Error log**: the errors of this run, with a button that copies them for a bug report.
- The console's button turns into "Stop waiting" while a command runs; the command itself cannot be interrupted.
- **Planned**: tools that are not wired yet; each row names the `adv` command it will wrap.
