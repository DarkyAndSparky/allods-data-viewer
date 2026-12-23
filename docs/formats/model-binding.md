# Model to texture binding (7.0 pack)

Status: `draft`. Checked on `Warlock` and `ArchdemonMage` (client 7.0, `Bin/pack.bin`, Bits32) and, for client 1.1.00.41, on the whole pack (see below).
The 18.0 (64-bit) layout is not read yet.

## Where the binding lives

The geometry `.bin` holds only vertices, indices and bones. The split into elements and the
textures are in the Geometry record of the resource database (`X.(Geometry).xdb`, an object of
`pack.bin`). Offsets below are relative to the Geometry record (`root`, its `db_id`) and
to the data block; layout is from the 7.0 editor structs (MIT, see `NOTICE`).

| Field | Offset | Note |
|---|---|---|
| `modelElements` array | `root + 228` (pointer), `root + 232` (byte size) | element size 120 bytes |
| element `lods` array | element `+ 20` (pointer), `+ 24` (byte size) | `Lod` is 20 bytes (earlier notes said 60: that is three lods) |
| `Lod` | `+4` index begin, `+8` index end, `+12` vertex begin, `+16` vertex end | in index/vertex units; LOD 0 is the first |
| element `material.diffuseTexture` | element `+ 44` | pointer, fix tag 0 |
| element `material.params` | element `+ 52` | pointer, fix tag 0, to a `CommonMaterialParams` record ([common-material.md](common-material.md)) |

## How the pointers are resolved

Array pointers and `diffuseTexture` are not stored in the image: they are listed in the fix table
(block 4, see [pack-fixes.md](pack-fixes.md)). For a field at offset `o` the table has an entry
with `offset == o`; tag 1 gives the data-block offset of the array, tag 0 gives the `db_id` of
the referenced object. The `db_id` is looked up in the file list of the database; the name is
the Texture resource (`…(Texture).xdb`), and the picture is the `.bin` of the same name.

## Verified

- `Warlock`: element 0 uses `Warlock.(Texture)`, element 1 `WarlockWeapon.(Texture)`.
- `ArchdemonMage`: nine elements, textures `ArchidemonMageWeapon`, `ArchdemonMageSkirt`,
  `ArchdemonMage`, `ArchdemonMageHelm`, `ArchdemonMageFlow`, `ArchdemonMageBand` (the folder
  contains exactly these files). LOD 0 vertex ranges end at the vertex count of the `.bin`
  (7942 and 7808).
- Over the whole 7.0 pack 22 178 Geometry records have elements, 20 706 of them with a texture.
- `params` of the elements decode with the same 84-byte record as the root material: on `Warlock` the effect mask is `WarlockFX.(Texture)` and `WarlockWeaponFX.(Texture)` (files that exist in the model folder), the reflection map `Creatures/ReflectMaps/Refmap15`, the contour texture `ContourTex05`, shininess 25.
- Over the whole 7.0 pack: 147 951 elements, 142 969 with a diffuse texture, 58 064 with a `params` record (the others have no pointer), of those effect mask 29 792, environment reflection 31 374, environment specular 29 663, bump 0.
- A rendering of both models shows the pictures on the right parts (hands, weapon, skirt).

## Not known

- Effect textures that are not in the model's folder (parts stay untextured).
- How the effect mask, reflection and contour textures are combined by the game shader (the glTF export uses only the diffuse texture; no standard glTF slot fits them). No element in the pack has a bump texture.
- LOD 1 and 2 ranges are read from the same structure but not used.
- Skinned (`skinIndex`, `virtualOffset`) element data.

## Client 1.1 (record layout `V1_1_02_0`)

The 1.1 records are smaller and the fields lie elsewhere. The reader picks the layout from the
signature of the database (`adv-core::version`, `ElementLayout::for_family`); an unknown signature
keeps the 7.0 layout, so nothing that worked before changes.

