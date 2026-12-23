# FSB4 sound banks

Status: `verified` for the container and for mono IMA ADPCM (one real bank, 119 streams, all decode);
`draft` for stereo order and raw PCM (no sample seen); other codecs `unknown`.

FSB4 is the sound container of clients 1.0–5.0; clients 7.0 and later (including the x64
clients 15.0+) switch to FSB5 — see [vorbis-fsb.md](vorbis-fsb.md).

Found in Cloud Pirates 1.5: `Voice_KaniaMale_Animation.bsb`. The `.bsb` wrapper is the same as for FSB5
(zlib, then a 4 byte length prefix); inside, the data starts with `FSB4` instead of `FSB5`.

## Layout (little endian)

Header, 48 bytes: `"FSB4"`, stream count, size of all sample headers, size of all stream data, version
(`0x00040000`), bank mode (`0x20` seen), 8 zero bytes, 16 byte hash (not checked).

Sample header (80 bytes seen; the first `u16` is its own size, the reader accepts 64 or more):

| Offset | Field |
|---|---|
| 0 | `u16` header size |
| 2 | name, 30 bytes, zero padded |
| 32 | `u32` length in samples (frames) |
| 36 | `u32` data length in bytes |
| 40, 44 | loop start, loop end |
| 48 | `u32` mode flags |
| 52 | `i32` frequency in Hz |
| 56..62 | default volume, pan, priority |
| 62 | `u16` channel count |

Stream data follows the sample headers, streams back to back in header order.

## Codec

Mode flag `0x00400000` = IMA ADPCM (seen: mode `0x00500020`, mono, 44 100 Hz). One block per channel is 36 bytes:
`i16` predictor, `u8` step index, one reserved byte, 32 bytes of nibbles (low nibble first), giving 64 samples.
The header predictor and index are the state before the first nibble; the header itself is not a sample.
Check: after 64 nibbles the state equals the next block's header (exact for the first blocks of the sample bank).
Stereo: blocks of the channels are assumed to alternate per 64 frames (not verified).

Raw PCM (draft): mode bit `0x10` = 16-bit, `0x08` = 8-bit (`0x80` unsigned) when no codec bit is set.
Any other codec bit (for example MPEG `0x00200000`) is reported as unsupported with the mode value.

**CELT: mode bit `0x08000000`** (`FSOUND_OGG`/`FSOUND_CELT` of FMOD 3.33+, identified; a third of the streams
of 2.0 and 3.0, one to three banks of 4.0.2, 5.0 and 7.0). The stream data is CELT packets in the FMOD framing: a
packet starts with the BE `u32` magic `0x17C30DF3`, then the LE `u32` packet size, then the packet body; the packets
are the same as in FSB5 mode 12. Two facts set FSB4 CELT apart:

- **32-byte alignment.** FMOD aligns the start of every CELT stream to a 32-byte boundary, and the padding is not
  counted in `data_len`. Checked on client 2.0 `Chargen.bsb`: all 37 streams start with the magic at
  `(data_pos + 31) & !31` and the last stream ends exactly at the bank length. The reader aligns since 0.1.119.
- **Two libcelt versions.** The sample header of a CELT stream is 84 bytes (not 80), and offset 80 holds the LE
  `u32` libcelt version: `0x80000009` = libcelt **0.6.1**, `0x80000010` = 0.11.0. FMOD writes the extradata into the
  first sample header of the bank only (vgmstream notes the same). Allods 2.0 and 3.0 are **0.6.1** (checked on
  `Chargen.bsb` and `Interface.bsb` of 2.0); the bitstream of 0.6.1 differs from 0.11.0 (it has a pitch prefilter,
  `pitch_index = ec_dec_uint(...)`, and no post-filter).
- **Fixed-size packets, one per 512 samples.** Unlike FSB5 mode 12 (length-prefixed packets), a 0.6.1 stream is
  `frames` packets of the same size `data_len / frames` (checked on 2.0 `Chargen.bsb`: 217x240, 195x240, 213x240 —
  exact division). Each packet is the 8-byte FMOD header (`17 C3 0D F3` magic + LE `u32` payload length, always
  `pkt-8`) followed by one libcelt frame; the reader strips the header and validates the length field.
