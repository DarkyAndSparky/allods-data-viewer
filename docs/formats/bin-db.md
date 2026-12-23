# Resource databases (`.bin`)

**Status: container of both generations verified on real files; the memory image is decoded only
where stated below.** Summary of the public notes of the MIT reference project
(see [REFERENCES.md](../REFERENCES.md)), checked against our own samples.

A database such as `pack.bin` is a **zlib stream** (some clients store it already inflated — see
below). The inflated payload is a sequence of chunks (`id`, `size`, body) holding a **raw memory
image** of the game's C++ objects plus tables that relocate pointers and name the resources.

## Two generations

The record layout comes in two generations. Client executables became 64-bit at 15.0, and the
database layout switched with them; sound and `.pak` containers do **not** follow this split
(see [fsb4.md](fsb4.md), [vorbis-fsb.md](vorbis-fsb.md), [pak.md](pak.md)).

| Aspect | Bits32 (clients 1.0–11, Warp, Cloud Pirates, server 7.0) | V2 (clients 15.0–18.0) |
|---|---|---|
| Header | chunk 0 = 8-byte **version id** (hash of the struct definitions; registry in `adv-core::version`) | bare **12-byte version buffer** (three u32) before the first chunk |
| Version discriminator | 8-byte id → per-build registry → record family | revision word (bytes 4..8 of the buffer): 1139 (17.0), 1147/1148 (18.0) |
| Chunk header | `u32 id`, `u32 size` | `u32 id`, `u64 size` |
| Chunk set | 0 hash, 1 TxtFiles, 2 metadata, 3 data image, 4 fixes, then pak refs/pak names | no TxtFiles; metadata, data, fixes, optional chunk 5 |
| Metadata directory | `(rel, count)` pairs from body offset **0**: pair 0 = resource name table, pair 1 = struct names | pairs from body offset **24**: five pairs (id indexes; see V2 section) |
| Resource names | every root object named (12-byte records `rel, size, db_id`) | revision ≤1139 names 4 081 resources; revision 1147+ names **none** |
| Fixes | 8-byte entries; chunk `size` **counts entries**, not bytes | 16-byte entries (build 1148: 8.18 million) |
| Reader | `crates/core/src/db32.rs` | `crates/core/src/db.rs` |

`probe_layout` (first 48 inflated bytes) picks the reader; an unsupported V2 revision is skipped
without inflating. `adv db info` prints a summary for both layouts; `adv db find <data/Packs>`
locates the pak that carries `pack.bin`. Per-build inventory (which pak, size, resources, version
id): [client-versions.md](client-versions.md).

## Bits32 layout (clients 1.0–11)

Chunk framing (verified on Cloud Pirates 1.5 `Bin/pack.bin`: 65 608 296 bytes inflated; chunks
0: 8 (version hash), 1: 1 915 896 (text references), 2: 6 130 500 (metadata), 3: 45 670 336
(data image), 4: 1 476 687 (fixes); about 10.4 MB follow — pak references and pak names, framing
not decoded there). Client 10.0 `pack.bin`: 355.8 MB inflated, 411 035 resources, 1 369 struct
names. Client 1.1.00.41 `pack.bin` (in `Bin.pak`): 109 711 384 bytes inflated, 149 706 resources,
no pak lists, and the fixes chunk `size` holds **entry count** (1 755 609 entries × 8 bytes =
exactly the rest of the file).

Metadata (chunk 2): directory pairs `(rel, count)` start at body offset 0.

- Pair 0 — resource name table: 65 521 buckets of `(rel, count)`; records of 12 bytes
  `(rel, size, db_id)`. `db_id` of a resource is the byte offset of its root object inside the
  data chunk. The adler32 stored with every name block matches (verified on 42 827 names of the
  Cloud Pirates database and on the 10.0 database).
- Pair 1 — struct names: 12-byte records `rel, size, unused` (Cloud Pirates: 742 structs).

Fixes (chunk 4): entries of 8 bytes. `kind = data & 3`; a record whose address equals the `dbId`
of an object, with kind 0 and the "external" bit (bit 2) set, carries the object's **type**: its
second word is an index into the struct list of chunk 2. Kind 3 records hold offsets inside the
data image. Checked on several databases (LocalizedResources, MapRegion/MapResource/
TerrainPackInfo, MediaSystemRoot/GameMechanics/Texture and others).

After the fixes chunk: pak references and pak names (framing not fully decoded). Block 6 of the
7.0 database lists 25 packs — pack 9 is `Characters.pak`, pack 10 `Characters.h.pak`. So the
`binaryFile`/`binaryFile2` fields of a texture are `(pack index, file index)` pairs, and the
second file of a texture (`X.(Texture).hi.bin` in server `.xdb`) lives in the `.h.pak` beside the
main one.

Some clients store `Bin/pack.bin` **without the zlib layer** (1.0.04.22: 88 MB, 1.1.04.28:
124 MB of plain Bits32 bytes). The readers fall back to raw bytes when the file is not a zlib
stream; `adv db info` summarizes such files the same way.

