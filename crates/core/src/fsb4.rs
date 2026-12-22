//! FMOD sound banks, FSB4 variant (Cloud Pirates `.bsb`/`.fsb` from the first game generation).
//!
//! Layout (see `docs/formats/fsb4.md`): a 48 byte header, one sample header per stream
//! (normally 80 bytes), then the stream data one after another. Streams decode to 16-bit PCM
//! from IMA ADPCM (verified on a real mono bank) or raw PCM (draft: no sample seen).

use crate::error::{Error, Result};
use crate::fsb::{Bank, Pcm, Stream};
use crate::limits::Limits;

const HEADER_LEN: usize = 48;
/// Smallest sample header that holds every field read here.
const MIN_SAMPLE_HEADER: usize = 64;
const MODE_8BIT: u32 = 0x8;
const MODE_16BIT: u32 = 0x10;
const MODE_UNSIGNED: u32 = 0x80;
/// `FSOUND_DELTA`; FMOD 4 sets it on MPEG streams (checked against the data, see [`mpeg_frames`]).
const MODE_MPEG: u32 = 0x200;
const MODE_IMA_ADPCM: u32 = 0x0040_0000;
/// FMOD 3.33+ reuses this bit for `FSOUND_OGG`/`FSOUND_CELT`; the data of real streams starts
/// with the CELT packet magic, so it is CELT (checked on client 2.0 banks, 2026-12-14).
const MODE_CELT: u32 = 0x0800_0000;
/// Mode bits that select a compressed or console codec (IMA ADPCM and CELT are handled separately).
const MODE_OTHER_CODEC: u32 = 0xFFA0_0000;

const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const INDEX_DELTA: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
/// One IMA block of a channel: 4 header bytes and 32 bytes of nibbles.
const IMA_BLOCK: usize = 36;
const IMA_SAMPLES: usize = 64;

