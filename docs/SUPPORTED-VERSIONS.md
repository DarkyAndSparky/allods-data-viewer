# Supported client versions

The viewer is built for every client generation (old and new). This table says, per generation
and feature, what has really been tried. It is updated when a build is tested.

Status words: `verified` (checked on real data of that client), `draft` (implemented, checked on
little data), `partial`, `unknown` (not tried), `no` (cannot be done yet, reason in the note).
Nothing here is guessed: an empty or `unknown` cell means nobody has tested it.

A per-build inventory (DB location and size, version ids, sound, content counts, version files,
texture-binding coverage) lives in [formats/client-versions.md](formats/client-versions.md) —
that table is the version map; this page tracks what the *viewer supports*.

## Generations seen so far

| Generation | Where it comes from | Pack database layout |
|---|---|---|
| 7.0 | Cloud Pirates 1.5 / 1.7, `Bin/pack.bin` | 32-bit (`Bits32`), file names present |
| 1.0.00 – 1.0.06 | `Profiles/game.version`: `ver3` | 32-bit; 1.x records |
| 2.0 – 11.0 | `ver5`; `pack.bin` mostly in `BaseLoc<lang>.pak` | 32-bit; 2.0.01 has the 1.x records |
| 1.1.00.41 | client 1.1, `Bin.pak` holds `Bin/pack.bin` and 78 `Bin/Maps_*.bin` | 32-bit, same container as 7.0; signature `2419FD3C1B6C738A`; texture records, sound records and model elements (texture per element) read |
| 1.1.02.0 | `ver4` (the Python exporter targets it) | 32-bit; bindings read (99.5 %) |
| 15.0, 16.0 | flat layout, x86 and x64 databases | V2 x86 and x64; see `docs/formats/bin-db.md` |
| 18.0 (builds 1139, 1147, 1148) | current client | 64-bit (`V2`); from 1147 the struct table moved to slot 1 and there is no name table |
| Warp | separate game on the engine | 32-bit; bindings read; no `.xdb` |

## Database version ids

First bytes of the inflated `Bin/pack.bin`: 8 bytes in the old container, 12 in the newer one.
Folder names are the maintainer's. The last column says whether the p0pmann fork of EditorTools
([REFERENCES.md](REFERENCES.md)) has struct layouts for the id; none was tried here.

