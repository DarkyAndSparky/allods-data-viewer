# Status

Snapshot of what works, per area. Written 2026-12-05 for version 0.1.96; areas touched since then updated 2026-12-10 for
0.1.109; header refreshed 2026-12-12 for 0.1.118; the reversibility levels of section 5 and the rows they touch updated
2026-12-12 for 0.1.119 (rows not retested against real clients keep their earlier level). The plan is [ROADMAP.md](ROADMAP.md); what was tried on which client generation is
[SUPPORTED-VERSIONS.md](SUPPORTED-VERSIONS.md); the format rules are in [formats/README.md](formats/README.md).
Words: `verified` = checked on real files; `draft` = implemented, little data; `unchecked` = taken from an older
document and not rechecked in this pass.

## 1. Areas

| Area | Works today | Gaps | Level | Notes |
|---|---|---|---|---|
| Archives | `.pak` (zip with a second zlib layer), plain zip, tar, gz, 7z, xz; list, tree, extract, CRC32 verify; save one file | `pack` from an original archive (0.1.111); `extract-all` with manifest (0.1.109) not run on real paks | L0 proven by property test, real paks pending | [formats/pak.md](formats/pak.md), [archives.md](formats/archives.md) |
| Localization | `.loc` both layouts, dump (csv, tsv, json), search, page view in the app | no writer; no import | L0 as stored; no writer yet (R-6) | [formats/loc.md](formats/loc.md) |
| Textures and pictures | DXT1/3/5 and raw to PNG and DDS; ICO, DDS, PNG, JPEG, GIF, BMP, TGA, CUR; PNG written by our own code | WebP (I-1); unknown formats | L1 for PNG and DDS, proven | [formats/texture-bin.md](formats/texture-bin.md), [pictures.md](formats/pictures.md) |
| Audio | FSB5: Vorbis, CELT (any channel count), IMA ADPCM, PCM16; FSB4: IMA, PCM, MP3, **CELT 0.6.1 native (0.1.128)**; WAV and MP3 export; player | 11 of 15 FSB5 modes (table in section 3); nothing listened to for the 0.1.93 codecs; 0.6.1 verified numerically against vgmstream (37+90 streams of 2.0), not by ear | L2; PCM to WAV is L1, proven | [formats/vorbis-fsb.md](formats/vorbis-fsb.md), [fsb4.md](formats/fsb4.md), [media.md](formats/media.md) |
| Video | `.ogv` header, extract, in-window playback | MKV remux | L0 (raw copy) | [formats/media.md](formats/media.md) |
| FMOD events (`.bev`) | project, wave banks, categories, groups, events with the fixed part, sound definitions with playlists | layers and parameters; event to playlist link; play buttons | read only | [formats/fev1.md](formats/fev1.md) |
| Resource databases | 64-bit V2 and 32-bit readers; `adv db info/packs/find/textures/sound`; client and server detection | JSON export of other types and versions (7.0 `Texture` and `Geometry` exist, 0.1.107); XML; 18.0 object images; names for 18.0 | read only | [formats/bin-db.md](formats/bin-db.md) |
| Models | geometry to OBJ and GLB, with skeleton and clips; 7.0 and 1.1 texture binding | `Ship4_Hull`, `ElfFemale`; 18.0 binding; model complex in one file | read only | [formats/geometry-bin.md](formats/geometry-bin.md), [model-binding.md](formats/model-binding.md) |
| Skeletons and animations | decoder, glTF, player, material tracks decoded | tracks not in glTF; pose semantics | read only | [formats/skeletal-animation.md](formats/skeletal-animation.md) |
| Client and server version | `game.version` `ver3`, `ver4` and `ver5`; `adv version-diff`; `client.version` (5.0); `Version.pak`; server `Version.txt`; `.rev` | header of `client.version` not understood | read only | [formats/game-version.md](formats/game-version.md), [server-version.md](formats/server-version.md) |
| Desktop app | tree, search, previews of all above, 3D view, player, save as | newest UI not visually checked; `app.ts` 493 lines | | [ARCHITECTURE.md](ARCHITECTURE.md) |
| CLI | commands documented in [CLI.md](CLI.md) (reference of 2026-12-06 for 0.1.101, plus `pack` (0.1.111), `verify-roundtrip` (0.1.119) and `audio scan` (0.1.119); the drift test is D-1) | `doctor` does not exist; commands added from 0.1.102 to 0.1.118 except `verify-roundtrip` are not yet in CLI.md | | |
| Quality | fmt, clippy `-D warnings`, 308 core tests, 41 session, 2 desktop, 55 web; CodeQL, gitleaks, `cargo deny`, `cargo audit` | no fuzz; no cancel; Actions not pinned by SHA | | [SECURITY-AND-QUALITY.md](SECURITY-AND-QUALITY.md) |

