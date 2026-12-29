//! `.(ParticleAnimation).bin`: cached particle tracks (the engine's `ParticleSets`).
//!
//! The file is a zlib stream; the inflated data is a chunk list (`u32 id, u32 size`) whose
//! chunk 0 is the particle sets. A set is `u16 sprite count, u16 0, u32 offset of the emitter
//! table (relative to byte 4), u32 emitter count`; an emitter is 48 bytes (ten floats: the
//! position box `min xyz, size xyz`, the size box `min wh, size wh`, two zeros) and a table of
//! 12-byte particles (`u16 begin frame, u16 duration, u32 track offset relative to the particle,
//! u32 track size`). A track holds five channels: position (`3H`, normalised to the position
//! box), size (`2H`, normalised to the size box), rotation (`H`, 65536 per turn, wraps), colour
//! (`4B`, RGBA) and sprite (`B`). A channel is its key count (`u8`, `u16` when the particle
//! lasts more than 255 frames), the key times of all keys but the first (which is 0) in the
//! same width, then the values. The last key sits at the particle's duration. Values between
//! keys are interpolated by the engine with an 8-bit fraction. The layout is the one the
//! `allods-resource-exporter` reference decoded from `Animation.pdb` of client 1.1.02; it
//! was checked against the Cloud Pirates files `Cannon_Shot01` and `HitBody_Grade01`, where
//! every track is consumed exactly. The position and size are read as normalised to their
//! box (`min + size * value / 65535`); the emitters of the files checked have boxes of size
//! 0, so that reading is an assumption, not a checked fact.

use crate::error::{Error, Result};

/// Emitters of a file at most.
const MAX_EMITTERS: usize = 4_096;
/// Particles of a file at most.
const MAX_PARTICLES: usize = 2_000_000;
/// Keys of a channel at most.
const MAX_KEYS: usize = 4_096;

/// One keyed channel of a particle track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    /// Key times in frames: 0 first, then the stored times, then the particle's duration for
    /// the last key (the times of the first and the last key are not stored).
    pub times: Vec<u16>,
    /// The values, `components` numbers per key, as stored (unsigned).
    pub values: Vec<u32>,
    /// Numbers per value.
    pub components: usize,
}

impl Channel {
    fn parse(
        d: &[u8],
        mut at: usize,
        components: usize,
        value_width: usize,
        duration: u16,
    ) -> Result<(Self, usize)> {
        // The key count and the key times are a byte, or a u16 for a particle that lasts
        // more than 255 frames; the values have the width of their type.
        let wide = duration > 255;
        let read = |at: usize, width: usize| -> Result<u32> {
            let b = d
                .get(at..at + width)
                .ok_or_else(|| Error::format("particles: a channel is cut off"))?;
            Ok(match width {
                1 => u32::from(b[0]),
                _ => u32::from(u16::from_le_bytes([b[0], b[1]])),
            })
        };
        let (time_width, count) = (
            if wide { 2 } else { 1 },
            read(at, if wide { 2 } else { 1 })? as usize,
        );
        at += time_width;
        if count == 0 || count > MAX_KEYS {
            return Err(Error::format("particles: bad key count"));
        }
        // The first key is at 0 and the last at the duration; the times in between are stored.
        let mut times = vec![0u16];
        for _ in 2..count {
            times.push(read(at, time_width)? as u16);
            at += time_width;
        }
        let mut values = Vec::with_capacity(count * components);
        for _ in 0..count {
            for _ in 0..components {
                values.push(read(at, value_width)?);
                at += value_width;
            }
        }
        if times.len() > 1 {
            times.push(duration);
        }
        Ok((
            Channel {
                times,
                values,
                components,
            },
            at,
        ))
    }

    /// The value at `frame` between the keys, each component interpolated linearly; `wrap`
    /// lets a component run around 65536 (the rotation).
    fn sample(&self, frame: u16, wrap: bool) -> Vec<u32> {
        let last = self.times.len() - 1;
        let i = self
            .times
            .iter()
            .rposition(|&t| t <= frame)
            .unwrap_or(0)
            .min(last);
        let at = |k: usize| &self.values[k * self.components..(k + 1) * self.components];
        if i == last {
            return at(i).to_vec();
        }
        let (t0, t1) = (self.times[i], self.times[i + 1]);
        let f = i64::from(frame - t0) * 256 / i64::from(t1 - t0).max(1);
        at(i)
            .iter()
            .zip(at(i + 1))
            .map(|(&x, &y)| {
                let mut delta = i64::from(y) - i64::from(x);
                if wrap {
                    if delta > 32_767 {
                        delta -= 65_536;
                    }
                    if delta < -32_768 {
                        delta += 65_536;
                    }
                }
                let v = i64::from(x) + ((delta * f) >> 8);
                if wrap {
                    (v & 0xFFFF) as u32
                } else {
                    v.max(0) as u32
                }
            })
            .collect()
    }
}