fn u16_at(d: &[u8], pos: usize) -> Option<u16> {
    d.get(pos..pos.checked_add(2)?)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(d: &[u8], pos: usize) -> Option<u32> {
    d.get(pos..pos.checked_add(4)?)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Parses an FSB4 bank (already unwrapped).
///
/// # Errors
/// [`Error::Format`] for a bad header or tables and data running past the end;
/// [`Error::Limit`] for an absurd stream count.
pub fn parse(d: &[u8], limits: &Limits) -> Result<Bank> {
    if d.len() < HEADER_LEN || &d[..4] != b"FSB4" {
        return Err(Error::format("missing FSB4 header"));
    }
    let bad = || Error::format("truncated FSB4 header");
    let count = u32_at(d, 4).ok_or_else(bad)? as usize;
    let shdr = u32_at(d, 8).ok_or_else(bad)? as usize;
    let version = u32_at(d, 16).ok_or_else(bad)?;
    let bank_mode = u32_at(d, 20).ok_or_else(bad)?;
    if count as u64 > limits.max_entries || count > d.len() {
        return Err(Error::limit(format!(
            "{count} streams does not fit the file"
        )));
    }
    let data_start = HEADER_LEN
        .checked_add(shdr)
        .filter(|&e| e <= d.len())
        .ok_or_else(|| Error::format("sample headers run past end of file"))?;
    let mut streams = Vec::with_capacity(count);
    let mut pos = HEADER_LEN;
    let mut data_pos = data_start;
    for i in 0..count {
        let size = usize::from(u16_at(d, pos).ok_or_else(bad)?);
        if size < MIN_SAMPLE_HEADER || pos + size > data_start {
            return Err(Error::format(format!("sample header {i} is malformed")));
        }
        let h = &d[pos..pos + size];
        let name_bytes = h.get(2..32).ok_or_else(bad)?;
        let end = name_bytes
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(name_bytes.len());
        let samples = u64::from(u32_at(h, 32).ok_or_else(bad)?);
        let data_len = u32_at(h, 36).ok_or_else(bad)? as usize;
        let mode = u32_at(h, 48).ok_or_else(bad)?;
        let freq = u32_at(h, 52).ok_or_else(bad)?;
        let channels = u32::from(u16_at(h, 62).ok_or_else(bad)?).max(1);
        // Streams follow one another. A placeholder bank (client 1.0 `Placeholder/Bank.bsb`:
        // three headers that each claim all 4096 data bytes of the bank) has no room for the
        // later streams; a stream that fits the data area on its own then shares the data from
        // its start, and a stream longer than the whole area is damaged.
        // FSB4 CELT streams are 32-byte aligned by FMOD (checked on client 2.0 `Chargen.bsb`:
        // 37/37 streams start with the CELT packet magic at `(data_pos + 31) & !31`, and the
        // last stream ends at the exact bank length).
        if mode & MODE_CELT != 0 {
            data_pos = (data_pos + 31) & !31;
        }
        let (offset, next) = match data_pos.checked_add(data_len).filter(|&e| e <= d.len()) {
            Some(end) => (data_pos, end),
            None if data_len > 0 && data_len <= d.len() - data_start => (data_start, data_pos),
            None => {
                return Err(Error::format(format!(
                    "data of stream {i} runs past end of file"
                )));
            }
        };
        // CELT extradata (libcelt version) sits right after the 80-byte sample header
        // (checked on client 2.0 `Chargen.bsb`: 84-byte headers, `0x80000009` at +80).
        let celt_lib = if mode & MODE_CELT != 0 && size > 80 {
            u32_at(h, 80).ok_or_else(bad)?
        } else {
            0
        };
        streams.push(Stream {
            name: String::from_utf8_lossy(&name_bytes[..end]).into_owned(),
            frequency: Some(freq).filter(|&f| f > 0),
            channels,
            samples,
            data_offset: offset,
            data_len,
            vorbis_crc: None,
            mode,
            celt_lib: Some(celt_lib).filter(|&v| v != 0),
        });
        data_pos = next;
        pos += size;
    }
    Ok(Bank {
        version,
        mode: bank_mode,
        streams,
        fsb4: true,
    })
    .map(|mut bank| {
        // FMOD writes the CELT extradata into the first sample header only (like vgmstream
        // notes); every CELT stream of the bank uses that libcelt version.
        let lib = bank
            .streams
            .iter()
            .find(|s| s.mode & MODE_CELT != 0 && s.celt_lib.is_some())
            .and_then(|s| s.celt_lib);
        for s in &mut bank.streams {
            if s.mode & MODE_CELT != 0 && s.celt_lib.is_none() {
                s.celt_lib = lib;
            }
        }
        bank
    })
}

struct ImaChannel {
    predictor: i32,
    index: i32,
}

impl ImaChannel {
    fn step(&mut self, nibble: u8) -> i16 {
        let step = STEPS[self.index as usize];
        let mut diff = step >> 3;
        if nibble & 1 != 0 {
            diff += step >> 2;
        }
        if nibble & 2 != 0 {
            diff += step >> 1;
        }
        if nibble & 4 != 0 {
            diff += step;
        }
        if nibble & 8 != 0 {
            diff = -diff;
        }
        self.predictor = (self.predictor + diff).clamp(-32768, 32767);
        self.index = (self.index + INDEX_DELTA[usize::from(nibble & 7)]).clamp(0, 88);
        self.predictor as i16
    }
}

/// One MPEG audio frame header (Layer III only).
struct MpegFrame {
    /// Length of the frame in bytes, header included.
    len: usize,
}

/// Reads the header at `pos`: MPEG 1, 2 or 2.5, Layer III, a legal bitrate and sample rate.
fn mpeg_header(d: &[u8], pos: usize) -> Option<MpegFrame> {
    let h = d.get(pos..pos.checked_add(4)?)?;
    if h[0] != 0xFF || h[1] & 0xE0 != 0xE0 {
        return None;
    }
    let version = (h[1] >> 3) & 3; // 3 = MPEG 1, 2 = MPEG 2, 0 = MPEG 2.5
    let layer = (h[1] >> 1) & 3; // 1 = Layer III
    let bitrate = usize::from(h[2] >> 4);
    let rate_index = usize::from((h[2] >> 2) & 3);
    let padding = usize::from((h[2] >> 1) & 1);
    if version == 1 || layer != 1 || bitrate == 0 || bitrate == 15 || rate_index == 3 {
        return None;
    }
    const KBPS_V1: [usize; 15] = [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    const KBPS_V2: [usize; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    const RATES: [[usize; 3]; 3] = [
        [44100, 48000, 32000],
        [22050, 24000, 16000],
        [11025, 12000, 8000],
    ];
    let (kbps, rate, per_frame) = match version {
        3 => (KBPS_V1[bitrate], RATES[0][rate_index], 144_000),
        2 => (KBPS_V2[bitrate], RATES[1][rate_index], 72_000),
        _ => (KBPS_V2[bitrate], RATES[2][rate_index], 72_000),
    };
    Some(MpegFrame {
        len: per_frame * kbps / rate + padding,
    })
}

/// True when the stream data begins with an MPEG Layer III frame (a leading non-MPEG
/// prefix of up to 256 bytes is allowed; found on 1.1.04.28 music banks, where the prefix
/// grows per stream up to ~180 bytes, 2026-12-22).
fn starts_with_mpeg(data: &[u8]) -> bool {
    first_mpeg(data).is_some()
}

/// The first MPEG frame of a stream: its offset (a leading prefix is tolerated) and the
/// frame. A second frame must follow right after (FMOD pads frames to an even size).
fn first_mpeg(data: &[u8]) -> Option<(usize, MpegFrame)> {
    for pos in 0..256.min(data.len()) {
        if let Some(f) = mpeg_header(data, pos)
            .filter(|f| (0..4).any(|gap| mpeg_header(data, pos + f.len + gap).is_some()))
        {
            return Some((pos, f));
        }
    }
    None
}

/// Name of the FSB4 sample mode flags, from the bits this project has seen on real streams
/// ([`MODE_8BIT`], [`MODE_16BIT`], [`MODE_UNSIGNED`], `0x40` stereo, [`MODE_MPEG`],
/// [`MODE_IMA_ADPCM`], [`MODE_CELT`]); for example `0x00500020 (IMA ADPCM, stereo)`. Bits not
/// named here are not interpreted: their meaning is not established. The kind of codec follows
/// the rule of [`decode`]: IMA ADPCM, then MPEG when the data starts with MP3 frames, then
/// CELT, then raw PCM, else another codec bit is set.
#[must_use]
pub fn mode_name(mode: u32, is_mpeg: bool) -> String {
    const STEREO: u32 = 0x40;
    let codec = if mode & MODE_IMA_ADPCM != 0 {
        "IMA ADPCM"
    } else if is_mpeg {
        "MPEG"
    } else if mode & MODE_CELT != 0 {
        "CELT"
    } else if mode & MODE_OTHER_CODEC == 0 && mode & (MODE_8BIT | MODE_16BIT) != 0 {
        if mode & MODE_16BIT != 0 {
            "PCM 16-bit"
        } else {
            "PCM 8-bit"
        }
    } else if mode & MODE_OTHER_CODEC != 0 || mode & MODE_MPEG != 0 {
        "other codec"
    } else {
        "unknown"
    };
    let mut parts = vec![codec.to_owned()];
    if mode & STEREO != 0 {
        parts.push("stereo".to_owned());
    }
    if mode & MODE_UNSIGNED != 0 {
        parts.push("unsigned".to_owned());
    }
    format!("{mode:#010x} ({})", parts.join(", "))
}

/// True when the stream is MPEG audio stored as it is (MP3 frames).
#[must_use]
pub fn is_mpeg(bank_bytes: &[u8], s: &Stream) -> bool {
    s.mode & MODE_MPEG != 0
        && s.mode & (MODE_IMA_ADPCM | MODE_8BIT | MODE_16BIT) == 0
        && bank_bytes
            .get(s.data_offset..s.data_offset.saturating_add(s.data_len))
            .is_some_and(starts_with_mpeg)
}

/// The MP3 frames of an MPEG stream, joined without the padding FMOD puts between them. The
/// result is an ordinary `.mp3` file and is the stream as stored, not a re-encode.
///
/// A frame is followed by 0 to 3 padding bytes; the next frame is the first header found there.
/// The scan ends at the first place without a frame (trailing padding of the stream).
///
/// # Errors
/// [`Error::Format`] when the data is outside the bank or holds no MPEG frame at all.
pub fn mpeg_frames(bank_bytes: &[u8], s: &Stream) -> Result<Vec<u8>> {
    let data = bank_bytes
        .get(s.data_offset..s.data_offset.saturating_add(s.data_len))
        .ok_or_else(|| Error::format("stream data is outside the bank"))?;
    let mut out = Vec::with_capacity(data.len());
    let Some((lead, _)) = first_mpeg(data) else {
        return Err(Error::format("stream holds no MPEG frame"));
    };
    let mut pos = lead;
    while let Some(f) = mpeg_header(data, pos) {
        let end = pos + f.len;
        let Some(frame) = data.get(pos..end) else {
            break;
        };
        out.extend_from_slice(frame);
        match (0..4).find(|gap| mpeg_header(data, end + gap).is_some()) {
            Some(gap) => pos = end + gap,
            None => break,
        }
    }
    if out.is_empty() {
        return Err(Error::format("no MPEG frame in the stream"));
    }
    Ok(out)
}

/// Decodes one stream of an FSB4 bank to PCM.
///
/// # Errors
/// [`Error::Unsupported`] for codecs other than IMA ADPCM and raw PCM, [`Error::Format`] for
/// data outside the bank.
pub fn decode(bank_bytes: &[u8], s: &Stream) -> Result<Pcm> {
    let data = bank_bytes
        .get(s.data_offset..s.data_offset.saturating_add(s.data_len))
        .ok_or_else(|| Error::format("stream data is outside the bank"))?;
    let rate = s
        .frequency
        .ok_or_else(|| Error::unsupported("unknown sample rate"))?;
    let channels = s.channels as usize;
    let samples = if s.mode & MODE_IMA_ADPCM != 0 {
        decode_ima(data, channels, s.samples)
    } else if s.mode & MODE_CELT != 0 {
        // The same packet framing as FSB5 mode 12, but two incompatible libcelt versions exist
        // (the version is in the sample header extradata, checked on client 2.0 `Chargen.bsb`).
        if s.celt_lib == Some(0x8000_0009) {
            return decode_celt061(data, rate, channels, s.samples);
        }
        // 0.11.0 (`0x80000010`) and banks without extradata: the decoder handles the
        // post-filter these streams carry.
        crate::fsb::decode_celt(data, rate, channels, s.samples)?
    } else if s.mode & MODE_OTHER_CODEC == 0 && s.mode & (MODE_8BIT | MODE_16BIT) != 0 {
        decode_pcm(data, channels, s.samples, s.mode)
    } else if is_mpeg(bank_bytes, s) {
        // At most one frame per 4 data bytes can exist, and the header says how many samples.
        let by_size = s.data_len / 4 + 1;
        let wanted = usize::try_from(s.samples).unwrap_or(usize::MAX);
        let pcm = crate::mp3dec::decode(
            &mpeg_frames(bank_bytes, s)?,
            wanted.min(by_size.saturating_mul(1152)),
        )?;
        return Ok(pcm);
    } else {
        return Err(Error::unsupported(format!(
            "FSB4 stream mode {:#010x} cannot be decoded here",
            s.mode
        )));
    };
    Ok(Pcm {
        rate,
        channels: s.channels,
        samples,
    })
}

/// Decodes an FSB4 CELT 0.6.1 stream (`celt_lib == 0x8000_0009`). FMOD stores one packet
/// per 512-sample frame, all of the same size `data_len / frames`, each wrapped in an
/// 8-byte header: u32 magic `0xf30dc317` and u32 payload length (`pkt - 8`; checked on
/// `Chargen.bsb` across mono and stereo streams). The payload goes to the libcelt 0.6.1
/// decoder unchanged.
fn decode_celt061(data: &[u8], rate: u32, channels: usize, frames: u64) -> Result<Pcm> {
    if rate != 44_100 || !(1..=2).contains(&channels) {
        return Err(Error::unsupported(format!(
            "FSB4 CELT 0.6.1 stream {rate} Hz / {channels} ch is not supported"
        )));
    }
    let frame_count = frames.div_ceil(512);
    if frame_count == 0 || !data.len().is_multiple_of(frame_count as usize) {
        return Err(Error::format(format!(
            "CELT data of {} bytes does not split into {frame_count} packets",
            data.len(),
        )));
    }
    let pkt = data.len() / frame_count as usize;
    let mut dec = crate::celt::Decoder061::new(channels);
    let mut pcm_f32 = Vec::with_capacity((frames as usize).saturating_mul(channels));
    for chunk in data.chunks(pkt).take(frame_count as usize) {
        // Strip the FMOD wrapper when it is present; a bank without it still decodes.
        let payload = if chunk.len() > 8
            && u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as usize
                == chunk.len() - 8
        {
            &chunk[8..]
        } else {
            chunk
        };
        pcm_f32.extend_from_slice(&dec.decode_frame(payload));
    }
    let wanted = usize::try_from(frames)
        .unwrap_or(usize::MAX)
        .saturating_mul(channels);
    pcm_f32.truncate(wanted);
    let samples: Vec<i16> = pcm_f32
        .into_iter()
        .map(|v| (v * 32767.0).round().clamp(-32768.0, 32767.0) as i16)
        .collect();
    Ok(Pcm {
        rate,
        channels: channels as u32,
        samples,
    })
}

/// IMA ADPCM as FMOD 4 stores it (the Microsoft multi-channel layout). A group of `36 * channels`
/// bytes holds 64 frames: first the 4 byte header of every channel (predictor `i16`, step index,
/// one reserved byte), then 8 rounds of 4 data bytes per channel, channel after channel. Each
/// channel's 32 data bytes are 64 nibbles; a channel gives 64 samples per group: the header
/// predictor, then the first 63 nibbles (the last nibble is not used).
///
/// Checked on real banks: mono (`World_ZE1_3D.bsb`) and stereo (`Interface.bsb`). Same-channel
/// blocks chain (the predictor after 63 nibbles is within one step of the next header) in 83 to
/// 85 % of the stereo blocks with this layout; with the channel blocks one after another, as it
/// was read until 0.1.89, it was 22 to 25 %.
pub(crate) fn decode_ima(data: &[u8], channels: usize, frames: u64) -> Vec<i16> {
    let group = IMA_BLOCK.saturating_mul(channels);
    let groups = data.len().checked_div(group).unwrap_or(0);
    let wanted = usize::try_from(frames).unwrap_or(usize::MAX);
    let total = groups.saturating_mul(IMA_SAMPLES).min(wanted);
    let mut out = vec![0i16; total.saturating_mul(channels)];
    for g in 0..groups {
        let base = g * group;
        for c in 0..channels {
            let Some(header) = data.get(base + 4 * c..base + 4 * c + 4) else {
                return out;
            };
            let mut st = ImaChannel {
                predictor: i32::from(i16::from_le_bytes([header[0], header[1]])),
                index: i32::from(header[2]).min(88),
            };
            for k in 0..IMA_SAMPLES {
                // The header predictor is the first sample of the block; the next 63 samples
                // come from the first 63 nibbles (the last nibble is not used).
                let v = if k == 0 {
                    st.predictor as i16
                } else {
                    let j = k - 1;
                    let byte_index = j / 2;
                    let at = base
                        + 4 * channels
                        + (byte_index / 4) * 4 * channels
                        + 4 * c
                        + byte_index % 4;
                    let Some(&byte) = data.get(at) else {
                        return out;
                    };
                    st.step(if j % 2 == 0 { byte & 15 } else { byte >> 4 })
                };
                let frame = g * IMA_SAMPLES + k;
                if frame < total {
                    out[frame * channels + c] = v;
                }
            }
        }
    }
    out
}

/// Raw interleaved 16-bit little endian PCM (FSB5 mode 2).
pub(crate) fn decode_pcm16(data: &[u8], channels: usize, frames: u64) -> Vec<i16> {
    decode_pcm(data, channels, frames, MODE_16BIT)
}

/// Raw interleaved PCM, 16-bit little endian or 8-bit (unsigned when flagged).
/// Draft: no real bank with this mode has been seen.
fn decode_pcm(data: &[u8], channels: usize, frames: u64, mode: u32) -> Vec<i16> {
    let wide = mode & MODE_16BIT != 0;
    let width = if wide { 2 } else { 1 };
    let available = data.len() / width / channels.max(1);
    let total = available.min(usize::try_from(frames).unwrap_or(usize::MAX));
    let count = total.saturating_mul(channels);
    if wide {
        data.as_chunks::<2>()
            .0
            .iter()
            .take(count)
            .map(|b| i16::from_le_bytes(*b))
            .collect()
    } else {
        data.iter()
            .take(count)
            .map(|&b| {
                let v = if mode & MODE_UNSIGNED != 0 {
                    i16::from(b) - 128
                } else {
                    i16::from(b as i8)
                };
                v << 8
            })
            .collect()
    }
}

#[cfg(test)]
pub(crate) mod testutil {
    /// One test stream: name, mode flags, frequency, channels, samples, data.
    pub type TestStream<'a> = (&'a str, u32, u32, u16, u32, Vec<u8>);

    /// Builds an FSB4 from test streams.
    pub fn build(streams: &[TestStream<'_>]) -> Vec<u8> {
        let mut headers = Vec::new();
        let mut data = Vec::new();
        for (name, mode, freq, ch, samples, bytes) in streams {
            let mut h = vec![0u8; 80];
            h[..2].copy_from_slice(&80u16.to_le_bytes());
            h[2..2 + name.len()].copy_from_slice(name.as_bytes());
            h[32..36].copy_from_slice(&samples.to_le_bytes());
            h[36..40].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
            h[48..52].copy_from_slice(&mode.to_le_bytes());
            h[52..56].copy_from_slice(&freq.to_le_bytes());
            h[62..64].copy_from_slice(&ch.to_le_bytes());
            headers.extend_from_slice(&h);
            data.extend_from_slice(bytes);
        }
        let mut out = b"FSB4".to_vec();
        for v in [
            streams.len() as u32,
            headers.len() as u32,
            data.len() as u32,
            0x0004_0000,
            0x20,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.resize(48, 0);
        out.extend_from_slice(&headers);
        out.extend_from_slice(&data);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::build;
    use super::*;

    fn ima_block(predictor: i16, index: u8, nibbles: u8) -> Vec<u8> {
        let mut b = predictor.to_le_bytes().to_vec();
        b.extend_from_slice(&[index, 0]);
        b.extend(std::iter::repeat_n(nibbles, 32));
        b
    }

    #[test]
    fn ima_block_follows_the_reference_step_rule() {
        // Index 0 (step 7), nibble 0b0111: diff = 0 + 1 + 3 + 7 = 11; the index rises by 8.
        let d = build(&[("a", 0x0050_0020, 44_100, 1, 64, ima_block(100, 0, 0x77))]);
        let b = parse(&d, &Limits::default()).expect("parse");
        assert_eq!(b.streams[0].name, "a");
        let pcm = decode(&d, &b.streams[0]).expect("decode");
        assert_eq!((pcm.rate, pcm.channels, pcm.samples.len()), (44_100, 1, 64));
        // The header predictor is the first sample of the block.
        assert_eq!(pcm.samples[0], 100);
        assert_eq!(pcm.samples[1], 111);
        // Index is 8 now (step 16): diff = 2 + 4 + 8 + 16 = 30.
        assert_eq!(pcm.samples[2], 141);
    }

    #[test]
    fn a_block_starts_with_its_header_and_uses_63_nibbles() {
        // Two blocks of silence nibbles (0): each block gives its predictor, then 63 samples that
        // only wander by the smallest step, so the second block's first sample is its own header.
        let mut data = ima_block(500, 0, 0x00);
        data.extend(ima_block(-300, 0, 0x00));
        let d = build(&[("a", MODE_IMA_ADPCM, 44_100, 1, 128, data)]);
        let b = parse(&d, &Limits::default()).expect("parse");
        let pcm = decode(&d, &b.streams[0]).expect("decode");
        assert_eq!(pcm.samples.len(), 128);
        assert_eq!((pcm.samples[0], pcm.samples[64]), (500, -300));
        // Nibble 0 at step 7 adds nothing (7 >> 3 is 0): a block stays at its predictor.
        assert!(pcm.samples[..64].iter().all(|&v| v == 500));
        assert!(pcm.samples[64..].iter().all(|&v| v == -300));
    }

    /// MPEG-1 Layer III, 128 kbps, 44.1 kHz frame (417 bytes, 418 with the padding bit).
    fn mp3_frame(padding: bool) -> Vec<u8> {
        let mut f = vec![0xFF, 0xFB, 0x90 | if padding { 2 } else { 0 }, 0x00];
        f.resize(if padding { 418 } else { 417 }, 0x5A);
        f
    }

    #[test]
    fn mpeg_stream_is_recognised_and_its_frames_are_joined_without_padding() {
        let mut data = mp3_frame(false);
        data.push(0); // FMOD pads to an even size
        data.extend(mp3_frame(true));
        data.extend(mp3_frame(false));
        data.extend([0u8; 3]); // trailing padding
        let d = build(&[("m", 0x1000_2240, 44_100, 2, 3 * 1152, data.clone())]);
        let b = parse(&d, &Limits::default()).expect("parse");
        assert!(is_mpeg(&d, &b.streams[0]));
        let mp3 = mpeg_frames(&d, &b.streams[0]).expect("frames");
        let mut want = mp3_frame(false);
        want.extend(mp3_frame(true));
        want.extend(mp3_frame(false));
        assert_eq!(mp3, want);
        let e = decode(&d, &b.streams[0]).expect_err("not PCM");
        assert!(e.to_string().contains("MP3"), "{e}");
    }

    /// Energy of `samples` (one channel of interleaved stereo) at `freq` Hz (Goertzel).
    fn tone_energy(samples: &[i16], channels: usize, ch: usize, rate: f64, freq: f64) -> f64 {
        let w = 2.0 * std::f64::consts::PI * freq / rate;
        let coeff = 2.0 * w.cos();
        let (mut s1, mut s2) = (0.0f64, 0.0f64);
        for f in samples.chunks(channels) {
            let s0 = f64::from(f[ch]) + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        s1 * s1 + s2 * s2 - coeff * s1 * s2
    }

    #[test]
    fn an_mpeg_stream_decodes_to_the_tone_that_was_encoded() {
        // One second of a 1 kHz tone, stereo, through the MP3 encoder of this crate.
        let rate = 44_100u32;
        let mut samples = Vec::new();
        for n in 0..rate {
            let v = ((f64::from(n) * 2.0 * std::f64::consts::PI * 1000.0 / f64::from(rate)).sin()
                * 12_000.0) as i16;
            samples.push(v);
            samples.push(v);
        }
        let mp3 = crate::fsb::Pcm {
            rate,
            channels: 2,
            samples,
        }
        .to_mp3()
        .expect("encode");
        let frames = 38usize;
        let d = build(&[("tone", 0x1000_2240, rate, 2, (frames * 1152) as u32, mp3)]);
        let b = parse(&d, &Limits::default()).expect("parse");
        assert!(is_mpeg(&d, &b.streams[0]));
        let pcm = decode(&d, &b.streams[0]).expect("decode");
        assert_eq!((pcm.rate, pcm.channels), (rate, 2));
        assert_eq!(pcm.samples.len(), frames * 1152 * 2);
        for ch in 0..2 {
            let at_tone = tone_energy(&pcm.samples, 2, ch, f64::from(rate), 1000.0);
            let elsewhere = tone_energy(&pcm.samples, 2, ch, f64::from(rate), 5000.0);
            assert!(
                at_tone > 200.0 * elsewhere,
                "channel {ch}: {at_tone} against {elsewhere}"
            );
        }
        // The WAV file of the stream has a header and the same samples.
        assert_eq!(pcm.to_wav().len(), 44 + pcm.samples.len() * 2);
    }

    #[test]
    fn a_wrong_sample_count_in_the_header_cannot_make_the_output_grow() {
        let mut data = mp3_frame(false);
        for _ in 0..4 {
            data.extend(mp3_frame(false));
        }
        // The header claims 4 billion samples; the data holds 5 frames at most.
        let d = build(&[("m", 0x1000_2240, 44_100, 2, u32::MAX, data)]);
        let b = parse(&d, &Limits::default()).expect("parse");
        if let Ok(pcm) = decode(&d, &b.streams[0]) {
            assert!(pcm.samples.len() <= 5 * 1152 * 2 * 2);
        }
    }

    #[test]
    fn a_mode_with_the_mpeg_bit_but_other_data_is_not_mpeg() {
        let d = build(&[("x", 0x1000_2240, 44_100, 2, 100, vec![0x11; 900])]);
        let b = parse(&d, &Limits::default()).expect("parse");
        assert!(!is_mpeg(&d, &b.streams[0]));
        assert!(mpeg_frames(&d, &b.streams[0]).is_err());
        let e = decode(&d, &b.streams[0]).expect_err("unsupported");
        assert!(e.to_string().contains("0x10002240"), "{e}");
    }

    #[test]
    fn truncated_mpeg_data_never_panics() {
        let mut data = mp3_frame(false);
        data.extend(mp3_frame(false));
        for cut in 0..data.len() {
            let d = build(&[("m", 0x1000_2240, 44_100, 2, 2304, data[..cut].to_vec())]);
            if let Ok(b) = parse(&d, &Limits::default()) {
                let _ = is_mpeg(&d, &b.streams[0]);
                let _ = mpeg_frames(&d, &b.streams[0]);
            }
        }
    }

    #[test]
    fn length_is_cut_to_the_declared_samples() {
        let d = build(&[("a", MODE_IMA_ADPCM, 22_050, 1, 10, ima_block(0, 0, 0))]);
        let b = parse(&d, &Limits::default()).expect("parse");
        assert_eq!(decode(&d, &b.streams[0]).expect("decode").samples.len(), 10);
    }

    /// A stereo group: both headers, then 8 rounds of 4 bytes per channel.
    fn ima_stereo_group(left: (i16, u8, u8), right: (i16, u8, u8)) -> Vec<u8> {
        let mut g = Vec::new();
        for (p, i, _) in [left, right] {
            g.extend(p.to_le_bytes());
            g.extend([i, 0]);
        }
        for _ in 0..8 {
            g.extend([left.2; 4]);
            g.extend([right.2; 4]);
        }
        g
    }

    #[test]
    fn stereo_group_has_both_headers_first_and_data_in_chunks_of_four_bytes() {
        // Left: predictor 1000, nibbles 0x99 (negative); right: predictor -1000, nibbles 0x11
        // (positive, the same size). The two channels must not mix.
        let data = ima_stereo_group((1000, 0, 0x99), (-1000, 0, 0x11));
        assert_eq!(data.len(), 72);
        let d = build(&[("s", MODE_IMA_ADPCM, 44_100, 2, 64, data)]);
        let b = parse(&d, &Limits::default()).expect("parse");
        let pcm = decode(&d, &b.streams[0]).expect("decode");
        assert_eq!(pcm.samples.len(), 128);
        // The header predictors are the first frame.
        assert_eq!((pcm.samples[0], pcm.samples[1]), (1000, -1000));
        // The first nibble moves the channels by the same amount in opposite directions.
        assert_eq!(pcm.samples[2] - 1000, -(pcm.samples[3] + 1000));
    }

    #[test]
    fn stereo_channels_follow_their_own_data_chunks() {
        // Distinct data for the two channels in every one of the 8 rounds: the left channel
        // uses nibble 0xF (large step up), the right one nibble 0x0 (no change): their sample
        // paths must be different from the first sample after the header on.
        let data = ima_stereo_group((0, 0, 0x77), (0, 0, 0x00));
        let d = build(&[("s", MODE_IMA_ADPCM, 44_100, 2, 64, data)]);
        let b = parse(&d, &Limits::default()).expect("parse");
        let pcm = decode(&d, &b.streams[0]).expect("decode");
        let left: Vec<i16> = pcm.samples.iter().step_by(2).copied().collect();
        let right: Vec<i16> = pcm.samples.iter().skip(1).step_by(2).copied().collect();
        assert!(left[63] > 100, "left rises: {}", left[63]);
        assert!(right.iter().all(|&v| v == 0), "right stays silent");
    }

    #[test]
    fn raw_pcm16_is_copied() {
        let bytes: Vec<u8> = [1i16, -2, 3].iter().flat_map(|v| v.to_le_bytes()).collect();
        let d = build(&[("p", MODE_16BIT | 0x20, 8000, 1, 3, bytes)]);
        let b = parse(&d, &Limits::default()).expect("parse");
        assert_eq!(
            decode(&d, &b.streams[0]).expect("decode").samples,
            [1, -2, 3]
        );
    }

    #[test]
    fn headers_that_all_claim_the_whole_data_share_it() {
        // Client 1.0 `Placeholder/Bank.bsb`: three headers, each with the length of all the
        // data in the bank. Streams after the first cannot follow it; they share its data.
        let pcm: Vec<u8> = [1i16, -2, 3, 4]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let mode = 0x0008_0130;
        let mut d = build(&[
            ("a", mode, 22_050, 1, 4, pcm.clone()),
            ("b", mode, 22_050, 1, 4, pcm.clone()),
            ("c", mode, 22_050, 1, 4, pcm.clone()),
        ]);
        let data_start = 48 + 3 * 80;
        d.truncate(data_start + pcm.len());
        let b = parse(&d, &Limits::default()).expect("parse");
        assert_eq!(b.streams.len(), 3);
        for s in &b.streams {
            assert_eq!(decode(&d, s).expect("decode").samples, [1, -2, 3, 4]);
        }
        assert_eq!(b.streams[2].data_offset, data_start);
    }

    #[test]
    fn a_stream_longer_than_all_the_data_is_still_an_error() {
        let mut d = build(&[("a", 0x0008_0130, 22_050, 1, 4, vec![0; 8])]);
        d[48 + 36..48 + 40].copy_from_slice(&9u32.to_le_bytes());
        assert!(parse(&d, &Limits::default()).is_err());
    }

    #[test]
    fn other_codecs_are_refused_by_name() {
        let d = build(&[("m", 0x0020_0020, 8000, 1, 3, vec![0; 4])]);
        let b = parse(&d, &Limits::default()).expect("parse");
        let e = decode(&d, &b.streams[0]).expect_err("unsupported");
        assert!(e.to_string().contains("0x00200020"), "{e}");
    }

    #[test]
    fn mode_names_follow_the_flags_seen_on_real_streams() {
        assert_eq!(mode_name(0x0050_0020, false), "0x00500020 (IMA ADPCM)");
        assert_eq!(
            mode_name(0x2040_2040, false),
            "0x20402040 (IMA ADPCM, stereo)"
        );
        assert_eq!(mode_name(0x1000_2240, true), "0x10002240 (MPEG, stereo)");
        // The MPEG bit without MP3 frames is not called MPEG.
        assert_eq!(
            mode_name(0x1000_2240, false),
            "0x10002240 (other codec, stereo)"
        );
        assert_eq!(mode_name(0x0008_0130, false), "0x00080130 (PCM 16-bit)");
        assert_eq!(mode_name(0x0010_2130, false), "0x00102130 (PCM 16-bit)");
        assert_eq!(
            mode_name(0x0000_0008 | MODE_UNSIGNED, false),
            "0x00000088 (PCM 8-bit, unsigned)"
        );
        assert_eq!(mode_name(0x0800_0000, false), "0x08000000 (CELT)");
        assert_eq!(mode_name(0x0800_0400, false), "0x08000400 (CELT)");
        assert_eq!(mode_name(0, false), "0x00000000 (unknown)");
    }

    #[test]
    fn celt_streams_decode_like_in_fsb5() {
        // The packet framing is the one of FSB5 mode 12: the data starts with the packet
        // magic, then the packet size, then the packet. The packets here are silence of the
        // test encoder (see fsb::tests::celt_stream), as in the synthetic FSB5 tests.
        let mut data = crate::fsb::CELT_PACKET_MAGIC.to_le_bytes().to_vec();
        data.extend_from_slice(&40u32.to_le_bytes());
        data.extend_from_slice(&[0u8; 40]);
        data.extend_from_slice(&crate::fsb::CELT_PACKET_MAGIC.to_le_bytes());
        data.extend_from_slice(&40u32.to_le_bytes());
        data.extend_from_slice(&[0u8; 40]);
        let d = build(&[("c", MODE_CELT, 44_100, 1, 1024, data)]);
        let b = parse(&d, &Limits::default()).expect("parse");
        let pcm = decode(&d, &b.streams[0]).expect("decode");
        assert_eq!(
            (pcm.rate, pcm.channels, pcm.samples.len()),
            (44_100, 1, 1024)
        );
    }

    #[test]
    fn celt_mode_without_packets_is_an_error() {
        let d = build(&[("c", MODE_CELT, 44_100, 1, 64, vec![0u8; 64])]);
        let b = parse(&d, &Limits::default()).expect("parse");
        let e = decode(&d, &b.streams[0]).expect_err("no packets");
        assert!(e.to_string().contains("no CELT packets"), "{e}");
    }

    #[test]
    fn truncated_and_corrupted_banks_are_errors() {
        let d = build(&[("a", MODE_IMA_ADPCM, 44_100, 1, 64, ima_block(0, 0, 0))]);
        for cut in [3, 47, 60, d.len() - 1] {
            assert!(parse(&d[..cut], &Limits::default()).is_err(), "cut {cut}");
        }
        let mut bad = d.clone();
        bad[48..50].copy_from_slice(&10u16.to_le_bytes());
        assert!(parse(&bad, &Limits::default()).is_err());
        let mut huge = d;
        huge[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(&huge, &Limits::default()).is_err());
    }

    #[test]
    fn damaged_index_byte_is_clamped_not_a_panic() {
        let d = build(&[("a", MODE_IMA_ADPCM, 44_100, 1, 64, ima_block(0, 255, 0xFF))]);
        let b = parse(&d, &Limits::default()).expect("parse");
        assert_eq!(decode(&d, &b.streams[0]).expect("decode").samples.len(), 64);
    }
}