Version ids (first 8 inflated bytes) identify the struct-definition set; registry in
`crates/core/src/version.rs` maps them to a family (Client11 / Client30 / Other→V7_0) that picks
the record layouts. Collected ids per build: [client-versions.md](client-versions.md). The id of
1.1.00.41 (`2419FD3C1B6C738A`) was checked on the client release; rows copied from
AllodsOnlineEditorTools tables are marked there as not checked on our files.

`VisualItem` cross-check (7.0 client database against 4.0 server `.xdb`): 9993 items present in
both by name; the `TexturePatch` reference agrees for 9965, the hidden elements for 9501 (the
rest may be real version changes). Slot numbers pair with `dress70::slot_name`. `TexturePatch`
rectangles are `x1, y1, x2, y2` in 0..1 in the `.xdb`; the record stores `x1, x2, y1, y2`.

### The `Texture` object across builds

Field offsets from the object start (little-endian u32; record length in brackets). Field names
per `types.xml`: `mipSW, mipsNumber, generateMachain`/`generateMipChain`, `type`
(`TextureElementType`: 0 DXT1, 1 DXT3, 2 DXT5, 3 RGBA, 4 L8), `width`, `height`, `realWidth`,
`realHeight`, `disableLODControl`.

| Build | Layout |
|---|---|
| 1.1.00.41 | 92 B: type +32, width +52, height +56, mips +60, `0xFFFFFFFF` +64, alpha +88 |
| Cloud Pirates 1.5 (game 7.0) | 100 B: width +60, mips +68, type +72, realWidth +76, realHeight +80, alpha +84, height +88 |
| 7.0.00.76 (told by version id) | 108 B: height +64, mips +72, type +92, width +96 |
| 10.0.0.40 | 104 B: width +64, `0xFFFFFFFF` +68, mips +72, type +76, realWidth +80, realHeight +84, flag +88, height +92 |

`db32.rs` accepts a layout only when its fields are plausible (power-of-two size up to 16384,
mips ≤ log2(longest side) + 1, type 0..4); the 7.0 layout is tried first, the 1.1 one is the
fallback distinguished by the `0xFFFFFFFF` word position. The PDB of an early 1.1 editor build
(`Scene3D.pdb`, V1_1_02_0 fork layouts) agrees: `Texture` 92 bytes / 14 fields. Status: sizes and
mips **verified** on 14 108 textures (1.1) and on the Cloud Pirates/10.0 sets; type and alpha
words **draft** (in Cloud Pirates, +84 decides DXT1 vs DXT5 where the type word alone cannot).

## V2 layout (clients 15.0+)

The inflated payload starts with a 12-byte version buffer (three u32). In the checked samples it
is `0x592E02CC, 0x473, 0x2689119F` (17.0-generation files; revision word 1139) and
`0xA9DD6B8B, 0x47C, 0x851028A6` (18.0 build 1148). The third u32 `0x2689119F` equals the magic
of the current `.loc` layout 2 (see [loc.md](loc.md)) — a database and its localization files
share the serialization revision. The per-file magic of the small 18.0 language packs is
`0xC98CCA86`.

Chunks: `u32 id`, `u64 size`, body. No TxtFiles chunk. The 18.0 master `pack.bin`: 72.9 MB
deflated, 78 MB zlib stream, 723 MB inflated; metadata body 23 981 472 bytes; 1 507 struct
names; 313 referenced paks; 8.18 million fixes (16-byte entries).

Metadata directory: five `(rel, count)` pairs starting at body offset 24. The MIT project
AllodsOnlineEditorTools (`doc/bin-format.md`) documents the semantics for revisions that keep
names: pair 0 ObjId→DbId (65 521 buckets, 9-byte keys `(1, objId, pad)`), pair 1 DbId→file name
(4 081 buckets; each block is delimiter 1, adler32 of the name, the name, a pad byte; bucket =
adler32 mod count), pair 2 struct names, pair 3 ResId→DbId, pair 4 DbId→ResId. Root objects have
names but no objId; every other object has an objId and no name.

**Revision 1147+ shifts the table order by one**: pair 1 becomes the struct table (18.0 master:
1 506 16-byte records `rel, length`), the file-name table disappears, pair 2 and 3 hold
65 521-bucket id tables, pair 4 is empty. Observed record shapes: pair 0 = 16-byte
`(rel, size = 8, id)` entries whose 8-byte targets are keys `(u32 1, u32 serial id)` with
ascending serial values; pairs 2/3 = 16-byte entries of two offsets inside the data image.
`adv-core::db` reads this layout with empty names.

17.0 (`BaseLocall_x64.pak/Bin/pack.bin`, 71.4 MB deflated / 75.8 MB zlib): pair 0 keys
`(u32 1, u32 id, 0)` with serial ids (a key lives in bucket `id mod 65 521`); pair 1 = 4 081
named resources (of ~520 names inspected most are `MapResource`, a few textures — paths such as
`Maps/Domination02/MapResource.xdb`); pair 2 = 1 498 struct names. The `db.rs` pair numbering
matches this revision; the record decoding is verified only on synthetic data.

