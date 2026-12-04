# `.bev` of client 1.1: FMOD event project `FEV1`

Status: **draft**. The header, the wave banks, the category tree and (version `0x3D`) the tree of
event groups with the fixed part and the category of every event are read and checked against three
real files of client 1.1.00.41; the table of sound definitions (the playlists with their waves) is read
and checked on four files. Layers, parameters, envelopes and reverbs are **not decoded**.

Samples (client 1.1.00.41, `.bev` from `SFX_*.pak`, `BaseLoceng.pak`, and one sent by the maintainer):

| File | Stored as | Inflated | Version | Wave banks | Categories | Names | Wave files |
|---|---|---|---|---|---|---|---|
| `Placeholder.bev` | plain | 804 bytes | `0x003D0000` | 1 | 2 | 2 | 1 |
| `CharactersFoley.bev` (79 KB) | zlib | 945 378 bytes | `0x003D0000` | 34 | 6 | 2 021 | 3 125 |
| `Voice.bev` (40 KB, in `BaseLoceng.pak`) | zlib | 546 191 bytes | `0x00390000` | 40 | 6 | 702 | 1 929 |

## Container

A `.bev` is either the file itself or a **zlib stream** of it (the large ones; `78 9C` at the
start). The inflated file: `u32` length of the rest, the text `FEV1`, then:

| Part | Content |
|---|---|
| version | `u32`: `0x003D0000` (`0x00390000` in `Voice.bev`) |
| two words | `u32 32`, `u32 40` in the sample; meaning not known |
| project name | length-prefixed string (`u32` length that counts the closing zero, text, zero) |
| wave banks | `u32` count; each: `u32` streaming type (`0x100` and `0x200` seen), `u32` maximum streams, **from version `0x3D0000` on an 8 byte id**, name string. The name is the sound bank (`<name>.bsb` or `.fsb` in the `SFX_*` archives) |
| categories | a tree: name string, `f32` volume, `f32` pitch, 8 bytes (unknown), `u32` number of children, the children in the same form. The root is `master` with `music`, `sfx`, `interface`, `ambient`, `voice` below it |
| the rest | event groups, events, sound definitions, reverbs: **not decoded** |

The order project name, wave banks, category tree, then event groups agrees with the open
`fmodeventfile.cpp` of xoreos-tools (GPL-3.0), which describes an older version of the format; it
was read as a format reference only, no code was taken (see `docs/REFERENCES.md`). The 8 byte bank
id of versions from `0x3D` is not in that description and was found in the samples.

## What is known about the rest (observed, not decoded)

- An event group (`Placeholder` in the small sample) is a name string, a `u32` count of user
  properties, a `u32` count of subgroups and a `u32` count of events, then the subgroups and the
  events. This holds for the one group of `Placeholder.bev`.
- An event starts with a `u32` (16 in the sample), its name string and a 16 byte id, then floats
  and words: volume `1.0`, pitch, randomisations, priority `128`, maximum playbacks `1`, a mode
  word, `1.0` and `10000.0` (minimum and maximum distance), and so on. Its tail has the name of its
  category (`master` in the sample). The length of an event is not constant (layers, parameters such
  as `armor`, envelopes), and the layout of those parts for this version is not known.
- The wave file names appear in file order with their bank, for example
  `elf_female/cloth/ElfFemale_attack1H01_cloth_take_3.wav` (`CharactersFoley.bev`, bank
  `Foley_ElfFemale_cloth`).

## Event groups and events (read since 0.1.93, version `0x3D0000`)

After the category tree: `u32` number of groups, then the groups. A group: name string, `u32` number of user properties, `u32` number of subgroups, `u32` number of events, then the subgroups, then the events. A user property: name string, `u32` type, value; type 2 is a string (`ALTNAME`, for example `ElfFemale` on the group `Elf_female`); types 0 and 1 are read as an integer and a float but were not seen. The traversal ends exactly where the next section starts (in `CharactersFoley.bev` at byte 486 991 of 945 378, followed by `u32 6`).

