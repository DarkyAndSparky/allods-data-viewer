//! An AVI file writer for decoded videos: uncompressed 24-bit pictures (BI_RGB) and, when the
//! video has a soundtrack, 16-bit PCM. Every player and editor reads it; the price is size, there
//! is no compression. The planar YCbCr pictures of [`crate::video`] are converted with BT.601.

use std::io::{Seek, SeekFrom, Write};

use crate::video::{Frame, VideoMeta};
use crate::{Error, Result};

/// The format of a PCM soundtrack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcmFormat {
    /// Channels.
    pub channels: u16,
    /// Samples per second.
    pub rate: u32,
    /// Bits per sample (8 or 16).
    pub bits: u16,
}

impl PcmFormat {
    fn block(self) -> u32 {
        u32::from(self.channels) * u32::from(self.bits / 8)
    }
}

/// Reads a PCM WAV file: its format and the bytes of its data.
///
/// # Errors
///
/// Fails when the file is not a plain PCM WAV file.
pub fn parse_wav(d: &[u8]) -> Result<(PcmFormat, &[u8])> {
    let bad = || Error::Format("not a PCM WAV file".to_owned());
    if d.len() < 12 || &d[..4] != b"RIFF" || &d[8..12] != b"WAVE" {
        return Err(bad());
    }
    let mut at = 12usize;
    let mut fmt = None;
    while at + 8 <= d.len() {
        let size = u32::from_le_bytes([d[at + 4], d[at + 5], d[at + 6], d[at + 7]]) as usize;
        let body = at + 8;
        let end = body.saturating_add(size).min(d.len());
        match &d[at..at + 4] {
            b"fmt " if end - body >= 16 => {
                let w = |o: usize| u16::from_le_bytes([d[body + o], d[body + o + 1]]);
                let tag = w(0);
                let rate = u32::from_le_bytes([d[body + 4], d[body + 5], d[body + 6], d[body + 7]]);
                if tag != 1 && tag != 0xFFFE {
                    return Err(bad());
                }
                fmt = Some(PcmFormat {
                    channels: w(2),
                    rate,
                    bits: w(14),
                });
            }
            b"data" => {
                let f = fmt.ok_or_else(bad)?;
                if f.channels == 0 || !matches!(f.bits, 8 | 16) {
                    return Err(bad());
                }
                return Ok((f, &d[body..end]));
            }
            _ => {}
        }
        at = body.saturating_add(size.saturating_add(size & 1));
    }
    Err(bad())
}

/// BT.601 limited-range YCbCr to RGB, one picture to bottom-up BGR rows padded to four bytes.
#[must_use]
pub fn frame_to_bgr(meta: &VideoMeta, f: &Frame) -> Vec<u8> {
    let (w, h) = (f.width as usize, f.height as usize);
    let stride = (w * 3).div_ceil(4) * 4;
    let mut out = vec![0u8; stride * h];
    let cw = meta.chroma_width() as usize;
    let ch = meta.chroma_height() as usize;
    let clamp = |v: i32| v.clamp(0, 255) as u8;
    for y in 0..h {
        let row = &mut out[(h - 1 - y) * stride..][..w * 3];
        for x in 0..w {
            let yy = i32::from(f.planes[0][y * w + x]);
            let cx = (x >> meta.chroma_shift_x).min(cw.saturating_sub(1));
            let cy = (y >> meta.chroma_shift_y).min(ch.saturating_sub(1));
            let cb = i32::from(f.planes[1].get(cy * cw + cx).copied().unwrap_or(128)) - 128;
            let cr = i32::from(f.planes[2].get(cy * cw + cx).copied().unwrap_or(128)) - 128;
            let c = 298 * (yy - 16);
            row[x * 3] = clamp((c + 516 * cb + 128) >> 8);
            row[x * 3 + 1] = clamp((c - 100 * cb - 208 * cr + 128) >> 8);
            row[x * 3 + 2] = clamp((c + 409 * cr + 128) >> 8);
        }
    }
    out
}

fn u32le(v: u32) -> [u8; 4] {
    v.to_le_bytes()
}

/// Writes an AVI file chunk by chunk and patches the sizes in `finish`.
pub struct AviWriter<W: Write + Seek> {
    w: W,
    meta: VideoMeta,
    audio: Option<PcmFormat>,
    /// (offset of RIFF size, avih frames, video length, audio length, movi size, movi data start)
    pos: [u64; 6],
    index: Vec<([u8; 4], u32, u32)>,
    frames: u32,
    audio_bytes: u64,
    movi_start: u64,
}

