# Samples that are needed

For the project owner. Samples are needed to **verify** the formats instead of guessing. What you send stays in our working
conversation: **game data does not go into the repository** (a project rule, checked by `scripts/ci/check-repo.mjs`).

If you sent something before but it is not visible in a new session, send it again: a duplicate is better than a guess.

## The quickest way: one script

1. Copy `scripts/local/collect-samples.ps1` from the repository to your computer (on Linux and macOS use
   `scripts/local/collect-samples.sh`, which needs `unzip`, `zip`, `od` and `awk`).
2. Open PowerShell and run (replace the path with the game client folder):

```
powershell -ExecutionPolicy Bypass -File .\collect-samples.ps1 -GameDir "C:\Games\Allods"
```

3. `adv-samples.zip` appears on the desktop. Send it.

What the script does: it changes nothing in the game folder and sends nothing over the network. It reads every `.pak`, writes
the list of entries of each pak, statistics by extension, the first 64 bytes (hex) of the smallest entries of each
extension, and copies up to two of the smallest files of each extension (at most 300 KB each). The archive is usually a few
megabytes. The bash twin was tested on a synthetic client; the PowerShell script was not run on Windows by its author. If a
script reports an error, send the whole text.

## What is needed beyond the script (by priority)

| No. | What | Why | How |
|---|---|---|---|
| 1 | A list of the packs folder (names and sizes) and the client version (RU, EU, another server) | to learn which paks and format versions exist | already in `report.txt` of the script; write the version in words |
| 2 | **Two or three small `.fsb` and/or `.bsb` files** (up to 1 MB) | to find the FSB version and the codec | the script copies small ones; if there are none, find them by hand in the sound paks |
| 3 | One whole `.ogv` (the smallest) and the name of the pak with the video | to check the codecs (Theora, Vorbis) and playback | extract it from `Video.pak` with any archiver (a pak is a ZIP) |
| 4 | **A texture `.bin` and its record** in the resource database | sizes, pixel type, mip order | send the texture `.bin` and the database file that describes it; say how the texture is named in the game |
| 5 | `pack.bin` and the client version it comes from | database V1 or V2, x86 or x64 | the whole file; if large, the first 4 KB and the size |
| 6 | `.xdb` files (if any) | descriptions of database fields | one or two small ones |
| 7 | A model with its textures and materials: the model, its material and texture | the layouts of models for some clients are still unknown; a full set helps | three files of one item (for example a simple weapon), and its name in the game |
| 8 | `.loc` texts of the second (64 bit) layout from several client versions | to settle the layout v2 | `Texts*.pak` of other versions; if a file is huge, see "How to cut the start of a file" |

Files 2 to 7 are small. If a messenger or chat does not accept a file, split the archive or cut off the start of the file.

## How to cut the start of a file (the first 4096 bytes)

```
$in  = [IO.File]::OpenRead("C:\path\to\file.loc")
$buf = New-Object byte[] 4096
$n   = $in.Read($buf, 0, 4096); $in.Close()
[IO.File]::WriteAllBytes("$env:USERPROFILE\Desktop\head.bin", $buf[0..($n-1)])
```

For a `.pak` (a ZIP) any archiver is enough; you can simply rename `X.pak` to `X.zip`.

## Answers in words (in any language, short)

- Which client version, which server (RU, EU, a fan server)?
- Is there anything besides `.pak` and `.exe` in the client folder: separate `.loc`, `.fsb`, `.bsb`, `.ogv` files?
- Which result do you want to see first: text (`.loc` to CSV), textures (PNG), sound (WAV or MP3)?

## What happens with a sample

| Sample | Result |
|---|---|
| `.fsb` / `.bsb` | a description in `docs/formats/media.md` or `vorbis-fsb.md` with a status, then a test |
| `.ogv` | a refinement for the video work (playback, recoding) |
| texture + database | `.bin` to PNG or DDS (roadmap M2) |
| `pack.bin` | databases to JSON or XML (roadmap M6, F-1) |
| model, material, texture | glTF and the 3D view (roadmap M7, M8) |
| `.loc` v2 | the second `.loc` layout and its writer (roadmap R-6) |

What you send is **not** kept in the repository, is not published and is used only to verify how the formats are read.