## 2. Clients the maintainer has

Folders in `Downloadsllodsclients` (inventory refreshed 2026-12-22 for the client-campaign pass); coverage is taken from
[SUPPORTED-VERSIONS.md](SUPPORTED-VERSIONS.md) and [CLIENTS.md](CLIENTS.md) and is `unchecked` until the detailed pass.
Most top-level folders hold several builds in subfolders; the campaign runs them one at a time.

| Folder | Versions inside | In the documents |
|---|---|---|
| `allods 1.0` | 1.0.00.0, 1.0.03.19, 1.0.03.26.2, 1.0.04.22 | 1.0 read (`Bank.bsb`, 0.1.93); database not checked |
| `allods 1.1` | 1.1.00.3; plus `AO SRV DOKER 1.1.02`, `Allods_Server 1.1`, `Helper` | checked 2026-11-26 |
| `Allods 2.0` | 2.0.4.49 EN, 2.0.6.42 EN, 2.0.6.65 EN | CELT 0.6.1 banks verified (0.1.128, `Chargen`/`Interface`) |
| `allods 3.0` | 3.0.0.39, 3.0.00.89 arabic, 3.0.2.33 DE; plus `Allods-Online-3.0-Server` | server-pak CD-tail quirk documented |
| `allods 4.0` | 4.0.2.42 | roundtrip campaign 1490/1490 byte-identical |
| `allods 5.0` | 5.0.2.55 | `client.version`, sound banks (0.1.93); database not checked |
| `allods 7.0` | 7.0.0.73 EN, Allods 7.0.0.76 Revelation; plus `SERVER 7.0` | Cloud Pirates family; 7.0 column |
| `allods 8.0` | 8.0.0.61, 8.0.1.41 | no row yet |
| `allods 9.0` | 9.0.0.48, 9.0.01.89 FR | sound scanned 2026-12-14 (STATUS 3.1 note) |
| `allods 10` | 10.0.0.40 EN | `pack.bin` 10.0 mentioned in the old roadmap; no client row |
| `allods 11` | 11.0.12 EN | row without data ("unknown") |
| `allods 15.0.3.23` | 15.0.3.23 | x64 database, partial |
| `allods 16.0.01.78.2 FR` | 16.0.01.78.2 FR | sound scanned 2026-12-14 (STATUS 3.1 note) |
| `allods 17.0` | 17.0.1.85 | version id in `SUPPORTED-VERSIONS.md`; no layouts for this build |
| `allods 18.0` | 18.0.0.17, 18.0.0.29 | current client; builds 1139, 1147, 1148 |
| `allods warp (19-02-2020)` | Warp private server | `Packs`, `Profiles`; separate game, no `.xdb` |
| `Cloud pirates` | 1.1.4.11, 1.1.5.32, 1.1.7.7, Пираты Штурм небес ПТС 1.2.3.0 | CP family rows in `CLIENTS.md` |
| `Editor`, `Helper` | map editor, dev kit (`LocKit`, `PDB`, `168362.rev`) | rows in `CLIENTS.md` |

## 3. Sound bank codec modes

Found by `adv audio scan` over every folder of section 2 on 2026-12-13 (0.1.119, debug build): 11 091 archives, 13 060 banks, 329 904 streams; the run had
one error (section 3.3).

### 3.1 FSB5 modes

Mode number is in the bank header. Clients of FSB5 banks: 4.0.2, 5.0, 7.0, 7.0 family (Cloud Pirates, Warp), 10.0, 11.0.12, 15.0, 17.0, 18.0.
Cells are banks (streams).

| Mode | Codec | 4.0.2 | 5.0 | 7.0 | 10.0 | 11.0.12 | 15.0 | 17.0 | 18.0 | `CloudPirates` / `CloudPirates 1.5` | Warp | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1, 3, 4, 5 | PCM 8, 24, 32 bit, float | - | - | - | - | - | - | - | - | - | - | not in any client; A-2 not needed for them |
| 2 | PCM 16 bit | 3 (7) | 1 (1) | - | - | - | - | - | - | - | - | **verified** on one bank of client 5.0 (0.1.93) |
| 6, 8, 9, 10, 13, 14 | GC ADPCM, VAG, HE-VAG, XMA, ATRAC9, XWMA | - | - | - | - | - | - | - | - | - | - | not in any client (A-3: nothing to implement) |
| 7 | IMA ADPCM | 423 (9 588) | 571 (12 661) | 57 (885) | 20 (290) | 20 (290) | 21 (299) | 14 (198) | 14 (198) | - / - | 21 (307) | **verified** against the Vorbis version of the same sounds, correlation 0.96 to 0.998 (0.1.93) |
| 11 | MPEG | - | - | - | - | - | - | - | - | - | - | not in any client; the FSB4 MP3 path exists |
| 12 | CELT | 114 (3 599) | 199 (7 715) | 78 (2 067) | 12 (534) | 12 (534) | 25 (1 073) | 24 (1 068) | 24 (1 068) | - / - | 12 (534) | **verified** (stereo against vgmstream; 6 channels against the stereo mix, 0.1.93) |
| 15 | Vorbis | - | - | 2 673 (67 367) | 955 (22 535) | 961 (22 843) | 1 178 (29 419) | 1 415 (31 687) | 1 416 (32 758) | 154 (2 263) / 171 (2 497) | 1 118 (26 955) | **verified** against vgmstream |

