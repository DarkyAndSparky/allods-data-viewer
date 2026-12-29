# Client versions knowledge base

Per-version reference for future developers: what every known client build contains, where its
database, sound, textures and models live, and what the viewer can read in each. Data source: the
full campaign over `Downloads/allodsclients` (19 folders, 35 builds); scripts and
raw reports in `adv-output/run-clients-2026-12/` (see "Reproducing" at the bottom). Format details
live in the sibling notes; this page is the version map.

Reading the master table:

- **game.version** — text from `Profiles/game.version` (or `client.version` for 5.0), layout tag
  (`ver3` = 1.0, `ver4` = 1.1, `ver5` = 2.0 and everything later). Details:
  [game-version.md](game-version.md).
- **pack.bin in** — which pak of `data/Packs` holds the resource database (`Bin/pack.bin`);
  the session resolves this automatically.
- **DB** — inflated size / named resources of that `pack.bin` (`adv db info`).
- **Sound** — FSB archives / banks / streams found by `adv audio scan` over the whole client.
- **Hi-res** — count of `*.HiRes.pak` sidecar paks in `data/Packs` (0 = the build ships none).
- **Coverage** — model texture-binding coverage (`adv bind-coverage`) **with 0.1.128** (the
  Client30 element family fix); values are geometries resolved / % textures resolved. The raw
  per-build reports predate the fix and show 0 for 3.0/4.0.

## Master inventory