| Version id | Layout | Found in (surveyed folders) | pack.bin in | Name `adv` gives it | Layouts in the fork |
|---|---|---|---|---|---|
| `24205A780B458ABD` | 32-bit | 1.0.00.0 | `Bin.pak` | Allods Online 1.0.00 | not checked |
| `C44EFE15657AACC3` | 32-bit | 1.0.2.8 | `Bin.pak` | Allods Online 1.0.02 | no |
| `B034DC96B621D943` | 32-bit | 1.0.03.19, 1.0.03.26.2 | `Bin.pak` | Allods Online 1.0.03 | not checked |
| `049273DAC63E9749` | 32-bit | 1.0.04.22 | `Bin.pak` | Allods Online 1.0.04.22 | no |
| `30495B4826816AA1` | 32-bit | 1.0.05.41 | `Bin.pak` | Allods Online 1.0.05.41 | not checked |
| `B816533474A26B8B` | 32-bit | 1.0.06.36 | `Bin.pak` | Allods Online 1.0.06.36 | not checked |
| `74332D63CD4AF27D` | 32-bit | 1.1.00.3 | `Bin.pak` | Allods Online 1.1.00 | not checked |
| `2419FD3C1B6C738A` | 32-bit | 1.1.00.41 | `Bin.pak` | Allods Online 1.1.00.41 | no |
| `5847DB469364493C` | 32-bit | 1.1.02.0 | `Bin.pak` | Allods Online 1.1.02.0 | not checked |
| `386140C62DB5CE23` | 32-bit | 1.1.04.28 | `Bin.pak` | Allods Online 1.1.04.28 | no |
| `E005F56EDD44F87A` | 32-bit | 2.0.01.10 | `Bin.pak` | Allods Online 2.0.01.10 | not checked |
| `30FBAB7BFB87798C` | 32-bit | 2.0.4.49 | `BaseLoc*.pak` | Allods Online 2.0.04 | not checked |
| `9CB2D0F2D5BE0A54` | 32-bit | 2.0.06.42, 2.0.6.65 | `BaseLoc*.pak` | Allods Online 2.0 | no |
| `2060B40B8CBE5B8D` | 32-bit | 3.0.00.39, 3.0.00.89 | `BaseLoc*.pak`, `System.0.pak` | Allods Online 3.0 | yes |
| `945D9BAEBFC555E6` | 32-bit | 3.0.2.33 | `BaseLoc*.pak` | Allods Online 3.0.02 | not checked |
| `142C33C48A1D1EB6` | 32-bit | 3.0.05.36 | `BaseLoc*.pak` | Allods Online 3.0.05 | not checked |
| `641AD1D48E1FD7EC` | 32-bit | 4.0.02.42 | `BaseLoc*.pak` | Allods Online 4.0.02 | yes |
| `6093DA9A3AD3AF36` | 32-bit | 5.0.02.55 | `BaseLoc*.pak` | Allods Online 5.0.02 | no |
| `2C833A62AD7971C9` | 32-bit | 6.0.03.35 | `BaseLoc*.pak` | Allods Online 6.0.03.35 | not checked |
| `7025BD5027724A6D` | 32-bit | 7.0.0.73, 7.0.0.76 | `BaseLoc*.pak`, `Bin.pak` | Allods Online 7.0.00 | yes |
| `B4E3364666AEA4F9` | 32-bit | 8.0.0.61 | `BaseLoc*.pak` | — | not checked |
| `90C6C84E3F429D45` | 32-bit | 8.0.1.41 | `BaseLoc*.pak` | — | not checked |
| `D437ABB424E1B037` | 32-bit | 9.0.0.48 | `BaseLoc*.pak` | — | not checked |
| `381A876943E4F76D` | 32-bit | 9.0.1.89 | `BaseLoc*.pak` | — | not checked |
| `D864DAAF84FF613F` | 32-bit | 10.0.0.40 | `BaseLoc*.pak` | — | no |
| `9826C85DC87CC68D` | 32-bit | 11.0.0.12 | `BaseLoc*.pak` | — | no |
| `30DC552D6D16BA41E85192E4` | 64-bit | 15.0.3.23 | `BaseLoc*_x64.pak` | — | no |
| `30A13B367BA316D7417A3068` | 64-bit | 16.0.01.78.2 | `BaseLoc*_x64.pak` | — | not checked |
| `CC022E5973040000C60FA437` | 64-bit | 17.0.1.85 | `BaseLocall_x64.pak` | — | no (the fork has 17.0.01.49, another id) |
| `070142AC7E0400008F3A5B83` | 64-bit | 18.0.0.17 | `BaseLocall.pak` | — | no |
| `C81D9EB87F0400000D24A798` | 64-bit | 18.0.0.29 | `BaseLocall.pak` | — | not checked |
| `DC1B2B50418B8AF7` | 32-bit | cloudpirates1.1.4.11 | `BaseLoc*.pak` | Cloud Pirates 1.1.4.11 | not tried |
| `84670E415B98AC0E` | 32-bit | cloudpirates1.1.5.32 | `BaseLoc*.pak` | Cloud Pirates 1.5 | no |
| `B077EC9F77A40AA0` | 32-bit | cloudpirates1.1.7.7 | `BaseLoc*.pak` | Cloud Pirates 1.7.7 | parse only (1.7.7) |
| `449B0554ADE8A1B6` | 32-bit | cloudpirates1.2.3.0 | `BaseLoc*.pak` | Cloud Pirates 1.2.3.0 | not tried |
| `C03B7B092F31F705` | 32-bit | warp | `BaseLoc*.pak` | — | no |
| `ACF95ECB521B5F0BE85192E4` | x86 | 15.0.3.23 (seen earlier) | `BaseLocrus_x86.pak` | — | no |
| `0CAD95515E84FAF9417A3068` | x86 | 16.0.01.78.2 (seen earlier) | `BaseLoc*_x86.pak` | — | not checked |