So every FSB5 bank of every client is in a mode we decode: A-2 and A-3 are closed by this scan (no sample exists to decode or test on).

### 3.2 FSB4 sample modes

An FSB4 bank carries its flags per sample; the mode value is printed by the scan with the bits this project has identified
(`0x00400000` IMA ADPCM, `0x10` 16-bit, `0x40` stereo, `0x200` with MP3 frames: MPEG, `0x08000000` CELT, see [formats/fsb4.md](formats/fsb4.md)). Clients of FSB4 banks:
1.0.2 (and the `Editor` folder, which holds the same 216 banks), 1.1, 2.0, 3.0, and a few banks in 4.0.2, 5.0 and 7.0. Cells are streams;
`banks` is the number of banks that use the mode where they differ from one.

| Sample mode | Codec | 1.0.2 | 1.1 | 2.0 | 3.0 | 4.0.2 / 5.0 / 7.0 | State |
|---|---|---|---|---|---|---|---|
| `0x00400000`, `0x20400000`, `0x80400000`, `0x00402020`, `0x00500020`, `0x00502020`, `0x20402040`, `0x20500040` | IMA ADPCM | 4 437 | 5 424 | 5 527 | 6 551 | 43 / - / - | IMA ADPCM **verified** on a real mono bank; stereo in 1.1 (0.1.89) |
| `0x00000010`, `0x00001130`, `0x00009130`, `0x00080130`, `0x00100130`, `0x00102130`, `0x0010a130`, `0x00100150`, `0x00002150` | PCM 16 bit | 211 | 203 | 279 | 12 | 3 / - / - | draft (no real bank decoded in this pass) |
| `0x00002240`, `0x00100220`, `0x10002240`, `0x10100220`, `0x10000200` | MPEG (MP3 frames) | 5 887 | 3 286 | 1 | 1 | - / - / - | **verified** on `Music_Astral.fsb` (0.1.89) |
| `0x08000000` (also with `0x400`, `0x800`) | CELT | - | - | 2 959 | 3 205 | 16 / 16 / 48 streams in 1, 1, 3 banks | identified 2026-12-14: CELT packets (FSB5 mode 12 framing), 32-byte aligned; **libcelt 0.6.1** (sample extradata `0x80000009`), which decodes through `--vgmstream` (checked on 2.0 `Chargen.bsb`, 37 streams, r2168); the native port of 0.6.1 is [A-6](ROADMAP.md). 0.11.0 (`0x80000010`) is decoded by the built-in decoder since 0.1.119 |

### 3.3 Notes of the scan

- The FSB4 bank flags seen are `0x20` (1.0.2, `Editor`, part of 1.1) and `0x40` (the rest); their meaning is not established, the
  scan counts them without naming them.
- One archive failed: `Editor/data/SFX/Voice_Loc/eng.pak` (`Could not find EOCD`), so its banks, if any, are not in the table.
- `Helper` holds no sound bank.
- Two further clients scanned 2026-12-14 (0.1.119), zero errors; only the modes of the 3.1 table occur: `allods 9.0.01.89 FR`
  — 1 394 archives, 985 banks, 23 332 streams (Vorbis 954 banks / 22 509 streams, CELT 12 / 534, IMA 19 / 289);
  `allods 16.0.01.78.2 FR` — 706 archives, 1 276 banks, 31 642 streams (Vorbis 1 240 / 30 381, CELT 24 / 1 068,
  IMA 12 / 193).
- Raw results (`--json` per client) are kept by the maintainer outside the repository.

## 4. CLI against app

Updated 2026-12-15 (0.1.121); still coarse, D-2 makes it exact.

