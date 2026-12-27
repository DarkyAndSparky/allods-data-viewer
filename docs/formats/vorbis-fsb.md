# FMOD Vorbis in FSB5 (codec 15)

FSB5 is the sound container of clients 7.0 and later (including the x64 clients 15.0+); earlier
clients ship FSB4 — see [fsb4.md](fsb4.md).

**Status: verified.** Our own decoder (`crates/core/src/vorbis.rs`) was compared with the output of vgmstream
on 11 streams of the bank `Voice_Kvator_Phrases_3_rus.fsb` (mono and stereo, 48 kHz, 28.6 million samples):
the lengths are equal, the difference is at most 2 units of the least significant bit (50% of the samples are exactly equal;
the difference is in rounding and floating point precision). Another 62 streams from `SFX_Ambience`
and `Voice_Kvator_Phrases_2_2_rus.bsb` (including 22 kHz and other codebook sets) decode
without errors, without silence and without clipping; there is no reference for them. The four channel music
(`Music_Zone_*`) was not checked.

## FSB5 header (60 bytes, little endian)

Status: `verified` against the parser (`crates/core/src/fsb.rs`) and the banks listed above.

| Offset | Size | Field | Meaning |
|---|---|---|---|
| 0 | 4 | `magic` | `FSB5` |
| 4 | 4 | `version` | 0 or 1 (seen: 1) |
| 8 | 4 | `stream_count` | number of streams |
| 12 | 4 | `sample_headers_size` | bytes of the sample header table that follows the header |
| 16 | 4 | `name_table_size` | bytes of the name table after the sample headers (0 = no names) |
| 20 | 4 | `data_size` | bytes of audio data after the name table |
| 24 | 4 | `mode` | codec of the bank (15 Vorbis, 12 CELT, 7 IMA ADPCM, 2 PCM16) |
| 28 | 32 | `reserved` | zeros, a hash and a dummy; not used by the decoders here |
| 60 | 8 | first sample header | bit field: frequency index, channel layout (bits 5 to 6), data offset (bits 7 to 33, units of 32 bytes), sample count; see above |

Order after the header: sample headers, name table, audio data.

## How a stream is laid out

- The audio data of a stream starts at `bank data + stream offset` (27 bits, in units of 32 bytes
  in the sample header, bits 7 to 33; bit 6 of the word belongs to the channels field and is not part of the offset: on the mono music
  `Music_ASS.fsb` and `Music_Astral_hangar.fsb` it is set, while the data starts right after the tables); the length of a stream is the difference of the offsets of neighbouring streams.
- FMOD does **not store** the Vorbis headers (identification, comment, setup). An extra chunk
  of type 11 of the sample holds the CRC32 of the setup packet; the packet itself is taken from a table
  of known setups (codebooks, floors, residues, mappings, modes).
- Block sizes are fixed: short 256, long 2048. The sample rate and the number of channels come from
  the sample header (a chunk of type 1 sets the number of channels).
- Audio packets follow one another: `u16 length`, then a Vorbis packet without Ogg framing. A length of 0 or 0xFFFF
  means the end. The number of samples is limited by the value from the sample header.

## Table of setups

The whole table of vgmstream is built in: 161 setups (ISC licence; in vgmstream they were taken from
python-fsb5, which got them out of FMOD), compressed with zlib in `crates/core/data/vorbis_setups.bin.z`
(about 170 KB). The file is made by `scripts/dev/gen-vorbis-setups.py`; the attribution is in `NOTICE`. A test parses all
161 setups. A bank with an unknown CRC gives the error "not in the built-in list". The end to end check
against vgmstream was done on five setups from the supplied banks only; the other 156 pass
parsing but were not compared with a reference.

## What is implemented

The Vorbis I specification: codebooks (lookup tables 1 and 2), floor type 1, residues of types 0, 1 and 2,
mapping type 0 with square polar channel coupling, windows, the inverse MDCT through a fast
Fourier transform. Floor type 0 and non-standard block sizes are not supported.
The table `floor1_inverse_dB_table` is built as a geometric progression from 1.0649863e-7 to 1 (the way
libvorbis does it, up to the floating point error).

## Check on music

`Music_ASS.fsb` (158.7 s), `Music_Astral_hangar.fsb` (147.7 s) and all 90 streams of `Music_Zone.fsb` (48 kHz) decode
to the declared length. Before the offset fix the first packet was read shifted, the decoder returned a few hundred
samples and reported success; now a stream that ends before 98% of the declared length gives an error.

