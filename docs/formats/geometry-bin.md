# Model geometry `X.(Geometry).bin`

**Status: container verified (2026-11-14): vertex block, index block and the next block size are read exactly; vertex stride is guessed, the tail is not decoded.** Samples: `AirElemental` and
`Anakonda` from the owner's `Desktop.zip` (2026-11-10). Analysed 2026-11-11.

## Container

- A zlib stream. Inflated sizes: AirElemental 214 606 bytes, Anakonda 97 766 bytes.
- `Kaa.(Geometry).bin` in the Anakonda folder inflates to a file that starts with the same
  bytes as `Anakonda.(Geometry).bin` (same vertex block header and size); we did not compare
  the rest.

## Layout seen

| Offset | Size | Meaning |
| --- | --- | --- |
| 0 | u32 | blob id 0 = vertex buffer (see "Blob list" below) |
| 4 | u32 | size in bytes of the vertex block |
| 8 | block size | vertices, little endian, fixed stride |
| 8 + block | u32 | blob id 1 = index buffer |
| 12 + block | u32 | 32 718 (AirElemental), 50 154 (Anakonda); meaning unknown, it is not a byte count of the index data |
| 16 + block | u16 each | triangle list: indices, three per triangle |
| after the indices | rest | unknown table, 81 104 bytes in AirElemental; looks like a list of small integers |

## Vertices

- First 20 bytes of a vertex: position as 3 x f32, then texture coordinates as 2 x f32.
  Checked on real data: positions are plausible (AirElemental spans about 6.8 x 5.7 x 5.5
  units; Anakonda is a long thin body) and the triangles drawn from the index list form
  a recognisable shape.
- **The stride is not constant.** AirElemental: 36 bytes (2799 vertices; the last 16 bytes
  look like packed normal/tangent bytes plus a byte pattern `ff 00 00 00` that repeats).
  Anakonda: 32 bytes (1290 vertices). Where the stride is stored is not known; the file
  may carry it in the tail or in the resource database (G-19).
- In AirElemental the first indices are `0 1 2 3 4 5 ...`, then ordinary triangles. All
  indices in the first 16 361 u16 values are below the vertex count (2799), then values
  jump above it, so about 16 360 u16 belong to the triangle list (the exact count is not
  known; 16 360 is not a multiple of 3, so some sub-meshes may share the stream).

## Not known

- Stride guess (2026-11-20): candidates 24, 28, 32, 36 that divide the vertex block and keep all indices inside; the winner has the fewest non-finite positions (first three floats of each vertex), then the `ff ff ff` tag, then the fewest vertices no index points to. Verified on client 2.0 models `Ship4_Hull` (28 bytes, 12 288 vertices), `ElfFemale` (36, 21 664), `ElfFemale_CutScene` (36, 21 734), `HadaganFemale` (36, 23 830): all four have only finite positions, which the old rule (first fit, picked 24) failed. The real stride is still not stored anywhere that is known.
- Vertex stride rule, vertex format flags, number of sub-meshes and their index ranges.
- Whether the bone index of a vertex is the skeleton index or a palette slot (see "Vertex skin data").
- Which texture goes on which sub-mesh (materials are a separate, unknown format).
- Whether the unit is metres or arbitrary.

## Next steps

1. Binding of elements to textures in 7.0 is done: [model-binding.md](model-binding.md). Left: the 18.0 layout and the other material fields.
2. Skinned element data (`skinIndex`, `virtualOffset`).

## Container, confirmed (2026-11-14)

