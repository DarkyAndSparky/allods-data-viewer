# The window: a short guide

What each part of the app does. Every label exists in Russian and English; the language select at the top right
(`RU` / `EN`) switches both at once and the choice is remembered.

## Header

| Control | What it does |
|---|---|
| **Viewer** / **Tools** tabs | the viewer (tree, previews) or the tools workbench; the chosen tab is remembered |
| path box | type or paste a folder or `.pak`; `Tab` completes the path, `Enter` opens it |
| `↵` `📁` `📦` `✕` | open the typed path, pick a folder, pick a `.pak`, close the opened data (hover for the full text) |
| theme select | system, dark, light or high contrast (symbols; hover for the names) |
| `RU` / `EN` | interface language |
| `ℹ` | About: version, licence, third-party components |

The header has no logo: the window title bar and About show it. `F11` toggles real fullscreen.

## Viewer

- **Path row** above every preview: back, forward and up (like Explorer), then three toggles: the file tree, the info
  panel (file view only) and focus mode `⛶`, which hides both side panels so the preview gets the whole window. The state
  of the panels is remembered. The splitter between tree and preview can also be dragged (or double-clicked to fold).
- **Models** show the stage first. The controls sit under it: wireframe, Z up, camera reset, **Reset all** (camera,
  wireframe, Z up, texture, parts, animation, loop and scene back to the defaults), texture, parts, animation clip, pause
  and loop. The **Scene** panel sets the background (dark, gray, light, black), light strength, axes, grid and
  auto-rotate; it is remembered.
- **Pictures** have a size choice (for textures whose size is guessed), zoom (also `Ctrl` + wheel) and **Reset all**.

## Tools

- **Archives**: Unpack a `.pak`, Verify CRCs, Pack a folder, Verify the round trip. A badge says whether a tool only reads
  ("Read-only") or writes files ("Writes files"). Long runs show progress and can be paused or cancelled.
- **Diagnostics**: the same checks as `adv doctor`, and a console that runs any `adv` command.
- **Planned**: tools that are not wired yet; each row names the `adv` command it will wrap.
