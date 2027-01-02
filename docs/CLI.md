# `adv` command line reference

`adv` is the command line tool of Allods Data Viewer. Run it as `cargo run -p adv-cli -- <command> ...` or as the built
`target/release/adv` (`adv.exe` on Windows). Without arguments it prints `Allods Data Viewer <version> (core <version>)`.
Written on 2026-12-06 for version 0.1.101 from the output of the program (see "How this was checked" at the end);
`pack` was added in 0.1.111, `verify-roundtrip` in 0.1.119, later commands up to 0.1.128. `scripts/ci/check-cli-docs.mjs`
checks that every command of `adv --help` has a section here (22 commands on 2026-12-23).
What the app can do that the CLI cannot, and the reverse: [STATUS.md](STATUS.md) section 4.

## `adv pack <folder> --source <pak> -o <new.pak>`

Writes a new archive from an `extract-all` folder. Entries whose file is unchanged are copied from `--source` byte for
byte; changed files are compressed again. Files added to the folder are ignored and a missing file is an error. Never
overwrites; a target inside `data/Packs` needs `--i-know`. A changed entry is written as given: keep the inner zlib layer.

## `adv extract-all <pak> -o <folder>`

Writes `<folder>/files/` (entries with the ZIP layer removed, the inner zlib layer kept) and `<folder>/manifest.json`
(every central directory field and the local extra field, in archive order). The folder must not exist. Exit code 2 when
some entry was not written. Zip64 and multi-disk archives are refused.

## `adv dump-record <pack.bin> <name-substring> [--bytes <N>]`

Research helper (added in 0.1.128): finds database records whose name contains the substring
(case-insensitive) and dumps each record head as hex, followed by every pointer fix that lands
inside the dumped range with the resource name its value resolves to. `--bytes 0` lists the
matching records without dumps. Works for 32-bit and V2 databases, packed or inflated.

## `adv bind-coverage <client-folder> [--samples <N>]`

Texture-binding coverage of a client (added in 0.1.128): how many model elements of the client's resource
database point at a diffuse texture that exists in the client's archives. Prints geometries, elements,
resolved/total textures and the percentage, then up to `--samples` missing texture names. Works for the
32-bit database clients (1.x–11, Cloud Pirates); 64-bit V2 clients (15.0+) have no bindings table yet.
Example: `adv bind-coverage "allods 1.1/allods 1.1.04.28"` → `textures resolved: 47267/47296 (99.9%)`.

## `adv db grep <pack.bin> <TEXT> [--min-len N] [--limit N] [--json]`
Searches the text stored in the data image of a database (names, paths, identifiers; any case) and names the record each hit lies in: `<offset> <struct> <resource> "<text>"`. The record layouts are not decoded, so it finds text, not numbers. Defaults: texts of at least 4 characters, 200 hits. **Exit:** 0; 1 when nothing is found or on an error.

## `adv db summary <pack.bin> [--json]`
How many resources each struct type has (a table of the database), most frequent first.
## `adv vessel <client-folder> [name] [--json] [--item ITEM]… [--paint STATE] [--glb FILE | --export DIR] [--overwrite]`

A ship of Cloud Pirates as the client's database assembles it (added in 0.1.158): every equipment item of
the ship (`VesselItem`, with its class such as `vessel_weapon_boards` or `vessel_device_engine`), every part
of an item (`VesselComponent`), the slot the part attaches to (a bone of the parent model, such as
`Slot_Board`), the geometry of the part with its clips and mount points, the paint jobs of the part (visual
states and the `GeometryPreset` each one selects), the effects the part's actions attach (cannon shots,
smoke) and the sounds it plays (FMOD event, project, `.bev` and `.bsb` banks, the slot it plays at).
`name` is the `VesselResource` to show or a part of its name, for example `Ship1`; without a name the
vessels of the client are listed. `--json` prints the same as a document (`schema: adv.vessel/1`). Works for
the Cloud Pirates family (1.1.5, 1.1.7, 1.2.3). Which slots a device item occupies is game logic that the
database does not state; the item class is printed instead.

The `import_ship.py` written by `--export` needs Blender 5.0 or newer.

`--glb FILE` writes the assembled ship as one binary glTF file: every part hangs under the bone (slot) of the part it names, the clips of all parts are merged into one animation per kind, and a weapon attached to the root is added once per mount point of the hull. `--export DIR` writes the same model as `<name>.glb` with `manifest.json` (parts, slots, textures, clips, sounds, effects, notes), `import_ship.py` (a Blender script that builds the scene from the manifest), `sounds/` (WAV) and `fx/` (the particle tracks as JSON). `--item ITEM` (repeat it) assembles only the equipment items of that name, for example one hull variant instead of all of them; `--paint STATE` (for example `Color_02`) makes the parts that have that visual state use its textures. Existing files are not replaced unless `--overwrite` is given. The same assembly is shown in the window "Composite ships" (Ctrl+Shift+V). **Exit:** 0; 1 on an error (unknown ship or item, client
without a 32-bit database, file exists).

## `adv db visual-item <pack.bin> [--filter <wildcard>]`

Prints `VisualItem` records of a 7.0 database: dress slot (a number), hidden model elements and the texture patches
(rectangle `x1, x2, y1, y2` and texture name) per sex. Slot names are given where known.

## `adv db geometry <pack.bin> [--filter <wildcard>]`

Prints `Geometry` records of a 7.0 database as a JSON array: boxes, joints, model elements with LOD ranges
and the diffuse texture name. Records that cannot be read are counted on standard error.

## `adv db texture <pack.bin> [--filter <wildcard>]`

Prints the `Texture` records of a 7.0 database as a JSON array. **Output:** enum fields (`pool`, `type`) are numbers;
`binaryFile` and `binaryFile2` are pack and file indices. Other versions are rejected.

### `adv tex import <IMAGE> --like <ORIGINAL.bin> -o <NEW.bin> [--dxt 1|3|5] [--overwrite]`