An event of version `0x3D0000`, after its name, as read and checked on `Placeholder.bev`, `CharactersFoley.bev` (1 007 events, all in the category `sfx`):

| Part | Size | Content |
|---|---|---|
| start | 4 | `u32` 16 in all samples, then the name string |
| id | 16 | 16 bytes, different for every event |
| volume, pitch | 4 + 4 | floats (1.0 and 0.0 in the samples) |
| randomisations | 8 | pitch and volume randomisation |
| priority | 4 | 128 in the samples |
| max playbacks | 4 | 1 or more |
| unknown word | 4 | 10000 in all samples |
| mode | 4 | `0x00180008` in `3dsound`, `0x00280010` in `2dsound` (the only bytes that differ besides the name, id and distance); the bit `0x08` or `0x10` is the 2D or 3D flag of FMOD |
| min and max distance | 4 + 4 | floats: 1.0 and 10000.0 in `3dsound`, 1.0 and 40.0 in `2dsound`, 1.0 and 10.0 in the Elf foley events |
| 92 bytes | 92 | one word, 2D speaker levels (8 floats), the cone (360, 360, 1.0), playback behaviour, doppler (1.0), two reverb levels, spread, fade in and out, spawn intensity and its randomisation (1.0, 0.0), pan level (1.0), position randomisation. Only the sane values listed were checked; the reader skips these |
| layers | 4 | number of layers (1 or 2 in the samples) |
| variable part | ? | layers, parameters (for example `armor`), envelopes: **not decoded** |
| last item | 4 + string | `u32` 1, then the name of the category of the event |

The end of the variable part is found by its last item: the first place after the layer count where a word 1 is followed by a string that is the name of a category of the project. This held for all 1 007 events of `CharactersFoley.bev` and for the 2 of `Placeholder.bev` (the tree ends where the next section begins), but it is a search, not a length field: an event that contains such a pair earlier would end too early. The size of an event is not constant (`attack1H` is 479 bytes).

Version `0x390000` (`Voice.bev`, 652 events in 3 groups): the tree is found the same way and gives the group and event names and the categories (`voice`), but the fixed part has another layout (read with the `0x3D` layout it gives nonsense), so no numbers are reported for it.

## Sound definitions (verified on four files, 2026-12-03)

After the groups and events, up to the end of the file, comes the table of sound definitions: the playlists that events play. Checked on `AmbientsIndoor.bev`, `AmbientsOutdoor.bev`, `Music.bev` and `SFX/Voice/Voice.bev` (the last is the older version `0x39`): the table parses to the end of each file and leaves a tail of 12 to 28 bytes.

```
u32 count
count times:
    string name                       "/Proj/Group/SubGroup/Event" or "/wwind_drone"
    u32 mode                          0 in definitions with one wave; 1, 2, 3 in those with several
    u32 entries                       number of playlist entries (waves and pauses together)
    entries times:
        u32 type                      0 = wave, 2 = pause
        u32 weight                    100 in every file seen
        type 0: string file           "ie1/IE1_CommandBridge.wav"
                string bank           the wave bank, e.g. "Ambients_IE1"
                u32 index             index of the wave in that bank
                u32 length            milliseconds
        type 2: nothing
```

(strings: `u32` length counting the zero, bytes, zero.) The tail after the table starts with a zero word and then a short block that begins with a length word and the letters `comp` (4 bytes seen in `AmbientsIndoor`); it is not decoded.

| File | Definitions | Waves | Pauses |
|---|---|---|---|
| `AmbientsIndoor.bev` | 13 | 38 | 11 |
| `AmbientsOutdoor.bev` | 76 | 103 | 0 |
| `Music.bev` | 39 | 68 | 1 |
| `Voice.bev` | 652 | 1 957 | 84 |

