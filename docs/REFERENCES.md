# References

Projects and documents we studied. What we may take from each depends on its licence
([ADR-0001](adr/0001-license-clean-room.md)). The GitHub links were checked on 2026-12-05 by reading the repositories
(`git ls-remote` and a clone without file contents: the repository exists, the licence file and the last commit date were
read). The maintainer keeps archives of most of them (section 4).

## 1. How we may use a project

| Class | Licence | Rule |
|---|---|---|
| **A** | MIT, Apache-2.0, ISC (CC-BY-4.0 for text) | facts, and code may be ported (text may be quoted with attribution); the original copyright notice goes to `NOTICE` in the same commit |
| **B** | GPL, AGPL | **no code is copied or ported**; only facts about formats and behaviour, re-checked on real files |
| **C** | no licence written | no code is copied; facts only, re-derived from samples |
| **D** | any | not used (out of scope) |
| **E** | the maintainer's own data sets | file layout only; nothing is copied |

## 2. GitHub repositories

| Project | Link | Licence | Last commit | What it gives | Class |
|---|---|---|---|---|---|
| AllodsOnlineEditorTools (Paulus, C#) | https://github.com/paulus-allods/AllodsOnlineEditorTools | MIT | 2026-08-21 | documented `.bin` database format (V1, V2 x86/x64), ImHex patterns, per-version struct layouts, texture `.bin` to DDS/PNG, JSON/XML export; its README lists support for 1.1.02.0, 3.0.0.x, 4.0.02.4x, 7.0.00.7x, 14.0.01.71 and parsing only for Cloud Pirates 1.7.7 and 17.0.01.55; its `doc/bin-format.md` and hexpat patterns are facts | A |
| AllodsOnlineEditorTools, fork (p0pmann / Paul Opmann, C#) | https://github.com/p0pmann/AllodsOnlineEditorTools | MIT (`LICENSE` of the original, Paulus) | 2026-09-05 (`215c1af1`) | adds to upstream `e168fda4`: struct layouts `V17_0_01_49` (64 bit), restoring of resource paths, localization table, export of unnamed resources, more tests. The supplied `..._SOME_FIX.zip` is identical to it (line endings aside). Not built or run by us | A (so far only facts used) |
| allods-unpacker14.0.01.77 (p0pmann, C++) | https://github.com/p0pmann/allods-unpacker14.0.01.77 | MIT (MinHook inside: BSD-2-Clause) | 2026-08-17 | DLL proxy that runs inside the 32 bit client 14.0.01.77 and calls its own XDB serializer. Injects code into the client, so it is not used ([ROADMAP.md](ROADMAP.md) section 7). Its README states behaviour of `.pak` databases and `pack.loc` text output | D |
| DarkyAndSparky/AllodsOnlineEditorTools | https://github.com/DarkyAndSparky/AllodsOnlineEditorTools | maintainer's fork; MIT as upstream | HEAD `09b656ab`, seen 2026-12-11 | not compared yet | A |
| DarkyAndSparky/AllodsOnlineEditorToolsnew | https://github.com/DarkyAndSparky/AllodsOnlineEditorToolsnew | MIT (fork of Paulus upstream) | HEAD `e168fda4`, checked 2027-01-02 | identical to upstream `paulus-allods/AllodsOnlineEditorTools` at the same commit; no fork-specific code or documentation changes. Audited the V1/V2 database reader, pointer-width handling, resource serializers, CLI and generated versioned structures | A (format facts used; no source code copied) |
| Allods-NovaGameData (Sorok-Dva) | https://github.com/Sorok-Dva/Allods-NovaGameData | MIT file by the uploader; the content is game data, which that file cannot license | archive of 2026-12-10 | 209 192 `.xdb` and 136 449 `.txt`; no `Texture` or `Geometry` files. Possible local source of names | C |
| DarkyAndSparky/allods-resource-exporter | https://github.com/DarkyAndSparky/allods-resource-exporter | MIT ("contributors") | `9348eed`, 2026-11-28, version 0.3.1 (read 2026-12-11) | maintainer's copy of the exporter of the audit; since 2026-11-26 it also has `Slot_` locators, trail templates, native particle flags, terrain LOD0. Module by module notes in [TOOLS-STUDY.md](reference/tools-study.md). Offsets are for 1.1.02.0 | A |
| DarkyAndSparky/var_dump | https://github.com/DarkyAndSparky/var_dump | none seen | read 2026-12-11 | Lua addon with a debugging helper of the same name; nothing for the data formats, not needed | C |
| AllodsUniversalUnpacker (`.ksy`) | not given | none | archive of 2026-12-10 | Kaitai description of the 32 bit `pack.bin` blocks 0 to 6, including pack names (6) | C |
| AllodsVersionTools (Python) | not given | none | archive of 2026-12-10 | `game.version` reading and checking (we read it already). Its launcher certificate patching is out of scope | C |
| AllodsOnlineUnpackerV8 (C++) | not given | none | archive of 2026-12-10 | a DLL hooked into the client | D |
| Universe, AstralTargeter, addon set (OLDodin), ForgePackage (Alfa-ao) | not given | MIT | archive of 2026-12-10 | Lua addons and an addon package manager: samples for UI formats | A |
| AllodsOnlineDatabaseUnpacker (Paulus, C#) | https://github.com/paulus-allods/AllodsOnlineDatabaseUnpacker | none | 2020-04-09 | "abandoned unpacker", client 1.1.02.0; inputs `Bin/pack.bin`, `Bin/Maps_*.bin`, `System/index.bin`, `Types/*.xml`; loads the game's own DLLs, which we do not do | C |
| blender-import (Paulus, Python) | https://github.com/paulus-allods/blender-import | none | 2023-10-30 | Blender 2.90 importer of geometry; the starting point for our Blender add-on (roadmap F-3) | C |
| allods-resource-exporter (enoly, Python) | https://github.com/enoly/allods-resource-exporter | MIT | 2026-11-28 | client 1.1.02.0 resources: record offsets, animation atom layout, collision and particle layouts; its own notes are `docs/*.md` in the repository | A (so far only facts used, nothing copied) |
| AOParser (koronabora, C++) | https://github.com/koronabora/AOParser | MIT | 2020-03-13 | parser for `.xdb` data into spreadsheets: reads item and loot `.xdb` and writes XLSX | A |
| AODataViewer (mrkriv, C#, NeoAxis) | https://github.com/mrkriv/AODataViewer | none written | 2019-04-07 | idea of the viewer, the `.loc` reader behaviour; the author told the maintainer in person (2026-11): "do what you want, no claims". No code is copied: MIT-compatible reuse needs a written licence (ask the author for a licence file). Its 109 binary DLLs are not ours | C |
| AOUIEditor (Ootsutsuki22, C#) | https://github.com/Ootsutsuki22/AOUIEditor | MIT | 2025-02-05 | editor of interface add-ons: UI widget prototypes, `.xdb` widget data | A |
| SarnautCore tools (Rust) | https://github.com/SarnautCore/tools | Apache-2.0 | 2026-08-20 | four crates, Rust 1.85 or newer: `sarnaut-assets` (content addressed asset store, BLAKE3, with `ingest`, `stats`, `verify`, `lookup`), `sarnaut-extract` (XDB to schema-validated YAML: items, zones), `sarnaut-pack` (needs `protoc`), `sarnaut-quest-census`; ideas for a manifest. Confirmed by the maintainer as the project meant here (2026-12-06) | A |
| SarnautCore client (C#, Godot 4.7.2) | https://github.com/SarnautCore/client | AGPL-3.0 | 2026-08-21 | converted-asset viewer, zone and lighting notes. Its own README is AGPL; the maintainer says the author allows study. MIT and AGPL do not mix | B |
| SarnautCore server (Go) | https://github.com/SarnautCore/server | AGPL-3.0 | 2026-08-20 | game server: modular shard, auth, gateway, QUIC and protobuf; 235 files. Not about game file formats | B |
| SarnautCore data-schemas | https://github.com/SarnautCore/data-schemas | AGPL-3.0 | 2026-08-20 | JSON Schemas for their game-design YAML and a small hand-made demo dataset (no game content) | B |
| SarnautCore launcher (Tauri 2, React) | https://github.com/SarnautCore/launcher | Apache-2.0 | 2026-08-20 | only a README so far: a launcher that installs the kit, ingests the user's own client and runs the conversion locally | A |
| SarnautCore web (Next.js) | https://github.com/SarnautCore/web | AGPL-3.0 | 2026-08-20 | only a README so far: admin and game master tools | B |
| SarnautCore docs | https://github.com/SarnautCore/docs | CC-BY-4.0 | 2026-08-20 | charter, 38 ADRs and specs (mechanics, protocol). Useful for us: ADR-0013 (the converter writes Godot-native output, glTF is only a bridge for artists), ADR-0014 (priorities: layered terrain, version profiles, LOD above 0, Blender animation export; **decoding of the proprietary FMOD codecs is skipped, lossless passthrough is enough**), ADR-0035 (the tutorial map of 1.1 is in `Inst_LeagueStart.Client.pak`; unpacked terrain dumps exist only in 2.0.04.49 and later) | A (text may be quoted with attribution) |
| SarnautCore infra | https://github.com/SarnautCore/infra | Apache-2.0 | not read | compose, Kubernetes/Agones, CI; found by trying the address, not studied | A |
| xoreos-tools (C++) | https://github.com/xoreos/xoreos-tools | GPL-3.0 | 2026-08-28 | `src/sound/fmodeventfile.cpp` (commit 4e03395, "SOUND: Add fmod event file loader"): the order of the parts of an FMOD `FEV1` file (project name, wave banks, category tree, event groups) was read from it and checked against real files; no code was copied. The 8 byte bank id and every offset of [formats/fev1.md](formats/fev1.md) come from samples of client 1.1 | B |
| vgmstream (C) | https://github.com/vgmstream/vgmstream | ISC (see `NOTICE`) | 2026-12-03 | the reference decoder behind `--vgmstream`; the table of Vorbis setup headers in `crates/core/data/vorbis_setups.bin.z` was built from `vorbis_codebooks_fsb.h` ([scripts/README.md](../scripts/README.md)) | A |
| AllodsLegacy-server-data (AllodsDevelopersCommunity) | https://github.com/AllodsDevelopersCommunity/AllodsLegacy-server-data | none | 2018-10-07 | XDB data of the 4.0.4.42 USGala server (2018): real `.xdb` resource names and the folder layout; nothing is copied into this repository | C |
| ao-srv-1.1.02.0 (maintainer) | https://github.com/DarkyAndSparky/ao-srv-1.1.02.0 | none | 2026-11-20 | server build 1.1.02.0, release archives, `STRUCTURE.md`; the source of the server `Version.txt` sample | E |
| ao-clt-1.1.00.41 (maintainer) | https://github.com/DarkyAndSparky/ao-clt-1.1.00.41 | none | 2026-11-20 | client 1.1.00.41, English, `STRUCTURE.md` | E |
| ao-helper-rv168362 (maintainer) | https://github.com/DarkyAndSparky/ao-helper-rv168362 | none | 2026-11-20 | helper kit for revision 168362: `LocKit`, `PatchTools`, `ObfuscationTools`, `PDB`, `Release_bin`, `Server`, `Unprotected`, `ProfilesDebug`, `168362.rev`, `TextRus.pak`. The maintainer confirmed (December 2026) that reading it is fine; layout and facts only, nothing is copied | E |
| Duplicati (C#, .NET) | https://github.com/duplicati/duplicati | MIT (core) | 2026-12-14 (clone studied) | encrypted incremental backups to cloud storage. Studied not for formats but for process: Playwright page tests per UI screen, ShellCheck workflow, issue templates, the pause/cancel/throttle treatment of long jobs, unit/integration split in CI. Nothing is copied; the adopted patterns are listed in the CHANGELOG entries of 0.1.121 | A |
| Aquilum (Rust, no WebView) | https://github.com/Freaction/Aquilum | none seen in the clone | 2026-12-14 (clone studied) | local-first Markdown knowledge base: Masonry/vello_cpu UI, tantivy search, an MCP server over the core, cargo-packager installers. Studied for Rust CI patterns (`--locked`, path-filtered workflows, `rust-cache`) and as the source of the MCP idea; not adopted yet. Without a licence text it is class C: facts only | C |
| DAS-Forge (Node.js platform, the maintainer's own project) | https://github.com/DarkyAndSparky/DAS-Forge | MIT | 2026-12-14 (clone studied) | the internal-apps platform whose scripts this project already borrowed from (`version.mjs`, `release-check`): `runDoctor` (one check list, CLI and admin panel call it — our D-3), `client-a11y.mjs` (our `web/scripts/a11y.mjs`), `check-tracked.mjs` (our `scripts/ci/check-tracked.mjs`), light/dark/high-contrast themes, the `deps-table.mjs` idea for Q-3 | A |
| allods-data-viewer (this project) | https://github.com/DarkyAndSparky/allods-data-viewer | MIT | see the repository | | |

Not on GitHub or link still needed (the maintainer to give the link or the archive when we reach them):

| Project | Licence | Use |
|---|---|---|
| ao-tools by gsomgsom, kosh, SLA (PHP: `.loc` extractor and compiler, `game.version` viewer and truncator) | none stated | facts only (formats in its `formats/*.txt`); link needed |
| AOTextureViewer (Yuri Grachev / Altair), closed `.exe` | no licence text | the project owner has the author's permission to study it (the author abandoned the project); behaviour is documented in [formats/texture-heuristics.md](formats/texture-heuristics.md) and re-implemented, no code or data file is copied. Ask the author to confirm in writing or add a licence file; link needed |
| AllodsV4_Developer (an injected DLL: time faking, file hooks, client code patch) | none shown | **not used** (class D): it patches the running client, which is out of scope ([ROADMAP.md](ROADMAP.md) section 7); link needed |
| `ao-godot-converter` and `ao-blender-converter` (Rust, Apache-2.0, about 11 000 lines for the first, per the SarnautCore docs) | Apache-2.0 | listed in the repository map of [SarnautCore/docs](https://github.com/SarnautCore/docs) (README) at `github.com/SarnautCore/ao-godot-converter` and `.../ao-blender-converter`, but **both addresses cannot be read without a login (checked 2026-12-06)**: private or not yet published. They are not in `SarnautCore/tools` (whose crates are `sarnaut-assets`, `sarnaut-extract`, `sarnaut-pack`, `sarnaut-quest-census`). The private `data` repository holds the extracted game-design data. By ADR-0013 the Godot converter emits meshes, skeletons and animations, so it must read the raw `Geometry` and `SkeletalAnimation` files that no supplied project reads (inferred, not seen); ask the author for access or for the layout notes |
| glTF 2.0.1 specification | Khronos, spec text | the maintainer's printed PDF is named "glTF 2.1" but is the 2.0.1 specification (2021-10-11 on the cover); its text is drawn as curves and cannot be searched. Not used so far; the glTF writer follows the public 2.0 rules |

## 3. Facts taken from the projects (concepts only)

- None of these projects reads raw `.(Geometry).bin` or `.(SkeletalAnimation).bin`. The SarnautCore client only loads the output of an external converter (`ao-godot-converter`), so it gives no dequantization and no channel-to-bone facts. Raw formats come from our own analysis, see [formats](formats/README.md).
- From the SarnautCore client: a model is a list of named surfaces (parts), each with its own texture and visibility flags; a skin is a list of slots, each slot being one bone and one inverse bind matrix; bones have names, parent indices and rest transforms; head, hair and armor parts are all present in one mesh and a class appearance picks surfaces by name. Expect the same in the raw data: the per-part texture binding lives in the resource database, not in the geometry file.
- The two copies of AllodsOnlineEditorTools that were supplied are identical; the "v2" archive and the dev and master archives of the unpacker are identical to the checked versions. The GitHub fork `DarkyAndSparky/AllodsOnlineEditorToolsnew` also points to the exact upstream HEAD `e168fda4`; its useful V2 x86/x64 reader and format notes are upstream work, not fork-specific additions.

## 4. Archives the maintainer keeps

Folder "AO SOFT" (screenshot of 2026-12-05; names as shown). They are not in the repository. Clients are listed in [STATUS.md](STATUS.md) section 2.

| Item | Is it in the sections above |
|---|---|
| `AllodsOnlineEditorTools-main.zip`, `AllodsOnlineEditorTools.txt` | AllodsOnlineEditorTools |
| `AllodsOnlineDatabaseUnpacker-dev.zip`, `-master.zip`, `AllodsOnlineDatabaseUnpacker.txt` | AllodsOnlineDatabaseUnpacker |
| `allods-resource-exporter-main.zip` | allods-resource-exporter |
| `AODataViewer.rar` | AODataViewer |
| `AOTextureViewer.exe` | AOTextureViewer |
| `AllodsV4 Developer.zip` | AllodsV4_Developer |
| `AllodsLegacy-server-data.txt`, `ao-helper-rv168362.txt`, `ao-clt-1.1.00.41.txt`, `ao-srv-1.1.02.0.txt` | the repositories of the same names (the text files hold the links) |
| `loc extracter & compiler.zip` | probably `ao-tools` (to confirm) |
| `BSBtoFSB` (folder), `MusicPlayerEx` and `[ADC]MusicPlayerEx-Full.zip` with their libraries (`NativeFmodEx`, `libfmodex*`, `lame_enc.dll`, `libogg.dll`, `libvorbis64.dll`, `output_mp3.dll`) | sound tools; `BSBtoFSB` is named in [formats/media.md](formats/media.md), the rest is not named anywhere yet |
| `AOTextReader.exe`, `AOTextReader 121.exe`, `EncodingChecker.rar`, `textures_database.bin`, `LuaDeCompiledSystem.zip`, `gt-wiki.zip`, `allods web doc.zip`, `allods wev libr.zip`, `Helper.zip`, `Allods.ttf` | not named in the documents; the maintainer decides which belong here (a font never enters the repository) |

## 5. Checks of the maintainer on Windows

Windows check of 0.1.10 (2026-11-11): `fmt`, `clippy`, 12+52 tests, web typecheck, test and build, `info`, `list`, `extract`, `loc dump`, `search`, `audio list`, `audio export` (11 WAV via vgmstream) all passed.
