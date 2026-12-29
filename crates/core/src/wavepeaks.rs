//! The shape of a sound: per-bucket peaks of a 16-bit PCM WAV file, for a waveform picture
//! (`adv audio wave`) and for checks such as clipping and silence.

use crate::error::{Error, Result};

/// Peaks of a sound, mixed over all channels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peaks {
    /// Frames (samples per channel).
    pub frames: usize,
    /// Channels.
    pub channels: u16,
    /// Samples per second.
    pub rate: u32,
    /// `(lowest, highest)` sample of each bucket.
    pub buckets: Vec<(i16, i16)>,
    /// Largest absolute sample.
    pub peak: u16,
    /// Samples at full scale (clipped).
    pub clipped: usize,
}

impl Peaks {
    /// Length in seconds.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        if self.rate == 0 {
            0.0
        } else {
            self.frames as f64 / f64::from(self.rate)
        }
    }
}

fn u16at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn u32at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Reads a 16-bit PCM WAV file (plain or extensible) and cuts it into `buckets` parts.
///
/// # Errors
/// When the data is not a 16-bit PCM WAV file.
pub fn peaks(wav: &[u8], buckets: usize) -> Result<Peaks> {
    if wav.get(..4) != Some(b"RIFF") || wav.get(8..12) != Some(b"WAVE") {
        return Err(Error::format("not a WAV file"));
    }
    let (mut channels, mut rate, mut bits) = (0u16, 0u32, 0u16);
    let mut data: Option<&[u8]> = None;
    let mut at = 12usize;
    while at + 8 <= wav.len() {
        let id = &wav[at..at + 4];
        let len = u32at(wav, at + 4).unwrap_or(0) as usize;
        let body = at + 8;
        let end = body.saturating_add(len).min(wav.len());
        if id == b"fmt " {
            channels = u16at(wav, body + 2).unwrap_or(0);
            rate = u32at(wav, body + 4).unwrap_or(0);
            bits = u16at(wav, body + 14).unwrap_or(0);
        } else if id == b"data" {
            data = Some(&wav[body..end]);
            break;
        }
        at = end + (len & 1);
    }
    let data = data.ok_or_else(|| Error::format("the WAV file has no data"))?;
    if channels == 0 || bits != 16 {
        return Err(Error::format("only 16-bit PCM WAV files are read"));
    }
    let frame = usize::from(channels) * 2;
    let frames = data.len() / frame;
    let n = buckets.clamp(1, frames.max(1));
    let mut out = vec![(i16::MAX, i16::MIN); n];
    let (mut peak, mut clipped) = (0u16, 0usize);
    for f in 0..frames {
        let b = f * n / frames.max(1);
        for c in 0..usize::from(channels) {
            let o = f * frame + c * 2;
            let s = i16::from_le_bytes([data[o], data[o + 1]]);
            let slot = &mut out[b];
            slot.0 = slot.0.min(s);
            slot.1 = slot.1.max(s);
            peak = peak.max(s.unsigned_abs());
            if s == i16::MAX || s == i16::MIN {
                clipped += 1;
            }
        }
    }
    for s in &mut out {
        if s.0 > s.1 {
            *s = (0, 0);
        }
    }
    Ok(Peaks {
        frames,
        channels,
        rate,
        buckets: out,
        peak,
        clipped,
    })
}

/// The waveform as text: `rows` lines (odd), one column per bucket, `#` where the sound
/// reaches that height, `-` on the middle line.
#[must_use]
pub fn ascii(p: &Peaks, rows: usize) -> Vec<String> {
    let rows = rows.max(3) | 1;
    let mid = rows / 2;
    let scale = |v: i16| -> i32 { (i32::from(v) * mid as i32) / 32768 };
    let mut grid = vec![vec![' '; p.buckets.len()]; rows];
    for (x, (lo, hi)) in p.buckets.iter().enumerate() {
        let top = mid as i32 - scale(*hi);
        let bottom = mid as i32 - scale(*lo);
        for y in top.max(0)..=bottom.min(rows as i32 - 1) {
            grid[y as usize][x] = '#';
        }
        if grid[mid][x] == ' ' {
            grid[mid][x] = '-';
        }
    }
    grid.into_iter().map(|r| r.into_iter().collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsb::Pcm;

    fn wav(samples: Vec<i16>, channels: u32) -> Vec<u8> {
        Pcm {
            rate: 8000,
            channels,
            samples,
        }
        .to_wav()
    }

    #[test]
    fn peaks_of_a_ramp_and_clipping() {
        let s: Vec<i16> = (0..100)
            .map(|i| if i == 99 { i16::MAX } else { i * 100 })
            .collect();
        let p = peaks(&wav(s, 1), 4).unwrap();
        assert_eq!(p.frames, 100);
        assert_eq!(p.buckets.len(), 4);
        assert_eq!(p.buckets[0].0, 0);
        assert_eq!(p.buckets[3].1, i16::MAX);
        assert_eq!(p.clipped, 1);
        assert_eq!(p.peak, 32767);
        assert!((p.seconds() - 0.0125).abs() < 1e-9);
    }

    #[test]
    fn stereo_is_mixed_and_ascii_has_the_wanted_shape() {
        let mut s = Vec::new();
        for i in 0..64 {
            s.push(if i % 2 == 0 { 20000 } else { -20000 });
            s.push(0);
        }
        let p = peaks(&wav(s, 2), 8).unwrap();
        let art = ascii(&p, 9);
        assert_eq!(art.len(), 9);
        assert!(art.iter().all(|l| l.chars().count() == 8));
        assert!(art[0].trim().is_empty() || art[1].contains('#'));
        assert!(art[4].chars().all(|c| c == '#'));
    }

    #[test]
    fn bad_input_is_an_error_not_a_panic() {
        assert!(peaks(b"nope", 4).is_err());
        assert!(peaks(&wav(vec![], 1), 4).is_ok());
        let w = wav(vec![1, 2, 3, 4], 1);
        for cut in 0..w.len() {
            let _ = peaks(&w[..cut], 3);
        }
    }
}
