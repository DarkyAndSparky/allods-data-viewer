//! Writing textures back: DXT compression, mip levels, `.dds` and `.png` input, texture `.bin` output.
//!
//! The encoder fits the two end colours of a block along its main colour axis and refines them
//! once by least squares. It is lossy; a `.dds` that already has the right format is copied as is.

use std::io::Write;

use flate2::{Compression, write::ZlibEncoder};

use crate::error::{Error, Result};
use crate::texture::{Dxt, Level, level_dims};

/// The largest side accepted from an input picture.
const MAX_SIDE: u32 = 16_384;

/// A picture as RGBA bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub data: Vec<u8>,
}

/// A parsed `.dds` with block compressed levels, largest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dds {
    /// Width of level 0.
    pub width: u32,
    /// Height of level 0.
    pub height: u32,
    /// Block format.
    pub format: Dxt,
    /// Level data, level 0 first.
    pub levels: Vec<Vec<u8>>,
}

fn check_dims(width: u32, height: u32) -> Result<()> {
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(Error::limit(format!("picture size {width}x{height}")));
    }
    Ok(())
}

/// Reads a `.png` of any colour type into 8-bit RGBA.
///
/// # Errors
///
/// Fails on a damaged file or a picture larger than 16384 pixels on a side.
pub fn read_png(bytes: &[u8]) -> Result<Rgba> {
    let bad = |e: png::DecodingError| Error::format(format!("png: {e}"));
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(bad)?;
    let (width, height) = (reader.info().width, reader.info().height);
    check_dims(width, height)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| Error::limit("png is too large"))?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(bad)?;
    buf.truncate(info.buffer_size());
    let data = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err(Error::format("png: palette was not expanded")),
    };
    Ok(Rgba {
        width,
        height,
        data,
    })
}

/// Reads a DXT1, DXT3 or DXT5 `.dds` (a single 2D picture).
///
/// # Errors
///
/// Fails on another pixel format or a file shorter than its header says.
pub fn read_dds(bytes: &[u8]) -> Result<Dds> {
    let word = |at: usize| -> Result<u32> {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or_else(|| Error::format("dds: truncated header"))
    };
    if bytes.get(..4) != Some(b"DDS ".as_slice()) || word(4)? != 124 {
        return Err(Error::format("not a dds file"));
    }
    let (height, width) = (word(12)?, word(16)?);
    check_dims(width, height)?;
    let format = match bytes.get(84..88) {
        Some(b"DXT1") => Dxt::Dxt1,
        Some(b"DXT3") => Dxt::Dxt3,
        Some(b"DXT5") => Dxt::Dxt5,
        _ => {
            return Err(Error::format(
                "dds: only DXT1, DXT3 and DXT5 are supported (save it in one of them)",
            ));
        }
    };
    let count = word(28)?.clamp(1, 15);
    let mut levels = Vec::new();
    let mut at = 128usize;
    for k in 0..count {
        let (w, h) = level_dims(width, height, k as i32);
        let size = usize::try_from(format.level_size(w, h))
            .map_err(|_| Error::limit("dds: level too large"))?;
        let data = bytes
            .get(at..at + size)
            .ok_or_else(|| Error::format(format!("dds: level {k} runs past end")))?;
        levels.push(data.to_vec());
        at += size;
    }
    Ok(Dds {
        width,
        height,
        format,
        levels,
    })
}

/// The picture at half size (box filter; a side of 1 stays 1).
#[must_use]
pub fn half(src: &Rgba) -> Rgba {
    let (width, height) = ((src.width / 2).max(1), (src.height / 2).max(1));
    let at = |x: u32, y: u32, c: usize| {
        let x = x.min(src.width - 1) as usize;
        let y = y.min(src.height - 1) as usize;
        u32::from(src.data[(y * src.width as usize + x) * 4 + c])
    };
    let mut data = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        for x in 0..width {
            for c in 0..4 {
                let sum = at(2 * x, 2 * y, c)
                    + at(2 * x + 1, 2 * y, c)
                    + at(2 * x, 2 * y + 1, c)
                    + at(2 * x + 1, 2 * y + 1, c);
                data.push(((sum + 2) / 4) as u8);
            }
        }
    }
    Rgba {
        width,
        height,
        data,
    }
}