impl<W: Write + Seek> AviWriter<W> {
    /// Starts a file for pictures of `meta` (and a soundtrack of the format `audio`).
    ///
    /// # Errors
    ///
    /// Fails when writing fails.
    pub fn new(mut w: W, meta: VideoMeta, audio: Option<PcmFormat>) -> Result<Self> {
        let io = |e: std::io::Error| Error::Io(e);
        let fps_den = meta.fps_den.max(1);
        let fps_num = meta.fps_num.max(1);
        let stride = (meta.width * 3).div_ceil(4) * 4;
        let image = stride * meta.height;
        let streams = 1 + u32::from(audio.is_some());
        let mut pos = [0u64; 6];
        w.write_all(b"RIFF").map_err(io)?;
        pos[0] = w.stream_position().map_err(io)?;
        w.write_all(&u32le(0)).map_err(io)?;
        w.write_all(b"AVI LIST").map_err(io)?;
        // hdrl size is known: avih (64) + video strl + audio strl.
        let strl_v = 12 + 8 + 56 + 8 + 40;
        let strl_a = if audio.is_some() {
            12 + 8 + 56 + 8 + 16
        } else {
            0
        };
        w.write_all(&u32le(4 + 64 + strl_v + strl_a)).map_err(io)?;
        w.write_all(b"hdrlavih").map_err(io)?;
        w.write_all(&u32le(56)).map_err(io)?;
        let micro = (1_000_000u64 * u64::from(fps_den) / u64::from(fps_num)) as u32;
        w.write_all(&u32le(micro)).map_err(io)?;
        w.write_all(&u32le(0)).map_err(io)?;
        w.write_all(&u32le(0)).map_err(io)?;
        w.write_all(&u32le(0x10)).map_err(io)?;
        pos[1] = w.stream_position().map_err(io)?;
        w.write_all(&u32le(0)).map_err(io)?;
        w.write_all(&u32le(0)).map_err(io)?;
        w.write_all(&u32le(streams)).map_err(io)?;
        w.write_all(&u32le(image)).map_err(io)?;
        w.write_all(&u32le(meta.width)).map_err(io)?;
        w.write_all(&u32le(meta.height)).map_err(io)?;
        w.write_all(&[0u8; 16]).map_err(io)?;
        // video stream list
        w.write_all(b"LIST").map_err(io)?;
        w.write_all(&u32le(strl_v - 8)).map_err(io)?;
        w.write_all(b"strlstrh").map_err(io)?;
        w.write_all(&u32le(56)).map_err(io)?;
        w.write_all(b"vids\0\0\0\0").map_err(io)?;
        w.write_all(&[0u8; 8]).map_err(io)?; // flags, priority, language
        w.write_all(&u32le(0)).map_err(io)?; // initial frames
        w.write_all(&u32le(fps_den)).map_err(io)?;
        w.write_all(&u32le(fps_num)).map_err(io)?;
        w.write_all(&u32le(0)).map_err(io)?; // start
        pos[2] = w.stream_position().map_err(io)?;
        w.write_all(&u32le(0)).map_err(io)?;
        w.write_all(&u32le(image)).map_err(io)?;
        w.write_all(&u32le(u32::MAX)).map_err(io)?;
        w.write_all(&u32le(0)).map_err(io)?;
        w.write_all(&[0u8; 8]).map_err(io)?;
        w.write_all(b"strf").map_err(io)?;
        w.write_all(&u32le(40)).map_err(io)?;
        w.write_all(&u32le(40)).map_err(io)?;
        w.write_all(&u32le(meta.width)).map_err(io)?;
        w.write_all(&u32le(meta.height)).map_err(io)?;
        w.write_all(&[1, 0, 24, 0]).map_err(io)?;
        w.write_all(&u32le(0)).map_err(io)?;
        w.write_all(&u32le(image)).map_err(io)?;
        w.write_all(&[0u8; 16]).map_err(io)?;
        if let Some(a) = audio {
            w.write_all(b"LIST").map_err(io)?;
            w.write_all(&u32le(strl_a - 8)).map_err(io)?;
            w.write_all(b"strlstrh").map_err(io)?;
            w.write_all(&u32le(56)).map_err(io)?;
            w.write_all(b"auds\0\0\0\0").map_err(io)?;
            w.write_all(&[0u8; 8]).map_err(io)?;
            w.write_all(&u32le(0)).map_err(io)?;
            w.write_all(&u32le(a.block())).map_err(io)?;
            w.write_all(&u32le(a.rate * a.block())).map_err(io)?;
            w.write_all(&u32le(0)).map_err(io)?;
            pos[3] = w.stream_position().map_err(io)?;
            w.write_all(&u32le(0)).map_err(io)?;
            w.write_all(&u32le(a.rate * a.block())).map_err(io)?;
            w.write_all(&u32le(u32::MAX)).map_err(io)?;
            w.write_all(&u32le(a.block())).map_err(io)?;
            w.write_all(&[0u8; 8]).map_err(io)?;
            w.write_all(b"strf").map_err(io)?;
            w.write_all(&u32le(16)).map_err(io)?;
            w.write_all(&1u16.to_le_bytes()).map_err(io)?;
            w.write_all(&a.channels.to_le_bytes()).map_err(io)?;
            w.write_all(&u32le(a.rate)).map_err(io)?;
            w.write_all(&u32le(a.rate * a.block())).map_err(io)?;
            w.write_all(&(a.block() as u16).to_le_bytes()).map_err(io)?;
            w.write_all(&a.bits.to_le_bytes()).map_err(io)?;
        }
        w.write_all(b"LIST").map_err(io)?;
        pos[4] = w.stream_position().map_err(io)?;
        w.write_all(&u32le(0)).map_err(io)?;
        w.write_all(b"movi").map_err(io)?;
        let movi_start = w.stream_position().map_err(io)? - 4;
        pos[5] = movi_start;
        Ok(Self {
            w,
            meta,
            audio,
            pos,
            index: Vec::new(),
            frames: 0,
            audio_bytes: 0,
            movi_start,
        })
    }

