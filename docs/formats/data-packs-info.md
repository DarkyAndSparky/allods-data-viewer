# `Version/DataPacksInfo.bin`

Status: **draft** (read to the end on Cloud Pirates 1.5 and 18.0 files; column meanings not confirmed).

Stored in `Version.pak` (stored raw in Cloud Pirates, zlib in 18.0: 3.7 MB packed, 35 MB text). Plain text, tab separated, one block per pak:

- header line: pak file name, file count, pak size in bytes (the size equals the real pak file size);
- one line per file: path inside the pak, index, size, attribute (32, 128 or 0), last column (one value for almost every file, a second for a minority);
- an empty line ends the block.

`GameCenterInfo.bin` in the same pak is 32 `#` characters, CRLF and a short number (for example `13.2000028`, `789`); meaning unknown.

Implementation: `adv_core::packsinfo`.

## `Version.pak` of six versions (checked 2026-11-29, samples sent by the maintainer)

One `Version.pak` of each version (the names of the samples are the maintainer's):

| Sample | `Version.pak` | `GameCenterInfo.bin` | `DataPacksInfo.bin` |
|---|---|---|---|
| Allods Online 7.0 | 171 bytes, only `Version/cork` (10 bytes `87 E4 F0 E0 F1 F2 E8 F2 DF 21`; as Windows-1251 it reads like a joke greeting, it is a plug) | none | none |
| Allods Online 11.0 | 2.9 MB | `505` | 935 paks, 278 206 files |
| Allods Online 17.0 | 3.7 MB | `359` | 711 paks, 366 381 files |
| Allods Online 18.0 | 3.7 MB | `789` | 719 paks, 371 491 files |
| Cloud Pirates 1.5 | 2.4 MB | `13.2000028` | 93 paks, 25 505 files |
| Cloud Pirates 1.7 | 2.5 MB | `13.2000028` | 222 paks, 26 119 files |

- `GameCenterInfo.bin` is text: 32 `#` characters, CRLF, one number. The numbers do not grow with the version (11.0 has 505, 17.0 has 359, 18.0 has 789), so they are some other counter; their meaning is not known. The two Cloud Pirates versions have the same number.
- `DataPacksInfo.bin` has the same line format in every version (see above); `packsinfo::parse` reads all five samples that have it, and the declared file count of every pak equals the number of lines listed (0 paks differ).
- **Telling the client from `Version.pak`** (`adv-core::clientid`, since 0.1.92): a client is recognised when the `GameCenterInfo` number is the same as in a sample and the pak count is within a fifth of that sample's; Cloud Pirates 1.5 and 1.7 are told apart by the pak count (93 against 222). This is recognition by sample, one installation of each version; a patch of the same version is expected to match, but that was not checked. The 7.0 stub is recognised by its `cork` file.
