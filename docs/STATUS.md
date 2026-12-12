# Status

Snapshot of what works, per area. Written 2026-12-05 for version 0.1.96; areas touched since then updated 2026-12-10 for
0.1.109; header refreshed 2026-12-12 for 0.1.118 (rows not retested against real clients keep their earlier level). The plan is [ROADMAP.md](ROADMAP.md); what was tried on which client generation is
[SUPPORTED-VERSIONS.md](SUPPORTED-VERSIONS.md); the format rules are in [formats/README.md](formats/README.md).
Words: `verified` = checked on real files; `draft` = implemented, little data; `unchecked` = taken from an older
document and not rechecked in this pass.

## 1. Areas

| Area | Works today | Gaps | Level | Notes |
|---|---|---|---|---|
| Archives | `.pak` (zip with a second zlib layer), plain zip, tar, gz, 7z, xz; list, tree, extract, CRC32 verify; save one file | `pack` from an original archive (0.1.111); `extract-all` with manifest (0.1.109) not run on real paks | L0 untested | [formats/pak.md](formats/pak.md), [archives.md](formats/archives.md) |
| Localization | `.loc` both layouts, dump (csv, tsv, json), search, page view in the app | no writer; no import | L0 untested | [formats/loc.md](formats/loc.md) |
| Textures and pictures | DXT1/3/5 and raw to PNG and DDS; ICO, DDS, PNG, JPEG, GIF, BMP, TGA, CUR; PNG written by our own code | WebP (I-1); unknown formats | L1 for PNG untested | [formats/texture-bin.md](formats/texture-bin.md), [pictures.md](formats/pictures.md) |
| Audio | FSB5: Vorbis, CELT (any channel count), IMA ADPCM, PCM16; FSB4: IMA, PCM, MP3; WAV and MP3 export; player | 11 of 15 FSB5 modes (table in section 3); nothing listened to for the 0.1.93 codecs | L2 | [formats/vorbis-fsb.md](formats/vorbis-fsb.md), [fsb4.md](formats/fsb4.md), [media.md](formats/media.md) |
| Video | `.ogv` header, extract, in-window playback | MKV remux | L0 (raw copy) | [formats/media.md](formats/media.md) |
| FMOD events (`.bev`) | project, wave banks, categories, groups, events with the fixed part, sound definitions with playlists | layers and parameters; event to playlist link; play buttons | read only | [formats/fev1.md](formats/fev1.md) |
| Resource databases | 64-bit V2 and 32-bit readers; `adv db info/packs/find/textures/sound`; client and server detection | JSON export of other types and versions (7.0 `Texture` and `Geometry` exist, 0.1.107); XML; 18.0 object images; names for 18.0 | read only | [formats/bin-db.md](formats/bin-db.md) |
| Models | geometry to OBJ and GLB, with skeleton and clips; 7.0 and 1.1 texture binding | `Ship4_Hull`, `ElfFemale`; 18.0 binding; model complex in one file | read only | [formats/geometry-bin.md](formats/geometry-bin.md), [model-binding.md](formats/model-binding.md) |
| Skeletons and animations | decoder, glTF, player, material tracks decoded | tracks not in glTF; pose semantics | read only | [formats/skeletal-animation.md](formats/skeletal-animation.md) |
| Client and server version | `game.version` `ver3` and `ver5`; `client.version` (5.0); `Version.pak`; server `Version.txt`; `.rev` | header of `client.version` not understood | read only | [formats/game-version.md](formats/game-version.md), [server-version.md](formats/server-version.md) |
| Desktop app | tree, search, previews of all above, 3D view, player, save as | newest UI not visually checked; `app.ts` 1 818 lines | | [ARCHITECTURE.md](ARCHITECTURE.md) |
| CLI | commands documented in [CLI.md](CLI.md) (reference of 2026-12-06 for 0.1.101, plus `pack` (0.1.111) and `verify-roundtrip` (0.1.119); the drift test is D-1) | `doctor` and `audio scan` do not exist; commands added from 0.1.102 to 0.1.118 except `verify-roundtrip` are not yet in CLI.md | | |
| Quality | fmt, clippy `-D warnings`, 292 core tests, 41 session, 2 desktop, 55 web; CodeQL, gitleaks, `cargo deny`, `cargo audit` | no fuzz; no cancel; Actions not pinned by SHA | | [SECURITY-AND-QUALITY.md](SECURITY-AND-QUALITY.md) |