## Client passports

From `scripts/local/survey-client` (without `Mods`, `Cache`, `Logs`). Sizes are of all files on disk
(GiB). "Mini" and "HiRes" count paks with these words in the name. The game version is read from
`Profiles/game.version`. Content counts per client are in
[formats/client-versions.md](formats/client-versions.md#content-of-each-client).

| Client | Game version | Files | GB | Paks | Mini | HiRes |
|---|---|---|---|---|---|---|
| 1.0.00.0 | 1.0.00.0 (ver3) | 180 | 2.1 | 144 | 2 | 0 |
| 1.0.2.8 | 1.0.02.8 (ver3) | 170 | 2.24 | 130 | 1 | 0 |
| 1.0.03.19 | 1.0.03.19 (ver3) | 172 | 2.26 | 132 | 1 | 0 |
| 1.0.03.26.2 | 1.0.03.26.2 (ver3) | 172 | 2.2 | 132 | 1 | 0 |
| 1.0.04.22 | 1.0.04.22 (ver3) | 177 | 2.29 | 137 | 1 | 0 |
| 1.0.05.41 | 1.0.05.41 (ver3) | 196 | 2.52 | 142 | 1 | 0 |
| 1.0.06.36 | 1.0.06.36 (ver3) | 182 | 2.68 | 144 | 1 | 0 |
| 1.1.00.3 | 1.1.00.3 (ver4) | 193 | 2.87 | 145 | 1 | 0 |
| 1.1.00.41 | 1.1.00.41 (ver4) | 189 | 2.86 | 144 | 1 | 0 |
| 1.1.02.0 | 1.1.02.0 (ver4) | 285 | 3.43 | 159 | 3 | 0 |
| 1.1.04.28 | 1.1.04.28 (ver4) | 255 | 3.35 | 207 | 3 | 0 |
| 2.0.01.10 | 2.0.01.10 (ver5) | 263 | 3.63 | 215 | 3 | 0 |
| 2.0.4.49 | 2.0.04.49 (ver5) | 263 | 4.01 | 223 | 3 | 0 |
| 2.0.06.42 | 2.0.06.42 (ver5) | 273 | 4.32 | 230 | 3 | 0 |
| 2.0.6.65 | 2.0.06.65.1 (ver5) | 272 | 4.33 | 230 | 3 | 0 |
| 3.0.00.39 | 3.0.00.89 (ver5) | 106 | 4.81 | 52 | 0 | 0 |
| 3.0.00.89 | 3.0.00.89 (ver5) | 284 | 4.84 | 235 | 3 | 0 |
| 3.0.2.33 | 3.0.02.33 (ver5) | 311 | 5.03 | 254 | 3 | 0 |
| 3.0.05.36 | 3.0.05.36 (ver5) | 322 | 5.48 | 264 | 3 | 0 |
| 4.0.02.42 | 4.0.02.42 (ver5) | 1575 | 6.58 | 1489 | 77 | 269 |
| 5.0.02.55 | 5.0.02.55.4 (ver5) | 1678 | 8.11 | 1611 | 77 | 261 |
| 6.0.03.35 | 6.0.03.55.2 (ver5) | 1986 | 8.67 | 1922 | 110 | 294 |
| 7.0.0.73 | 7.0.00.73 (ver5) | 188 | 2.09 | 123 | 102 | 0 |
| 7.0.0.76 | 7.0.00.76 (ver5) | 2034 | 9.05 | 1968 | 111 | 305 |
| 8.0.0.61 | 8.0.00.61 (ver5) | 2301 | 10.14 | 2245 | 161 | 358 |
| 8.0.1.41 | 8.0.01.41 (ver5) | 2394 | 10.61 | 2335 | 129 | 369 |
| 9.0.0.48 | 9.0.00.48 (ver5) | 2403 | 10.93 | 2352 | 155 | 370 |
| 9.0.1.89 | 9.0.01.89 (ver5) | 1429 | 10.61 | 1377 | 148 | 162 |
| 10.0.0.40 | 10.0.00.40.2 (ver5) | 949 | 11 | 895 | 197 | 162 |
| 11.0.0.12 | 11.0.00.12.1 (ver5) | 994 | 11.52 | 940 | 203 | 167 |
| 15.0.3.23 | 15.0.03.23 (ver5) | 805 | 14.7 | 673 | 198 | 165 |
| 16.0.01.78.2 | 16.0.01.78.2 (ver5) | 815 | 15.84 | 693 | 206 | 172 |
| 17.0.1.85 | 17.0.01.85 (ver5) | 989 | 16.95 | 711 | 215 | 176 |
| 18.0.0.17 | 18.0.00.17 (ver5) | 806 | 17.18 | 719 | 214 | 180 |
| 18.0.0.29 | 18.0.00.30 (ver5) | 1017 | 17.57 | 720 | 214 | 180 |
| cloudpirates1.1.4.11 | 1.4.11 (ver5) | 160 | 1.72 | 80 | 61 | 0 |
| cloudpirates1.1.5.32 | 1.5.32 (ver5) | 145 | 3.49 | 92 | 62 | 0 |
| cloudpirates1.1.7.7 | 1.7.7 (ver5) | 313 | 3.86 | 221 | 191 | 0 |
| cloudpirates1.2.3.0 | 0.T.1220058 (ver5) | 146 | 1.51 | 91 | 62 | 0 |
| warp | 11.0.00.37 (ver5) | 194 | 4.98 | 174 | 137 | 1 |

Notes:
- Folders with server or editor parts (1.1, 3.0, 7.0) were measured earlier with
  `collect-client-info` and are not in this table.
- **17.0 is 17.0.01.85**, a third build next to the two of the fork (.49 and .55).
- **7.0 has 111 `Mini` paks with no full twin** (`Characters.Mini.pak`, `Items.Mini.pak`, `Maps.Mini.pak`, ...) and 8
  `.h.pak` files. Before 0.1.116 the viewer skipped Mini paks and found no textures there.
- The `Editor` folder has 5 paks and 756 249 files; `Helper` has 1187 files (revision 168362, PDB files).

## Features by generation

| Feature | 7.0 | 11.0.12 | 15.0 | 18.0 | Note |
|---|---|---|---|---|---|
| Open `.pak`, `.zip`, tar, 7z, xz | verified | unknown | unknown | verified | the container is the same, only 7.0 and 18.0 data were opened |
| Texture decode (DXT1/3/5, RGBA, ...) | verified | unknown | unknown | verified | `hi` siblings supported |
| Geometry `.bin` to glTF / OBJ | verified | unknown | unknown | verified | 18.0 uses 40-byte bones and uniform bone scale |
| Skeleton and animation clips | verified | unknown | unknown | verified | player in the model view; non-uniform bone scale not handled |
| Resource database read (`pack.bin`) | verified | unknown | partial | partial | 15/16: V2 x86/x64 framing, named-resource and struct tables; 18.0: framing and struct names only, no resource names |
| Model to texture binding | draft | unknown | unknown | no | 7.0 from the Fixes table; 18.0 has no id to name table in `pack.bin` |
| Material textures (mask, reflection, contour) | draft | unknown | unknown | no | decoded for 7.0, not shown in the viewer |
| Sound `.bsb` (FSB4) / `.bev` | unknown | unknown | unknown | verified | some FSB4 codecs need samples |
| Texts `.loc` / `Texts.pak` | unknown | unknown | unknown | verified | |
| Map chunks | unknown | unknown | unknown | verified | see `docs/formats/map-chunk.md` |
| Video | unknown | unknown | unknown | verified | Windows check pending |

## Client 1.1.00.41 (checked on the client release `ao-clt-1.1.00.41`)

| Feature | Status | Note |
|---|---|---|
| Version signature | verified | `2419FD3C1B6C738A` in chunk 0 of all 79 databases of `Bin.pak`; `Profiles/game.version` says `1.1.00.41`. Not in the EditorTools table, which lists `5847DB469364493C` for 1.1.02.0 |
| Textured models (checkbox in the viewer, `glb_textured`) | verified on the exported file, not on screen | since 0.1.87 textures are found in all archives, any letter case: 4 875 of 5 032 models have at least one texture, 154 none, 3 not in the database. 0.1.83 to 0.1.86 left every 1.1 model white (textures were searched only in the model's own archive) |
| Model elements and texture per element | verified (record reading) | 5 189 Geometry records, 5 186 with elements, 39 585 elements, 38 675 with a diffuse texture; an independent Python reader (the MIT exporter, only its signature check relaxed) gives the same counts and the same ranges and textures for `ElfFemale`. Not checked: that the pictures look right in the window |
| Geometry `.bin` of 301 resources (characters, creatures, Kania) | verified (reading) | read by the exporter code with all its bounds checks passing; not rendered |
| `Texture` records | verified | 1 834 of 2 280 `.bin` textures match their record (mip count, level sizes); the other 446 have no record in `pack.bin` (their records are probably in `Maps_*.bin`, not read) |
| Skeletal animation clips | verified (reading and binding) | all 5 776 clips of `Characters.pak` and `Creatures.pak` decode; poses agree with the Python exporter on 68 424 samples; bone names and material tracks (transparency, texture shift) read. Tracks are bound to bones by name (26 % of the clips cannot be bound by number); 5 716 of 5 761 clips give an animated GLB. Not checked: the look in a viewer, playback of material tracks |
| 32-bit index buffers | partial | 32 of 5 189 Geometry records have the flag at +60 set (30 of them have more than 65 535 vertices). Whether our geometry reader handles them is not checked |
| `material.params` of elements | no | the record layout of 1.1 was not checked, the field is left empty |

Client 1.1.02.0 (signature `5847DB469364493C`) is recognised by signature only; no file of it was read here.

## Clients 1.0.02 and 5.0.02.55.4 (checked on files and screenshots from the maintainer)

| Feature | Status | Note |
|---|---|---|
| Version of client 1.0.02 | verified | `game.version` has the tag `ver3` (a header of three numbers, no compression); the reader gives `1.0.02.8` and the whole manifest (4 directories, 160 files, 130 of them in `/data/Packs/`). Before 0.1.93 the status bar said "version unknown". See [game-version.md](formats/game-version.md) |
| `Profiles/client.version` of client 5.0 | verified (records, packed size, MD5), header not understood | 1 735 files of the client, 8 662 262 248 bytes packed; the 16 bytes per record are the MD5 of the file (17 files checked); shown as a list. The 29 header bytes are not interpreted |
| FSB5 sounds of client 5.0 | verified by comparison with client 7.0 | IMA ADPCM (`AirElemental`, `Naira`: correlation 0.96 to 0.998 with the Vorbis version of the same sounds in 7.0), CELT music with 6 channels (`Music_StartZones.fsb`, `Music_Ingame.fsb`), PCM 16-bit (`Bank.bsb`). `Music_Zone.fsb` was not decoded (the file received was damaged). Not listened to |
| Vorbis sound banks of client 7.0 | reported working | by the maintainer (`Naira`, `AirElemental` of 7.0); same sounds as above |
| `Bank.bsb` of client 1.0.02 (FSB4) | draft | three headers claim all the data of the bank; the three streams read the same data (see [fsb4.md](formats/fsb4.md)) |
| Resource databases, textures, models of 1.0 and 5.0 | unknown | not tried |
| Server 1.1.02.0 (`Allods_Server`) | version verified | the status bar shows `Server data: 1.1.02.0 (r168362, 2010-06-03)` from `server/Version.txt`; the rest of the package (336 176 files, 2.6 GB by the status bar) is shown as plain files and not read. See [server-version.md](formats/server-version.md) |

## How to test a new client

Start with `scripts/local/survey-client.ps1 -Client "<folder>"` (see `scripts/README.md`): its
`report.md` has the passport row and the inventory of one client.

1. Open the `Packs` folder of the client in the viewer and note the build (shown in the title).
2. For each feature above try one file and write the result into the table.
3. A failing feature gets a line in `docs/ROADMAP.md` (a work item) with the file name and the error text.

Where the resource database lives differs between clients (`BaseLoc*.pak`, `Bin.pak`,
`System*.pak` or a loose `Bin/pack.bin`); the viewer looks in all of them.
