# Client versions knowledge base

Per-version reference for future developers: what every known client build contains, where its
database, sound, textures and models live, and what the viewer can read in each. Data source:
`scripts/local/survey-client` run on 40 client folders of the maintainer (2027-01), one at a time;
the SERVER 7.0 row comes from the earlier campaign of 2026-12. Format details live in the sibling
notes; this page is the version map.

Reading the master table:

- **game.version** — text from `Profiles/game.version` (or `client.version` for 5.0), layout tag
  (`ver3` = 1.0, `ver4` = 1.1, `ver5` = 2.0 and everything later). Details:
  [game-version.md](game-version.md).
- **Build** — the name of the maintainer's folder, not a version read from the data.
- **pack.bin in** — the pak that holds the resource database (`Bin/pack.bin`). Where every
  localisation has its own copy, one of them is named.
- **DB** — inflated size (MiB) / named resources of that `pack.bin` (`adv db info`).
- **Sound** — FSB archives / banks / streams found by `adv audio scan` over the whole client.
- **Hi-res** — paks with `HiRes` in the name (— = none).
- **Coverage** — model texture-binding coverage (`adv bind-coverage`): geometries resolved / %
  textures resolved. `not resolved` = `adv` found no bindings (unknown version id); `not scanned` =
  64-bit database, which has no binding reader yet.

## Master inventory