| Capability | CLI | App |
|---|---|---|
| Open folder or `.pak`, tree, kinds | `info`, `tree`, `list` | yes (`open_path`, `list_dir`, `file_kinds`, `census`) |
| Search names and texts | `search` | yes (`search`, `search_text`, `find_kind`) |
| `.loc` view and dump | `loc dump` | page view; save as |
| Extract a file | `extract` (many) | one file (`save_as`) |
| Extract a whole pak with manifest | `extract-all` | Tools tab "Unpack" (`tool_extract_all`), with progress and cancel |
| CRC check | `verify` | Tools tab "Verify CRCs" (`tool_verify`), with progress and cancel |
| Pack an extract-all folder | `pack` | Tools tab "Pack" (`tool_pack`) |
| Extract-pack-compare cycle | `verify-roundtrip` | Tools tab "Verify round trip" (`tool_roundtrip`) |
| Run any `adv` command | the CLI itself | Tools tab "adv console" (`cli_console`) |
| Folder diagnostics | `doctor` | Tools tab "Diagnostics" (`doctor`); the same checks (`adv_session::doctor`) |
| Texture to PNG or DDS | `tex` | preview and save |
| Sound list, play, export | `audio list`, `audio export`, `audio scan` | player; save WAV or MP3; no scan |
| Video | no | yes (`video_open`, `video_frames`, `video_audio`) |
| Model OBJ or GLB, clips, parts | `geom`, `anim` | yes (`get_mesh`, `get_clips`, `get_textured_glb`, `get_animated_glb`, `get_model_parts`, `get_assembled_glb`) |
| Databases | `db` | partly (version, sound and texture binding through previews) |
| `.bev` | `bev` | preview |
| Version of client or server | `db find` (client) | status bar (`game_version`) |
| Blobs of chunk files | `blobs` | no |

## 5. Reversibility levels

The levels are defined in [ROADMAP.md](ROADMAP.md) section 1: **L0** unchanged data packs back to the same bytes,
**L1** decode then encode gives equal data, **L2** the original stream is kept because what we only decode has no
encoder. The property tests (R-4) live in `crates/core/src/roundtrip.rs`; a format without a writer carries the
reason instead of a test.

| Format | Level | Test or reason |
|---|---|---|
| `.pak` (and plain zip) | L0 | proptest: packing an archive with no replacements is byte-identical, replaced entries read back with the new content and every other directory field survives. **Run on the real paks (2026-12-15, `adv verify-roundtrip` over every `data/Packs` of section 2): 12 392 of 12 402 paks rebuild byte for byte, 6.9 GB of the largest client included.** The ten exceptions are one documented class each: 6 zip64 archives the reader refuses, 2 server paks with the extra directory tail (formats/pak.md), 1 server pak with a broken end record, 1 differs only in that same unannounced directory tail |
| tar, gz, 7z, xz | none | readers only; `pack` writes `.pak` archives from `extract-all` folders and does not repack foreign containers |
| `.loc` | L0 as stored | no writer yet (R-6); `loc dump` (csv, tsv, json) is a one-way export; the reader is tested against the three sample files |
| Texture `.bin` to PNG | L1 for PNG | proptest: `write_png` decodes back to the same RGBA bytes. The DXT decode in front of it is lossy, so the original `.bin` stays (L2) |
| Texture `.bin` to DDS | L0, blocks verbatim | proptest: every mip level comes out byte for byte; there is no DXT encoder, so a source is never re-encoded |
| Raw 16/32-bit and L8 textures | L2 | decode only; the original stream is kept; no encoder by design |
| ICO, JPEG, GIF, BMP, TGA, CUR pictures | none, read only | decoded for viewing; only PNG is written by our own code (tested above) |
| FSB PCM16 to WAV | L1 | proptest: `Pcm::to_wav` parses back to the same rate, channels and samples, WAVE_FORMAT_EXTENSIBLE included above two channels |
| Vorbis, CELT, IMA ADPCM, FSB4 MP3 | L2 | decode only; the original stream is kept (`audio export` to MP3 is a one-way re-encode); no encoder by design, so no test |
| `.ogv` video | L0, raw copy | extraction copies the bytes verbatim, which the `.pak` test covers for the container; Theora decode has no writer |
| `.bev` (FEV1) | none | reader only; no writer is planned |
| Resource databases | none | reader only; the JSON export of 7.0 `Texture` and `Geometry` is one-way; database writing is F-8 |
| Geometry `.bin` to GLB | L1, glTF buffers | proptest: positions, UVs and indices come out of the binary chunk byte for byte; counts, byte offsets and the min/max box match. Geometry has no inverse reader, so the mesh itself is not compared |
| Geometry `.bin` to OBJ | none | text output; no OBJ reader in the project to read it back |
| `SkeletalAnimation` to GLB animation | L1, glTF buffers | the same writer as GLB above carries the clip; the clip has no inverse reader |
