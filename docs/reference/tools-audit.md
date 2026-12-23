# Audit of community tools

Reference material from the audit of 2026-11-26, in English. It is a condensed rewrite, not a line by line translation: the
status history, the "what we have" matrix, the stage table and the open questions already answered were left out, because
[ROADMAP.md](../ROADMAP.md) and [STATUS.md](../STATUS.md) replaced them. The Russian original is frozen in
[archive/PORTING-PLAN.md](../archive/PORTING-PLAN.md). Later findings: [TOOLS-STUDY.md](../reference/tools-study.md).

Marks: **read** = code or text was read; **agreed** = two or more sources say the same; **run** = checked on real files.
No third-party .NET or C++ tool was built or run in this audit.

## 1. Main conclusions

1. `allods-resource-exporter` (Python, MIT, client 1.1.02.0) is the most valuable source: it reaches finished results
   (meshes, textures, skeleton, clips, material tracks, particles, collision, terrain, scene, UI).
2. `AllodsOnlineEditorTools` (C#, MIT) has typed layouts of the resource database for five versions (1.1.02.0: 616
   structures, 3.0: 808, 4.0.02.43: 1022, 7.0.00.76: 1285, 14.0.01.71: 1462) and JSON (jdb) and XML (xdb) serializers.
3. No tool had layouts for 18.0.
4. No tool writes game files: no pak writer, texture import, `.loc` writer or working database writer. Packing is our own work.
5. `AllodsV4_Developer` is not ported: it injects into the client (out of scope, ROADMAP section 7).

## 2. Sources

| Source | Language, size | Licence | Client |
|---|---|---|---|
| `allods-resource-exporter` (github.com/enoly) | Python, 58 modules, 49 tests | MIT ("contributors") | 1.1.02.0 |
| `AllodsOnlineEditorTools` (two identical copies) | C# | MIT | 1.1.02.0, 3.0, 4.0.02.43, 7.0.00.76, 14.0.01.71; 17.0.01.55 parse only |
| `AllodsOnlineDatabaseUnpacker` (three identical copies) | C# | none | 1.1.02.0 |
| `blender-import` | Python, one file | none | 1.1.02.0, Blender 2.90 |
| `AODataViewer` | C#, NeoAxis | none; see [REFERENCES.md](../REFERENCES.md) | any |
| `AOUIEditor` | C# | MIT | UI addons, 15.0 |
| `AllodsV4_Developer` | C++ DLL | none | 1.x |
| `ao-helper-rv168362` | PDB, binaries, server paks | none | 1.1, revision 168362 |
| `AllodsLegacy-server-data` | 210 931 `.xdb` | none | server 4.0.4.42 |

Code is ported only from MIT projects, with a `NOTICE` entry in the same commit. From the others only facts are taken,
in our own words ([ADR-0001](../adr/0001-license-clean-room.md)).

## 3. How the game stores data

**Containers.** `.pak` is a ZIP; some entries have a second zlib layer. `LocPack.rus` and `LocPack.eng` (1.1) are ZIPs too.
Overlay order of packs is not to be guessed; take it from `DataPacksInfo.bin`. The client also reads loose files under
`data/` (an observation).

**`.bin` files** are one zlib stream holding blobs `u32 id, u32 size, bytes`:

| Resource | Blobs |
|---|---|
| Texture, UITexture | id = mip level, smallest first, ends at id 0; large levels in the sibling `.hi.bin` |
| Geometry | 0 vertices, 1 indices, 2 skeleton, then KD trees and fragments |
| SkeletalAnimation, ParticleSets, CollisionMesh, terrainDump | blob 0 |

Sizes and formats that the `.bin` lacks come from the database.

**Database `Bin/pack.bin`, `Maps_*.bin`:** a memory dump of C++ objects plus pointer relocations.

| Block (V1, 32 bit) | Content |
|---|---|
| 0 | 8 byte version hash (of the structure definitions, not the release) |
| 1 | TxtFiles: id to `.txt` name (main database only) |
| 2 | Metadata: DbId to file, structure list, ResId to DbId, DbId to ResId; buckets by Adler-32 of the name |
| 3 | Data: memory image |
| 4 | Fixes, 8 bytes each: type (bits 0-1), external (bit 2), address/4; the value is a dbid or an offset |
| 5, 6 | PakFileRefs and pack names (UTF-16), optional |