| Build | game.version | pack.bin in | DB (inflated / resources) | DB version id | Sound ark/bank/stream | Hi-res | Coverage |
|---|---|---|---|---|---|---|---|
| 1.0.00.0 | `ver3` 1.0.00.0 | `Bin.pak` | 32-bit, 76.9 MB / 110 662 | `24205A780B458ABD` "Allods Online 1.0.00" | 144/192/8882 | — | 3 867 / 99.8% |
| 1.0.2.8 | `ver3` 1.0.02.8 | `Bin.pak` | 32-bit, 78.7 MB / 113 509 | `C44EFE15657AACC3` "Allods Online 1.0.02" | 130/216/10545 | — | 3 967 / 99.8% |
| 1.0.03.19 | `ver3` 1.0.03.19 | `Bin.pak` | 32-bit, 80.1 MB / 114 988 | `B034DC96B621D943` "Allods Online 1.0.03" | 132/220/10743 | — | 4 020 / 99.8% |
| 1.0.03.26.2 | `ver3` 1.0.03.26.2 | `Bin.pak` | 32-bit, 80.1 MB / 114 988 | `B034DC96B621D943` "Allods Online 1.0.03" | 132/194/9350 | — | 4 020 / 99.8% |
| 1.0.04.22 | `ver3` 1.0.04.22 | `Bin.pak` | 32-bit, 84.0 MB / 120 286 | `049273DAC63E9749` "Allods Online 1.0.04.22" | 137/194/6718 | — | 4 163 / 99.8% |
| 1.0.05.41 | `ver3` 1.0.05.41 | `Bin.pak` | 32-bit, 89.7 MB / 127 825 | `30495B4826816AA1` | 142/231/8754 | — | not resolved |
| 1.0.06.36 | `ver3` 1.0.06.36 | `Bin.pak` | 32-bit, 94.6 MB / 134 717 | `B816533474A26B8B` | 144/232/8788 | — | not resolved |
| 1.1.00.3 | `ver4` 1.1.00.3 | `Bin.pak` | 32-bit, 104.5 MB / 149 533 | `74332D63CD4AF27D` "Allods Online 1.1.00" | 146/243/8862 | — | 5 185 / 99.8% |
| 1.1.00.41 | `ver4` 1.1.00.41 | `Bin.pak` | 32-bit, 104.6 MB / 149 706 | `2419FD3C1B6C738A` "Allods Online 1.1.00.41" | 145/238/8913 | — | 5 186 / 99.8% |
| 1.1.02.0 | `ver4` 1.1.02.0 | `Bin.pak` | 32-bit, 109.0 MB / 155 965 | `5847DB469364493C` "Allods Online 1.1.02.0" | 160/238/7539 | — | 5 809 / 99.5% |
| 1.1.04.28 | `ver4` 1.1.04.28 | `Bin.pak` | 32-bit, 118.8 MB / 173 075 | `386140C62DB5CE23` "Allods Online 1.1.04.28" | 208/268/7156 | — | 6 768 / 99.9% |
| 2.0.01.10 | `ver5` 2.0.01.10 | `Bin.pak` | 32-bit, 134.6 MB / 192 382 | `E005F56EDD44F87A` | 217/277/7447 | — | not resolved |
| 2.0.4.49 | `ver5` 2.0.04.49 | `BaseLoceng.pak` | 32-bit, 154.0 MB / 202 939 | `30FBAB7BFB87798C` "Allods Online 2.0.04" | 225/318/8601 | — | 9 265 / 99.7% |
| 2.0.06.42 | `ver5` 2.0.06.42 | `BaseLoceng_eu.pak` | 32-bit, 148.9 MB / 199 806 | `9CB2D0F2D5BE0A54` "Allods Online 2.0" | 232/310/8766 | — | 9 995 / 99.7% |
| 2.0.6.65 | `ver5` 2.0.06.65.1 | `BaseLoceng.pak` | 32-bit, 148.9 MB / 199 840 | `9CB2D0F2D5BE0A54` "Allods Online 2.0" | 232/310/8766 | — | 9 995 / 99.7% |
| 3.0.00.39 | `ver5` 3.0.00.89 | `System.0.pak` | 32-bit, 174.9 MB / 229 363 | `2060B40B8CBE5B8D` "Allods Online 3.0" | 52/361/9769 | — | 11 825 / 99.8% |
| 3.0.00.89 | `ver5` 3.0.00.89 | `BaseLocae.pak` | 32-bit, 175.1 MB / 229 683 | `2060B40B8CBE5B8D` "Allods Online 3.0" | 237/365/9858 | — | 11 844 / 98.0% |
| 3.0.2.33 | `ver5` 3.0.02.33 | `BaseLocger.pak` | 32-bit, 190.8 MB / 243 018 | `945D9BAEBFC555E6` "Allods Online 3.0.02" | 256/432/12910 | — | 12 454 / 99.8% |
| 3.0.05.36 | `ver5` 3.0.05.36 | `BaseLocger.pak` | 32-bit, 209.8 MB / 264 452 | `142C33C48A1D1EB6` "Allods Online 3.0.05" | 266/437/10949 | — | 13 349 / 99.8% |
| 4.0.02.42 | `ver5` 4.0.02.42 | `BaseLoceng.pak` | 32-bit, 260.9 MB / 304 067 | `641AD1D48E1FD7EC` "Allods Online 4.0.02" | 1491/549/13256 | 269 | 14 754 / 99.8% |
| 5.0.02.55 | `ver5` 5.0.02.55.4 | `BaseLoceng_eu.pak` | 32-bit, 277.9 MB / 340 071 | `6093DA9A3AD3AF36` "Allods Online 5.0.02" | 1612/772/20393 | 261 | 18 042 / 99.8% |
| 6.0.03.35 | `ver5` 6.0.03.55.2 | `BaseLoceng_eu.pak` | 32-bit, 327.7 MB / 389 492 | `2C833A62AD7971C9` | 1924/872/21892 | 294 | not resolved |
| 7.0.0.73 | `ver5` 7.0.00.73 | `BaseLoceng_eu.pak` | 32-bit, 347.4 MB / 408 937 | `7025BD5027724A6D` "Allods Online 7.0.00" | 125/396/11271 | — | 22 161 / 41.9% |
| 7.0.0.76 | `ver5` 7.0.00.76 | `Bin.pak` | 32-bit, 322.5 MB / 397 765 | `7025BD5027724A6D` "Allods Online 7.0.00" | 1970/899/21844 | 305 | 22 178 / 100.0% |
| SERVER 7.0 | `ver5` 7.0.00.00 | server layout | n/m | n/m | 313/1912/48523 | 8 `*.h.pak` | 25 461 / 100% |
| 8.0.0.61 | `ver5` 8.0.00.61 | `BaseLoceng_eu.pak` | 32-bit, 361.3 MB / 425 952 | `B4E3364666AEA4F9` | 2247/973/23197 | 358 | 24 107 / 100.0% |
| 8.0.1.41 | `ver5` 8.0.01.41 | `BaseLoceng_eu.pak` | 32-bit, 364.1 MB / 429 952 | `90C6C84E3F429D45` | 2337/975/23219 | 369 | 24 444 / 100.0% |
| 9.0.0.48 | `ver5` 9.0.00.48 | `BaseLoceng_eu.pak` | 32-bit, 387.0 MB / 445 631 | `D437ABB424E1B037` | 2354/983/23302 | 370 | 25 652 / 100.0% |
| 9.0.1.89 | `ver5` 9.0.01.89 | `BaseLocfra.pak` | 32-bit, 371.4 MB / 453 643 | `381A876943E4F76D` | 1394/985/23332 | 162 | 26 482 / 100.0% |
| 10.0.0.40 | `ver5` 10.0.00.40.2 | `BaseLoceng_eu.pak` | 32-bit, 339.3 MB / 411 035 | `D864DAAF84FF613F` | 897/987/23359 | 162 | 20 754 / 100.0% |
| 11.0.0.12 | `ver5` 11.0.00.12.1 | `BaseLoceng_eu.pak` | 32-bit, 361.4 MB / 434 355 | `9826C85DC87CC68D` | 942/993/23667 | 167 | 21 880 / 100.0% |
| 15.0.3.23 | `ver5` 15.0.03.23 | `BaseLocrus_x64.pak` | 64-bit, 567.0 MB / 535 | `30DC552D6D16BA41E85192E4` | 675/1224/30791 | 165 | not scanned |
| 16.0.01.78.2 | `ver5` 16.0.01.78.2 | `BaseLocfra_x64.pak` | 64-bit, 604.9 MB / 543 | `30A13B367BA316D7417A3068` | 706/1276/31642 | 172 | not scanned |
| 17.0.1.85 | `ver5` 17.0.01.85 | `BaseLocall_x64.pak` | 64-bit, 673.0 MB / 519 | `CC022E5973040000C60FA437` | 719/1453/32953 | 176 | not scanned |
| 18.0.0.17 | `ver5` 18.0.00.17 | `BaseLocall.pak` | 64-bit, 692.0 MB / 0 | `070142AC7E0400008F3A5B83` | 720/1454/34024 | 180 | not scanned |
| 18.0.0.29 | `ver5` 18.0.00.30 | `BaseLocall.pak` | 64-bit, 693.9 MB / 0 | `C81D9EB87F0400000D24A798` | 728/1465/34148 | 180 | not scanned |
| cloudpirates1.1.4.11 | `ver5` 1.4.11 | `BaseLocrus.pak` | 32-bit, 60.3 MB / 38 189 | `DC1B2B50418B8AF7` "Cloud Pirates 1.1.4.11" | 80/58/931 | — | 1 489 / 96.6% |
| cloudpirates1.1.5.32 | `ver5` 1.5.32 | `BaseLoceng.pak` | 32-bit, 61.7 MB / 42 377 | `84670E415B98AC0E` "Cloud Pirates 1.5" | 94/171/2497 | — | 1 770 / 97.1% |
| cloudpirates1.1.7.7 | `ver5` 1.7.7 | `BaseLoceng.pak` | 32-bit, 62.6 MB / 42 827 | `B077EC9F77A40AA0` "Cloud Pirates 1.7.7" | 221/154/2263 | — | 1 772 / 98.1% |
| cloudpirates1.2.3.0 | `ver5` 0.T.1220058 | `BaseLoceng.pak` | 32-bit, 59.6 MB / 37 078 | `449B0554ADE8A1B6` "Cloud Pirates 1.2.3.0" | 91/51/962 | — | 1 408 / 96.5% |
| warp | `ver5` 11.0.00.37 | `BaseLocWarprus.pak` | 32-bit, 82.0 MB / 115 434 | `C03B7B092F31F705` | 174/1151/27796 | 1 | 5 808 / 100.0% |