18.0 language packs (`pack.rus.bin` / `pack.eng_eu.bin`, ~2 MB inflated each): pair 1 = struct
names (16/17 records), pair 0 = 65 521 buckets + 16-byte records `(rel, 8, data offset)` keyed by
`(1, serial id)` — 1 362 resources with localized `Texture` records readable (e.g. 128x128,
6 mips, type 2); pairs 2/3 = id↔offset hash indexes. Resources are addressed by numeric id; the
link between a pak entry name (`X.(Texture).bin`) and the id is **not found** in these packs or
in `pack.bin`.

`System/index.bin` is **not** the missing name source: the client `System.pak` holds a 6-byte
`System/index.srv`, and `System.Mini.pak` only `System/Corks/DBNMesh.bin` and
`System/Corks/Texture.bin`. The 1.1 **server** tree has a real `System/index.bin` (21.2 MB): a
serialized dictionary of length-prefixed class names
(`gameMechanics.constructor.schemes.item.ItemResource`, `...VisualItem`, `...BuffResource`, ...,
101 distinct classes) and length-prefixed `.xdb` paths — about 194 000 paths (24 155 `(Texture)`,
8 164 `(SkeletalAnimation)`, 6 305 `(VisObjectTemplate)`, 5 832 `(Geometry)`). Record framing
around the names is not decoded; useful as a name dictionary for 1.1 only.

### Texture object in the V2 data image

160 bytes (checked on samples of the master `pack.bin` and on 1122 `Texture` objects of
`pack.rus.bin`; status draft for the exact field roles):

| offset | word | samples show |
|---|---|---|
| +120 | A | equals E (512, 512, 128, …) |
| +124 | B | always −1 (looks like `mipSW`) |
| +128 | C | 4–9 (looks like `mipsNumber`) |
| +132 | D | 1, 2, 3, 5 (not boolean) |
| +136 | E | width |
| +140 | F | height |
| +144 | G | type: 2 (DXT5) / 0 (DXT1) |
| +148 | H | equals F |
| +152 | bytes | flags (`disableLODControl`, `alphaTex`, …) |

A = E and F = H in every checked sample; all sizes are powers of two, so the
width/realWidth pairs remain indistinguishable. Consequence for the app: 18.0 texture sizes stay
guessed by heuristics ([texture-heuristics.md](texture-heuristics.md)).

## Map databases `Bin/Maps_<name>.bin`

Client 10.0 `BaseLoceng_eu.pak/Bin/` holds 270 such files (0.02–2.5 MB deflated, zip entry zlib
inside zlib). The payload is the same Bits32 chunk database (`Maps_2ndCircle.bin`: 5 875
resources, 32 structs). Splat-map `Texture` objects read 256x256, 1 mip, type word 1, flag word
7; the matching `.bin` is a single 131 072-byte record (2 bytes per pixel, words look like pure
RGB565 primaries `0xF800`/`0x07E0`/`0x001F`). Status: pixel format inferred; type/flag words
unknown. The viewer picks square RGB565 for names containing `SplatMap`.

The x64-era `Maps_*.bin` of 17.0/18.0 (version word 1139/1147) are the same V2 family, 2 MB
inflated each.

## Where the databases live

| Generation | `Bin/pack.bin` inside | Also |
|---|---|---|
| 1.0–1.1 | `data/Packs/Bin.pak` | 78× `Bin/Maps_*.bin` (1.1) |
| 2.0–5.0 | `BaseLoc<lang>.pak` (`BaseLoceng.pak`, `BaseLoceng_eu.pak`, `BaseLocger.pak`); 3.0.0.39 keeps it in `System.0.pak` | `Bin/Maps_*.bin` |
| 7.0–11 | `BaseLoc<lang>.pak` | `Bin/Maps_*.bin`; Warp `BaseLocWarprus.pak` |
| 15.0+ | `BaseLocall.pak` (17.0: `BaseLocall_x64.pak`) | `Bin/pack.eng_eu.bin`, `Bin/pack.rus.bin`, `Bin/Maps_*.bin` |

The session looks for `BaseLoc*.pak` (not HiRes/Mini) up to three folders below the opened
folder, prefers `rus`, then `eng`, then the first by name; reads texture sizes from
`Bin/pack.bin`, then from `Bin/Maps_<map>.bin` for resources under `Maps/<map>/`; reads with the
Bits32 reader first, falls back to V2; a missing or damaged database is ignored and the old size
guess is used.

## Open questions

1. Name↔id link for revision 1147+ (17.0 partially, 18.0 fully unnamed resources).
2. Meaning of the 18.0 directory slots 2/3 (id tables) and of pair 4.
3. V2 record layouts: `NDb::Geometry`, `ModelElement`, texture bindings (no element reader yet —
   [model-binding.md](model-binding.md)).
4. The unframed tail after the fixes chunk in Bits32 samples (pak refs and pak names).
5. `Texture` type/flag words in the Bits32 variants and the exact roles in the 160-byte V2 record.