/// One particle of an emitter: when it lives and how it moves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Particle {
    /// The frame the particle appears at.
    pub begin: u16,
    /// Frames it lives.
    pub duration: u16,
    /// Position in the emitter's position box, `3H`, each 0..=65535.
    pub position: Channel,
    /// Size in the emitter's size box, `2H`.
    pub scale: Channel,
    /// Rotation, `H`, 65536 per turn.
    pub rotation: Channel,
    /// Colour, `4B`, RGBA.
    pub color: Channel,
    /// Sprite index, `B`, held from key to key.
    pub sprite: Channel,
}

/// A particle at one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleFrame {
    /// Position in model space.
    pub position: [f32; 3],
    /// Width and height.
    pub size: [f32; 2],
    /// Rotation in radians.
    pub rotation: f32,
    /// Colour, 0..=1 per component.
    pub color: [f32; 4],
    /// Sprite index.
    pub sprite: u8,
}

impl Particle {
    /// The particle at `frame` counted from its begin; the last key is held beyond the end.
    #[must_use]
    pub fn frame(&self, frame: u16, bounds: &[f32; 10]) -> ParticleFrame {
        let frame = frame.min(self.duration);
        let lerp = |normalized: u32, min: f32, size: f32| min + size * normalized as f32 / 65_535.0;
        let p = self.position.sample(frame, false);
        let s = self.scale.sample(frame, false);
        let c = self.color.sample(frame, false);
        ParticleFrame {
            position: [
                lerp(p[0], bounds[0], bounds[3]),
                lerp(p[1], bounds[1], bounds[4]),
                lerp(p[2], bounds[2], bounds[5]),
            ],
            size: [
                lerp(s[0], bounds[6], bounds[8]),
                lerp(s[1], bounds[7], bounds[9]),
            ],
            rotation: self.rotation.sample(frame, true)[0] as f32 * std::f32::consts::TAU
                / 65_536.0,
            color: [
                c[0] as f32 / 255.0,
                c[1] as f32 / 255.0,
                c[2] as f32 / 255.0,
                c[3] as f32 / 255.0,
            ],
            sprite: self.sprite.sample(frame, false)[0] as u8,
        }
    }
}

/// One emitter: a box the particles move in, and its particles.
#[derive(Debug, Clone, PartialEq)]
pub struct Emitter {
    /// `min xyz, size xyz, min wh, size wh, 0, 0`.
    pub bounds: [f32; 10],
    /// The particles.
    pub particles: Vec<Particle>,
}

/// The particle sets of a file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParticleSets {
    /// How many sprites the effect uses (the atlas is a resource of its own).
    pub sprites: u16,
    /// The emitters.
    pub emitters: Vec<Emitter>,
}

impl ParticleSets {
    /// Reads chunk 0 of an inflated `.(ParticleAnimation).bin`.
    ///
    /// # Errors
    ///
    /// Fails when the data is not a consistent particle file.
    pub fn parse(inflated: &[u8]) -> Result<ParticleSets> {
        let (sprites, aux, rel, count) = head(inflated)?;
        if aux != 0 || count > MAX_EMITTERS as u32 {
            return Err(Error::format("particles: not a particle file"));
        }
        let table = 4 + rel as usize;
        let mut emitters = Vec::new();
        let mut total = 0usize;
        for e in 0..count as usize {
            let at = table + e * 48;
            let b = inflated
                .get(at..at + 48)
                .ok_or_else(|| Error::format("particles: emitter table is cut off"))?;
            let mut bounds = [0f32; 10];
            for (k, v) in bounds.iter_mut().enumerate() {
                *v = f32::from_le_bytes([b[k * 4], b[k * 4 + 1], b[k * 4 + 2], b[k * 4 + 3]]);
            }
            if bounds.iter().any(|v| !v.is_finite()) {
                return Err(Error::format("particles: emitter bounds are not finite"));
            }
            let (erel, n) = (
                u32::from_le_bytes([b[40], b[41], b[42], b[43]]),
                u32::from_le_bytes([b[44], b[45], b[46], b[47]]),
            );
            total += n as usize;
            if total > MAX_PARTICLES {
                return Err(Error::limit("particles: too many particles"));
            }
            let mut particles = Vec::new();
            for p in 0..n as usize {
                let at = at + 40 + erel as usize + p * 12;
                let Some(h) = inflated.get(at..at + 12) else {
                    return Err(Error::format("particles: particle table is cut off"));
                };
                let u16_at = |k: usize| u16::from_le_bytes([h[k], h[k + 1]]);
                let (begin, duration) = (u16_at(0), u16_at(2));
                let (prel, size) = (
                    u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as usize,
                    u32::from_le_bytes([h[8], h[9], h[10], h[11]]) as usize,
                );
                let track_at = at + 4 + prel;
                let track = inflated
                    .get(track_at..track_at + size)
                    .ok_or_else(|| Error::format("particles: a track is cut off"))?;
                let mut used = 0;
                let mut channel = |components, width| -> Result<Channel> {
                    let (c, next) = Channel::parse(track, used, components, width, duration)?;
                    used = next;
                    Ok(c)
                };
                let particle = Particle {
                    begin,
                    duration,
                    position: channel(3, 2)?,
                    scale: channel(2, 2)?,
                    rotation: channel(1, 2)?,
                    color: channel(4, 1)?,
                    sprite: channel(1, 1)?,
                };
                if used != size {
                    return Err(Error::format(
                        "particles: a track has unknown bytes at its end",
                    ));
                }
                particles.push(particle);
            }
            emitters.push(Emitter { bounds, particles });
        }
        Ok(ParticleSets { sprites, emitters })
    }