Fix types: 0 reference to another resource, 1 pointer inside Data (length at +4), 2 and 3 type tags (index in the
structure list), which is how the type of an object is known. V2 (from 15.0): 12 byte header, no TxtFiles, five metadata
tables (ObjId added), 64 bit fields, 16 byte fixes, address times 8.

**Structure descriptions** exist three times: EditorTools attributes (offsets, five versions); `Types/types.xml` of the
server data (field names, types, `ChunkID`, no offsets); PDB symbols (exact offsets).

**XDB references.** `Name.(Type).xdb` is XML; `href="File.(Type).xdb#xpointer(/Type)"`, a leading `/` means the `data`
root. A character is a graph: `VisCharacterTemplate`, `VisObjectTemplate` (client type, absent from server data), geometry,
skeleton, animations, `defaultDress` (`VisualItem`), sounds (`CharacterSoundVariation`: animation to FMOD event).
`VisualItem` has `dressSlot`, `texturePatches`, `armorShapes` (per sex, with `Slot_*` locators) and `hiddenGeosets`: this
is how clothes pick sub-meshes. `IndexedTexture` has `binaryFile` and `binaryFile2` (`.hi.bin`). Exporting a model with
everything therefore needs a dependency graph, which we do not have.

## 4. The tools

### 4.1 allods-resource-exporter

29 commands from `extract` to `scene`, `terrain`, `ui` and `portraits`. Practices worth keeping: inputs read only, output
only into a new folder; limits at every inflate; unknown layouts are errors; a report with SHA-256 beside every export;
`OK` against `PARTIAL` states; OBJ read back and compared; synthetic tests only.

Offsets for 1.1.02.0 (**read**):

| Area | Facts |
|---|---|
| Geometry root | vertex blob size +48, index +244, skeleton +80; vertex declarations +28 (92 bytes: stride +40, position +44, UV0 +28, normal +56); `modelElements` +180 (112 bytes) |
| Model element | declaration id +8, vertex base +12, `skinIndex` +16, name +20, material name +32, material extension +80, diffuse texture fix +84, LODs +96 (20 bytes) |
| Vertex | position float3, UV float2, normal 4 bytes as `c/127.5 - 1` in XYZ order (not BGRA); 16 bit indices |
| Texture | type +32 (0, 1, 2 = DXT1, 3, 5), width +52, height +56, mips +60 |
| Skeleton (blob 2) | four arrays: nodes 52 bytes (3x4 inverse bind matrix by columns, parent u16 at +48), names 8, order u16, local transforms 48 |
| Clip | u16 fps, u16 frames; arrays: atoms 20 bytes (+4), names (+12), order (+20), material atoms (+28), their names (+36) |
| Transform atom | u16 flags, u16 varying; 7 channels (position x, y, z, scale, 3 angles); a flag bit means constant; varying scalar = min + step * u16; angle = u16 * 2pi / 65536; `varying == 7 - popcount(flags)` |
| Material atom | flags 1 transparency (byte, amount removed), 2 U shift (u16, wraps), 4 V shift |
| Particles | emitters 48 bytes; channels position 3H, scale 2H, rotation H, colour 4B, sprite B; a cache of tracks, not a simulation |
| Collision | u32 = size - 4; faces 24 bytes: plane 4f plus edge planes; vertices from three planes |
| Terrain (`terrainDump`) | materials 9 bytes, patches 32, subpatches 40; vertices 8 or 12 bytes; two surfaces; culled by the sign of `normal.z * (h1 - h2)` |
| Localization (`Bin/pack.loc`) | three blocks: names to slot, (length, offset) table, UTF-16 strings |

Its own limits: no writing, nothing newer than 1.1, no trails, shaders, sound or Lua. Its validation numbers are its
author's claims.

### 4.2 AllodsOnlineEditorTools

`pack unpack/ls/info`, `texture bin export`, `--as <version>` (fields matched by name). Reflection reader over field
offsets; abstract types without a type fix are not read. Note: for non-DXT textures its DDS header uses the type name as
FourCC, which other programs cannot open; use pixel masks or the DX10 header. No 17/18 layouts in this copy (a later
fork has 17.0.01.49), no DDS import, no `.bin` or `.pak` writing.

### 4.3 Others

- **DatabaseUnpacker** loads the game's own DLLs; excluded. Useful only as a list of enum values (579 animation names,
  `DressSlot`, `ModelMorphControl`, `BlendEffect` and others), wanted for naming clips.