## 2. Clients the maintainer has

Folders in `Downloads\allodsclients` (screenshot 2026-12-05); coverage is taken from
[SUPPORTED-VERSIONS.md](SUPPORTED-VERSIONS.md) and [CLIENTS.md](CLIENTS.md) and is `unchecked` until the detailed pass.

| Folder | Version | In the documents |
|---|---|---|
| `10 eng` | 10.0 (English) | `pack.bin` 10.0 mentioned in the old roadmap; no client row |
| `allods 1.0.2` | 1.0.02 | version read, `Bank.bsb` (0.1.93); database not checked |
| `allods 1.1` | 1.1.00.41 | checked 2026-11-26 |
| `Allods 2.0` | 2.0 | one mention (`.loc` samples); no row |
| `allods 3.0` | 3.0 | no row |
| `allods 5.0` | 5.0.02.55.4 | `client.version`, sound banks (0.1.93); database not checked |
| `allods 7.0` | 7.0 | Cloud Pirates family; 7.0 column |
| `allods 11.0.12` | 11.0.12 | row without data ("unknown") |
| `allods 15.0.3.23` | 15.0 | x64 database, partial |
| `allods 17.0` | 17.0 | version id in `SUPPORTED-VERSIONS.md`; no layouts for this build |
| `allods 18.0.0.17` | 18.0 | current client; builds 1139, 1147, 1148 |
| `allods warp (19-02-2020)` | Warp | separate game; no `.xdb` |
| `CloudPirates`, `CloudPirates 1.5` | 7.0 | 1.5 and 1.7 in `CLIENTS.md` |
| `Editor`, `Helper` | map editor, dev kit | rows in `CLIENTS.md` |

## 3. FSB5 codec modes

Mode number is in the bank header. `adv audio scan` (A-1) will say which exist in the clients.

| Mode | Codec | State |
|---|---|---|
| 1, 3, 4, 5 | PCM 8, 24, 32 bit, float | not implemented (A-2) |
| 2 | PCM 16 bit | **verified** on one bank of client 5.0 (0.1.93) |
| 6 | GC ADPCM | not implemented; implement only if the scan finds it |
| 7 | IMA ADPCM | **verified** against the Vorbis version of the same sounds, correlation 0.96 to 0.998 (0.1.93) |
| 8, 9 | VAG, HE-VAG | not implemented; same rule |
| 10, 14 | XMA, XWMA | not implemented; same rule |
| 11 | MPEG | not implemented (A-2; the FSB4 MP3 path exists) |
| 12 | CELT | **verified** (stereo against vgmstream; 6 channels against the stereo mix, 0.1.93) |
| 13 | ATRAC9 | not implemented; same rule |
| 15 | Vorbis | **verified** against vgmstream |

## 4. CLI against app

Initial table, `unchecked`; D-2 makes it exact.

| Capability | CLI | App |
|---|---|---|
| Open folder or `.pak`, tree, kinds | `info`, `tree`, `list` | yes (`open_path`, `list_dir`, `file_kinds`, `census`) |
| Search names and texts | `search` | yes (`search`, `search_text`, `find_kind`) |
| `.loc` view and dump | `loc dump` | page view; save as |
| Extract a file | `extract` (many), `extract-all` (whole pak) | one file (`save_as`) |
| CRC check | `verify` | no |
| Texture to PNG or DDS | `tex` | preview and save |
| Sound list, play, export | `audio list`, `audio export` | player; save WAV or MP3 |
| Video | no | yes (`video_open`, `video_frames`, `video_audio`) |
| Model OBJ or GLB, clips | `geom`, `anim` | yes (`get_mesh`, `get_clips`, `get_textured_glb`, `get_animated_glb`) |
| Databases | `db` | partly (version, sound and texture binding through previews) |
| `.bev` | `bev` | preview |
| Version of client or server | `db find` (client) | status bar (`game_version`) |
| Blobs of chunk files | `blobs` | no |