    /// The last frame any particle lives at.
    #[must_use]
    pub fn duration(&self) -> u16 {
        self.emitters
            .iter()
            .flat_map(|e| e.particles.iter())
            .map(|p| p.begin.saturating_add(p.duration))
            .max()
            .unwrap_or(0)
    }

    /// The particles alive at `frame`: the emitter index, the particle and its state.
    #[must_use]
    pub fn alive(&self, frame: u16) -> Vec<(usize, &Particle, ParticleFrame)> {
        let mut out = Vec::new();
        for (e, emitter) in self.emitters.iter().enumerate() {
            for p in &emitter.particles {
                if frame >= p.begin && frame <= p.begin.saturating_add(p.duration) {
                    out.push((e, p, p.frame(frame - p.begin, &emitter.bounds)));
                }
            }
        }
        out
    }
}

/// `sprites, 0, emitter table offset, emitter count`.
fn head(d: &[u8]) -> Result<(u16, u16, u32, u32)> {
    let b = d
        .get(..12)
        .ok_or_else(|| Error::format("particles: the file is shorter than its head"))?;
    let u16_at = |k: usize| u16::from_le_bytes([b[k], b[k + 1]]);
    let u32_at = |k: usize| u32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
    Ok((u16_at(0), u16_at(2), u32_at(4), u32_at(8)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A channel of a particle that lasts up to 255 frames: the key count, the byte times
    /// of keys 2.., then the values in the width of their type.
    fn channel(times: &[u16], values: &[u32], components: usize, width: usize) -> Vec<u8> {
        assert_eq!(times.len(), (values.len() / components).saturating_sub(2));
        let mut d = vec![(values.len() / components) as u8];
        for &t in times {
            d.push(t as u8);
        }
        for &v in values {
            if width == 1 {
                d.push(v as u8);
            } else {
                d.extend((v as u16).to_le_bytes());
            }
        }
        d
    }

    /// The track of a particle (five channels, see [`Particle`]).
    fn track() -> Vec<u8> {
        let mut track = Vec::new();
        // position 3H: one key; scale 2H: keys at 0, 10, 20; rotation H: one; colour 4B: keys
        // at 0, 5, 20; sprite B: one. The times of the first and the last key are not stored.
        track.extend(channel(&[], &[0, 32_768, 65_535], 3, 2));
        track.extend(channel(&[10], &[65_535, 65_535, 0, 0, 0, 0], 2, 2));
        track.extend(channel(&[], &[16_384], 1, 2));
        track.extend(channel(
            &[5],
            &[255, 0, 0, 255, 0, 0, 0, 128, 0, 0, 0, 128],
            4,
            1,
        ));
        track.extend(channel(&[], &[2], 1, 1));
        track
    }

    /// A particle table: `begin, duration, track offset, track size` per record (12 bytes),
    /// then the tracks. The offset counts from the offset field (byte 4 of the record).
    fn particle_table(particles: &[(u16, u16)]) -> Vec<u8> {
        let track = track();
        let mut d = Vec::new();
        for (p, &(begin, duration)) in particles.iter().enumerate() {
            let offset = 12 * (particles.len() - p) - 4;
            d.extend(begin.to_le_bytes());
            d.extend(duration.to_le_bytes());
            d.extend((offset as u32).to_le_bytes());
            d.extend((track.len() as u32).to_le_bytes());
        }
        for _ in particles {
            d.extend(&track);
        }
        d
    }

    /// One emitter with two particles of 20 frames: its table follows the record.
    fn file() -> Vec<u8> {
        let emitter_at = 12;
        let mut data = vec![0u8; emitter_at];
        data[0..2].copy_from_slice(&5u16.to_le_bytes());
        data[4..8].copy_from_slice(&8u32.to_le_bytes());
        data[8..12].copy_from_slice(&1u32.to_le_bytes());
        let bounds: [f32; 10] = [-1.0, -2.0, -3.0, 0.0, 0.0, 0.0, 0.5, 0.25, 0.0, 0.0];
        for v in bounds {
            data.extend(v.to_le_bytes());
        }
        data.extend(8u32.to_le_bytes());
        data.extend(2u32.to_le_bytes());
        data.extend(particle_table(&[(2, 20), (3, 20)]));
        data
    }

    #[test]
    fn reads_emitters_particles_and_samples_frames() {
        let sets = ParticleSets::parse(&file()).expect("particle file 1");
        assert_eq!(sets.sprites, 5);
        assert_eq!(sets.emitters.len(), 1);
        assert_eq!(sets.emitters[0].particles.len(), 2);
        assert_eq!(sets.duration(), 23);
        assert!(sets.alive(0).is_empty());
        let (_, _, state) = sets.alive(2)[0];
        assert_eq!(state.position, [-1.0, -2.0, -3.0]);
        assert_eq!(state.size, [0.5, 0.25]);
        assert_eq!(state.color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(state.sprite, 2);
        assert!((state.rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        // Local frame 10 of the first particle: the colour faded to alpha 128 (the size stays
        // at the box: it has no size); the second particle is alive from frame 3 to 23.
        assert_eq!(sets.alive(3).len(), 2);
        let (_, _, mid) = sets.alive(12)[0];
        assert_eq!(mid.size, [0.5, 0.25]);
        assert!((mid.color[3] - 128.0 / 255.0).abs() < 1e-6);
        assert_eq!(sets.alive(23).len(), 1);
        assert!(sets.alive(24).is_empty());
        // With boxes of size 2 (position) and 1 (size) the keys 0, 32768 and 65535 map onto
        // the start, the middle and the end: full size at the first frame, nothing from key 10 on.
        let mut data = file();
        for (k, v) in data[12..52].as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let value: f32 = match k {
                3..=5 => 2.0,
                8..=9 => 1.0,
                _ => 0.0,
            };
            v.copy_from_slice(&value.to_le_bytes());
        }
        let sets = ParticleSets::parse(&data).expect("particle file 2");
        let p = sets.alive(2)[0].2.position;
        assert!(
            (p[0] - 0.0).abs() < 1e-6 && (p[1] - 1.0).abs() < 1e-4 && (p[2] - 2.0).abs() < 1e-4
        );
        assert_eq!(sets.alive(2)[0].2.size, [1.0, 1.0]);
        assert_eq!(sets.alive(12)[0].2.size, [0.0, 0.0]);
    }

    #[test]
    fn damage_and_foreign_data_are_errors_not_panics() {
        assert!(ParticleSets::parse(&[]).is_err());
        let data = file();
        for cut in 0..data.len() {
            let _ = ParticleSets::parse(&data[..cut]);
        }
        let mut damaged = data.clone();
        for (i, b) in damaged.iter_mut().enumerate() {
            if i % 3 == 0 {
                *b = 0xFF;
            }
        }
        let _ = ParticleSets::parse(&damaged);
        // A track with bytes left over is refused.
        let mut data = file();
        let record = 12 + 48;
        let size = u32::from_le_bytes(data[record + 8..record + 12].try_into().expect("4")) + 1;
        data[record + 8..record + 12].copy_from_slice(&size.to_le_bytes());
        data.push(0);
        assert!(ParticleSets::parse(&data).is_err());
    }
}

#[cfg(test)]
mod real {
    use super::*;
    /// Reads the file named by `ADV_PARTICLE_SAMPLE` (a real client file) when it is set.
    #[test]
    fn real_file() {
        let Ok(path) = std::env::var("ADV_PARTICLE_SAMPLE") else {
            return;
        };
        let raw = std::fs::read(&path).expect("read");
        let data =
            crate::geometry::inflate(&raw, &crate::limits::Limits::default()).expect("inflate");
        let (id, size) = (
            u32::from_le_bytes(data[0..4].try_into().expect("4")),
            u32::from_le_bytes(data[4..8].try_into().expect("4")) as usize,
        );
        assert_eq!(id, 0);
        let sets = ParticleSets::parse(&data[8..8 + size]).expect("particle sets");
        eprintln!(
            "{}: sprites {} emitters {} particles {} duration {}",
            path,
            sets.sprites,
            sets.emitters.len(),
            sets.emitters
                .iter()
                .map(|e| e.particles.len())
                .sum::<usize>(),
            sets.duration()
        );
    }
}