- **blender-import** reads `.xdb` and geometry, no skeleton or materials; unusable as code. Material XML: `BlendEffect`
  0..4 = ADD, ALPHA, ALPHA_ADD, COLOR, COLOR_ADD; `scrollRGB`, `scrollAlpha`, `uTranslateSpeed`, `vTranslateSpeed`,
  `transparencyTexture`, `useFog`, `visible`.
- **AODataViewer** guesses vertex strides and exports FBX; no new format knowledge, some interface ideas.
- **AOUIEditor** (for the UI layer): an addon is `.xdb` (UTF-8 without BOM), `.txt` (UTF-16LE), `.lua` (Windows-1251);
  widgets inherit prototypes; layers are simple, tiled (Middle is 0 or 2^N, N >= 5) or animated. Its sample game
  resources must not be copied here.
- **ao-helper:** only PDB facts are of interest. `Unprotected`, `ObfuscationTools` and `PatchTools` are not used.
- **Server data:** real resource names, XDB shape and `types.xml`; too large for CI.

## 5. Run on client 1.1.00.41 (2026-11-26, **run**)

- Database signature `2419FD3C1B6C738A`: not in EditorTools, rejected by the exporter (it expects 1.1.02.0).
- Block 4 stores the **number** of 8 byte fixes, not a byte size.
- 149 706 resources: Texture 21 357, SkeletalAnimation 7365, VisObjectTemplate 5627, Geometry 5189.
- With only the signature constant changed, the exporter read all 301 `Geometry` whose `.bin` were extracted (1417
  meshes) without errors. This confirms the geometry offsets; nothing was compared by eye.
- `vb32` (32 bit indices) is at **+60**: set in 32 of 5189 records; the exporter's byte +329 is 0 in all of them.
- Texture offsets type +32, **+52, +56**, mips +60: 1834 of 2280 `.bin` textures passed a full mip size check; the other
  446 have no record in the main database. Type 3 (79 records) is described nowhere.
- Our clip decoder read all 5776 clips; poses agreed with the exporter on 289 clips (difference up to 2.3e-6). Material
  tracks exist in 32 clips.
- Binding clips to a skeleton by bone index is wrong for 26 % of clips; bind by name (done in 0.1.86).
- The client ships UI addon documentation and samples in `data/Mods`, not studied yet.

## 6. One file for a model complex (maintainer requirement, 2026-11-28)

The format is binary glTF 2.0 (`.glb`). Extension statuses were read on 2026-11-28; check them again before building.

| Part | In glTF | Plan |
|---|---|---|
| Meshes, LODs, skeleton, skin, bone animations | native | all clips in one file; LODs as nodes |
| Materials, textures | native, PNG embedded | skins as `KHR_materials_variants` or separate files |
| Scroll and transparency tracks | `KHR_animation_pointer` or `extras` | both behind a switch, default `extras` (decision 2026-11-26) |
| Sounds | `KHR_audio_emitter` (draft) | embedded, extension used but not required |
| Particles | no standard | `extras` plus sprites; our Blender add-on rebuilds them |
| States, `Slot_*` points | empty nodes and `extras` | |

OpenUSD was not chosen (heavy to write from Rust). A folder stays as the second output:
`manifest.json` (dependency graph, `OK`/`PARTIAL`, hashes), `model.glb`, `clips/`, `materials.json`, `attachments.json`,
`fx/`, `collision.glb`, `sounds/`, `states.json`. The Blender add-on targets Blender 4.x.

## 7. Principles and ideas kept from the plan

- Read data, never run third-party game code. Layouts should be data tables per version, checked automatically.
- An unknown layout is an error; a partial result says why. A synthetic test is not "verified".
- Ideas not yet in the roadmap: DDS for every texture type; addon pack and `addon verify`; batch export with resume and a
  per-resource report; resource dependency graph (`adv deps`); enum names for clips.
- 18.0 layouts: compute them from `types.xml` with MSVC x64 rules and confirm on sample objects. `llvm-pdbutil` could not
  open `AOgame.pdb` ("too many directory blocks").
- Database writing is a project goal (decision 2026-11-26): first 1.1, only after a byte for byte read-write round trip.
- Scope decision of 2026-11-26: 32 bit client versions first; FBX not planned.

## 8. Risks and open points

- The order of fields of `GeometryFragment` is not confirmed.
- The exporter's facts come from disassembling client DLLs; cite it as the source and keep ADR-0001.
- Versions differ: each needs its own control run.