| Field | Offset | Note |
|---|---|---|
| `modelElements` array | `root + 180` (pointer), `root + 184` (byte size) | element size 112 bytes |
| element `lods` array | element `+ 96` (pointer), `+ 100` (byte size) | `Lod` is 20 bytes |
| `Lod` | `+4` vertex end, `+8` vertex begin, `+12` index end, `+16` index begin | the order differs from 7.0 |
| element `material.diffuseTexture` | element `+ 84` | pointer, fix tag 0 |
| element `material.params` | element `+ 80` | nullable pointer; **not read** |
| `Geometry.vb32` (32-bit indices) | `root + 60` | the byte at `root + 329` is not this flag |
| `Geometry` record size | 400 bytes | |

Sources: the 1.1.02.0 structs of AllodsOnlineEditorTools (MIT) and the MIT Python exporter agree on
all of these, except that the exporter tests the byte at +329 for `vb32`; on the 1.1.00.41 database
that byte is 0 in all 5 189 records while the byte at +60 is 1 in 32 records (30 of them have more
than 65 535 vertices), so +60 is the flag.

Verified on client 1.1.00.41 `Bin/pack.bin`: 5 189 Geometry records, 5 186 with elements,
39 585 elements, 38 675 with a diffuse texture. The Rust reader and an independent Python reader
give the same totals, and for `ElfFemale` (54 elements) the same index and vertex ranges and
the same texture names (checked on elements 0, 19 and 23). Nine elements have a `lods` array whose
byte size is not a multiple of 20; the Python reader rejects them, the Rust reader reads the first
entry. Not checked: the look of the textured models, the material scroll and transparency fields.


## ModelElement layouts per client family

The record layout family is picked from the database version id (`adv-core::version`:
Client11 / Client30 / Other→V7_0); `adv-core::binding` holds the offsets:

| Family | Builds | element size | elements at | name at | lods at | diffuse at | params at |
|---|---|---|---|---|---|---|---|
| Client11 | 1.0.04–1.1.x | 112 B | +180 | +20 | +96 | +84 | +80 |
| Client30 | 2.0–4.0, 3.0 | 128 B (`linkedElements` added) | +180 | +20 | +96 | +84 | +80 |
| Client50 | 5.0.x | 128 B | +172 (one 8-byte field dropped from the head) | +20 | +96 | +84 | +80 |
| V7_0 | 7.0–11, Cloud Pirates, Warp | 120 B | +228 (`modelElements`) | +88 | +20 | +44 | +52 |

`material.params` behind `params_at`: the Client11/Client30 family uses the layout decoded by
`parse_common_material_v11` ([common-material.md](common-material.md)), the V7_0 family its own
at +52. All three families live inside the **32-bit** database generation; the 64-bit (V2,
15.0+) element/binding records are not decoded yet ([bin-db.md](bin-db.md)).

## VisualItem dressing and texture atlases

Boss and NPC models do not always carry their texture bindings in `Geometry.modelElements`.
Confirmed with a record dump tool (`adv db dump-record`) on clients 1.1.04.28 and 2.0.6.65:

- `Creatures/Aidenus/Aidenus.(Geometry).xdb` of 1.1.04.28 has **no** `modelElements` fix
  (`root + 180`); its looks live in `Creatures/Aidenus/Variations/Aidenus_Default.(VisualItem).xdb`.
- The `VisualItem` records form an **inheritance chain**: `Aidenus_Default` points at a base item
  (1.1: `Items/VisualItems/Pants/Plate_C_08OrcWarriorPants`; 2.0: `.../Helm/Leather_E_09HadaganPsionic`)
  through a fix at +12 (1.1) or +92 (2.0).
- The texture list of a `VisualItem` is an array of **52-byte entries, texture database id at
  entry +12**: in 7.0 the first entry starts around +400 (the `+324` pointer of `dress70`), in
  1.1 around +348, in 2.0 around +364. Entries of `Aidenus_Default` reference the Aidenus texture
  set: Body/Cape/Head/Staff/Staff.tr/Sword (+ `FX` pairs).