    fn chunk(&mut self, id: [u8; 4], data: &[u8]) -> Result<()> {
        let io = |e: std::io::Error| Error::Io(e);
        let at = self.w.stream_position().map_err(io)? - self.movi_start;
        let size =
            u32::try_from(data.len()).map_err(|_| Error::Format("chunk too large".to_owned()))?;
        self.w.write_all(&id).map_err(io)?;
        self.w.write_all(&u32le(size)).map_err(io)?;
        self.w.write_all(data).map_err(io)?;
        if data.len() % 2 == 1 {
            self.w.write_all(&[0]).map_err(io)?;
        }
        let at = u32::try_from(at)
            .map_err(|_| Error::Format("an AVI file is limited to 4 GiB".to_owned()))?;
        self.index.push((id, at, size));
        Ok(())
    }

    /// Adds one picture (converted) and `audio` bytes of the soundtrack that belong to it.
    ///
    /// # Errors
    ///
    /// Fails when writing fails or the file would pass 4 GiB.
    pub fn frame(&mut self, f: &Frame, audio: &[u8]) -> Result<()> {
        let bgr = frame_to_bgr(&self.meta, f);
        self.chunk(*b"00db", &bgr)?;
        self.frames += 1;
        if self.audio.is_some() && !audio.is_empty() {
            self.chunk(*b"01wb", audio)?;
            self.audio_bytes += audio.len() as u64;
        }
        Ok(())
    }

