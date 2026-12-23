# File formats

This directory is the source of truth for format descriptions in this project. If a
status or layout conflicts with an older planning or status document, prefer the
notes here. See [CONTRIBUTING.md](../../CONTRIBUTING.md) for the rules and
[REFERENCES.md](../REFERENCES.md) for sources.

| Format | Status | Note |
|---|---|---|
| `.pak` archive | verified | [pak.md](pak.md) |
| `.loc` localization, layout 1 | verified | [loc.md](loc.md) |
| `.loc` localization, layout 2 (64 bit) | verified (structure and text offsets; item keys require the resource database) | [loc.md](loc.md) |
| Textures `.bin` | draft (container verified) | [texture-bin.md](texture-bin.md) |
| Community texture list `textures_database.bin` (TDB2) | decoded, see texture-heuristics | [texture-list-tdb2.md](texture-list-tdb2.md) |
| Size and format guessing for textures without `.xdb` | verified on 438 textures | [texture-heuristics.md](texture-heuristics.md) |
| Game version file `Profiles/game.version` | `ver5` verified on four real files, `ver4` (client 1.1) draft on two, `ver3` (client 1.0) verified on one (version and install manifest) | [game-version.md](game-version.md) |
| `server/Version.txt` of a game server (version and revision) | verified on one file (server 1.1.02.0) | [server-version.md](server-version.md) |
| `Profiles/client.version` (client 5.0): files of the client with packed size and MD5 | verified on one file, MD5 on 17 files; header not interpreted | [game-version.md](game-version.md) |
| FMOD Vorbis streams in FSB5 (codec 15) | verified against vgmstream | [vorbis-fsb.md](vorbis-fsb.md) |
| FSB5 CELT (codec 12, up to 6 channels), IMA ADPCM (7), PCM 16-bit (2) | verified by comparison (IMA against Vorbis of client 7.0, 6-channel CELT against the stereo mix); not listened to | [vorbis-fsb.md](vorbis-fsb.md) |
| FSB4 sound banks and `.bev` projects | partly verified | [fsb4.md](fsb4.md) |
| Audio `.fsb` / `.bsb` (FSB5, Vorbis), video `.ogv` (Theora) | partly verified | [media.md](media.md) |
| MP3 export | verified in core on real and synthetic streams | [mp3-export.md](mp3-export.md) |
| ZIP and common compressed archives | partly verified | [archives.md](archives.md) |
| Resource databases `.bin` | container of both generations (32-bit Bits32, 64-bit V2) verified; memory image decoded where stated | [bin-db.md](bin-db.md) |
| Resource database objects in memory | draft | [pack-bin-object-image.md](pack-bin-object-image.md) |
| Model geometry `.(Geometry).bin` | draft (vertices and triangles located) | [geometry-bin.md](geometry-bin.md) |
| Common materials and texture bindings | draft | [common-material.md](common-material.md) |
| Pack pointer fixes (7.0 Bits32 `Bin/pack.bin`, block 4) | verified layout; tags 0/1/6/7 not decoded | [pack-fixes.md](pack-fixes.md) |
| Collision mesh data (layout only) | draft (in-memory layout from debug symbols; file unknown) | [collision-mesh.md](collision-mesh.md) |
| Skeletal animation `.(SkeletalAnimation).bin` | draft (header read by the app; tracks decoded by the core with strict checks; pose semantics open) | [skeletal-animation.md](skeletal-animation.md) |
| Client map chunks (`terrainDump`, splat maps, lightmaps) | draft (files and container seen; contents unknown) | [map-chunk.md](map-chunk.md) |
| NDb record layouts from PDB symbols (1.x editor) | draft (field lists only; serialization unknown) | [ndb-pdb-layouts.md](ndb-pdb-layouts.md) |
| `Version/DataPacksInfo.bin` pak and file list | draft | [data-packs-info.md](data-packs-info.md) |
| Client versions knowledge base (per-build DB/sound/hi-res/coverage map) | per-build inventory of all known builds | [client-versions.md](client-versions.md) |

| Pictures (`.ico`, `.dds`, JPEG/GIF/BMP size) | verified on one icon and one DDS | [pictures.md](pictures.md) |
| SVG sanitization | verified in core; browser rendering separate | [svg.md](svg.md) |
| Materials (model to texture binding) | draft for 7.0 (element ranges and `diffuseTexture` verified on two models); 18.0 not read | [model-binding.md](model-binding.md) |
| Sound to object binding | draft: record types found in 7.0 and 18.0, layouts unknown | [sound-binding.md](sound-binding.md) |
| `.bev` of client 1.1 (FMOD event project `FEV1`) | header, wave banks, categories and the sound definitions with their waves: verified on four files; groups and events not decoded | [fev1.md](fev1.md) |