Compared with the original AODataViewer (author's permission, no code copied) and checked on
AirElemental, Anakonda and Kaa:

| Offset | Size | Meaning |
| --- | --- | --- |
| 0 | u32 | blob id 0 (vertex buffer) |
| 4 | u32 `V` | vertex block size in bytes |
| 8 | `V` | vertices |
| 8 + V | u32 | blob id 1 (index buffer) |
| 12 + V | u32 `F` | **index block size in bytes**; always a multiple of 6 (three u16 per triangle) |
| 16 + V | `F` | u16 indices |
| 16 + V + F | u32 | blob id 2 (skeleton) |
| 20 + V + F | u32 `S` | size of the next block (5620 in AirElemental, 6308 in Anakonda/Kaa) |
| 24 + V + F | rest | in Anakonda exactly `S` bytes; in AirElemental 81100 bytes: `S` bytes and then more blocks (a count `3`, sizes 75472, 44912, ...), not decoded |

Counts: AirElemental 2799 vertices, 5453 triangles; Anakonda 1290 vertices, 8359 triangles.
This replaces the earlier note that the u32 at `12 + V` is not a byte count: it is.

The original viewer also guesses the stride: candidates 24, 28, 32 and 36 that divide `V`, and
a candidate is accepted when the last three bytes of the 5th or 7th vertex are `ff ff ff`.
We additionally require that every index is below the vertex count. Result: AirElemental 36,
Anakonda 32. Position at +0 and UV at +12 are the first 20 bytes of each vertex.
`adv geom info` and `adv geom obj` (0.1.11) use this. `adv geom glb` (0.1.21) writes a binary glTF 2.0
(positions, UVs not flipped, u16 triangles); a file made from AirElemental loads in Three.js `GLTFLoader` with
2799 vertices and 5453 triangles. The triangle winding is not verified against the game.

## Tail block: skeleton data (draft, 2026-11-15)

Resource file names carry their type: `<Name>.(Geometry).bin`, `<Name>.(Texture).bin` (with
`<Name>.hi.(Texture).bin` for the sharp levels), `<Name>.<Clip>.(SkeletalAnimation).bin`. The app
uses the tag to tell models from textures without opening the files.

## Skeleton in the tail block (2026-11-16, read by `adv_core::skeleton`)

The block after the index data (`S` bytes, see the table above) holds the skeleton. Checked on
AirElemental (46 bones), Anakonda and Kaa (52 bones). Status: the layout below reads all three files
into a consistent skeleton (one root, no loops, sensible names and parents); what the matrix and position
mean is not verified against the game.

- It starts with four `(offset, count)` pairs of `u32`: AirElemental `(32, 46) (2416, 46) (5512, 46)
  (2768, 46)`. **Each offset is relative to the address of its own pair**, so pair `k` (at byte `8 * k`)
  points to `8 * k + offset`: bone entries at 32, name references at 2424, a float table at 2792, a
  `u16` table at 5528. Everything fits the block exactly (32 + 46 x 52 = 2424).
- **Bone entry, 52 bytes**: 9 `f32` matrix, 3 `f32` position, `u32` **parent index** (`65535` = none).
  AirElemental has one root, `VisualSceneNode`; Anakonda's hierarchy reads `Tongue_03` under
  `Tongue_02`, `Jaw` under `Jaw_root`, `Head` under `HeadRoot`. Row or column order of the matrix and
  the frame of the position are not verified. Computed as the difference of positions, two rest
  positions match two animation channels exactly (`skeletal-animation.md`).
- **Name reference, 8 bytes**: `u32` offset relative to the address of the reference, `u32` length including
  the terminating zero. Names sit in a pool after the tables, each padded to 4 bytes; bone `i` has name `i`
  (`Spine1`, `L_arm`, `L_forearm`, ... for AirElemental).
- Float table (pair 3): not decoded; may hold inverse bind matrices.
- `u16` table (pair 4): a permutation of `0..count` that also ends every animation clip of the model;
  its meaning is unknown.
- AirElemental has more blocks after the first `S` bytes (a count 3, then sizes 75472, 44912, 955, 27856,
  2841 and 1740); not decoded.

## Vertex skin data (2026-11-16, read by `Geometry::skin`)

The last 8 bytes of a vertex are four weights (`u8`) and four bone indices (`u8`), in that order:
stride 36 bytes 28..32 and 32..36, stride 32 bytes 24..28 and 28..32. Checked on all vertices of
AirElemental and Anakonda:

- a slot has a weight exactly when its index is not `0xFF` (0 mismatches in 2799 vertices);
- the weights add up to 255 or 256 (2416 and 383 of 2799 vertices in AirElemental);
- the stored index is **three times the bone number** (values 0, 3, ... 84, so bones 0..28 in
  AirElemental, below the 46 of the skeleton; the shader's register layout), and it indexes the
  bones in the order of the skeleton (see "Bind pose" below for the check: the vertices of a bone
  sit around that bone in the skeleton order, not in the order of the 46 `u16` table).

Other bytes of a 36-byte vertex: 20..23 is a normal as three unsigned bytes (x / 255 x 2 - 1, length
1 in all 2000 vertices tested) followed by `ff`; bytes 24..28 of a 36-byte vertex hold something
else (tangent?), not decoded. Stride 32: bytes 20..23 are the normal as well.

## Bind pose (2026-11-16, `Skeleton::world_pose` / `local_pose`)

**The bone entries hold the inverse bind transform**: with `M` the stored 3x3 matrix (read as nine
numbers in file order, row by row) and `p` the stored position, the bone sits at `-(M * p)` in model space
and `M` is its rotation in model space. Evidence:

- Vertices whose first weight is 200 or more, grouped by bone: the centre of each group is **0.55 units**
  from the bone computed this way in AirElemental (25 bones with 15 or more vertices; the mean distance
  to a random bone is 2.65) and **0.21** in Anakonda (random 3.05). The other readings tried (position as
  is, `-p`, `-M^T * p`, positions composed down the parents) all fit as badly as chance.
- The position of a bone relative to its parent, `parentRotation^T * (position - parentPosition)`, equals
  the first three parameters of an animation channel **exactly**: `Spine1` `(0.42, 0.009, -0.09)`,
  `R_forearm` `(-0.328, 0.006, -0.945)`, `Head` `(0, -1.529, 0.596)` (see `skeletal-animation.md`).
- Binary glTF written from this (bones as nodes with these local transforms, inverse bind matrices
  `[M^T | p]`, `JOINTS_0` and `WEIGHTS_0`) loads in Three.js and the bind pose reproduces every vertex
  to 1e-5 (AirElemental 2799 vertices, Anakonda 1290). That check is circular for the matrices
  (they are built to cancel) and only proves the file is consistent; the two bullets above are the real evidence.

## Bone matrices with scale, models of 18.0 (verified on `Mirianna`, 2026-11-23)

In `Mirianna.(Geometry).bin` (client 18.0, 99 bones) the rows of the stored matrix of 89 bones have the length 0.8333 (that is `1/1.2`; determinant 0.5787), and the rest (`Slot_*`, `Global`, `transform*`, `VisualSceneNode`) have the length 1. The position of a bone in world space is the inverse of `[m^T | p]`: `[m / s² | -m·p / s²]`, where `s` is the length of a row; in models of 7.0 `s = 1`, and the formula agrees with the earlier one. The local translation is `R_p^T (w - w_p) / a_p`, the scale of a node is `a / a_p` (`a = 1/s`). Cross-check: the translation of the local rest pose matched the first frame of the clip `Mirianna.Idle` for the bones `ClothBack1_6_R`, `Spine2`, `Breast_L`, `RightArm`, `Global` (to four digits); for `Twist_L` (row length 0.815, not 0.833) it did not match (0.5866 against 0.4866). Before the fix the clip of this model was rejected ("the clip does not fit the skeleton"); now the `.glb` export with animation passes for `Idle`.

## Blob list (2026-11-17, verified on 295 sample files)

Every geometry, animation clip and map `terrainDump` file in our samples (295 files) is an exact list of blobs, with ids 0, 1, 2 first in geometry files (`adv blobs <file>` prints the list; `adv_core::blob`). The inflated file is a plain list of blobs: `u32 localID`, `u32 size`, `size` bytes. In the
database record of the model (`Geometry`) the vertex buffer, index buffer and skeleton are
declared as blobs with `localID` 0, 1 and 2, which is exactly what the "unknown" words above
are. Later IDs hold further blobs (KD-tree geometry, portal and area fragments; the "count 3,
sizes ..." tail seen in AirElemental). The vertex declaration (stride, component types and
offsets), the sub-meshes (model elements with vertex and index ranges per LOD) and the
material to texture binding are **not in the `.bin`**; they are in the database record. See
[../TOOLS-STUDY.md](../TOOLS-STUDY.md).

## The Geometry record in the `pack.bin` database (material binding, draft)

Vertices, indices and bones are in the `.bin`, while the elements of a model, the materials and the textures are described in the Geometry record in the `pack.bin` database. Detailed descriptions: [pack-bin-object-image.md](pack-bin-object-image.md) (the data image, pointers), [pack-fixes.md](pack-fixes.md) (the Fixes table), [common-material.md](common-material.md) (the material record). The sections below are a log of the analysis in order; where they disagree with those three files, those files are right.

### The first samples and what was not decoded

Samples: `World_Races_Folk`, `World_Races_Goblin`, `World_Races_Historian`, `Solo_Creatures_Turret.Mini` and `Solo_Creatures_AstralTurret_solo.Mini`. Next to each other in the paks are `X.(Geometry).bin`, `X.(CollisionMesh).bin`, `X.(SkeletalAnimation).bin` and `Textures/*.(Texture).bin`; no model `.bin` holds material or texture names (Turret: 3370 vertices, 7288 triangles, 25 bones, a 3060 byte tail without strings).

In the unpacked image of `pack.bin` (x64, 703 896 034 bytes) there are records that describe the elements of a model: the image holds 7516 strings of the form `…_psd_SG` (the material name of an element, for example `WaterFolk_House_Wall_psd_SG`), the names of elements (`Folk_House_02`, `Folk_House_01_Snow`, `Historian_Camp_Mattock_SG`) and next to them pairs of `u32` with ranges (begin, end) of vertices and indices. This agrees with the fields of `ModelElement` in EditorTools V14 (`materialName`, `name`, `lods` with `indexBufferBegin/End`, `vertexBufferBegin/End`, `material.diffuseTexture`). For `World_Races_Goblin` and `Solo_Creatures_Turret` there are no strings in this database.

Not decoded: the offsets of the fields in the x64 image (EditorTools has only 32 bit layouts), the link of the Geometry record to the `.bin` file (the file name was not found in the record; a candidate: the total ranges of the elements match the number of vertices and indices of the file), the pointer `diffuseTexture` to a Texture record and the name of the texture file through it (the name table of this database holds 519 roots). Status: `unknown`.

### Geometry objects in the data image (draft, 2026-11-23)

In `pack.bin` (x64) the type tags (`Database::type_tags`) give 33 466 `Geometry` objects (out of 553 861 tags of all types). The distance from a tag to the next tag is from 648 to a few thousand bytes for them: for example 648, 1320, 1424, 1608, 2000, 2120. A type tag does not necessarily cover all nested objects (the element `Folk_House_02` with its name and ranges lies inside an area tagged as `Texture` of 304 bytes, so nested records can sit in the area of another tag). The head of Geometry in x64 holds `f32` values (bounds, scales) and pairs of equal `u64` words such as `(0x28, 0x28)`, `(0x140, 0x140)`: this is apparently how arrays are written; the meaning of the pairs and the mapping of the fields to `Geometry` of EditorTools V14 are not confirmed. The numbers in the record of the element `Folk_House_02` (1050, 2046, 462, 960, …) did not match the 508 vertices and 881 triangles of the file `Folk_House_02.(Geometry).bin`, so this record probably belongs to another file or the fields are read differently. Status: `unknown`.

### Geometry in the 32 bit database, first analysis (draft, 2026-11-23)

Sample: `Solo/World/Props/Models/SA_Balloon_Chest_Default.(Geometry).xdb` in `pack.bin` of client 1.x (Cloud Pirates, a 32 bit image, 64 739 692 bytes unpacked, data from 7 999 148). The root with `db_id` 37 496 768 gives a Geometry head of 400 bytes (this matches `StructSize(400)` for `Geometry` in the layout of EditorTools V7_0_00_76): from +32 six `f32` bounds (a plausible AABB: 0.056 … 2.9), from +352 on pairs `(rel, rel)` of empty arrays. Right after the head lie nested records with inline strings: the names of nodes (`Baloon01`, `Baloon02`), the material name of the element `SA_Balloon_Chest_Default_psd_SG` (+1264 from the root), the name of the element `Baloon_Chest` and the path of an effect `ASS/FX/World/SA_Pirate_Balloon`. A string lies right after its structure, not at a pointer from the head.

Not confirmed: the rule "the target of a pointer = the address of the field + the value" (in those pairs `(0x2c, 0x2c)`, `(0x70, 0x70)` the target falls inside the head itself), the bounds of the `ModelElement` record and the position of `diffuseTexture`. Status: `unknown`.

### The Geometry head, checked on two models of client 7.0 (2026-11-23)

Sample: `Bin/pack.bin` of client 7.0 (338 145 304 bytes, already without zlib, a 32 bit image, data from 63 554 240) and the files `ArchdemonMage.(Geometry).bin`, `Warlock.(Geometry).bin` next to it. The roots `Creatures/ArchdemonMage/ArchdemonMage.(Geometry).xdb` (`db_id` 41 865 232) and `Warlock.(Geometry).xdb` (225 265 716). The head is 400 bytes, the fields are at the offsets of the layout of EditorTools V7_0_00_76 (`StructSize(400)`):

| Offset | Field | ArchdemonMage | Warlock | Cross-check with the `.bin` |
|---|---|---|---|---|
| +184 / +188 | `indexBuffer` `localId` / `size` | 1 / 113 274 | 1 / 110 646 | size = triangles × 3 × 2 (18 879 and 18 441) |
| +356 / +360 | `vertexBuffer` `localId` / `size` | 0 / 281 088 | 0 / 254 144 | size = vertices × stride (7808 × 36 and 7942 × 32) |
| +196, +200 | `joints`, bytes | 2256 | 2256 | 94 bones × 24 |
| +232, +236 | `modelElements`, bytes | 1080 | 240 | 9 and 2 elements × 120 |
| +368, +372 | `vertexDeclarations`, bytes | 116 | 116 | 1 × 116 |

An array takes 16 bytes here: `u32 0`, bytes, bytes, `u32 0`. Instead of the number of elements the size in bytes is written (it divides by the size of an element), and the first word 0 is a pointer to the start that the Fixes table fills in. The `stride` and the number of vertices of the `.bin` are not needed for this: they are in `vertexDeclarations`. Status: `verified` for these fields on two models; `unknown` for the contents of the arrays (elements, materials, textures): the Fixes table has to be decoded (chunk 4, records of 8 bytes; example pairs: `0x26,0`, `0x51,72`, `0x35e,0`, `0x389,484`; the low three bits of the first word take the values 0, 1, 5, 6, 7) to learn where the empty start of an array points.

### First look at the Geometry record in 18.0 and the placement of arrays (draft, 2026-11-23)

The model `Mirianna` (client 18.0: `Mirianna.(Geometry).bin`, 4465 vertices with stride 32, 10 058 triangles, 99 bones, a block after the indices of 12 180 bytes). In the unpacked `pack.bin` of 18.0 (723 056 098 bytes) the numbers of the file are found close together: the size of the index buffer 60 348 (`10 058 × 3 × 2`), 304 bytes further the size of the vertex buffer 142 880 (`4465 × 32`), 12 180 between them; the material name `Mirianna_SG` lies 6 KiB from the head (121 610 612). Arrays are written as triples of `u64` (start 0, end, capacity): for bones 3960 = 99 × 40, for vertex declarations 116; two more arrays with sizes 1152 and 704 are not matched. So in x64 a bone record is 40 bytes (24 in 7.0).

In 7.0 for `ArchdemonMage.(Geometry).xdb` the distance to the next tag, 3852 bytes, equals `400 + 1080 + 2256 + 116`: the head, the elements, the bones and the vertex declarations lie one after another right after the head, so the start of each array (word 0) points to the end of the previous one. After the head, from +400, come records that look like `ModelElement` (six `f32` bounds at the start, then `3`, `238700` and repeats of 28 bytes with `65535`); the bounds of the `ModelElement` fields and the position of the material are not confirmed, and there are no material names among the inline strings of 7.0 (the material is apparently a reference to another object). Status: `unknown`.

### ModelElement in the image of 7.0, records of `Warlock.(Geometry)` (draft, 2026-11-23)

The root `Creatures/ArchdemonMage/Warlock.(Geometry).xdb` takes 3176 bytes (up to the next root `Warlock.(Texture).xdb`). Arrays and strings are written as a triple of `u32` (start, size in bytes, capacity): a non-empty array has the start 0 (the Fixes table fills it in), an empty one has all three words equal to one "live" address of the build machine (`0x3a13c918`). A string is the same kind of triple: `(0, length, capacity)`, the text lies outside the structure. This is how `ModelElement` of the layout of EditorTools V7 is read:

| Offset in the element | Field | Element 0 | Element 1 |
|---|---|---|---|
| +4 | `linkedElements` (a triple) | empty | empty |
| +20 | `lods` (a triple) | 0, 60, 60 → one `Lod` of 60 bytes | the same |
| +36…+76 | `material` (40 bytes) | at +48 the tail `\0xdb` (a path to an `.xdb`), the rest zeros | zeros |
| +76 | `materialName` (a triple) | length 10, capacity 17 | length 10, capacity 17 |
| +88 | `name` (a triple) | length 9, capacity 17 | length 11, capacity 17 |
| +100…+112 | `skinIndex`, `vertexBufferOffset`, `vertexDeclarationID`, `virtualOffset` | 0, 0, 0, 0 | 0, 0, 0, 0 |

The elements follow one another at 120 bytes each; the distance between the `lods` vectors of element 0 (+2896) and element 1 (+3016) is 120. The array starts at the offset +2876 from the root, after it come the texts of the bone names (94 bones × 24 bytes from +400; the long names `SkirtFront4_L`, `StaffChainA1` lie from +2655). The layout inside the root is not equal to the order of the fields of the head: the arrays go in the order of traversal, not by field, so the border of an array is found by the neighbouring records, not by the sum of the sizes.

Not decoded: where the texts of `materialName` and `name` lie (they are not in the record, the start is 0), how `Lod` (60 bytes) is built, which path is stored in `ResourcePointer diffuseTexture` (only the tail `xdb` is visible). Status: `draft` for the offsets of `ModelElement` (they matched V7 on two elements), `unknown` for the texts.

### The declared stride (2026-11-23)

`geometry::declared_stride(xdb)` reads `<stride>` of the first `<vertexDeclarations>` block of the Geometry description in an `.xdb` (from 16 to 256 bytes is accepted). It is a helper function with three tests; the CLI does not pass the description yet, so the stride is still set with `--stride`. Status: `draft`; the analysis of the object image is not finished.