Facts worth knowing from the table:

- `game.version` is not build-unique and may differ from the folder name: 3.0.00.39 reports
  `3.0.00.89`, 6.0.03.35 reports `6.0.03.55.2`, 18.0.0.29 reports `18.0.00.30`. Use the DB version id
  as the build fingerprint.
- The DB record layout is **32-bit through 11.0** (and in Warp and Cloud Pirates); 15.0 and later are
  64-bit. The flat 15.0 and 16.0 clients carry both an x86 and an x64 database; `adv` reads both
  since 0.1.161. The surveys behind this page were made before that, so the table shows the x64 one.
- `pack.bin` is in `Bin.pak` up to 2.0.01.10, then in `BaseLoc<lang>.pak` (3.0.00.39 keeps it in
  `System.0.pak`, 7.0.0.76 Revelation in `Bin.pak`), and in `BaseLocall*.pak` from 17.0.
- 32-bit clients have further small databases, one per map, next to `pack.bin`.
- 18.0 databases have no named resources (no name table).

## Sound by generation

| Generation | Container | Codecs | Notes |
|---|---|---|---|
| 1.0 | FSB4 (`.fsb`, `.bsb` = zlib-wrapped FSB4) | PCM 16-bit (`0x…1130`), MPEG (`0x…220`, `0x…2240` stereo) | `.bev` FMOD event projects (FEV1), see [fev1.md](fev1.md) |
| 1.1 | FSB4 + FEV1 | same | music MPEG streams carry a non-MPEG prefix of up to ~180 bytes before the first frame — the detector scans the first 256 bytes ([fsb4.md](fsb4.md)) |
| 2.0 | FSB4 | + **CELT 0.6.1** (`extradata 0x80000009`): `Chargen.bsb` (37 streams), `Interface.bsb` (90) | fixed-size packets, 8-byte FMOD header per packet; native decoder since 0.1.128 ([fsb4.md](fsb4.md)) |
| 3.0–5.0 | FSB4 | PCM/MPEG/CELT mix; archive counts jump at 4.0 (1491 arks) | hi-res re-voicing arrives with the hi-res paks |
| 7.0–11 | **FSB5** | Vorbis (codec 15), CELT (12, up to 6 ch), IMA ADPCM (7), PCM 16 (2) | [vorbis-fsb.md](vorbis-fsb.md) |
| 15–18 | FSB5 | same; bank counts ~2× (1453–1465 banks) | biggest banks of the series |
| SERVER 7.0 | FSB4/FSB5 mix | 48 523 streams — the largest sound base measured | server-side voice/emotes |

