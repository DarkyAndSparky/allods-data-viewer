# Texture size and format without `.xdb`: a heuristic

**Status: checked on 438 textures with known sizes (add-ons), 2026-11-11.**
Source: the community program "Allods Online Texture Viewer" (Yuri Grachev / Altair, version 1.6.1).
The author gave permission to study it (as told by the project owner; there is no written licence).
The code of the program is not copied: the behaviour is described here and written anew (`crates/core/src/texheur.rs`).

## The idea

The `.bin` of a texture does not store the width, the height or the format. The program derives them from the size of the data:

1. **The format** from the alpha blocks. For every 16 byte block of all mip levels the first
   8 bytes of the block are taken. Matches with patterns are counted:
   - DXT3: `ff ff ff ff ff ff ff ff`;
   - DXT5: `04 29 03 29 aa aa aa aa`, `f3 9c d3 9c aa aa aa aa`, `ff ff 00 00 00 00 00 00`,
     `00 01 ff…ff`, `00 05 ff…ff` (8 bytes), and the 6 byte pattern `49 92 24 49 92 24` at offset 2.
   - Result: if there are DXT3 matches, then DXT3 when there are more of them than of DXT5, otherwise DXT5; if there are
     only DXT5 matches, DXT5; if there are no matches, DXT1.
   - The enumeration in the program: Unknown=0, DXT1=1, DXT3=2, DXT5=3.
2. **The number of pixels** of level 0: the bytes (for DXT1 times 2, for DXT3 and DXT5 times 1).
3. **Size candidates.** `s = floor(sqrt(pixels))`. If `s` is a power of two, then `s×s`; otherwise
   `w = NextPowerOf2(s)`, `h = pixels / w`, and `h` must be a power of two.
   Then, starting from `(w, h)`, a list is built: the width halves and the height doubles while the product
   equals the number of pixels, `w >= 4`, `h <= 4096`; then the same in the other direction (`w <= 4096`, `h >= 4`).
   The original pair is in the list twice. The list is sorted by width (stable).
4. **The default choice.** If there is more than one mip slot (highest index + 1 = `n`), the first candidate
   with `min(w, h) = 2^(n+1)` is taken; otherwise the middle one (`count/2`, minus 1 when `count` is even).
5. **Padding** (transparent edges): the number of fully transparent columns on the right and rows at the bottom
   on level 0; `realWidth = width − paddingWidth`.

## Check

On 438 textures from add-ons (they have an `.xdb` with the exact size): the size was guessed exactly for 318,
for 108 the right size is among the candidates but another one was chosen, for 12 the right size is not there
(small textures whose levels were dropped). The format matched for 427 of 438.
Conclusion: the guess is useful but not reliable; that is why `adv tex convert --index N` lets you pick
another candidate, and the reliable source stays the `.xdb` or the resource database.

## The file `textures_database.bin` (TDB1/TDB2)

A record: a path string (.NET `BinaryReader.ReadString`: a 7 bit length, then UTF-8), then
`u16 index` (the index of the candidate in the list above), `u8 format` (0 to 3 as above) and, in TDB2,
`u16 padW`, `u16 padH`. TDB1 (`"TDB "`) has no padding. The earlier "7 unknown bytes"
in [texture-list-tdb2.md](texture-list-tdb2.md) are exactly these fields. The index makes sense only together
with the data of the texture, because the candidate list is built from the size of the file.

## Orientation by content and wide-first tie-break (0.1.82)

Status: **verified** on the 14 108 textures of client 1.1.00.41 that have a record in `Bin/pack.bin`
(Characters, Items, Creatures, Ships, Spells, World races). The database size was taken as truth and
compared with the guess made from the `.bin` alone.

| Guess | Size right | Format right |
|---|---|---|
| Before 0.1.82 (first candidate with the mip-count short side) | 4 213 (30 %) | about 99.5 % |
| 0.1.82 | 13 824 (98 %) | about 99.5 % |

What changed:

1. The mip count of a texture fixes only the short side (`2^(mips+1)`), so a wide and a tall picture
   with the same short side are equally likely by size. The wide one is chosen by default: 11 122 of
   the 14 299 non-square textures in the database are wider than tall.
2. Equal-size candidates are then decoded at a mid-sized mip level (the smallest level with at least
   256 blocks) and scored by the luminance step across the edges of the 4x4 blocks, horizontal and
   vertical edges averaged separately. A picture decoded with the wrong width glues unrelated blocks
   together. Another candidate replaces the default only when its score is at least 15 % lower.
   Candidates with fewer than two blocks in a direction are not scored.

Left wrong (284 of 14 108): thin hair and glove textures (256x64, 256x32, 256x16) with noisy content,
`mips = 1` textures of 256x4, and about 60 textures whose format (DXT5 against DXT1) is not told apart
by the alpha block patterns. The resource database stays the reliable source when it is available.