## Other FSB5 codecs

The codec number is in the `mode` field of the bank header: 1 to 5 PCM, 6 GC ADPCM, 7 IMA ADPCM, 8 VAG, 9 HE-VAG, 10 XMA, 11 MPEG,
12 CELT, 13 ATRAC9, 14 XWMA, 15 Vorbis. Supported: 15, 12, 7 and 2. The others give an error with the name of the codec; the bank can still be saved as a file.

### CELT (mode 12)

Status: `verified` for `Voice_*.bsb` of 18.0 (44100 Hz, stereo, frame 512). FMOD embeds CELT 0.11.0 (libcelt, Xiph, 2011-02-03), which is not compatible with the final Opus. Stream data: a sequence of packets `u32 magic 0xf30dc317`, `u32 size`, the packet (range coder). The frame size is not stored in the bank: it is taken from the set 512/1024/256/2048/128, the first for which `ceil(samples / frame) = number of packets` (512 by default). The length from the bank header trims the output. The decoder is a port of `libcelt` (float build, without the postfilter: it is switched off in the FMOD build, and the postfilter flag in a packet is treated as corruption) in `crates/core/src/celt`; the mode is built as `celt_mode_create(rate, frame)`. The output is 16 bit, rounded to even.

Check: the PCM of the first stream of `Voice_PraidenMale_Animation_rus.bsb` (76 packets, 38912 samples) was compared with a reference C decoder built from the same libcelt: the maximum difference is 1 LSB. Six `Voice_*` banks (477 streams, 1738 s) decode without errors. Not checked: other frame sizes, listening in the game; packets with the postfilter (not seen).

### PCM 16 bit (mode 2)

Status: `verified` on one bank (`Bank.bsb` of client 5.0: 22 050 Hz, mono, 2028 samples). The stream data is raw `i16` little endian, channels interleaved. The other PCM modes (1, 3, 4, 5) are not implemented.

### IMA ADPCM (mode 7)

Status: `verified`. Client 5.0 keeps its sounds in IMA ADPCM, client 7.0 keeps the same sounds in Vorbis (codec 15). The banks `AirElemental` (23 streams, mono, 44 100 Hz) and `Naira` (55 streams, stereo, 48 000 Hz) of both clients were compared stream by stream: the correlation of the PCM from IMA of 5.0 with the PCM from Vorbis of 7.0 is 0.957 to 0.998 (mono) and 0.962 to 0.993 (stereo); the difference is the loss of Vorbis itself. The block layout is the same as in FSB4 (`fsb4.md`): mono is a 36 byte block for 64 samples; stereo is a group of 72 bytes (two headers, then 4 bytes of data per channel). The length of a stream by the bank header is the number of samples; the last incomplete block is not decoded. The implementation reuses `fsb4::decode_ima`.

### More than two channels in CELT

Status: `verified` for 6 channels. FMOD codes channels as stereo pairs: 6 channels are three CELT decoders, and a frame is three packets in a row (pair 1, 2, 3). A stream has three times as many packets as a stereo stream of the same length (`Conquer_adaptive`: 82 947 packets, frame 512, 14 156 288 samples). Check: the third pair of channels of `Conquer_adaptive` (`Music_StartZones.fsb`, client 5.0) matches the stereo stream `Conquer_high` (correlation 0.98, equal level); the other pairs are other tracks of the adaptive music. All streams of `Music_StartZones.fsb` (14) and `Music_Ingame.fsb` (11) decode without errors. Output: the channels of the pairs follow one another (pair 1 left and right, pair 2, pair 3); the order against the 5.1 layout was not checked. An odd number of channels: the last decoder is mono (`draft`, not seen).

## Number of channels in FSB5

Bits 5 to 6 of the mode word of a sample are the channel layout field: 0 is mono, 1 is stereo, 2 is 6 channels, 3 is 8 channels (the value 3 did not occur in the samples, status: draft). The adaptive music tracks of client 18.0 (`Siege_warfare_adaptive`, `JungleAdaptive` and others) are 6 channel Vorbis. A chunk of type 1, if present, overrides the number of channels. A WAV with more than two channels is written with a WAVE_FORMAT_EXTENSIBLE header; MP3 mixes 5.1 and 7.1 down to stereo (quality loss).