## Hi-res texture history

No hi-res overlays exist in 1.0–3.0. They appear in **4.0.2 (269 `*.HiRes.pak`)**, continue in 5.0
(261), and from 10/11 the naming changes to `X.HiRes.pak`. Notable exceptions:

- **7.0.0.73 EN ships without hi-res** — this is the whole reason its bind-coverage sits at 41.9%
  while every other 7.0+ build is at 100%: the geometry bindings point at `*.HiRes.pak` entries
  that are simply absent from this build.
- SERVER 7.0 uses `*.h.pak` (8 files) instead of `*.HiRes.pak`.
- Warp (a 11.0-derived spin-off) carries exactly one hi-res pak.

Session lookup order for hi-res: `{pak}.HiRes.pak/{inner}` then `{pak}.HiRes.pak` then the plain
pak (`crates/session/src/lib.rs` (`hi_sibling`)).

## Geometry families and model coverage

Three element layouts cover every readable build (details:
[model-binding.md](model-binding.md), [geometry-bin.md](geometry-bin.md)):

| Family | Builds | Element size | elements offset | diffuse at | CommonMaterialParams |
|---|---|---|---|---|---|
| Client11 | 1.0.04–1.1.x | 112 B | +180 | +56 | none (no params block) |
| Client30 | 2.0–4.0, 3.0 | 128 B | +180 | +84 | `parse_common_material_v11` (offsets +24…+60, incl. FX `effectMaskTexture` at +52) |
| Client50 | 5.0 | 128 B | **+172** (one 8-byte field dropped from the Geometry head) | +84 | same as Client30 |
| V7_0 | 7.0–11, warp, CP | 120 B | +228 (modelElements) | lod fields [16,12,8,4] | 7.0 layout |

Coverage facts (measured with 0.1.152; every build of the table now reads):

- 1.0.00.0 → 1.1.04.28: 99.5–99.9%. The earliest builds were opened by registering their version
  ids — their `Geometry` records match the Client11 offsets exactly (checked on the pointer-fix
  offsets of `Aidenus.(Geometry)`).
- 2.0.6.x read 9 995 geometries / 99.7%. They spent a while at "365 / 99.2%" because the 2.0
  version id was registered as Client11: under the 112-byte element size 9 630 of 9 995 records
  failed the element-array plausibility check. The reader now names the offending `bytes` and
  `elem` values in that error, which is what exposed the mis-registration.