fn to565(c: [f32; 3]) -> u16 {
    let q = |v: f32, max: f32| (v.clamp(0.0, 255.0) * max / 255.0).round() as u16;
    (q(c[0], 31.0) << 11) | (q(c[1], 63.0) << 5) | q(c[2], 31.0)
}

fn from565(c: u16) -> [f32; 3] {
    let (r, g, b) = ((c >> 11) & 31, (c >> 5) & 63, c & 31);
    [
        f32::from((r << 3) | (r >> 2)),
        f32::from((g << 2) | (g >> 4)),
        f32::from((b << 3) | (b >> 2)),
    ]
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum()
}

/// Picks indices for the given end points; returns them with the total error.
/// `weights[i]` is the share of the second end point in palette entry `i`.
fn assign(
    pixels: &[[f32; 3]; 16],
    used: &[bool; 16],
    c0: u16,
    c1: u16,
    weights: &[f32],
) -> ([u8; 16], f32) {
    let (a, b) = (from565(c0), from565(c1));
    let palette: Vec<[f32; 3]> = weights
        .iter()
        .map(|&w| std::array::from_fn(|i| a[i] * (1.0 - w) + b[i] * w))
        .collect();
    let mut index = [3u8; 16];
    let mut total = 0.0;
    for p in 0..16 {
        if !used[p] {
            continue;
        }
        let mut best = (0, f32::MAX);
        for (i, colour) in palette.iter().enumerate() {
            let d = dist(pixels[p], *colour);
            if d < best.1 {
                best = (i, d);
            }
        }
        index[p] = best.0 as u8;
        total += best.1;
    }
    (index, total)
}

