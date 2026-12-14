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
  2026-12-13 on the round trip, server paks of client 3.0). In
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