- The entry count includes the pauses: `RandomRocks5` has 12 waves and 6 pauses and the count `18`.
- Pauses (type 2) are a guess from where they sit (after the waves of a definition with several of them); only the type and the weight are stored.
- **Length is milliseconds**: 33 waves of `Music.bev` matched, within 30 ms, the durations of the streams of a `Music_Zone.fsb` (client 5.0; the stream order is different there, so the *index* could not be checked against it).
- The name of a definition is the path of the group of its event plus the event name (`/AmbientsIndoor/Zones/IE1/CommandBridge` for the event `CommandBridge` in `Zones/IE1`), so an event finds its playlist by its path. A few definitions have a name of their own at the top (`/wwind_drone`).
- Not confirmed: which of the mode numbers 1, 2, 3 is random, random without repeat or shuffle; whether the index is the position in the bank as the game's `.fsb`/`.bsb` lists it.

## More about events (`AmbientsIndoor.bev`, `AmbientsOutdoor.bev`, `Music.bev`, `Voice.bev`, 2026-12-03)

Checked with the reader of the section above, which was written in another chat; both were then put together in 0.1.95.

- **Independent count**: a separate scan for event headers (type 8 or 16, a printable name, a 16 byte id, a plausible volume and priority) found 10, 28 and 38 events in `AmbientsIndoor`, `AmbientsOutdoor` and `Music`; the tree reader gives the same 10, 28 and 38, and 652 in `Voice` (the version `0x39` tree, with no numbers). With `AmbientsIndoor` all 10 events read with the fixed part and the values that the table above lists (volume `1.0`, priority `128`, distances `1.0` and `10000.0`; `Music` has volume `0.2512` for the music events).
- Event type words `8` and `16` are both seen (`Placeholder.bev` has 16 in all of them).
- A parameter (`Day Time` in `RoomHadaganShipBig`): name, then floats `0.0` and `24.0` (the range), a flags word `3`; before the parameters stand two words `2`, `2` and the number of parameters (this is from three events only).
- **Event and sound definition meet by name only in simple events.** Seven of the ten events of `AmbientsIndoor` have a sound definition with the name `/<group path>/<event>` (for example `/AmbientsIndoor/Zones/IE1/CommandBridge`); the others, and all events of `AmbientsOutdoor` and `Music`, do not (`OutdoorAmbients/AstralCoast` plays definitions such as `/Desert/desert_pan_night`). Half of `Voice` matches by path. The link of the other events is inside their layers, which are not decoded.
- Layers: a layer with a sound and a layer driven by a parameter are laid out differently, with 16 bit fields that break the word alignment; not understood.
- The section right after the events is *not* the table of sound definitions. In `AmbientsIndoor.bev` the last bytes before the table are records that start with `02 00 00 00` and hold the numbers `40000` and `60000` (as the records after the groups of `CharactersFoley.bev` start with `02 00 00 00`); the table of sound definitions is found by its content, not by its position.

## After the events (not decoded)

In `CharactersFoley.bev` the groups are followed by `u32 6` and six records that start with `02 00 00 00 / 00 00 00 00 / 00 00 00 00 / 01 00 00 00 / 1.0f ...` (sound definition templates?). They do not have the layout of the older description (a size of 40 to 200 bytes was tried; none gave a list of sound definitions with valid template numbers), so this section is not the table of sound definitions (see above: that table is found by its content).

## What the reader gives (`adv-core::fev1`, `adv bev`)

Exactly: version, project name, wave banks (type, maximum streams, id, name), category paths, the event groups with their events (see above) and the sound definitions with their playlists (`sound_defs`; empty when the table is not found; the app shows them under Sound definitions). As an
**outline**: every length-prefixed, zero-terminated printable string after the category tree in
file order, without repeats, split into wave file names (`.wav`, `.ogg`, `.mp3`) and the other
names (groups, events, parameters, sound definitions, reverbs, paths). The outline can contain a
chance string that looks like a name; it does not say which name is an event and which a group.
A file that does not fit the layout still gives its project name and the outline, with
`structured` false. `adv bev FILE --unpack OUT` writes the inflated file (an existing file is
never overwritten).

## Open

The layer and the parameter of an event of version `0x3D`, the fixed part of version `0x39`, the section between the events and the sound definitions, the reverbs; the two
header words; the 8 bytes inside a category; the meaning of the streaming type values.