/// One 8-byte colour block. With `punch` (DXT1 only) pixels with alpha below 128 become
/// transparent and the block uses the three colour mode.
fn color_block(block: &[[u8; 4]; 16], punch: bool) -> [u8; 8] {
    let pixels: [[f32; 3]; 16] =
        std::array::from_fn(|i| std::array::from_fn(|c| f32::from(block[i][c])));
    let used: [bool; 16] = std::array::from_fn(|i| !punch || block[i][3] >= 128);
    let transparent = used.iter().any(|u| !u);
    let weights: &[f32] = if transparent {
        &[0.0, 1.0, 0.5]
    } else {
        &[0.0, 1.0, 1.0 / 3.0, 2.0 / 3.0]
    };
    let count = used.iter().filter(|u| **u).count();
    let mut out = [0u8; 8];
    if count == 0 {
        out[4..].fill(0xFF);
        return out;
    }
    let chosen = || (0..16).filter(|&i| used[i]);
    let mean: [f32; 3] =
        std::array::from_fn(|c| chosen().map(|i| pixels[i][c]).sum::<f32>() / count as f32);
    // Main axis of the colours: a few power iterations on the covariance matrix.
    let mut cov = [[0.0f32; 3]; 3];
    for i in chosen() {
        for r in 0..3 {
            for c in 0..3 {
                cov[r][c] += (pixels[i][r] - mean[r]) * (pixels[i][c] - mean[c]);
            }
        }
    }
    let mut axis = [0.577f32; 3];
    for _ in 0..8 {
        let next: [f32; 3] = std::array::from_fn(|r| (0..3).map(|c| cov[r][c] * axis[c]).sum());
        let len = next.iter().map(|v| v * v).sum::<f32>().sqrt();
        if len < 1e-6 {
            break;
        }
        axis = next.map(|v| v / len);
    }
    let along = |i: usize| {
        (0..3)
            .map(|c| (pixels[i][c] - mean[c]) * axis[c])
            .sum::<f32>()
    };
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for i in chosen() {
        lo = lo.min(along(i));
        hi = hi.max(along(i));
    }
    let end = |t: f32| std::array::from_fn(|c| mean[c] + axis[c] * t);
    let (mut c0, mut c1) = (to565(end(hi)), to565(end(lo)));
    let (index, error) = assign(&pixels, &used, c0, c1, weights);
    // Least squares: the end points that fit the chosen indices best.
    let (mut aa, mut ab, mut bb) = (0.0f32, 0.0f32, 0.0f32);
    let (mut ax, mut bx) = ([0.0f32; 3], [0.0f32; 3]);
    for i in chosen() {
        let b = weights[usize::from(index[i])];
        let a = 1.0 - b;
        aa += a * a;
        ab += a * b;
        bb += b * b;
        for c in 0..3 {
            ax[c] += a * pixels[i][c];
            bx[c] += b * pixels[i][c];
        }
    }
    let det = aa * bb - ab * ab;
    if det.abs() > 1e-6 {
        let r0 = to565(std::array::from_fn(|c| (ax[c] * bb - bx[c] * ab) / det));
        let r1 = to565(std::array::from_fn(|c| (bx[c] * aa - ax[c] * ab) / det));
        if assign(&pixels, &used, r0, r1, weights).1 < error {
            (c0, c1) = (r0, r1);
        }
    }
    // The order of the end points selects the mode: c0 > c1 is four colours.
    if transparent == (c0 > c1) {
        std::mem::swap(&mut c0, &mut c1);
    }
    let (mut index, _) = assign(&pixels, &used, c0, c1, weights);
    if !transparent && c0 == c1 {
        index = [0; 16];
    }
    out[..2].copy_from_slice(&c0.to_le_bytes());
    out[2..4].copy_from_slice(&c1.to_le_bytes());
    let bits = (0..16).fold(0u32, |acc, i| acc | (u32::from(index[i]) << (2 * i)));
    out[4..].copy_from_slice(&bits.to_le_bytes());
    out
}

