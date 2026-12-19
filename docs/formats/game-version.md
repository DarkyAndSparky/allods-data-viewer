# `Profiles/game.version`

Status: `ver5` **verified** on four real files (18.0.00.05, 11.0.00.12.1, two Warp 11.0.00.37 files); `ver4` (client 1.1) **draft** on two real files (`1.1.00.41`, `1.1.02.0`); `ver3` (client 1.0) **verified** on one file (`1.0.02.8`); the parser reads each to its last byte.

## The three layouts side by side

| | `ver3` (client 1.0) | `ver4` (client 1.1) | `ver5` (clients 11 and later) |
|---|---|---|---|
| tag at offset | 12 (after three numbers) | 4 | 4 |
| manifest | plain, directly after the version text, no directory count | zlib stream (`78 DA`) after one number, starts with the directory count | the same as `ver4` |
| checksum per file | 4 bytes | 4 bytes | two 16 byte values |
| sample versions | `1.0.02.8` | `1.1.00.41`, `1.1.02.0` | `11.0.00.12.1`, `18.0.00.05` |

The checksum width is chosen by the tag (`ver4` and `ver3` four bytes, anything else 32). A `game.version` of an unknown layout, or a damaged one (for example a copy saved through a text editor, which replaces bytes with U+FFFD), shows only its version line and a notice, never raw bytes. `adv version-diff A B` compares the file lists of two such files.

| Offset | Size | Meaning |
|---|---|---|
| 0 | 4 | number, unknown (about the size of the rest) |
| 4 | 4 | tag `ver5` |
| 8 | 4 | little-endian length `n` of the version text |
| 12 | `n` | UTF-8 version text, for example `18.0.00.05` |
| 12+n | 4 | number, unknown (close to the zlib stream size but not exact) |
| 16+n | rest | zlib stream (starts `78 DA`) with the install manifest |

Manifest (after inflating, all numbers little endian):

1. `u32` directory count.
2. For each directory: `u32` record size (unknown use), text (`u32` length + bytes) path such as `/bin/`, `u32` file count.
3. For each file: text name, `u32` size, 32 bytes (two 16 byte values, probably checksums), 1 byte flag.

The manifest lists the files a launcher installs (`/bin/`, `/Profiles/`, `/data/Mods/...`), not the paks. 

Implementation: `adv_core::gamever`. The Cloud Pirates sample folders had no `game.version`.

## `ver4` (client 1.1)

Status: `draft` (two real files, versions `1.1.00.41` and `1.1.02.0`; the manifest was read to its last byte in both). The header and the zlib stream are as in `ver5`; the only difference found is the file record: **4 bytes** of checksum (not two 16 byte values) before the flag byte. Implementation: `adv_core::gamever::parse` picks the width by the tag.

## `ver3` (client 1.0)

The same manifest, without compression, and a different header (5 405 byte sample file, version `1.0.02.8`):

| Offset | Size | Meaning |
|---|---|---|
| 0 | 4 | number (the file size minus 12 in the sample) |
| 4 | 4 | number, unknown (it is neither the CRC32 nor the Adler-32 of bytes 8 to the end) |
| 8 | 4 | number, unknown (`5` in the sample, which has 4 directories) |
| 12 | 4 | tag `ver3` |
| 16 | 4 + `n` | length and text of the version |
| 20+`n` | rest | directory records up to the end of the file, no directory count |

Directory record: `u32` record size (counts its own 4 bytes, here), path text, `u32` file count, files. File: name text, `u32` size, **4 bytes** (probably CRC32; one value in `ver3`, two 16 byte values in `ver5`), 1 byte flag (`0` or `1`). The sample holds `/Profiles/` (8 files), `/bin/` (21), `/data/Packs/` (130, the paks of the client) and `/` (1). The reader finds the layout by the tag position (offset 4 or 12).

## `Profiles/client.version` (client 5.0)

Status: `verified` on one file (5.0.02.55.4, 50 647 bytes): the records, the packed size and the MD5 against 17 real files of the client; the 29 header bytes are not understood.

| Offset | Size | Meaning |
|---|---|---|
| 0 | 29 | header: a number (`0x3bdd704f`), a zero byte, 16 bytes, two numbers (the last is `2`); not interpreted. The 16 bytes and the numbers are none of: MD5, SHA-1, CRC32, Adler-32, length of the inflated data, the zlib part, the whole file or any of the 17 files checked |
| 29 | rest | zlib stream (starts `78 9C`) |

Inflated (115 216 bytes in the sample): records one after another to the end, no count: `u8` path length, path (from the client root, backslashes, for example `data\Packs\Ships_Components.p2.pak`), `u64` **packed size**, 16 bytes **MD5 of the file**. 1 735 records in the sample, 8 662 262 248 bytes of packed size in total; the records fill the data exactly.

It lists every file of the client that the launcher keeps up to date: the paks of `data\Packs`, and also program files (`Mods\*.dll`, `protect.exe`), profiles (`Profiles\*.cfg`, `Profiles\game.version`) and mod files (`data\Mods\...txt`); it does not list `Personal\` or itself. Checked with the files of the client (the maintainer's 24 files): all 17 listed files that were present have the MD5 of the record (the record is of the file as shipped: `client.cfg` was 62 packed bytes and 104 real, and still matches, so the profiles were not edited); the packed size equals the length of the file compressed with zlib at level 6 (default) for the 12 files tried (nine small profile files, three DLLs; level 9 differs by a few bytes). For a pak, which is already compressed, the packed size is about the file size, so the total (8.66 GB) is the size of the download. The app shows the file as a list (`path<TAB>packed size<TAB>MD5`; the first line is the count and the total packed size). Implementation: `adv_core::gamever::parse_client_version`.

## Where the app looks for the version (0.1.92)

1. `Profiles/game.version` (or `game.version`) in the opened folder, in up to two folders above it, and in each folder directly **inside** the opened folder: opening `allods 1.1` finds `allods 1.1/Allods Online/Profiles/game.version`. Before 0.1.92 only the folders above were searched, so opening the folder that holds the client folder showed "version unknown". The reader accepts any four character tag at offset 4 (`ver5`, `ver4`) and `ver3` with the tag at offset 12.
2. If there is none: the client recognised from `Version.pak` (see `data-packs-info.md`), for example `Allods Online 18.0 (Version.pak)`; for numbers that are not in the table `Version.pak: GameCenter 999, 12 archives`.
