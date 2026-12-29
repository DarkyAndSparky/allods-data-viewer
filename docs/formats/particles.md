# `.(ParticleAnimation).bin`: cached particle tracks

Status: **verified** for the layout of the file (every track of the samples is consumed exactly,
nothing left over) and **draft** for the meaning of the position and size keys (see "Open
questions"). The layout is the one the `allods-resource-exporter` reference (class A, MIT) decoded
from `Animation.pdb` of client 1.1.02; here it was re-checked on files of Cloud Pirates 1.2.3.0.
Reader: `adv_core::particles`, command `adv fx info`.

Samples (Cloud Pirates 1.2.3.0, `Solo_SFX_Cannons.Mini.pak`, inflated):

| File | Inflated | Sprites | Emitters | Particles | Frames |
|---|---|---|---|---|---|
| `Cannon_Shot01.(ParticleAnimation).bin` | 45 904 bytes | 3 | 4 (16, 5, 19, 1 particles) | 41 | 89 |
| `HitBody_Grade01.(ParticleAnimation).bin` | 276 108 bytes | 20 | 11 | 945 | 60 |

The file is a zlib stream. The inflated data is a chunk list (`u32 id, u32 size`, the body
after each head); the particle sets are chunk 0 and the only chunk in the samples.

## Chunk 0

| Offset | Type | Meaning | Status |
|---|---|---|---|
| 0 | `u16` | sprite count of the effect | verified |
| 2 | `u16` | 0 | verified |
| 4 | `u32` | offset of the emitter table, relative to byte 4 (8 in the samples) | verified |
| 8 | `u32` | emitter count | verified |
| 4 + offset | `48` bytes each | the emitters | verified |

An emitter record:

| Offset | Type | Meaning |
|---|---|---|
| 0 | `10 × f32` | the position box (`min x y z`, `size x y z`) and the sprite size box (`min w h`, `size w h`); two zeros |
| 40 | `u32` | offset of the particle table, relative to byte 40 of the record |
| 44 | `u32` | particle count |

A particle record (12 bytes; the records of an emitter are contiguous, the tracks follow):

| Offset | Type | Meaning |
|---|---|---|
| 0 | `u16` | the frame the particle appears at |
| 2 | `u16` | the frames it lives |
| 4 | `u32` | offset of the track, relative to byte 4 of the record |
| 8 | `u32` | size of the track in bytes |

## The track

Five channels in this order, one after the other without padding:

| Channel | Value type | Content |
|---|---|---|
| position | `3 × u16` | where the particle is inside the position box |
| size | `2 × u16` | the size inside the size box |
| rotation | `u16` | the angle, 65536 per turn |
| colour | `4 × u8` | RGBA |
| sprite | `u8` | the sprite index, held from key to key |

A channel: the key count (`u8`; a `u16` when the particle lives more than 255 frames), then the
key times of the keys between the first and the last one (`u8` or `u16`, as the count, in
order): the first key is at frame 0 and the last key at the particle's duration, and neither
time is stored; then the values of every key.

Between two keys the engine interpolates with an 8-bit fraction: `v = a + (b - a) * f >> 8`
with `f = (frame - ta) * 256 / (tb - ta)`; the rotation wraps around 65536.

## What the file does not hold

The frame rate, the sprite atlas, the blend mode, whether the particles follow the object or the
world, the velocity and the emitter names are not in the file; they are fields of the
`ParticleAnimation` record of the resource database (`shape-ParticleAnimation.txt` of the
Cloud Pirates campaign lists its fields).

## Open questions

- The position and size keys are read as normalised to their box (`min + size * key / 65535`).
  Every emitter of the samples has a box of size 0, so the particles of one emitter sit at one
  point and the keys do not move them; where the per-particle spread of a shot comes from (the
  emitter record, a random seed) is not known. The reference exporter multiplies the raw key by
  the size without normalising.
- The two zeros at the end of the emitter record and the `u16 0` at byte 2 of the chunk were 0 in
  every sample.