/// The interpolated alpha block of DXT5.
fn alpha_block(block: &[[u8; 4]; 16]) -> [u8; 8] {
    let max = block.iter().map(|p| p[3]).max().unwrap_or(255);
    let min = block.iter().map(|p| p[3]).min().unwrap_or(0);
    let mut out = [0u8; 8];
    out[0] = max;
    out[1] = min;
    if max == min {
        return out;
    }
    let (a0, a1) = (u32::from(max), u32::from(min));
    let mut palette = [a0, a1, 0, 0, 0, 0, 0, 0];
    for k in 1..7 {
        palette[k + 1] = ((7 - k as u32) * a0 + k as u32 * a1) / 7;
    }
    let mut bits = 0u64;
    for (i, p) in block.iter().enumerate() {
        let a = u32::from(p[3]);
        let best = (0..8).min_by_key(|&k| palette[k].abs_diff(a)).unwrap_or(0);
        bits |= (best as u64) << (3 * i);
    }
    out[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    out
}

/// Compresses a picture to DXT blocks.
///
/// # Errors
///
/// [`Error::Format`] when the data length does not match the size.
pub fn encode_dxt(picture: &Rgba, format: Dxt) -> Result<Vec<u8>> {
    let (w, h) = (picture.width as usize, picture.height as usize);
    check_dims(picture.width, picture.height)?;
    if picture.data.len() != w * h * 4 {
        return Err(Error::format("picture data does not match its size"));
    }
    let mut out = Vec::new();
    for by in 0..h.div_ceil(4) {
        for bx in 0..w.div_ceil(4) {
            let block: [[u8; 4]; 16] = std::array::from_fn(|i| {
                let x = (bx * 4 + i % 4).min(w - 1);
                let y = (by * 4 + i / 4).min(h - 1);
                let at = (y * w + x) * 4;
                std::array::from_fn(|c| picture.data[at + c])
            });
            match format {
                Dxt::Dxt1 => {}
                Dxt::Dxt3 => {
                    let bits = (0..16).fold(0u64, |acc, i| {
                        acc | (((u64::from(block[i][3]) + 8) / 17) << (4 * i))
                    });
                    out.extend(bits.to_le_bytes());
                }
                Dxt::Dxt5 => out.extend(alpha_block(&block)),
            }
            out.extend(color_block(&block, format == Dxt::Dxt1));
        }
    }
    Ok(out)
}

/// A texture `.bin` from its levels: chunks smallest level first, as a zlib stream.
///
/// # Errors
///
/// Fails when a level is too large for the format or compression fails.
pub fn write_levels(levels: &[Level]) -> Result<Vec<u8>> {
    let mut sorted: Vec<&Level> = levels.iter().collect();
    sorted.sort_by_key(|l| std::cmp::Reverse(l.id));
    let mut out = ZlibEncoder::new(Vec::new(), Compression::best());
    for level in sorted {
        let size = i32::try_from(level.data.len()).map_err(|_| Error::limit("level too large"))?;
        out.write_all(&level.id.to_le_bytes())?;
        out.write_all(&size.to_le_bytes())?;
        out.write_all(&level.data)?;
    }
    Ok(out.finish()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::Limits;
    use crate::texture::{decode_dxt, read_levels, write_dds, write_png};

    fn picture(width: u32, height: u32) -> Rgba {
        let data = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .flat_map(|(x, y)| [(x * 8) as u8, (y * 8) as u8, 100, 255 - (x * 8) as u8])
            .collect();
        Rgba {
            width,
            height,
            data,
        }
    }

    #[test]
    fn compressed_picture_decodes_close_to_the_source() {
        let src = picture(16, 16);
        for format in [Dxt::Dxt1, Dxt::Dxt3, Dxt::Dxt5] {
            let mut src = src.clone();
            if format == Dxt::Dxt1 {
                src.data
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .for_each(|p| p[3] = 255);
            }
            let data = encode_dxt(&src, format).expect("encode");
            assert_eq!(data.len() as u64, format.level_size(16, 16));
            let back = decode_dxt(&data, 16, 16, format).expect("decode");
            let worst = back
                .iter()
                .zip(&src.data)
                .map(|(a, b)| a.abs_diff(*b))
                .max();
            assert!(worst.expect("pixels") <= 24, "{format:?}: {worst:?}");
        }
    }

    #[test]
    fn dxt1_keeps_cut_out_pixels_transparent() {
        let mut src = picture(4, 4);
        src.data
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|p| p[3] = 255);
        src.data[3] = 0;
        let data = encode_dxt(&src, Dxt::Dxt1).expect("encode");
        let back = decode_dxt(&data, 4, 4, Dxt::Dxt1).expect("decode");
        assert_eq!(back[3], 0);
        assert_eq!(back[7], 255);
    }

    #[test]
    fn levels_png_and_dds_round_trip() {
        let levels = vec![
            Level {
                id: 0,
                data: vec![1; 16],
            },
            Level {
                id: 1,
                data: vec![2; 16],
            },
        ];
        let bin = write_levels(&levels).expect("write");
        let read = read_levels(bin.as_slice(), &Limits::default()).expect("read");
        assert_eq!(read, [levels[1].clone(), levels[0].clone()]);

        let src = picture(5, 3);
        let png = write_png(5, 3, &src.data).expect("png");
        assert_eq!(read_png(&png).expect("read"), src);

        let dds = write_dds(4, 4, Dxt::Dxt5, &[&[7; 16], &[8; 16]]).expect("dds");
        let read = read_dds(&dds).expect("read");
        assert_eq!((read.width, read.height, read.format), (4, 4, Dxt::Dxt5));
        assert_eq!(read.levels, [vec![7; 16], vec![8; 16]]);
        assert!(read_dds(&dds[..140]).is_err());
    }
}