- **3.0.0.39 opened with the Client30 family: 11 825 geometries / 99.8%**. 4.0.2.42: 14 754 / 99.8%.
- 7.0–11, warp: 100% (except 7.0.0.73 EN = 41.9%, missing hi-res paks, see above).
- 5.0.2.55 needed its own family: the 5.0 `Geometry` head drops one 8-byte field, so
  `modelElements` sits at +172 (the record's pointer fixes move 180/204/224 → 172/196/216);
  18 042 geometries / 99.8 %. 2.0.4.49, 3.0 DE and arabic opened by registering their version
  ids (they share the Client30 layouts).


## FX overlay (effect mask)

- Field: `CommonMaterialParams.effectMaskTexture` at byte offset **+52** of the C# record
  (incl. the 24-byte object header); parsed by `parse_common_material_v11`
  (`crates/core/src/material.rs`), carried as `ElementBinding.params.effect_mask`.
- Validated names: `hadaganfemalehairfx04…12` — FX textures resolve next to the diffuse via the
  same `texture_vpath` (incl. the hi-res sibling lookup).
- GLB export: FX goes to `emissiveTexture` with `emissiveFactor [1,1,1]`; UI switch "FX overlay"
  next to "hires" (0.1.128).
- 7.0+ uses the same concept via its own material layout (see [common-material.md](common-material.md)).

## Texture dressing (VisualItem / atlas system)

Confirmed on 1.1.04.28 and 2.0.6.65 (details and per-client coverage:
[model-binding.md](model-binding.md)):

- Boss/creature models dress through `Variations/<Name>_Default.(VisualItem).xdb`; a VisualItem
  may carry an inheritance pointer to the base item; per body part a `TextureComponents` entry
  (52-byte record, texture db_id at +12).
- PCs use body-part meshes + 9 part atlases (`LegUpper`, `TorsoLower`, `Hand`, `ArmLower`, `Foot`,
  `TorsoUpper`, `ArmUpper`, `LegLower`, `Face`), naming
  `<Class>_<Q><Set>_<PART>_<M|F>_<D|U>.(Texture).xdb`.
- Creatures use whole-body textures; this is why the Aidenus / AstralCtulhu sample sets were chosen
  (boss chains) — see the sample inventory below.
- DB object fields must be resolved **by FIX TAG through the metadata struct table (chunk 2)**, not
  by fixed offsets: 1.1 and 7.0 records share offsets but individual items keep fields at different
  places. `adv dump-record <pack.bin> <name> [--bytes N]` prints fixes with data-relative offsets.

## Sample sets for regression testing

`adv-output/run-clients-2026-12/samples/<build>/` — 37 build folders (~2.9 GB), identical
methodology per build:

- `entity/Aidenus*`, `entity/AstralCtulhu*`, `entity/ArchdemonMage*` — full entity chains (model,
  textures incl. hi-res sibling, FX, animations) for the three recurring bosses;
- `Placeholder*` — the placeholder pak (bounds/UV/skeleton reference that exists in every build);
- `music/`, `sfx/` — one music bank and one SFX bank (FSB4 or FSB5 per generation);
- `samples.log` — what was copied and from where.

Campaign root also keeps per-build logs (`*.log`, `*.audio.txt`, `*.census.txt`, `*.db.txt`,
`*.bind-coverage.txt`, `*.geom.txt`, `*.tex.txt`) and the scripts
(`scripts/run-all.sh` — 4 workers, `run-build.sh`, `collect-all.sh`, `topup-coverage.sh`,
`report.sh`, `probe-entity.sh`).

## DB version ids seen

| Version id | Layout | Found in (surveyed folders) | pack.bin in | Name `adv` gives it |
|---|---|---|---|---|
| `24205A780B458ABD` | 32-bit | 1.0.00.0 | `Bin.pak` | Allods Online 1.0.00 |
| `C44EFE15657AACC3` | 32-bit | 1.0.2.8 | `Bin.pak` | Allods Online 1.0.02 |
| `B034DC96B621D943` | 32-bit | 1.0.03.19, 1.0.03.26.2 | `Bin.pak` | Allods Online 1.0.03 |
| `049273DAC63E9749` | 32-bit | 1.0.04.22 | `Bin.pak` | Allods Online 1.0.04.22 |
| `30495B4826816AA1` | 32-bit | 1.0.05.41 | `Bin.pak` | — |
| `B816533474A26B8B` | 32-bit | 1.0.06.36 | `Bin.pak` | — |
| `74332D63CD4AF27D` | 32-bit | 1.1.00.3 | `Bin.pak` | Allods Online 1.1.00 |
| `2419FD3C1B6C738A` | 32-bit | 1.1.00.41 | `Bin.pak` | Allods Online 1.1.00.41 |
| `5847DB469364493C` | 32-bit | 1.1.02.0 | `Bin.pak` | Allods Online 1.1.02.0 |
| `386140C62DB5CE23` | 32-bit | 1.1.04.28 | `Bin.pak` | Allods Online 1.1.04.28 |
| `E005F56EDD44F87A` | 32-bit | 2.0.01.10 | `Bin.pak` | — |
| `30FBAB7BFB87798C` | 32-bit | 2.0.4.49 | `BaseLoc*.pak` | Allods Online 2.0.04 |
| `9CB2D0F2D5BE0A54` | 32-bit | 2.0.06.42, 2.0.6.65 | `BaseLoc*.pak` | Allods Online 2.0 |
| `2060B40B8CBE5B8D` | 32-bit | 3.0.00.39, 3.0.00.89 | `BaseLoc*.pak`, `System.0.pak` | Allods Online 3.0 |
| `945D9BAEBFC555E6` | 32-bit | 3.0.2.33 | `BaseLoc*.pak` | Allods Online 3.0.02 |
| `142C33C48A1D1EB6` | 32-bit | 3.0.05.36 | `BaseLoc*.pak` | Allods Online 3.0.05 |
| `641AD1D48E1FD7EC` | 32-bit | 4.0.02.42 | `BaseLoc*.pak` | Allods Online 4.0.02 |
| `6093DA9A3AD3AF36` | 32-bit | 5.0.02.55 | `BaseLoc*.pak` | Allods Online 5.0.02 |
| `2C833A62AD7971C9` | 32-bit | 6.0.03.35 | `BaseLoc*.pak` | — |
| `7025BD5027724A6D` | 32-bit | 7.0.0.73, 7.0.0.76 | `BaseLoc*.pak`, `Bin.pak` | Allods Online 7.0.00 |
| `B4E3364666AEA4F9` | 32-bit | 8.0.0.61 | `BaseLoc*.pak` | — |
| `90C6C84E3F429D45` | 32-bit | 8.0.1.41 | `BaseLoc*.pak` | — |
| `D437ABB424E1B037` | 32-bit | 9.0.0.48 | `BaseLoc*.pak` | — |
| `381A876943E4F76D` | 32-bit | 9.0.1.89 | `BaseLoc*.pak` | — |
| `D864DAAF84FF613F` | 32-bit | 10.0.0.40 | `BaseLoc*.pak` | — |
| `9826C85DC87CC68D` | 32-bit | 11.0.0.12 | `BaseLoc*.pak` | — |
| `30DC552D6D16BA41E85192E4` | 64-bit | 15.0.3.23 | `BaseLoc*_x64.pak` | — |
| `30A13B367BA316D7417A3068` | 64-bit | 16.0.01.78.2 | `BaseLoc*_x64.pak` | — |
| `CC022E5973040000C60FA437` | 64-bit | 17.0.1.85 | `BaseLocall_x64.pak` | — |
| `070142AC7E0400008F3A5B83` | 64-bit | 18.0.0.17 | `BaseLocall.pak` | — |
| `C81D9EB87F0400000D24A798` | 64-bit | 18.0.0.29 | `BaseLocall.pak` | — |
| `DC1B2B50418B8AF7` | 32-bit | cloudpirates1.1.4.11 | `BaseLoc*.pak` | Cloud Pirates 1.1.4.11 |
| `84670E415B98AC0E` | 32-bit | cloudpirates1.1.5.32 | `BaseLoc*.pak` | Cloud Pirates 1.5 |
| `B077EC9F77A40AA0` | 32-bit | cloudpirates1.1.7.7 | `BaseLoc*.pak` | Cloud Pirates 1.7.7 |
| `449B0554ADE8A1B6` | 32-bit | cloudpirates1.2.3.0 | `BaseLoc*.pak` | Cloud Pirates 1.2.3.0 |
| `C03B7B092F31F705` | 32-bit | warp | `BaseLoc*.pak` | — |

A dash in the last column means `adv` has no name for the id. Ids are registered in
`crates/core/src/version.rs`; an unknown id still parses, but the id picks the record family.

## Content of each client

Files on disk and entries inside archives, counted by `adv census` (`Mods`, `Cache`, `Logs` left out).

| Client | Textures | Hi-res textures | Models | Animations | Banks .bsb / .fsb | .bev | Video |
|---|---|---|---|---|---|---|---|
| 1.0.00.0 | 15572 | 0 | 3722 | 5190 | 187 / 5 | 13 | 0 |
| 1.0.2.8 | 16335 | 0 | 3823 | 5587 | 209 / 7 | 14 | 0 |
| 1.0.03.19 | 16457 | 0 | 3875 | 5722 | 213 / 7 | 14 | 0 |
| 1.0.03.26.2 | 16462 | 0 | 3875 | 5722 | 187 / 7 | 14 | 0 |
| 1.0.04.22 | 17123 | 0 | 4018 | 5991 | 187 / 7 | 14 | 0 |
| 1.0.05.41 | 18652 | 0 | 4282 | 6393 | 224 / 7 | 14 | 0 |
| 1.0.06.36 | 20840 | 0 | 4642 | 6846 | 225 / 7 | 14 | 0 |
| 1.1.00.3 | 23503 | 0 | 5031 | 7353 | 235 / 8 | 14 | 0 |
| 1.1.00.41 | 23508 | 0 | 5032 | 7386 | 230 / 8 | 14 | 0 |
| 1.1.02.0 | 26419 | 0 | 5654 | 8158 | 230 / 8 | 13 | 0 |
| 1.1.04.28 | 30810 | 0 | 6588 | 9538 | 257 / 11 | 13 | 0 |
| 2.0.01.10 | 34887 | 0 | 7691 | 11358 | 264 / 13 | 13 | 0 |
| 2.0.4.49 | 38701 | 0 | 9453 | 13459 | 304 / 14 | 14 | 0 |
| 2.0.06.42 | 41225 | 0 | 10176 | 16552 | 295 / 15 | 15 | 0 |
| 2.0.6.65 | 41225 | 0 | 10176 | 16552 | 295 / 15 | 15 | 0 |
| 3.0.00.39 | 43953 | 0 | 12065 | 19276 | 352 / 9 | 13 | 0 |
| 3.0.00.89 | 44154 | 0 | 12085 | 19275 | 356 / 9 | 13 | 0 |
| 3.0.2.33 | 46580 | 0 | 12645 | 20434 | 422 / 10 | 14 | 0 |
| 3.0.05.36 | 48542 | 0 | 13530 | 21779 | 421 / 16 | 19 | 0 |
| 4.0.02.42 | 52494 | 47971 | 14828 | 28477 | 525 / 24 | 20 | 0 |
| 5.0.02.55 | 61474 | 54451 | 18040 | 37415 | 748 / 24 | 49 | 0 |
| 6.0.03.35 | 65890 | 60527 | 20324 | 43106 | 848 / 24 | 42 | 0 |
| 7.0.0.73 | 19673 | 9036 | 5240 | 28178 | 388 / 8 | 42 | 0 |
| 7.0.0.76 | 67827 | 61911 | 21260 | 43922 | 873 / 26 | 42 | 0 |
| 8.0.0.61 | 72920 | 66414 | 23204 | 50703 | 963 / 10 | 48 | 4 |
| 8.0.1.41 | 72237 | 65600 | 23531 | 51202 | 965 / 10 | 48 | 12 |
| 9.0.0.48 | 69968 | 63244 | 24365 | 50837 | 973 / 10 | 48 | 26 |
| 9.0.1.89 | 68781 | 62403 | 23515 | 50462 | 975 / 10 | 48 | 26 |
| 10.0.0.40 | 69812 | 62364 | 23522 | 51272 | 977 / 10 | 48 | 28 |
| 11.0.0.12 | 72334 | 64122 | 24995 | 52534 | 983 / 10 | 48 | 29 |
| 15.0.3.23 | 80525 | 70488 | 31853 | 58952 | 1197 / 27 | 63 | 40 |
| 16.0.01.78.2 | 83009 | 72675 | 34221 | 60306 | 1241 / 35 | 63 | 44 |
| 17.0.1.85 | 85627 | 76087 | 37614 | 62741 | 1398 / 54 | 63 | 46 |
| 18.0.0.17 | 86939 | 77171 | 38283 | 63502 | 1407 / 47 | 64 | 34 |
| 18.0.0.29 | 86957 | 77197 | 38348 | 63575 | 1417 / 47 | 64 | 34 |
| cloudpirates1.1.4.11 | 3404 | 3258 | 1667 | 688 | 54 / 4 | 6 | 1 |
| cloudpirates1.1.5.32 | 4887 | 4718 | 1977 | 723 | 167 / 4 | 12 | 6 |
| cloudpirates1.1.7.7 | 5149 | 4979 | 1978 | 724 | 150 / 4 | 11 | 6 |
| cloudpirates1.2.3.0 | 3248 | 3098 | 1589 | 651 | 47 / 4 | 7 | 0 |
| warp | 22471 | 21807 | 6822 | 44144 | 1141 / 10 | 68 | 6 |

## Version files

`game.version` lists the files of the client; `client.version` was found in 5.0 only. `Version.pak`
(from 4.0) states the pak and file counts of the **full** client: 7.0.0.73 has 123 paks on disk and its
`Version.pak` says 1917. In 7.0.0.76 the file is present but these numbers were not read from it.

| Client | game.version manifest files | client.version files / paks | Version.pak: GameCenter / paks / files |
|---|---|---|---|
| 1.0.00.0 | 170 | — | — |
| 1.0.2.8 | 160 | — | — |
| 1.0.03.19 | 162 | — | — |
| 1.0.03.26.2 | 162 | — | — |
| 1.0.04.22 | 167 | — | — |
| 1.0.05.41 | 172 | — | — |
| 1.0.06.36 | 174 | — | — |
| 1.1.00.3 | 233 | — | — |
| 1.1.00.41 | 232 | — | — |
| 1.1.02.0 | 237 | — | — |
| 1.1.04.28 | 295 | — | — |
| 2.0.01.10 | 307 | — | — |
| 2.0.4.49 | 318 | — | — |
| 2.0.06.42 | 327 | — | — |
| 2.0.6.65 | 327 | — | — |
| 3.0.00.39 | 347 | — | — |
| 3.0.00.89 | 347 | — | — |
| 3.0.2.33 | 366 | — | — |
| 3.0.05.36 | 377 | — | — |
| 4.0.02.42 | 1610 | — | 789 / 1486 / 175691 |
| 5.0.02.55 | 1727 | 1735 / 1611 | 505 / 1607 / 208610 |
| 6.0.03.35 | 2037 | — | 505 / 1920 / 235838 |
| 7.0.0.73 | 2039 | — | 505 / 1917 / 243003 |
| 7.0.0.76 | 2039 | — | — / — / — |
| 8.0.0.61 | 2356 | — | 505 / 2245 / 266586 |
| 8.0.1.41 | 2446 | — | 505 / 2335 / 266984 |
| 9.0.0.48 | 2461 | — | 505 / 2352 / 263788 |
| 9.0.1.89 | 1487 | — | 506 / 1376 / 259022 |
| 10.0.0.40 | 1004 | — | 505 / 894 / 265540 |
| 11.0.0.12 | 1046 | — | 505 / 935 / 278206 |
| 15.0.3.23 | 851 | — | 359 / 673 / 316752 |
| 16.0.01.78.2 | 871 | — | 506 / 693 / 355158 |
| 17.0.1.85 | 889 | — | 359 / 711 / 366381 |
| 18.0.0.17 | 894 | — | 359 / 719 / 371681 |
| 18.0.0.29 | 895 | — | 359 / 720 / 372392 |
| cloudpirates1.1.4.11 | 125 | — | 0.1000123 / 91 / 21393 |
| cloudpirates1.1.5.32 | 137 | — | 13.2000028 / 93 / 25505 |
| cloudpirates1.1.7.7 | 266 | — | 13.2000028 / 222 / 26119 |
| cloudpirates1.2.3.0 | 136 | — | 10085 / 92 / 20619 |
| warp | 1291 | — | — |

## Open questions

1. **V2 bindings (15.0+)** — no element/binding reader for the 64-bit databases yet, so 15–18
   have no coverage numbers.
2. **Builds with a guessed family** — the ids of 1.0.05.41 and 1.0.06.36 (read as 1.1),
   2.0.01.10 (as 2.0) and 6.0.03.35 (as 5.0) are registered, but `adv bind-coverage` has not
   been run on them since; the coverage column above is from before.
3. **15.0 / 16.0** — `adv db textures` finds no texture records in the x64 database, and the x86
   Texture layout is not verified.
4. **VisualItem tag→field map** — the DB metadata struct table (chunk 2) should give the
   field names behind the fix tags; EditorTools C# structs are the reference.

## Reproducing

One client at a time; the script writes `Downloads/BUILDS/survey-<name>/report.md`:

```powershell
cargo build --release -p adv-cli
.\scripts\local\survey-client.ps1 -Client "<client folder>" -Name <build>
```

Reports hold paths of the local machine and are not committed.