| Build | game.version | pack.bin in | DB (inflated / resources) | DB version id | Sound ark/bank/stream | Hi-res | Coverage |
|---|---|---|---|---|---|---|---|
| 1.0.00.0 | `ver3` 1.0.00.0 | `Bin.pak` | 32-bit, 76.9 MB / 110 662 | `24205A780B458ABD` "Allods Online 1.0.00" | 144/192/8882 | — | 3 867 / 99.8% |
| 1.0.02.8 | `ver3` 1.0.02.8 | `Bin.pak` | 78.7 MB / 113 509 | `C44EFE15657AACC3` "Allods Online 1.0.02" | 130/216/10545 | — | 3 967 / 99.8% |
| 1.0.03.19 | `ver3` 1.0.03.19 | `Bin.pak` | 80.1 MB / 114 988 | `B034DC96B621D943` "Allods Online 1.0.03" | 132/220/10743 | — | 4 020 / 99.8% |
| 1.0.03.26.2 | `ver3` 1.0.03.26.2 | `Bin.pak` | 80.1 MB / 114 988 | `B034DC96B621D943` (same as 1.0.03.19) | 132/194/9350 | — | 4 020 / 99.8% |
| 1.0.04.22 | `ver3` 1.0.04.22 | `Bin.pak` | 84.0 MB / 120 286 | `049273DAC63E9749` (registered) | 137/194/6718 | — | 4 163 / 99.8% |
| 1.1.00.3 | `ver4` 1.1.00.3 | `Bin.pak` | 104.5 MB / 149 533 | `74332D63CD4AF27D` "Allods Online 1.1.00" | 146/243/8862 | — | 5 185 / 99.8% |
| 1.1.00.41 | `ver4` 1.1.00.41 | `Bin.pak` | 104.6 MB / 149 706 | `2419FD3C1B6C738A` | 145/238/8913 | — | 5 186 / 99.8% |
| 1.1.02.0 | `ver4` 1.1.02.0 | `Bin.pak` | 109.0 MB / 155 965 | known | 160/238/7539 | — | 5 809 / 99.5% |
| 1.1.04.28 | `ver4` 1.1.04.28 | `Bin.pak` | 118.8 MB / 173 075 | `386140C62DB5CE23` (registered) | 208/268/7156 | — | 6 768 / 99.9% |
| 2.0.4.49 EN | `ver5` 2.0.04.49 | `BaseLoceng.pak` | n/m | `30FBAB7BFB87798C` | 225/318/8601 | — | 9 265 / 99.7% |
| 2.0.6.42 EN | `ver5` 2.0.06.42 | `BaseLoceng.pak` | n/m | `9CB2D0F2D5BE0A54` "Allods Online 2.0" | 232/310/8766 | — | 9 995 / 99.7% |
| 2.0.6.65 EN | `ver5` 2.0.06.65.1v6 | `BaseLoceng.pak` | n/m | `9CB2D0F2D5BE0A54` | 232/310/8766 | — | 9 995 / 99.7% |
| 3.0.0.39 | `ver5` 3.0.00.89 (!) | `System.0.pak` | n/m | `2060B40B8CBE5B8D` "Allods Online 3.0" | 52/361/9769 | — | 11 825 / 99.8% |
| 3.0.00.89 arabic | `ver5` 3.0.00.89 | `BaseLocae.pak` | n/m | `2060B40B8CBE5B8D` | 237/365/9858 | — | 11 844 / 98.0% |
| 3.0.2.33 DE | `ver5` 3.0.02.33 | `BaseLocger.pak` | n/m | `945D9BAEBFC555E6` "Allods Online 3.0.02" | 256/432/12910 | — | 12 454 / 99.8% |
| 3.0.5.36 DE | `ver5` 3.0.05.36 | `BaseLocger.pak` | n/m | `142C33C48A1D1EB6` "Allods Online 3.0.05" | 266/437/10949 | — | 13 349 / 99.8% |
| 4.0.2.42 | `ver5` 4.0.02.42 | `BaseLoceng.pak` | n/m | `641AD1D48E1FD7EC` "Allods Online 4.0.02" | 1491/549/13256 | 269 | 14 754 / 99.8% |
| 5.0.2.55 | `ver5` 5.0.02.55.4 (+`client.version`) | `BaseLoceng_eu.pak` | n/m | `6093DA9A3AD3AF36` "Allods Online 5.0.02" (registered) | 1612/772/20393 | 261 | 18 042 / 99.8% |
| 7.0.0.73 EN | `ver5` 7.0.00.73 | `BaseLoc*.pak` | n/m | n/m | 125/396/11271 | **0** | 22 161 / 41.9% |
| 7.0.0.76 Revelation | `ver5` 7.0.00.76 | `BaseLoc*.pak` | 32-bit, 322.5 MB / 397 765 | `7025BD5027724A6D` "Allods Online 7.0.00" | 1970/899/21844 | 305 | 22 178 / 100% |
| SERVER 7.0 | `ver5` 7.0.00.00 | server layout | n/m | n/m | 313/1912/48523 | 8 `*.h.pak` | 25 461 / 100% |
| 8.0.0.61 | `ver5` 8.0.00.61 | `BaseLoc*.pak` | n/m | n/m | 2247/973/23197 | 358 | 24 107 / 100% |
| 9.0.0.48 | `ver5` 9.0.00.48 | `BaseLoc*.pak` | n/m | n/m | 2354/983/23302 | 370 | 25 652 / 100% |
| 9.0.01.89 FR | `ver5` 9.0.01.89 | `BaseLoc*.pak` | 32-bit, 371.4 MB / 453 643 | `381A876943E4F76D` unknown | 1394/985/23332 | 162 | 26 482 / 100% |
| 10.0.0.40 EN | `ver5` 10.0.00.40.2B | `BaseLoceng_eu.pak` | n/m | `D864DAAF84FF613F` unknown | 897/987/23359 | 162 | 20 754 / 100% |
| 11.0.12 EN | `ver5` 11.0.00.12.1 | `BaseLoceng_eu.pak` | n/m | n/m | 942/993/23667 | 167 | 21 880 / 100% |
| Warp (19-02-2020) | `ver5` 11.0.00.37 | n/m | n/m | n/m | 174/1151/27796 | 1 | 5 808 / 100% |
| Cloud Pirates 1.1.4.11 | n/m | `BaseLoc*.pak` | n/m | `DC1B2B50418B8AF7` Cloud Pirates | n/m | — | 0 |
| Cloud Pirates 1.1.5.32 | `ver5` 1.5.32 | `BaseLoc*.pak` | n/m | n/m | 94/171/2497 | — | 0 |
| Cloud Pirates 1.1.7.7 | `ver5` 1.7.7 | `BaseLoc*.pak` | n/m | n/m | 221/154/2263 | — | 0 |
| Пираты Штурм небес ПТС 1.2.3.0 | `ver5` 0.T.1220058 | `BaseLoc*.pak` | n/m | n/m | 91/51/962 | — | 0 |
| 15.0.3.23 | flat layout, no `data/Packs` scan | `BaseLocall.pak` | 64-bit V2 (see bin-db.md) | n/m | n/m | n/m | not scanned |
| 16.0.01.78.2 FR | flat layout | `BaseLoc*.pak` | 64-bit V2 | n/m | n/m | n/m | not scanned |
| 17.0.1.85 | `ver5` 17.0.01.85 | `BaseLocall.pak` | 64-bit V2 (pack.bin 75.8 MB, version word 1139) | n/m | 719/1453/32953 | 176 | not scanned |
| 18.0.0.17 | `ver5` 18.0.00.17 | `BaseLocall.pak` | 64-bit V2 | n/m | 720/1454/34024 | 180 | not scanned |
| 18.0.0.29 | `ver5` 18.0.00.30 (!) | `BaseLocall.pak` | 64-bit V2, pack.bin 78 MB, version word 1147 | n/m | 728/1465/34148 | 180 | not scanned |