- **Native decoding since A-6.** The built-in decoder for 0.6.1 (`celt::decoder061`, a port of the float build of
  libcelt-0.6.1: `modes`, `rate`, `laplace`, `quant_bands`, `vq`, `bands`, `mdct`, `celt.c` decode loop) decodes both
  versions natively. The port keeps three 0.6.1 specifics that differ from the 0.11 code: the range decoder reads
  raw bits through the arithmetic decoder (0.11 reads them from the packet end, opus-style), `ec_dec_uint`'s high
  bits sit at `s<<ftb` (the 0.11 layout differs), and the pulse tables use `fits_in32` recursion plus the dedicated
  `cwrsi2..5` enumerations for bands narrower than 6 (their order differs from the generic one); the pulse cache
  `mode->bits` is built once with C=1 even for a stereo mode (modes.c:404). Verified against the vgmstream decode
  of all 37 streams of 2.0 `Chargen.bsb` (mono and stereo; waveform correlation above 0.96 against a locally built
  vanilla libcelt 0.6.1) and 90 streams of `Interface.bsb`. `--vgmstream` stays as a fallback flag.

## `.bev`

Status: `verified` for the container, project name, languages and the string table on two real files (`VoiceDialogs03.bev`, 28 874 bytes, and `Voice.bev` of Cloud Pirates); `unknown` for the event data.

A `.bev` is a zlib stream (FMOD Designer event project, `FEV `). The inflated data starts with a block that is not understood (128 bytes in `VoiceDialogs03.bev`, 80 in `Voice.bev`; the reader searches for the RIFF header in the first 1 KiB), then a RIFF `FEV ` container (little endian chunks, `tag`, `u32 size`, padded to even):

| Chunk | Content |
|---|---|
| `FMT ` | `u32` format version (`0x00450000` seen) |
| `LIST` `PROJ` | the project, with the chunks below |
| `OBCT` | table of `u32` numbers (counts of object kinds; meaning not known) |
| `PROP` | `u32` length, project name with a NUL (`VoiceDialogs03`) |
| `LGCY` | the event data (322 763 bytes in the sample); not decoded |
| `EPRP` | 184 bytes of `u32`/`f32` values; not decoded |
| `STRR` | `u32` count, `count` `u32` offsets into the text that follows, NUL-terminated strings |
| `LANG` | `u32` count, then `u32` length and a NUL-terminated name for each (`english`, `french`, `german`, `russian`, `turkish`), a trailing `u32` |

The string table of `VoiceDialogs03.bev` has 916 strings: language suffixes (`_rus`, `_eng`, ...), names of events and parameters (`Keeper1`, `Morok01`, `(distance)`, `occlusion`) and full paths of events, for example `/zones/Kvator/Phrases/Kvator_Wedding_Rada_01`. The viewer lists these and the chunk sizes; the link between an event and the sound banks (`LGCY`) is not decoded.

## MPEG audio and mode bits (verified on real banks)

**IMA ADPCM block.** A 36 byte block of a channel gives 64 samples: the header predictor is the *first sample*, then 63 samples come from the first 63 nibbles (the 64th nibble is not used). Until 0.1.87 the header was left out and 64 nibbles were decoded, so every 64th sample was wrong. Check on `World_ZE1_3D.bsb` (mono, mode `0x500020`, 5 streams): the mean jump between neighbouring samples at the joins of two blocks, divided by the mean jump elsewhere, was 1.98, 2.14 and 1.69 with the old rule and 0.98, 1.05 and 1.01 with the new one. The block header predictor also follows from the previous block: after 63 nibbles the predictor is within one step of the next header in 80 % of the blocks (71 % with 64 nibbles, 39 % with 62). Stereo IMA: see the next section.

