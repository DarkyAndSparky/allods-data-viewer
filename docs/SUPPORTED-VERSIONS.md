# Supported client versions

The viewer is built for every client generation (old and new). This table says, per generation
and feature, what has really been tried. It is updated when a build is tested.

Status words: `verified` (checked on real data of that client), `draft` (implemented, checked on
little data), `partial`, `unknown` (not tried), `no` (cannot be done yet, reason in the note).
Nothing here is guessed: an empty or `unknown` cell means nobody has tested it.

A per-build inventory (35 builds: DB location and size, version ids, sound census, hi-res paks,
texture-binding coverage) lives in [formats/client-versions.md](formats/client-versions.md) —
that table is the version map; this page tracks what the *viewer supports*.

## Generations seen so far

| Generation | Where it comes from | Pack database layout |
|---|---|---|
| 7.0 | Cloud Pirates 1.5 / 1.7, `Bin/pack.bin` | 32-bit (`Bits32`), file names present |
| 1.0.02 | client 1.0 (`Profiles/game.version`: `ver3`, version `1.0.02.8`) | not checked |
| 5.0.02.55.4 | client 5.0 (`Profiles/client.version`) | not checked |
| 1.1.00.41 | client 1.1, `Bin.pak` holds `Bin/pack.bin` and 78 `Bin/Maps_*.bin` | 32-bit, same container as 7.0; signature `2419FD3C1B6C738A`; texture records, sound records and model elements (texture per element) read |
| 1.1.02.0 | older clients (the Python exporter targets it) | not read by this project yet |
| 11.0.12 | Steam depot, `BaseLoceng_eu.pak` | unknown |
| 15.0–16.x | Allods 15.0.3.23 and 16.0.1.78.2 | V2 x86 and x64; see `docs/formats/bin-db.md` |
| 18.0 (builds 1139, 1147, 1148) | current client | 64-bit (`V2`); from 1147 the struct table moved to slot 1 and there is no name table |
| Warp | separate game on the engine | no `.xdb`, not tested |

## Database version ids

First bytes of the inflated `Bin/pack.bin`: 8 bytes in the old container, 12 in the newer one.
Read from the maintainer's clients; client names are his folder names. The last column says whether
the p0pmann fork of EditorTools ([REFERENCES.md](REFERENCES.md)) has struct layouts for the id; none was tried here.

| Client | Version id | Found in | Layouts in the fork |
|---|---|---|---|
| 1.0.02 | `C44EFE15657AACC3` | `Bin.pak` | no |
| 1.1 (client) | `2419FD3C1B6C738A` | `Bin.pak` | no |
| 2.0 | `9CB2D0F2D5BE0A54` | `BaseLoceng.pak` | no |
| 3.0 | `2060B40B8CBE5B8D` | `System.0.pak` | yes |
| 4.0.2 | `641AD1D48E1FD7EC` | `BaseLoceng.pak` | yes |
| 5.0 | `6093DA9A3AD3AF36` | `BaseLoceng_eu.pak` | no |
| 7.0 (client and server) | `7025BD5027724A6D` | `Bin.pak`, server `data/Bin/pack.bin` | yes |
| 10 (EN) | `D864DAAF84FF613F` | `BaseLoceng_eu.pak` | no |
| 11.0.12 | `9826C85DC87CC68D` | `BaseLoceng_eu.pak` | no |
| 1.0.04.22 | `049273DAC63E9749` | `Bin.pak` (stored inflated) | no |
| 1.1.04.28 | `386140C62DB5CE23` | `Bin.pak` (stored inflated) | no |
| 2.0 | `9CB2D0F2D5BE0A54` | `BaseLoceng.pak` | no |
| 15.0.3.23 x64 | `30DC552D6D16BA41E85192E4` | `BaseLocrus_x64.pak` | no |
| 15.0.3.0.23 x86 | `ACF95ECB521B5F0BE85192E4` | supplied client archive | no |
| 15.0.3.23 x64 | `30DC552D6D16BA41E85192E4` | `BaseLocrus_x64.pak` | no |
| 16.0.01.78.2 x86 | `0CAD95515E84FAF9417A3068` | supplied client archive | no |
| 16.0.1.78.2 x64 | `30A13B367BA316D7417A3068` | supplied client archive | no |
| 17.0 (17.0.01.85) | `CC022E5973040000C60FA437` | `BaseLocall_x64.pak` | no (the fork has 17.0.01.49, another id) |
| 18.0.0.17 | `070142AC7E0400008F3A5B83` | `BaseLocall.pak` | no |
| Warp (2020-02-19) | `C03B7B092F31F705` | `BaseLocWarprus.pak` | no |
| Cloud Pirates | `B077EC9F77A40AA0` | `BaseLoc*.pak` | parse only (1.7.7) |
| Cloud Pirates 1.5 | `84670E415B98AC0E` | `BaseLoc*.pak` | no |
| Cloud Pirates 1.1.4.11 | `DC1B2B50418B8AF7` | `BaseLocrus.pak` | not tried |
| Пираты Штурм небес ПТС 1.2.3.0 | `449B0554ADE8A1B6` | `BaseLoc*.pak` | not tried |

## Client passports

From `collect-client-info`: file lists of the maintainer's folders (without `Mods`, `Cache`, `Logs`). Sizes are of
all files. "Mini" and "HiRes" count paks with these words in the name. The game version is read from
`Profiles/game.version` where there is one.

| Client | Game version | Files | GB | Paks | Mini | HiRes |
|---|---|---|---|---|---|---|
| 1.0.02 | 1.0.02.8 (`ver3`) | 170 | 2.2 | 130 | 0 | 0 |
| 1.1 (client, server, helper) | 1.1.00.41 (`ver4`) | 13725 | 6.2 | 283 | 0 | 0 |
| 2.0 | 2.0.06.65.1 | 272 | 4.3 | 230 | 0 | 0 |
| 3.0 (client, server) | 3.0.00.89 | 39958 | 8.0 | 445 | 0 | 0 |
| 4.0.2 | none | 1575 | 6.6 | 1489 | 67 | 269 |
| 5.0 | none | 1678 | 8.1 | 1611 | 68 | 261 |
| 7.0 (client, server) | none (the app reads 7.0.00.76) | 740179 | 36.3 | 2276 | 114 | 361 |
| 10 (EN) | 10.0.00.40.2 | 955 | 11.1 | 895 | 194 | 162 |
| 11.0.12 | 11.0.00.12.1 | 994 | 11.5 | 940 | 200 | 167 |
| 15.0.3.23 | 15.0.03.23 | 805 | 14.7 | 673 | 195 | 165 |
| 17.0 | 17.0.01.85 | 989 | 17.0 | 711 | 212 | 176 |
| 18.0.0.17 | 18.0.00.17 | 806 | 17.2 | 719 | 211 | 180 |
| Warp 2020-02-19 | 11.0.00.37 | 194 | 5.0 | 174 | 137 | 1 |
| Cloud Pirates | 1.7.7 | 313 | 3.9 | 221 | 191 | 0 |
| Cloud Pirates 1.5 | 1.5.32 | 145 | 3.5 | 92 | 62 | 0 |

Notes:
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