`n/m` = not measured in the per-build reports (their `Bin.pak`-first heuristic only
captured 1.0–1.1; run `adv db find <data/Packs>` + `adv db info` on the located `pack.bin` to fill
a cell). Version-id → client-name mapping comes from the inflated `pack.bin` header (see
[bin-db.md](bin-db.md)).

Facts worth knowing from the table:

- `game.version` is not build-unique: 3.0.0.39 and 3.0.00.89 arabic both report `3.0.00.89`, and
  the 18.0.0.29 folder ships `18.0.00.30`. Do not use it as a build fingerprint; use the DB
  version id instead.
- The DB record layout stays **32-bit through at least 9.0**; only 15.0+ switched to the 64-bit
  `V2` reader (`db.rs`).
- `pack.bin` location moved twice: `Bin.pak` (1.0–1.1) → localization paks `BaseLoc<lang>.pak`
  (2.0+, except 3.0.0.39 which keeps it in `System.0.pak`) → `BaseLocall.pak` (15.0+).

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

| Version id | Client (self-reported) | Build |
|---|---|---|
| `049273DAC63E9749` | Allods Online 1.0.04.22 | 1.0.04.22 |
| `2419FD3C1B6C738A` | Allods Online 1.1.00.41 | 1.1.00.41 |
| `386140C62DB5CE23` | Allods Online 1.1.04.28 | 1.1.04.28 |
| `30FBAB7BFB87798C` | Allods Online 2.0.04 | 2.0.4.49 |
| `9CB2D0F2D5BE0A54` | Allods Online 2.0 | 2.0.6.42 / 2.0.6.65 |
| `2060B40B8CBE5B8D` | Allods Online 3.0 | 3.0.0.39 |
| `945D9BAEBFC555E6` | Allods Online 3.0.02 | 3.0.2.33 DE |
| `142C33C48A1D1EB6` | Allods Online 3.0.05 | 3.0.5.36 DE |
| `24205A780B458ABD` | Allods Online 1.0.00 | 1.0.00.0 |
| `C44EFE15657AACC3` | Allods Online 1.0.02 | 1.0.02.8 |
| `B034DC96B621D943` | Allods Online 1.0.03 | 1.0.03.19 / 1.0.03.26.2 |
| `74332D63CD4AF27D` | Allods Online 1.1.00 | 1.1.00.3 |
| `641AD1D48E1FD7EC` | Allods Online 4.0.02 | 4.0.2.42 |
| `6093DA9A3AD3AF36` | Allods Online 5.0.02 | 5.0.2.55 |
| `7025BD5027724A6D` | Allods Online 7.0.00 | 7.0.0.76 Revelation |
| `381A876943E4F76D` | unknown client | 9.0.01.89 FR |
| `D864DAAF84FF613F` | unknown client | 10.0.0.40 EN |

Registered in `crates/core/src/version.rs`: 1.0.00, 1.0.02, 1.0.03, 1.0.04.22, 1.1.00, 1.1.04.28, 2.0, 2.0.04, 3.0.02, 3.0.05, 5.0.02. The rest
fall back to family rules; unknown ids still parse — the id only picks the family.

## Open questions

1. **V2 bindings (15.0+)** — no element/binding reader for the 64-bit databases yet, so 15–18
   have no coverage numbers.
2. **VisualItem tag→field map** — the DB metadata struct table (chunk 2) should give the
   field names behind the fix tags; EditorTools C# structs are the reference.
3. **15.0/16.0 flat clients** — audio/DB/coverage never scanned (no `data/Packs` in the campaign
   script at the time); they parse via the 64-bit V2 reader.

## Reproducing

```sh
R=adv-output/run-clients-2026-12
sh $R/scripts/run-all.sh          # full pass, 4 workers, one client folder at a time
sh $R/scripts/collect-all.sh      # refresh samples/
adv audio scan <client-dir>       # ark/bank/stream census
adv db find <client>/data/Packs   # where is pack.bin
adv db info <pack.bin>            # layout, inflated size, resources, version id
adv bind-coverage <client-dir>    # geometry/texture coverage
adv dump-record <pack.bin> <substr> [--bytes N]
```