- The word at +252 is the **item level** (16 for `Plate_E_16DemonhunterWarriorPants`, 26 for
  `Aidenus_Default`), not the dress slot; the dress-slot offset of the 1.1 layout is still unknown.
- A 1.1 `VisualItem` references **texture components** — per-body-part texture atlases:
  fix@+60 → `Items/TextureComponents/LegUpper/...`, fix@+92 → `.../TorsoLower/...`.

### Texture-component atlases of player characters

`Items/TextureComponents/<body part>/` holds texture atlases per body part; the player-character
system paints worn pieces onto them (similar to WoW item composition). Parts and atlas counts on
1.1.04.28: LegUpper 1917, TorsoLower 1683, Hand 1465, ArmLower 1457, Foot 1443, TorsoUpper 1228,
ArmUpper 1055, LegLower 977, FaceLower 39, FaceUpper 36. Naming:
`<Class>_<Quality><Set>_<PART>_<SEX>_<VARIANT>.(Texture).xdb`, e.g.
`Cloth_D_01BlueRobe_LU_M_D` (Cloth, Diffuse, set 01BlueRobe, LegUpper, Male).

Two-layer character system: player characters are body-part meshes whose UVs map into these
atlases, worn `VisualItem`s supply the part atlases; monsters and bosses carry whole-body
textures through `Geometry.modelElements` (the path this document describes).

### Coverage of the diffuse binding per client (`adv bind-coverage`)

| Client | Geometries | Elements | Diffuse coverage |
|---|---|---|---|
| 1.0.04.22 | 4 163 | 32 371 | 99.8 % |
| 1.1.00.41 | 5 186 | 39 585 | 99.8 % |
| 1.1.02.0 | 5 809 | 43 708 | 99.5 % |
| 1.1.04.28 | 6 768 | 48 278 | 99.9 % |
| 2.0.6.42/.65 | 365 | 7 488 | 99.2 % of the elements that have a diffuse (87 % have none: 2.0 element layout differs, research) |
| 7.0.0.76 | 22 178 | 147 951 | 100.0 % |
| 7.0 SERVER | 25 461 | 161 336 | 100.0 % |
| 7.0.0.73 EN | 22 161 | 147 702 | **41.9 %** — the build ships without its `*.HiRes.pak`, so the missing textures simply do not exist in it |
| 8.0.0.61 | 24 107 | 158 068 | 100.0 % |
| 9.0.0.48 / 9.0.01.89 FR | 25 652 / 26 482 | ~164 000 | 100.0 % |
| 10.0.0.40 EN | 20 754 | 100 926 | 100.0 % |
| 11.0.12 EN | 21 880 | 105 444 | 100.0 % |
| Warp | 5 808 | 33 153 | 100.0 % |
| 3.0.x, 4.0.2.42, 5.0.2.55, 1.0.00–03.x, Cloud Pirates 1.1.x | 0 readable | — | the element/pointer layout of these databases is not derived yet (next research step) |
| 15.0–18.0 | — | — | 64-bit V2 databases: no binding table yet |

`adv bind-coverage <client folder>` prints these numbers.

### Hi-res textures: history

Hi-res data (`<X>.HiRes.pak` packs and `X.(Texture).hi.bin` entries inside them) first appears
in **client 4.0.2** (269 HiRes packs), is absent in 1.0–3.0, absent in the 7.0.0.73 EN build
(it ships base textures only — the reason for its 41.9 % coverage), present in 7.0.0.76 (305),
8.0 (358), 9.0 (370), 10/11 (162/167), 15–18 (165–180). The server tree of 7.0 keeps 8 sidecar
`*.h.pak` packs. `Session::hi_sibling` knows the `.hi.bin` / `.hi.(Texture).bin` / `X.h.pak`
name variants; the `X.HiRes.pak` entry variant is to be added.