Makes a texture `.bin` (and `.hi.bin`, when the original has one) from a `.png` or a DXT `.dds`.
The new picture must have the original's size; the levels are the original's. The format comes from
`--dxt`, else from the `.xdb` of the original, else from the `.dds`; a `.png` without an `.xdb` needs
`--dxt`. A `.dds` is copied without recompression and needs all mip levels of the original; a `.png`
is compressed and its mips are made here (lossy). The `.xdb` is not changed. Not yet tried in the game.

## Rules that hold for every command

- **Reads only.** No command changes or deletes a game file. Commands that write (`extract`, `audio export`, `bev --unpack`,
  `loc dump -o`, `tex convert`, `geom glb`, `geom obj`, `db find -o`) write new files at the path you give.
- **Existing output.** A writer never replaces an existing file or target silently: `extract` keeps what exists (reported, exit 2)
  unless `--overwrite`; `bev --unpack`, `loc dump -o`, `tex convert`, `geom glb` and `geom obj` refuse (exit 1,
  `... already exists; pass --overwrite`) unless `--overwrite`; `audio export` skips the streams whose target file exists
  (reported, kept) unless `--overwrite`.
- **Streams.** The result goes to stdout; warnings and errors go to stderr. An error is one line: `error: <path>: <reason>`.
- **Exit codes.** `0` success; `1` an error (the message is on stderr), or a check that found problems (`verify`), or a stream
  that failed (`audio export`); `2` a partial result: `extract` skipped, kept or failed some entries, or `info` (text or `--json`)
  reported skipped entries. A closed pipe (`adv list x.pak | head`) is not an error.
- **Compressed input.** Files that the game stores as a zlib stream (`.loc`, `.bsb`, `.bev`, databases, texture and geometry
  `.bin`) can be given as they are or already inflated; the commands detect it.
- **`--json`.** Where a command has it, it prints one JSON document with `"schema": 1`; fields are not removed within one schema number.
- **Patterns.** `--filter` takes `*` as "any characters" (not a regular expression) and is matched against the whole path.
- **Paths.** Entry paths use `/`. Names that Windows forbids are renamed on extraction (reported as `renamed for this platform`).

| Code | Meaning |
|---|---|
| 0 | done |
| 1 | an error; or `verify` found a problem; or some streams of `audio export` failed |
| 2 | partial: `extract` (some entries skipped, kept because they exist, or failed); `info` (text or `--json`) with skipped entries; `verify-roundtrip` (bytes differ or cycle incomplete) |

## Archives

### `adv info <PAK> [--json]`
Summary of a `.pak` (any zip). **Input:** an archive. **Output:** `File`, `Entries`, `Total size` (unpacked, bytes),
`Skipped` (entries that could not be listed, each named on stderr). With `--json`: `{entries, file, schema, skipped[], total_size}`.
**Exit:** 0, or 2 when entries were skipped (the same code in text mode and with `--json`).
```
$ adv info T.pak
File: T.pak
Entries: 4
Total size: 216 bytes
Skipped: 0
```

### `adv tree <PAK> [--dir DIR] [--depth N]`
The directory tree with file counts and a guessed kind of each file (`text`, `other`, ...). **Options:** `--dir` start
folder (`/` between names), `--depth` levels to print (default 2). **Exit:** 0.
```
$ adv tree T.pak --dir Data --depth 1
sub/  (1 files)
x.bin  [other]
```

### `adv list <PAK> [--filter PATTERN] [--long] [--sort name|size] [--json]`
One entry path per line. `--long` adds, in columns: size, packed size, CRC32, method. `--sort size` puts the largest first.
`--json` gives `{entries: [{crc32, method, packed, path, size}]}`. **Exit:** 0.
```
$ adv list T.pak --long
         171          176 09D2512D Deflate Bin/pack.rus.loc
```

### `adv verify <PATH>`
Checks the CRC32 of every entry of a pak, or of every `.pak` in a folder **and its subfolders**. **Output:** `Verified: N, problems: M`;
each problem on stderr. **Exit:** 0 when `M` is 0, otherwise 1.

### `adv extract <PAK> -o <DIR> [--filter PATTERN] [--raw] [--overwrite] [--flat]`
Writes the entries into a folder, keeping their paths. The second zlib layer that `.pak` entries often carry is removed unless
`--raw` is given. Existing files are kept unless `--overwrite`. `--flat` writes every file into `DIR` without subfolders (later
files with the same name are reported as existing). Writes are atomic (a temporary file is renamed) and never leave the folder.
**Output (stdout):** `Extracted: A, kept existing: B, failed: C`; on stderr: `exists, kept: <path>`, `renamed for this platform: <path>`,
`failed <path>: <reason>`, `skipped <name>: <reason>`. **Exit:** 0 when everything was written; **2** when anything was kept, failed or skipped.
```
$ adv extract T.pak -o out          # first run: exit 0
$ adv extract T.pak -o out          # again: "kept existing: 4", exit 2
$ adv extract T.pak -o out --overwrite
```

### `adv verify-roundtrip <PAK> [--keep DIR]`
Runs `extract-all` and `pack` on a copy of the archive and compares the repacked result with the original byte for byte.
The original is never modified: everything happens under a temporary folder that is removed after a clean cycle; `--keep DIR`
creates the work folder under `DIR` and keeps it. **Output:** `Round trip OK: N entries, output identical`; on a difference
`Round trip DIFFERS: first difference at byte B` and the area of that byte (an entry with its name, or the central directory
or end record that `pack` writes anew), the entries whose content `pack` had to rewrite if any, and `Work files kept: <path>`
when the folder stays; if `extract-all` or `pack` failed, `Round trip INCOMPLETE: extract-all exit A, pack exit B` and the byte
comparison is skipped. Zip64 and multi-disk archives are refused (as in `extract-all`). **Exit:** 0 a clean cycle; 2 the bytes
differ or the cycle is incomplete; 1 a hard error (the message is on stderr).

### `adv search <PATH> <QUERY> [--keys] [--limit N]`
Case-insensitive search in `.loc` texts (or keys with `--keys`) in a file, a pak or a folder (a folder is searched with its subfolders). **Input:** `PATH` is a `.loc`, a pak
or a folder. **Output:** one hit per line: `<file>[!<entry>]<TAB><id><TAB><key><TAB><text>`. `--limit` stops after N hits (default 100).
No hit is not an error: it prints nothing and exits 0. **Exit:** 0.
```
$ adv search T.pak ok
T.pak!Bin/pack.rus.loc  1       UI/Button.Ok.txt        OK
```
By default the query is looked for in the texts; with `--keys` in the keys. The same word can match one and not the other.