    /// Writes the index and the sizes, and gives the writer back.
    ///
    /// # Errors
    ///
    /// Fails when writing fails.
    pub fn finish(mut self) -> Result<W> {
        let io = |e: std::io::Error| Error::Io(e);
        let end = self.w.stream_position().map_err(io)?;
        let movi_size = u32::try_from(end - self.movi_start)
            .map_err(|_| Error::Format("an AVI file is limited to 4 GiB".to_owned()))?;
        self.w.write_all(b"idx1").map_err(io)?;
        self.w
            .write_all(&u32le(self.index.len() as u32 * 16))
            .map_err(io)?;
        for (id, at, size) in std::mem::take(&mut self.index) {
            self.w.write_all(&id).map_err(io)?;
            self.w.write_all(&u32le(0x10)).map_err(io)?;
            self.w.write_all(&u32le(at)).map_err(io)?;
            self.w.write_all(&u32le(size)).map_err(io)?;
        }
        let total = self.w.stream_position().map_err(io)?;
        let riff = u32::try_from(total - 8)
            .map_err(|_| Error::Format("an AVI file is limited to 4 GiB".to_owned()))?;
        let patch = |w: &mut W, at: u64, v: u32| -> Result<()> {
            w.seek(SeekFrom::Start(at)).map_err(io)?;
            w.write_all(&u32le(v)).map_err(io)
        };
        patch(&mut self.w, self.pos[0], riff)?;
        patch(&mut self.w, self.pos[1], self.frames)?;
        patch(&mut self.w, self.pos[2], self.frames)?;
        if let Some(a) = self.audio {
            patch(
                &mut self.w,
                self.pos[3],
                (self.audio_bytes / u64::from(a.block().max(1))) as u32,
            )?;
        }
        patch(&mut self.w, self.pos[4], movi_size)?;
        self.w.seek(SeekFrom::Start(total)).map_err(io)?;
        self.w.flush().map_err(io)?;
        Ok(self.w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta() -> VideoMeta {
        VideoMeta {
            width: 3,
            height: 2,
            chroma_shift_x: 1,
            chroma_shift_y: 1,
            fps_num: 10,
            fps_den: 1,
            frames: 2,
        }
    }

    fn frame(y: u8) -> Frame {
        Frame {
            width: 3,
            height: 2,
            planes: [vec![y; 6], vec![128; 2], vec![128; 2]],
        }
    }

    #[test]
    fn grey_pictures_become_padded_bottom_up_rows() {
        let bgr = frame_to_bgr(&meta(), &frame(235));
        assert_eq!(bgr.len(), 12 * 2);
        assert_eq!(&bgr[..3], &[255, 255, 255]);
        assert_eq!(&bgr[9..12], &[0, 0, 0], "row padding");
    }

    #[test]
    fn a_file_has_consistent_sizes_and_an_index() {
        let pcm = PcmFormat {
            channels: 1,
            rate: 8000,
            bits: 16,
        };
        let mut w =
            AviWriter::new(std::io::Cursor::new(Vec::new()), meta(), Some(pcm)).expect("start");
        w.frame(&frame(16), &[0u8; 1600]).expect("frame");
        w.frame(&frame(235), &[1u8; 1600]).expect("frame");
        let d = w.finish().expect("finish").into_inner();
        assert_eq!(&d[..4], b"RIFF");
        assert_eq!(
            u32::from_le_bytes([d[4], d[5], d[6], d[7]]) as usize,
            d.len() - 8
        );
        assert_eq!(&d[8..12], b"AVI ");
        assert!(d.windows(4).any(|w| w == b"idx1"));
        let frames = d.windows(4).position(|w| w == b"avih").expect("avih") + 8 + 16;
        assert_eq!(
            u32::from_le_bytes([d[frames], d[frames + 1], d[frames + 2], d[frames + 3]]),
            2
        );
    }

    #[test]
    fn wav_files_are_read_and_foreign_data_is_refused() {
        let mut wav = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&[1, 0, 2, 0]);
        wav.extend_from_slice(&44100u32.to_le_bytes());
        wav.extend_from_slice(&176_400u32.to_le_bytes());
        wav.extend_from_slice(&[4, 0, 16, 0]);
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&4u32.to_le_bytes());
        wav.extend_from_slice(&[1, 2, 3, 4]);
        let (f, d) = parse_wav(&wav).expect("wav");
        assert_eq!(
            (f.channels, f.rate, f.bits, d),
            (2, 44100, 16, &[1u8, 2, 3, 4][..])
        );
        assert!(parse_wav(b"nope").is_err());
        assert!(parse_wav(&[]).is_err());
    }

    #[test]
    fn a_decoded_test_video_becomes_an_avi_with_all_its_frames() {
        let data = crate::video::testutil::tiny_ogv();
        let mut stream =
            crate::video::VideoStream::open(&data, &crate::Limits::default()).expect("open");
        let meta = stream.meta();
        let mut w = AviWriter::new(std::io::Cursor::new(Vec::new()), meta, None).expect("start");
        let mut n = 0u64;
        while let Some(f) = stream.next_frame().expect("frame") {
            w.frame(&f, &[]).expect("write");
            n += 1;
        }
        let d = w.finish().expect("finish").into_inner();
        assert_eq!(n, meta.frames);
        assert_eq!(
            u32::from_le_bytes([d[4], d[5], d[6], d[7]]) as usize,
            d.len() - 8
        );
    }
}
