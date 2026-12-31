# `.pak` archives

**Status: verified** for the container (WinRAR and `unzip` open every sample).

## Container

- A `.pak` file is a standard ZIP archive.
- The client keeps archives in `data/Packs/` (and in some versions `data_warp/Packs/`).
  Entries of all of them form one virtual file system. Paths inside use `/`.
- Entries can be **stored** (method 0) or **deflated** (method 8). Both occur: the
  video archive stores `.ogv` files uncompressed, some text archives are deflated.
  Every entry carries a CRC32.
- **The central directory can hold more entries than the end record announces** (seen
  on the round trip, server paks of client 3.0). In
  `Allods-Online-3.0-Server/game/data/Packs/Langs/rus.pak` (and `TextRus.Server.pak`,
  40 434 entries each) the central directory region holds **105 970** entries, all of
  them valid (local header, name, CRC32 and compressed size agree); the end record
  announces 40 434 but its directory size covers the whole region, and there is no
  zip64 record. The first 40 434 names are the client-visible set (Items, Characters,
  Interface, ...), the other 65 536 are disjoint server names (World, Mechanics, Maps,
  ...). A reader that follows the end record (as `adv` does, like standard zip tools)
  sees 40 434; whether the game reads all of them is not known. Consequence for the
  round trip: `pack` reproduces the announced entries byte for byte and drops the
  unannounced directory tail, so the rebuilt file differs only there, and no entry
  content differs (`adv verify-roundtrip` reports "the difference is in fields pack
  writes anew").

## Entry data

- After the ZIP layer is decoded, the data may be wrapped in one more layer: a
  **zlib** stream. The localization archives are an example: the single entry of a
  text pak (`Bin/pack.loc`) is a zlib stream, even when the ZIP layer is deflated too
  (so it is compressed twice).
- Such an entry starts with `0x78` followed by `0x01`, `0x5E`, `0x9C` or `0xDA`.
- An entry that does not start with one of these pairs is plain data.
- An entry that starts like zlib but fails to inflate should be treated as plain data.
- **A stored entry can carry the CRC of the inflated content instead of the CRC of the
  stored bytes** (seen on the round trip). The map paks of client 4.0.2
  (`Maps/*.Client.pak`, `*.HiRes.pak`: SplatMap, lightmap, terrainDump and friends)
  are written as method 0 with both directory sizes set to the compressed size, but the
  payload is a zlib stream and the CRC32 (local header and central directory alike)
  matches the data **after** the zlib layer is removed. Example
  (`2ndCircle_040_044_4_4.Client.pak`, `0_6_SplatMap_0.(Texture).bin`): 13 848 stored
  bytes, CRC `d4b781f7`, which is the CRC of the 131 080 inflated bytes. Standard zip
  tools (and Python `zipfile`) report such an entry as a CRC error; the
  reader falls back to the inflated bytes and accepts the entry when their CRC agrees
  (`adv-core::pak::read`). Every entry of those paks follows this rule, so a whole-pak
  check of the affected paks is clean again.

## Bounded streaming and extraction

- `PakArchive::read_to` streams the ZIP entry through a temporary disk spool; it does not allocate a `Vec` proportional to the entry size. The spool is removed automatically when the operation ends.
- `Layer::Decoded` validates a candidate inner zlib stream in a bounded first pass, then streams its decoded bytes in a second pass. If a candidate stream is malformed, the original ZIP-layer bytes are returned as plain data, matching `read` semantics.
- The legacy stored-zlib CRC exception is preserved: raw bytes are spooled through the raw ZIP reader, the inner zlib stream is validated against the directory CRC, and only then are raw or decoded bytes emitted.
- The ZIP-layer size is bounded by `max_entry_size`; inner zlib output is bounded by `max_inflated_size`. The inner expansion ratio is also checked against `max_ratio` for outputs above `ratio_floor`. This closes the second-layer compression-ratio gap.
- `extract_entry` writes through `read_to` into an exclusively-created temporary sibling file and renames it after successful validation. The temporary name includes a process ID and monotonic sequence and is created with `create_new`; concurrent extractions cannot reuse a predictable `.adv-part` path.
- Packing checks cancellation while copying archive spans and between 64 KiB input chunks when recompressing replacements. The output is first built in a unique sibling temporary file and published with an atomic create-new hard link; cancellation or failure removes the temporary output and never leaves a partial final archive.

## Samples seen

| Archive | Entries |
|---|---|
| text pak, old client | `Bin/pack.loc` |
| text pak, new client | `Bin/pack.rus.loc`, `Bin/pack.eng_eu.loc` |
| video pak | `.ogv` files in folders per event |
| server lang pak, client 3.0 (`Langs/rus.pak`, `TextRus.Server.pak`) | 105 970 directory entries, of which the end record announces 40 434 (see above) |

## Open questions

- Encrypted or otherwise compressed entries.
- Duplicate paths across archives and which one wins.