## Bytes

`adv hex` works on the bytes of any loose file or `.pak` entry and never writes to its input. Every command takes
`<FILE> [--entry ENTRY] [--offset N] [--length N] [--max-size N]`: with `--entry` the decoded bytes of that entry of a pak,
otherwise the file; `--offset` and `--length` cut a window (decimal or `0x` hexadecimal; the rest of the data when `--length` is
absent, an offset past the end gives an empty window). A loose file is read only in the window; a window over `--max-size`
(default 256 MiB) is refused with the fix. Offsets are always absolute. `--json` (where listed) prints one document with `"schema": 1`.
The analysis is the same code as the Hex workspace of the desktop app (`adv_core::hexlab`); entropy, signatures and strings are
hints, not a parse (see [HEX-VIEWER.md](HEX-VIEWER.md)).

### `adv hex dump <FILE> [--width N] [--json]`
A classic hex dump: offset, bytes in groups of eight, `|text|`. Without `--length` the window is 256 bytes. `--width` 1 to 64 (16).
**Exit:** 0.

### `adv hex find <FILE> <PATTERN> [--text ENCODING | --regex [-i]] [--limit N] [--json]`
Finds a byte pattern: hex digits with or without spaces, `??` for any byte (`DE AD ?? EF`); with `--text ascii|utf8|utf16le|utf16be` the pattern
is a text and is searched in that encoding. Patterns are at most 256 bytes after encoding; overlapping matches are all reported. **Output:**
`0xOFFSET  decimal  bytes  |text|` per match and `N match(es)`; `--limit` (100) stops early and says so. **Exit:** 0, 1 when nothing matched.

With `--regex` the pattern is a regular expression over bytes (no Unicode: `\xDE` is the byte 0xDE, `.` is any byte including a newline, `-i` ignores ASCII case, `(?s)`, `{n,m}`, classes and alternation work). The engine runs in linear time and a pattern that compiles to more than 1 MiB is refused. Matches are printed with their length; empty matches are skipped. Exit 1 when nothing matches.

### `adv hex carve <FILE> [-o DIR] [--piece-max N] [--limit N] [--overwrite] [--json]`
Finds files embedded in the window by their signature (PNG, JPEG, GIF, DDS, ZIP, 7-Zip, GZIP, XZ, Ogg, RIFF, FSB, FEV, PE, ELF, SQLite, PDF, RAR, Zstandard, FLAC, Matroska, TIFF, BZip2) and cuts each out. A PNG ends at its `IEND` chunk, a ZIP at its end record, a RIFF by its size field and a JPEG at the first `FFD9`; any other piece (marked "length guessed") ends at the next signature, the end of the data or `--piece-max`. A signature inside an earlier piece is not cut again. Without `-o` it only lists; with `-o DIR` it writes `NNNN_OFFSET.ext` files (an existing file is refused without `--overwrite`). **Exit:** 0 when something was found, 1 otherwise.

### `adv hex strings <FILE> [--min N] [--utf16] [--limit N] [--json]`
Printable ASCII strings of at least `--min` characters (4); with `--utf16` also UTF-16LE/BE strings (the little-endian reading wins when
both fit the same text). Output: offset, encoding, text. **Exit:** 0.

### `adv hex entropy <FILE> [--block N] [--max-blocks N] [--json]`
Shannon entropy of the window (bits per byte, 0 to 8, with a one-phrase hint) and of every block (default 4096 bytes; the block grows
when more than `--max-blocks` (256) would be needed, so the whole window is covered). Text output draws a bar per block. **Exit:** 0.

### `adv hex histogram <FILE> [--top N] [--json]`
The byte classes (null, whitespace, printable, control, high) with counts and shares, and the `--top` (16) most common byte values. **Exit:** 0.

### `adv hex sigs <FILE> [--limit N] [--json]`
Names the signature at the start (PNG, DDS, ZIP, FSB, RIFF, zlib, BOMs and others) and lists the signatures of four or more bytes found
inside the window, in offset order (`--limit` 200). A signature proves nothing about the rest of the data. **Exit:** 0.

### `adv hex inspect <FILE> [--at OFFSET] [--json]`
The data inspector: u8, i8, u16, i16, u32, i32, u64, i64, f32 and f64 starting at `--at` (the window start when absent), little- and big-endian.
A value that does not fit before the end of the window is `-`. An `--at` outside the window is an error. **Exit:** 0.

### `adv hex sum <FILE> [--compare OTHER] [--json]`
CRC-32 (the checksum of `.pak` entries and ZIP), Adler-32 (the end of a zlib stream), MD5 and SHA-256 of the window. A loose file is read in pieces, so a whole pack or client file of any size can be checked against a published sum (`adv hex sum Data.pak`); `--max-size` applies only to archive entries. `--compare OTHER` hashes a second loose file with the same `--offset`/`--length` and prints both values with `same`/`DIFF`. **Exit:** 0; with `--compare` 1 when any value differs.

### `adv hex template <FILE> [-t <TEMPLATE.json> | --builtin NAME] [--json]`
Lays a JSON data template over the window and prints every field: offset, size, type, dotted name and value. The template is a list of named fields: `{"name": "Header", "endian": "little", "fields": [{"name": "magic", "type": "string", "len": 4}, {"name": "count", "type": "u16"}, {"name": "items", "type": "array", "count": "count", "fields": [{"name": "id", "type": "u8"}]}]}`. Types: `u8 u16 u32 u64 i8 i16 i32 i64 f32 f64`, `bytes` and `string` (with `len`), `array` (with `count` and `fields` for a record or `of` for one scalar type), `struct` (with `fields`). `len`, `count` and `offset` are a number or the name of an earlier integer field; `offset` moves the read position (relative to the window start); `endian` is `little` (default) or `big`. At most 4000 fields and 8 levels are produced. `count` may be `"rest"` (repeat until the data ends) and a field with `"peek": true` does not move the read position. `--builtin NAME` uses a template shipped with the program for a format of [docs/formats](formats/README.md): `blobs` (every inflated Geometry, SkeletalAnimation and map terrainDump file), `geometry`, `texture`, `game-version`, `example`. A file that is a zlib stream is laid out after inflating, and the output says so (offsets are then inside the inflated data). With neither `-t` nor `--builtin` the built-in templates' `"match"` rules (file name, signature, zlib content, exact fit, value ranges) choose the template for the bytes and the first output line says which (`# template texture: ...`); when none fits it is an error that lists the names. The viewer's "Map" tab uses the same code and the same list and offers the templates that fit as buttons. **Exit:** 0; 1 when the data ended before the template did (the fields before that are printed); an invalid template is an error.