**MPEG audio in FSB4 (mode `0x10002240`, the music).** `Music_Astral.fsb` (6 streams, stereo, 44.1 kHz) holds ordinary MP3 frames: MPEG-1 Layer III, 256 kbit/s, joint stereo; the stream data starts with `FF FB D0 40`. FMOD pads the frames to an even size (0 or 1 byte between two frames in the sample); a stream may end with padding. The mode bits seen: `0x40` stereo, `0x200` (`FSOUND_DELTA`, set on MPEG streams), `0x2000` 2D, `0x10000000`; there is no 8/16 bit flag and no IMA flag. The number of frames times 1152 is exactly the sample count of the stream (6 492 frames, 7 478 784 samples for `AstralBattle`), so the whole stream is frames. `adv-core::fsb4::mpeg_frames` joins the frames without the padding; the result is the stream as stored. Since 0.1.89 `adv-core::mp3dec` decodes the same frames to PCM with the `symphonia-bundle-mp3` decoder (no delay is trimmed, so a stream of `n` frames gives `n * 1152` samples per channel, exactly the sample count of the stream header). Checked on `Music_Astral.fsb`: for two streams (77 s and 93 s) the WAV is as long as the one `mpg123` writes from the same MP3 (3 398 400 and 4 081 536 frames), at offset 0, with a difference of 0.70 and 0.71 (16-bit units, RMS) against a signal of 7 739 and 8 800, that is 81 dB below the signal (the two decoders round differently). Decoding takes about 0.1 s per stream. All 6 streams decode with `mpg123 -t` without a message and have the expected lengths (2:49, 1:17, 1:32, 3:40, 3:07, 3:33). Status: **verified** for this bank. The rule that tells MPEG from other data is: the mode has the `0x200` bit, no 8-bit, 16-bit or IMA bit, and the data starts with (or contains within the first 256 bytes of the stream) an MPEG Layer III frame that is followed by another one. The 256-byte window covers music banks of client 1.1.04.28, where each stream carries a leading non-MPEG prefix that grows per stream up to ~180 bytes (a VBR/Xing-style header); before the window was widened those streams were reported as another codec.

Other modes seen: `0x500020` (mono IMA ADPCM, `World_ZE1_3D.bsb`), `0x102130` (mono PCM 16-bit, `Bank.bsb`, 2028 samples in 4096 bytes: the data is padded).

**`.bev` of client 1.1 is a different format.** `Music.bev` and `Placeholder.bev` start with a length word and the text `FEV1` (`2003 0000 4645 5631 0000 3d00 ...` in `Placeholder.bev`, 804 bytes), not with a RIFF `FEV ` container, so the reader of this project (which understands the RIFF variant) shows them as binary. The binary layout is not decoded yet.

## Stereo IMA ADPCM (checked on `Interface.bsb`)

`Interface.bsb` (client 1.1, 60 streams; modes `0x20402040` stereo and `0x402020` mono) has stereo IMA ADPCM streams (for example `BagClose_1`, 44 096 frames, 49 632 bytes). The layout is the Microsoft one: a group of 72 bytes holds 64 frames: first the 4 byte header of the left channel and the 4 byte header of the right channel, then 8 rounds of 4 data bytes of the left channel followed by 4 data bytes of the right channel. Each channel decodes like the mono block (the header predictor, then 63 nibbles). Until 0.1.89 the channel blocks were read one after another (36 bytes left, 36 bytes right).

How it was told apart: for each layout, the predictor after 63 nibbles of a block was compared with the header of the next block of the same channel (they agree within one step when the blocks really follow each other; mono banks give 80 %). Result on `BagClose_1`, `BagClose_2`, `CharScreenClose_1`: the Microsoft layout 85, 83 and 85 %; the old layout 25, 22 and 23 %; blocks grouped by 2, 4, 8 or 16 and all-left-then-all-right: 13 to 15 %, which is chance. The Rust decoder gives the same samples as an independent Python decoder on 4 streams. Left and right are almost uncorrelated in these interface sounds (the correlation is about 0), which is a property of the sounds, not of the layout.

Short sounds: footsteps are 0.1 to 0.45 s long (`SmallMud.bsb`, `SmallWood.bsb`, `SmiallWater.bsb`: mono PCM 16 bit, mode `0x100130`, 8 streams each). The list showed them as `0:00`; since 0.1.90 a sound under ten seconds is shown with hundredths (`0:00.30`).

## Placeholder bank (client 1.0)

`SFX_Placeholder.pak/SFX/Placeholder/Bank.bsb` (4 388 bytes with the wrapper): three sample headers (`PlaceHolder.wav` and two unnamed), each PCM 16-bit mono 22 050 Hz, 2028 samples, and each claiming all 4096 data bytes of the bank, so the later streams do not fit "back to back". Their mode flags differ (`0x00080130`, `0x00009130`, `0x0010a130`). Status: `draft`. The reader decodes a stream that does not fit after the previous one from the start of the data area when it fits there on its own (all three give the same 2028 samples); a stream longer than the whole data area is still an error. How FMOD itself treats these headers is not known.