### `adv hex patch <FILE> [--set OFFSET=HEXBYTES]... [--insert OFFSET=HEXBYTES]... [--delete OFFSET:COUNT]... [-o <COPY>] [--entry NAME] [--overwrite]`
Writes a **copy** of a file (or of the decoded bytes of a `.pak` entry with `--entry`) with the given changes; the original is never opened for writing. `--set 0x10=DE AD` replaces the bytes from that offset (decimal or `0x`), may be repeated. `--insert OFFSET=HEXBYTES` puts bytes in before that offset (the size grows; an offset equal to the size appends) and `--delete OFFSET:COUNT` removes bytes (the size shrinks). The groups are applied in this order: every `--delete`, then every `--insert`, then every `--set`; inside a group in the order given, and each change uses the offsets the earlier ones left. A change that runs past the end is an error, as are more than 100 000 changes or 16 MiB of new bytes. At least one of the three is required. Without `-o` the copy is `Name_chg.ext` next to the original (`Name_chg` without an extension); an existing copy is refused without `--overwrite`, and the original itself is always refused. The copy is written to a temporary name and renamed, so a failure leaves no half-written file. The viewer's HEX "Edit" tab uses the same code. **Exit:** 0 on success, 1 for a bad edit or destination.

### `adv hex extract <FILE> -o <OUTPUT> [--overwrite]`
Writes the window to a new file: cuts a byte range out of a file or a pak entry. An existing output is refused without `--overwrite`. **Exit:** 0.

### `adv hex diff <A> <B> [--entry-a ENTRY] [--entry-b ENTRY] [--max-size N] [--limit N] [--json]`
Compares two inputs byte by byte and lists the runs that differ (offset, length, the first eight bytes of each side); a difference in length is a
final run. `--limit` (100) stops early and says so. **Exit:** 0 when equal, 1 when they differ.

## Folders

The console of the desktop app also understands the basic shell words, on Windows and Linux alike: `ls` / `dir`, `cd`, `pwd`, `mkdir` / `md`, `mv` / `move` / `ren` / `rename`, `cp` / `copy`. They run the `adv fs` commands below; relative names are taken from the folder set with `cd`. Nothing is ever deleted, and nothing existing is replaced without `--overwrite` (`/y` and `-f` in the console mean the same). `ls ?` explains a word.

### `adv fs ls [DIR]`
Lists a folder: sub-folders first (`<DIR>`, name ends with `/`), then files with their size in bytes, and a count line. **Exit:** 0; 1 on an error.

### `adv fs mkdir <DIR>`
Creates the folder and the missing folders above it; an existing folder is fine. **Exit:** 0; 1 on an error.

### `adv fs mv <FROM> <TO> [--overwrite]`
Moves or renames a file or folder. When `TO` is an existing folder the item goes inside it under its own name. An existing target file is replaced only with `--overwrite`; a folder is never replaced. Across drives it copies first and removes the source only after the copy succeeded. **Exit:** 0; 1 on an error.

### `adv fs cp <FROM> <TO> [--overwrite]`
Copies a file, or a folder with everything in it (not into itself). Existing files are replaced only with `--overwrite`. **Exit:** 0; 1 on an error.

### `adv query <FOLDER> [--under PATH] [--kind K] [--name GLOB] [--min-size N] [--max-size N] [--min-width N] [--max-width N] [--min-height N] [--max-height N] [--min-vertices N] [--max-vertices N] [--min-triangles N] [--max-triangles N] [--limit N] [--format text|json]`
Finds files by their properties in a client folder and in the archives inside it: kind (`model`, `texture`, `animation`, `audio`, `video`, `text`, `database`, `other`; the kind is judged by name), name pattern (`*` is any run of characters, case ignored), size in bytes and, for textures, the size in pixels of the largest level (a width or height limit selects textures only; a texture that cannot be read is left out) and, for models, the number of vertices and triangles (`--min-vertices`, `--max-vertices`, `--min-triangles`, `--max-triangles` select models only; a model that cannot be read is left out). `--under` starts in a folder or archive of the folder. **Output:** one file per line, `<path><TAB><kind><TAB><size>[<TAB><width>x<height>][<TAB>N vertices, M triangles]`; `json` prints `{"schema": 1, "files": [{"path", "kind", "size", "width", "height"}]}`. `--limit` stops after N files (default 100). No file is not an error. Not yet possible: the number of vertices of a model. **Exit:** 0.
```
$ adv query "C:\Games\Allods" --kind texture --min-width 2048
Data.pak/UI/Big.(Texture).bin	texture	4194304	2048x2048
```

## Dependencies

### `adv deps <FOLDER> <MODEL> [--format text|json|dot] [--reverse [--under PATH] [--limit N]]`
Lists what a model refers to: every part (element) of the Geometry file and the textures it uses (diffuse, bump, effect mask, environment reflection and specular), each with the texture file found by name in the archives of `FOLDER` (the model's own archive first, then Russian, English, any). `MODEL` is the path inside the folder, for example `Data.pak/Models/x.(Geometry).bin`. `json` prints `{"model", "textures": [{"part", "role", "resource", "path"}]}`, `dot` a Graphviz graph (a texture that no archive has is drawn dashed). Needs the resource database of the client (see `adv bind-coverage`). Animations are not listed. With `--reverse` the argument is a texture file instead and the answer is the other way round: every model part that uses it (`<model><TAB><part><TAB><role>` per line, or `{"texture", "models": [{"model", "part", "role"}]}` with `--format json`; `dot` is not offered); `--under` limits where models are looked for, `--limit` (default 200) stops the walk. It reads the database record of every model, so on a whole client it takes a while; exit 1 when no model uses the texture. **Exit:** 0; 1 when a texture is not found in any archive; an error when the file is not a model of the database.

## Watching

### `adv export-all <FOLDER> <PATH> --mode raw|png|dds|glb|obj|video|avi -o <DIR>`

Writes everything of one kind below a virtual folder `PATH` (`""` for the whole client; also inside `.pak` archives) into a new folder `<DIR>/<name>_<mode>` with the sub-folders repeated: `raw` every file as stored, `png` or `dds` the textures, `glb` or `obj` the models, `video` the videos as stored, `avi` the videos as uncompressed AVI files (24-bit pictures, PCM sound; at most 4 GiB each). A name that is taken gets `_2`, `_3`; game files are only read. A file that fails is listed and the rest are still written. **Exit:** 0; 1 when some file failed or on an error. The same as the export buttons of the folder view.

### `adv watch <FOLDER> [--interval SECONDS] [--count N] [--timeout SECONDS] [--verify]`
Looks at a folder (everything below it, symbolic links not followed) every `--interval` seconds (default 2) and prints what changed: `added`, `changed` or `removed`, a tab and the path. With `--verify` every added or changed `.pak` is read entry by entry and a line `verified<TAB><path><TAB>N entries, M problem(s)` follows (problems go to the error output), so a copy that is still being written, or a damaged one, shows at once. It ends after `--count` reports or `--timeout` seconds (default 600), so it cannot hang a console for ever. **Exit:** 0; 1 when a verified archive had problems or on an error.

## Batch

### `adv batch <PLAN.json> [--keep-going] [--dry-run]`
Runs many commands from one file, one after another. The plan is a JSON list of steps, or `{"vars": {"NAME": "text"}, "steps": [...]}`. A step is a list of words as typed after `adv`, or `{"name": "...", "args": [...]}`. `${NAME}` in a word is replaced by a variable of the plan, otherwise by the environment variable of that name (an unknown name is an error before anything runs). A step cannot be `batch`. **Output:** `[n/N] name`, the output of the step and `  -> <exit code>`, then `N step(s), M failed`. The run stops at the first step that does not exit 0 (`--keep-going` runs the rest); `--dry-run` only lists the steps with the words replaced. **Exit:** 0 when every step exited 0, otherwise 1; 1 also for a plan that cannot be read.
```
{"vars": {"CLIENT": "C:\\Games\\Allods"}, "steps": [["verify", "${CLIENT}\\data\\Packs\\Data.pak"], {"name": "textures", "args": ["tex", "convert-all", "x", "-o", "out"]}]}
```

## Work folder

### `adv work [show | set PATH | default PATH | clear]`
The work folder is where results go when a command has no `-o` (`audio export`, `tex convert-all`). Order: the environment variable `ADV_WORK_DIR`; the path saved by `adv work set` (alias `default`) in the file `adv-work.txt` next to the program; otherwise the folder `adv-output` next to the program. `show` (the default) prints the folder and where it comes from (`env`, `saved`, `default`); `clear` deletes only the saved path. The desktop app (Settings, work folder) reads and writes the same file, so a folder chosen there is the folder of `adv`, and the other way round. The console of the desktop app runs the same commands, so it shares this folder. **Exit:** 0; 1 when the file cannot be written.

## Process memory

A read-only look at a running program (the game client), to analyse the data formats it holds in memory. Nothing is written into a process, nothing is injected, no debugger is attached and no thread is stopped: a process is opened for query and read only, and results are copies in files of our own (never over an existing file without `--overwrite`). The tool is for reading data formats, not for changing a game. Windows (also a Windows program under Wine on Linux: use the Linux build of `adv` and the Linux process id) and Linux (through `/proc`); elsewhere every command says it is not available. Reading another user's or a protected process needs administrator rights (Windows) or the same user and `kernel.yama.ptrace_scope=0` or root (Linux). A 32-bit `adv` cannot read a 64-bit process.

### `adv proc list [--name TEXT]`
Process id and program name, one per line (`--name` keeps the names that contain the text, any case).

### `adv proc modules <PID>`
Address, size, name and path of every loaded program and library. **Exit:** 0; 1 on an error (no such process, access denied).

### `adv proc regions <PID> [--readable]`
Address, size, protection (`rwx`) and the module or mapping each committed memory region belongs to.

### `adv proc threads <PID>`
Thread ids with their stack limits (Windows: all threads; Linux: the main thread).

### `adv proc read <PID> <ADDRESS> [SIZE]`
A hex dump of `SIZE` bytes (default 256, at most 65536) at an address (`0x1000` or decimal). Pages that cannot be read are shown as zeros.

### `adv proc dump <PID> (--module NAME | --address A --size N | --all) [--minidump] [-o FILE] [--overwrite] [--limit-mib N]`
Copies memory to a file: one module, an address range or all readable regions. Raw bytes by default; `--minidump` writes a Windows minidump (system information, module list and the copied ranges) that WinDbg, IDA, x64dbg and Ghidra can open, so the dump can go to other analysers. Without `-o` the file `proc_PID_what.bin` (`.dmp`) goes to the work folder. `--limit-mib` (default 2048) refuses a bigger copy. Unreadable pages are written as zeros and counted in the message.

### `adv proc strings <PID> [--module NAME] [--min-len N] [--grep TEXT] [--limit N]`
Text in memory: address, `a` (one byte per character) or `w` (UTF-16), and the string. Default: at least 6 characters, 200 strings, all readable regions.

### `adv proc stack <PID> [--tid N] [--ptr-size 4|8] [--limit N]`
The values on a thread's stack that point into the code of a module, as `slot  value  module+offset`, from the lowest address (the newest) up. It is a scan, not an exact unwind: the thread is not stopped, and old values left on the stack show up too.

## Checksum manifests

### `adv manifest create <DIR> -o <FILE> [--overwrite]`
Hashes every file under `DIR` (sub-folders included) and writes a JSON list: `{"schema": 1, "files": [{"path", "size", "sha256"}]}`, paths relative to `DIR` with `/`. Files are read in pieces, so a client of any size needs no memory. Nothing in `DIR` is modified; write the manifest outside it, otherwise the next run lists the manifest itself. An existing output file is replaced only with `--overwrite`. **Exit:** 0; 1 on an error.
```
$ adv manifest create "allods 7.0" -o allods-7.0.json
1969 files, 9123456789 bytes -> allods-7.0.json
```

### `adv manifest check <DIR> <MANIFEST> [--json]`
Compares `DIR` with a manifest: a file whose size or SHA-256 differs is `changed`, a listed file that is absent is `missing`, a file the manifest does not list is `extra`. Sizes are compared first, so a changed size is found without reading the file. `--json` prints `{"schema": 1, "ok", "changed", "missing", "extra", "match"}`. **Exit:** 0 when everything matches, 1 when the folder differs.

## Localization

### `adv loc dump <FILE> [--entry ENTRY] [--format csv|tsv|json] [-o FILE] [--overwrite] [--bom]`
Prints every item of a `.loc`. **Input:** a `.loc` (plain or zlib); with `--entry`, a pak and the entry inside it. Given a pak
without `--entry`, the error says `this is a .pak archive; pass --entry <name>`. **Output:** the
columns `id`, `key`, `text`. `csv` uses CRLF and quotes as RFC 4180; `tsv` writes `\r` and `\n` inside a text as the two characters;
`json` is `{items: [{id, key, text}]}`. `-o` writes a file instead of stdout (an existing file is refused without `--overwrite`);
`--bom` starts the file with a UTF-8 byte order mark (for Excel). Both `.loc` layouts are read. **Exit:** 0, or 1 on a damaged file.

## Sound

### `adv audio list <FILE>`
Lists the streams of an FSB4 or FSB5 bank (`.fsb`, or a `.bsb`, which is zlib wrapped). **Output:** `Streams: N (FSB5 version 1, codec mode 15 (Vorbis))`,
then per stream: number, sample rate, channels, duration, name. The FSB4 header stores sample flags instead of a codec number, so
for an FSB4 bank only the number is printed. **Exit:** 0.
```
$ adv audio list Bank5.0.bsb
Streams: 1 (FSB5 version 1, codec mode 2 (PCM 16-bit))
   1   22050 Hz  1ch      0.09 s  PlaceHolder
```

### `adv audio wave <FILE> [--index N] [--width N] [--rows N] [--json]`
The shape of one stream (numbered from 1 as in `adv audio list`) as text: length, rate, channels, peak level and the number of clipped (full scale) samples, then a picture of `--rows` lines (default 9) and `--width` columns (default 72). `--json` prints `{"schema", "stream", "seconds", "rate", "channels", "frames", "peak", "clipped", "buckets": [[low, high], ...]}`. Shows silence, clipping and loops at a glance.

### `adv audio scan <FOLDER> [--json]`
Counts the FSB codec modes over every sound bank in a folder. Walks the folder, parses each `.fsb` or `.bsb` file it finds and each
`.fsb`/`.bsb` entry of every `.pak` or `.zip` archive. The folder is only read; nothing is written. **Output:** `Folder: ...`,
`Archives scanned: N; banks: M; streams: S`, then one row per codec mode: `FSB5 mode 15 (Vorbis)` (the codec of an FSB5 bank
is in its header; `banks` counts the banks of that mode). An FSB4 bank has its flags in each sample, so it gives one row per sample
mode, `FSB4 sample 0x00500020 (IMA ADPCM)` (codec, then `stereo`, `unsigned` where set; `banks` counts the banks that use the mode;
bits this project has not identified are not interpreted). The FSB4 bank flags are counted below the table (`meaning not
established`). Then the first 20 banks that failed to parse. `--json` is one document (`schema`, `folder`, `archives`, `banks`,
`streams`, `modes`, `fsb4_bank_flags`, `error_count`, full `errors`). **Exit:** 0.
```
$ adv audio scan "allods 1.1/Allods Online/data/Packs"
Folder: allods 1.1/Allods Online/data/Packs
Archives scanned: 144; banks: 238; streams: 8913

codec mode                                          banks   streams
FSB4 sample 0x00100130 (PCM 16-bit)                    10       200
FSB4 sample 0x00500020 (IMA ADPCM)                    176      5105
FSB4 sample 0x10100220 (MPEG)                          34      3123

FSB4 bank flags (counted, meaning not established):
  0x00000020        40 banks
  0x00000040       198 banks
```

### `adv audio export <FILE> [-o <DIR>] [--format wav|mp3|ogg] [--overwrite] [--vgmstream PATH]`
Decodes every stream to a file in `DIR` (`<name>_<n>.wav`, or `.mp3`). Without `-o` the folder `<bank>_wav` (`_mp3`, `_ogg`) is made inside the work folder (see `adv work`). Built-in decoders: Vorbis, CELT (any channel count), IMA ADPCM,
PCM 16 bit (see [formats/vorbis-fsb.md](formats/vorbis-fsb.md)); other codecs give an error that names the codec. `mp3` is 320 kbps
(160 kbps up to 24 kHz). `ogg` is only for Vorbis banks (FSB5 mode 15): the original packets are put in an Ogg container without re-encoding (no loss; the output was not yet compared with another player). `--vgmstream` (or the environment variable `ADV_VGMSTREAM`) uses that `vgmstream-cli` instead; it is the way to
decode a codec we do not have. **Output:** `Decoded N stream(s) to <DIR>` (with `, N existing kept` when files were skipped); each
skipped or failed stream on stderr. A target file that already exists is kept unless `--overwrite`. **Exit:** 0; 1 when a stream failed
or the external tool is missing (`cannot run ...: install vgmstream-cli and pass --vgmstream`).

### `adv census <FOLDER> [--json]`

Surveys a client folder: the number of files (archive entries and plain files) and paks, files and
bytes by kind and by type (the `.(Type).bin` tag or the extension), `Profiles/game.version` (tag,
version, manifest totals), `Profiles/client.version` (files, paks, packed bytes) and `Version.pak`
(GameCenter number, pak and file counts). Folders named `Mods`, `Cache` and `Logs` are left out.
A part that cannot be read is reported inside its own object; the command still succeeds.

### `adv version-diff <A> <B>`
Compares the file lists of two `game.version` files (for example the `Profiles/game.version` of two client versions) and
prints the version line of each (`A: 1.1.00.41 (ver4)`), then `Added: N`, `Removed: N` and `Changed: N`, each followed by
its files (`+`, `-`, `~` and the full path such as `/data/Packs/Client.pak`). A file counts as changed when its size
differs, or when its checksum differs and both lists store a checksum of the same width (`ver3` and `ver4` keep 4 bytes,
`ver5` two 16 byte values, which are not compared with 4 byte ones). **Exit:** 0 when both files are read, 1 on a hard error.
Run on two real `ver4` files (1.1.02.0 against 1.1.00.41): it lists the added `bin` files.

### `adv diff <A> <B> [--paths] [--limit N] [--per-archive] [--sums [--all-files]]`
Compares two client folders (or two `.pak` files) by the catalogues of their archives; nothing is inflated. Every `.pak` under each
folder (up to 16 levels, links not followed) is matched by its path relative to the folder, for example `data/Packs/Client.pak`.
`Name.pak` and its parts `Name_1.pak`, `Name_2.pak` (1 to 3 digits after the last `_`) count as one archive, because a client update
moves files into parts; a later part replaces an earlier entry of the same path (an assumption, not checked against the game).
`--per-archive` compares every file on its own. two
single files are compared whatever they are called. **Output:** `A: <path> (N archive(s))`, `B: ...`; for every archive in both that
differs `~ <path>  (+added -removed ~changed)` (a file counts as changed when its size differs, or when both archives store a CRC32 and
the CRC32 differs); `Archives only in A: N` (`-`) and `Archives only in B: N` (`+`) with the paths; `Archives changed: N`;
`Files in changed archives: +N -N ~N`; archives that could not be read are listed with `!`. `--paths` lists the files of every
changed archive (`+`, `-`, `~`), at most `--limit` per archive (50 by default, 0 shows all). **Exit:** 0 when both sides were read
(differences are not an error), 1 when a folder or file cannot be read.

With `--sums` the files themselves are compared instead of the archive catalogues: the files below both folders (or two single files) are matched by path, a different size is a difference at once and files of the same size are hashed with SHA-256 on both sides (whole files, streamed; the path being hashed goes to the error stream). Only `.pak` files unless `--all-files`. **Output:** `A:`, `B:`, `~ <path>  size X -> Y B` or `~ <path>  sha256 <a> != <b>` for each file that differs, `Only in A: N` (`-`), `Only in B: N` (`+`) and a last line `Compared: N file(s), same: N, different: N; hashed N MiB`. The compare window of "Two clients" has the same check as the button "Compare packs by checksum" (a bounded amount of data per click, then "check the next files"). **Exit:** 0 when both sides were read, 1 when something cannot be read.

### `adv doctor [PATH] [--manifest FILE] [--json]`
Checks a game folder (the client root, `data`, `data/Packs` or a `.pak` — whatever the viewer opens) and prints one row per
check: `ok`/`warn`/`fail`, the check name and a message; a problem message names its fix. Checks: the folder opens
(`folder`), the `.pak` archives are found, with a count and a warning for every zip64 archive (`packs`), `game.version`
is found and readable (`game-version`), `vgmstream-cli` is reachable through `ADV_VGMSTREAM` or `PATH`, with the install
hint when it is not (`vgmstream`; the built-in decoders work without it). **Exit:** 2 when a check fails, otherwise 0
(warnings only inform). With `--manifest FILE` (written by `adv manifest create`) one more check, `manifest`, compares every file of the folder with the list and fails when a file changed, is missing or is not listed; it reads every file, so it is opt-in. The Tools tab "Diagnostics" panel calls the same checks.
```
$ adv doctor "allods 7.0/Allods Revelation 7.0"
ok         folder  allods 7.0/Allods Revelation 7.0 opens as game data
ok          packs  1969 .pak archive(s) found
ok    game-version  game version 7.0.00.76
warn     vgmstream  vgmstream-cli not found; the built-in decoders (Vorbis, CELT, IMA ADPCM, PCM) still work, ...
```

### `adv bev <FILE> [--json] [--unpack PATH] [--overwrite] [--event EVENT]`
Reads an FMOD event project (`.bev`, FEV1): project name, format version, wave banks, categories, event groups and events, the names
found in the file, wave file names and the sound definitions with their playlists (see [formats/fev1.md](formats/fev1.md)). **Output:**
sections `Project`, `Format version`, `Wave banks`, `Categories`, `Events`, `Names`, `Wave files`, `Sound definitions`. `--json` has
the same data (events with their numbers, `soundDefs`). `--unpack PATH` also writes the inflated file; an existing file is refused
(exit 1, `... already exists; pass --overwrite`) unless `--overwrite`. **Exit:** 0, or 1.
The projects of format `0x00450000` (Cloud Pirates) give the wave banks and the sound definitions (added in 0.1.158): the names, and
`file  [ #index, length ms]` per wave (the bank is not named per wave; the index is the stream's number in the project's bank minus
one). `--event EVENT` (`Group/Event`, added in 0.1.158) also prints `Event EVENT:` and the definitions it plays with their distance:
0 is the definition named like the event, 1 per name part that differs by case, a `Cannon_` prefix or a `_`, 2 per part with a typo.
That link is not decoded in these projects, so the definitions are matched by name (`/Cannon_Common/Small/Single` for
`Cannons/Cannon_Common/Small`, `/Cannon_Rocket_Launcher/Single` for `Cannons/RocketLauncher/Single`); the closest ones are shown.

## Textures and pictures

### `adv tex info <FILE>`
Shows the mip levels of a texture `.bin` (and its `.hi.bin` if present) and the guessed sizes. **Output:** `Levels: N`, per level
`mip <id>: <bytes> bytes`, the guessed format and candidate sizes (`WxH, ...`), then either `From .xdb: WxH (used WxH), format, N mip(s)`
or `No .xdb next to the file: width, height and format must be given with --size and --dxt.` **Exit:** 0, or 1.

### `adv tex convert-all <FOLDER> [-o <DIR>] [--format png|dds] [--crop] [--overwrite]`
Converts every `*(Texture).bin` found in `FOLDER` and below (for example a folder made by `extract-all`) with the size and format of the `.xdb` next to each file, and repeats the sub-folders inside `DIR` (default: `<folder name>_<format>` in the work folder). A texture that cannot be read is reported on stderr and the rest go on. **Output:** `Converted N texture(s) to DIR, M failed`. **Exit:** 0; 1 when any texture failed. Existing files are refused as in `tex convert` (and counted as failed) unless `--overwrite`.

### `adv tex convert <FILE> -o <OUT> [--format png|dds] [--size WxH] [--dxt 1|3|5] [--db PACK.bin [--db-id ID]] [--tdb LIST] [--index N] [--crop] [--mip N] [--channel rgb|r|g|b|a] [--overwrite]`
Converts a texture to PNG (one level; `--mip`, default the largest) or DDS (all levels). The `.bin` stores no size or format, so `--channel` (PNG only) writes the opaque colour (`rgb`) or one channel as a grey picture (`r`, `g`, `b`, `a`), to see masks and alpha apart.
they come from, in order: `--size` and `--dxt`; the `.xdb` next to the file; `--db` (a resource database; found by file name or
`--db-id`; see `adv db textures`); otherwise they are **guessed** from the data size (`--index N` picks another candidate from the
list `adv tex info` prints; `--tdb` is the community size list `textures_database.bin`). `--crop` cuts a PNG to the used picture.
An existing output file is refused without `--overwrite`. **Output:** the file. **Exit:** 0, or 1.

## Models and animation

### `adv geom info <FILE> [--stride N]`
Reads a geometry `.bin` (`X.(Geometry).bin`). **Output:** `Vertices: N (stride S bytes)`, `Triangles`, `Block after the indices`, bones and
`Vertices with bone weights: A of B`. The vertex size is guessed (24, 28, 32 or 36); `--stride` sets it. A file that starts with a
known magic of another format (a `.loc`) is refused by name instead of guessed.

### `adv geom uv <FILE> -o <OUT.png> [--size N] [--stride N] [--overwrite]`
Draws the UV unwrap of a model: every triangle as white lines in the unit square on a dark picture (`--size` pixels a side, 1 to 8192, default 1024), so you see how the texture lies on the model, where parts overlap and which area is unused. **Exit:** 0; 1 on an error (no triangles, bad size, existing output).

### `adv geom glb <FILE> -o <OUT.glb> [--stride N] [--anim CLIP.bin] [--overwrite]` and `adv geom obj <FILE> -o <OUT.obj> [--stride N] [--overwrite]`
Write the model as glTF binary (with the skeleton, and one animation when `--anim` names a `X.(SkeletalAnimation).bin` of the same
model) or as Wavefront OBJ (geometry only). An existing output file is refused without `--overwrite`. **Output:** `Wrote <OUT>`. **Exit:** 0, or 1.

### `adv anim <FILE> [--json]`
Reads an animation clip. **Output:** `Frame rate: R per second`, `Frames: N (S s)`, `Bones: N` with their names, `Material tracks: N`
with `name  (channels)`. **Exit:** 0, or 1.

### `adv fx info <FILE> [--json]`
Reads a particle effect (`X.(ParticleAnimation).bin`, zlib compressed or already inflated; added in 0.1.158). **Output:** `Sprites: N`
(the sprite count of the effect; the atlas is a resource of its own), `Emitters: N`, `Particles: N`, `Frames: N` (the last frame a
particle lives at; the frame rate is not stored in the file), then one line per emitter: its position box, the sprite size box, the
particle count and the frames they live at. `--json` prints the same as a document (`schema: 1`) with `alivePerFrame`: the number of
particles alive at every frame. The file holds keyed tracks, not a simulation (see [formats/particles.md](formats/particles.md)).
**Exit:** 0; 1 when the file is not a particle effect.

### `adv blobs <FILE>`
Lists the blocks of a geometry, animation or map chunk file. **Output:** a header `id   offset  size` and one tab separated row per blob.

## Resource databases

All take a database file (`pack.bin` and similar, a zlib stream); `adv db find` finds them inside paks first.

| Command | What it prints |
|---|---|
| `adv db info <FILE>` | the container layout (Bits32, V2 x86 or V2 x64), version bytes, struct types (`Struct types (N):` and one per line) and sizes |
| `adv db packs <FILE>` | the `.pak` files the database refers to, one per line |
| `adv db find <PATHS...> [-o DIR]` | for every database found by signature in the given paks or in the `.pak` files directly inside the given folders (**not** subfolders; unlike `verify` and `search`): `pak<TAB>entry<TAB>size<TAB>signature (hex)<TAB>client` on stdout, `N database(s) in M pak file(s)` and warnings (`cannot open ...`) on stderr; `-o` also copies them, one subfolder per pak. The client is `unknown` when the signature is not in the registry |
| `adv db textures <FILE> [--filter P] [--json]` | the `Texture` objects: type, size, mips |
| `adv db list <FILE> [--filter P] [--struct NAME] [--json]` | the named resources with their database ids (`--struct` keeps one struct type) |
| `adv db sound <FILE> [--filter P]` | the character sounds (`CharacterSoundVariation`) and sound projects: name, events file, banks (32-bit layout only) |

**Exit:** 0, or 1.

## How this was checked

The commands of the sections Archives, Localization, Sound (`list`, `export` including `--format mp3` and a missing `--vgmstream`) and `bev` were run
on 2026-12-06 with the release build of 0.1.101 on a synthetic pak and `.loc` (built for this purpose), a real `Bank.bsb` of client 5.0 and a
real `.bev`; the outputs and exit codes above are what they printed. `tex`, `geom glb`, `geom obj`, `anim`, `blobs` and the `db` commands
were **not run on real data** here (no sample at hand): their descriptions come from the help text and the source, and only the error
paths (a wrong file gives `error: <file>: invalid format: ...` and exit 1) were run.
